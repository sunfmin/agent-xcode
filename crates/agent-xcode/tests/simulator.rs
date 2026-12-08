//! `agent-xcode simulator`, the real binary on a stand-in `xcrun`
//! (tests/fake/xcrun): the pool's leases, releases and reaps, each test on
//! a pool and a stand-in of its own. A real device's reset is held by
//! tests/simulator_device.rs.

mod stand_in;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// The binary cargo built for these tests.
const BINARY: &str = env!("CARGO_BIN_EXE_agent-xcode");

/// The runtime and the device type a lease takes when given none: the
/// newest plain iOS runtime and the first iPhone the stand-in lists.
const RUNTIME: &str = "com.apple.CoreSimulator.SimRuntime.iOS-27-2";
const IPHONE: &str = "com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro";

/// Two other device types the stand-in lists.
const PRO_MAX: &str = "com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro-Max";
const IPAD: &str = "com.apple.CoreSimulator.SimDeviceType.iPad-Pro-13-inch-M5";

/// A pool and a stand-in of one test's own, under the system's temporary
/// directory.
struct Host {
    dir: PathBuf,
    /// The `XDG_CACHE_HOME` the binary is given: `cache` under `dir`.
    xdg_cache: PathBuf,
    /// Where the binary keeps the pool's file under it.
    caches: PathBuf,
}

impl Host {
    fn new(test: &str) -> Host {
        let dir = std::env::temp_dir().join(format!(
            "agent-xcode-simulator-{test}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        stand_in::link(&dir.join("bin"));
        Host {
            xdg_cache: dir.join("cache"),
            caches: dir.join("cache"),
            dir,
        }
    }

    /// A host whose `XDG_CACHE_HOME` is set and empty: the pool falls back
    /// to `~/Library/Caches`.
    fn empty_xdg_cache(test: &str) -> Host {
        let host = Host::new(test);
        Host {
            xdg_cache: PathBuf::new(),
            caches: host.dir.join("Library/Caches"),
            ..host
        }
    }

    /// The binary with `args`, on this host's pool and stand-in.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(BINARY);
        command
            .args(args)
            .env_clear()
            .current_dir(&self.dir)
            .env("HOME", &self.dir)
            .env("XDG_CACHE_HOME", &self.xdg_cache)
            .env("FAKE_XCRUN_STATE", self.dir.join("xcrun"))
            .env("PATH", self.dir.join("bin"));
        // Where an instrumented binary writes its coverage (slimfit's run):
        // without it, into the directory it runs in.
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        command
    }

    /// Runs the binary with `args`: its answer and its exit code.
    fn run(&self, args: &[&str]) -> (serde_json::Value, i32) {
        answer(self.command(args))
    }

    /// Leases a device: its udid.
    fn lease(&self) -> String {
        let (answer, code) = self.run(&["simulator", "lease"]);
        assert_eq!(code, 0, "{answer}");
        answer["udid"].as_str().unwrap().to_owned()
    }

    /// Each call the stand-in recorded that starts with `what`.
    fn calls(&self, what: &str) -> Vec<String> {
        fs::read_to_string(self.dir.join("xcrun/calls"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.starts_with(what))
            .map(String::from)
            .collect()
    }

    /// The stand-in's device `udid`.
    fn device(&self, udid: &str) -> PathBuf {
        self.dir.join("xcrun/devices").join(udid)
    }

    /// The pool's file, read as it is, by no command of the binary.
    fn pool(&self) -> serde_json::Value {
        let file = self.caches.join("agent-xcode/simulators.json");
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    /// Writes `text` as the pool's file.
    fn write_pool(&self, text: &str) {
        let dir = self.caches.join("agent-xcode");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("simulators.json"), text).unwrap();
    }

    /// Whether the pool's file holds no device.
    fn drained(&self) -> bool {
        self.pool()["devices"].as_array().is_some_and(Vec::is_empty)
    }

    /// Waits until the stand-in has deleted every device it created: the
    /// event a reaper ends with. A reaper writes the pool's file, the device
    /// dropped, before it deletes the device, so the file drained is not that
    /// event; the stand-in's `delete` line, written once the device is gone,
    /// is.
    fn deleted(&self) {
        until("the stand-in to delete every device it created", || {
            let deleted = self.calls("delete");
            self.calls("create").iter().all(|create| {
                let udid = create.trim_start_matches("create ");
                deleted.contains(&format!("delete {udid}"))
            })
        });
    }

    /// Releases `udid` with an idle time of one second, waits until every
    /// device of this host is deleted (the reaper the release started
    /// deletes `udid`), and removes this host.
    fn end(self, udid: &str) {
        let (answer, code) = self.run(&["simulator", "release", udid, "--idle", "1"]);
        assert_eq!(code, 0, "{answer}");
        self.deleted();
        assert!(self.drained(), "the pool still holds {}", self.pool());
        self.remove();
    }

    /// Removes this host. A reaper that found nothing to delete may still be
    /// writing the pool's file as it is removed, so a removal that fails is
    /// tried again; one that still fails leaves the directory, which the next
    /// run of the same test removes first: a test proves the pool, not this.
    fn remove(self) {
        for _ in 0..50 {
            if fs::remove_dir_all(&self.dir).is_ok() || !self.dir.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// How long a test waits for an event before it gives up: only a bound on
/// a process that never comes. Each wait ends at its event, so a passing
/// test never waits it out, and a loaded host (load 60-200 in a gate) slows
/// an event, never skips it.
const PATIENCE: Duration = Duration::from_secs(120);

/// Waits until `done`, polling it, at most [`PATIENCE`]; panics naming
/// `what` it waited for past that.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < PATIENCE, "waited {PATIENCE:?} for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// Runs `command`: its stdout, as JSON, and its exit code.
fn answer(mut command: Command) -> (serde_json::Value, i32) {
    let output = command.output().expect("the binary runs");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let answer =
        serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("one JSON object: {stdout:?}"));
    (answer, output.status.code().expect("the binary exits"))
}

/// A lease run in the background, with `args`, whose boot is held until
/// `booted` exists: its stderr is written to `<name>.err` in the host's
/// directory, where [`Host::waits`] reads it.
fn held_lease(host: &Host, name: &str, booted: &Path, args: &[&str]) -> std::process::Child {
    let mut command = host.command(&[&["simulator", "lease"], args].concat());
    command
        .env("FAKE_XCRUN_BOOTED_WHEN", booted)
        .stdout(Stdio::piped())
        .stderr(fs::File::create(host.dir.join(format!("{name}.err"))).unwrap());
    command.spawn().unwrap()
}

/// The udid a lease run with [`held_lease`] answered.
fn leased(lease: std::process::Child) -> String {
    let output = lease.wait_with_output().unwrap();
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{answer}");
    answer["udid"].as_str().unwrap().to_owned()
}

impl Host {
    /// Whether the lease run with [`held_lease`] as `name` said it waits for
    /// another lease's boot.
    fn waits(&self, name: &str) -> bool {
        fs::read_to_string(self.dir.join(format!("{name}.err")))
            .unwrap_or_default()
            .lines()
            .any(|line| line.starts_with(r#"{"waiting":"#))
    }
}

#[test]
fn two_leases_at_once_get_two_devices_booted_one_after_the_other() {
    let host = Host::new("two");
    // Each boot is held until the test makes this file: the second lease
    // comes to its boot while the first one's device is still booting,
    // whatever the host's load. It waits for that boot to end; before it
    // waited, both boots began at once.
    let booted = host.dir.join("booted");
    let leases = [
        held_lease(&host, "a", &booted, &[]),
        held_lease(&host, "b", &booted, &[]),
    ];
    until(
        "one lease to wait for the other's boot, or two boots",
        || {
            let began = host.calls("began-boot").len();
            (began == 1 && (host.waits("a") || host.waits("b"))) || began == 2
        },
    );
    assert_eq!(host.calls("began-boot").len(), 1, "{:?}", host.calls(""));
    assert_eq!(host.calls("create").len(), 1, "{:?}", host.calls(""));
    fs::write(&booted, "").unwrap();
    let udids = leases.map(leased);
    assert_ne!(udids[0], udids[1]);
    assert_eq!(host.calls("create").len(), 2);
    assert_eq!(host.calls("boot").len(), 2);
    assert!(host.calls("overlap").is_empty(), "{:?}", host.calls(""));
    let (status, _) = host.run(&["simulator", "status"]);
    let devices = status["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 2, "{status}");
    for device in devices {
        assert_eq!(device["state"], "leased");
        assert_eq!(device["runtime"], RUNTIME);
        assert_eq!(device["device_type"], IPHONE);
        assert_eq!(device["leased_by"], std::process::id());
    }
    let (answer, code) = host.run(&["simulator", "release", &udids[0], "--idle", "1"]);
    assert_eq!(code, 0, "{answer}");
    host.end(&udids[1]);
}

#[test]
fn a_lease_of_an_idle_device_answers_while_another_boots() {
    let host = Host::new("idleboot");
    let idle = host.lease();
    let booted = host.dir.join("booted");
    let booting = held_lease(&host, "booting", &booted, &[]);
    until("the second device's boot to begin", || {
        host.calls("began-boot").len() == 2
    });
    let (answer, code) = host.run(&["simulator", "release", &idle, "--idle", "120"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(host.lease(), idle);
    assert_eq!(host.calls("boot").len(), 1, "{:?}", host.calls(""));
    fs::write(&booted, "").unwrap();
    let other = leased(booting);
    let (answer, code) = host.run(&["simulator", "release", &idle, "--idle", "1"]);
    assert_eq!(code, 0, "{answer}");
    host.end(&other);
}

#[test]
fn a_lease_waiting_for_a_boot_takes_a_device_released_meanwhile() {
    let host = Host::new("meanwhile");
    let first = host.lease();
    let booted = host.dir.join("booted");
    let booting = held_lease(&host, "booting", &booted, &[]);
    until("the second device's boot to begin", || {
        host.calls("began-boot").len() == 2
    });
    let waiting = held_lease(&host, "waiting", &booted, &[]);
    until("the third lease to wait for the boot", || {
        host.waits("waiting")
    });
    let (answer, code) = host.run(&["simulator", "release", &first, "--idle", "120"]);
    assert_eq!(code, 0, "{answer}");
    fs::write(&booted, "").unwrap();
    let other = leased(booting);
    assert_eq!(leased(waiting), first);
    assert_eq!(host.calls("create").len(), 2, "{:?}", host.calls(""));
    let (answer, code) = host.run(&["simulator", "release", &first, "--idle", "1"]);
    assert_eq!(code, 0, "{answer}");
    host.end(&other);
}

#[test]
fn a_booting_lease_killed_does_not_block_the_next() {
    let host = Host::new("killed");
    // The killed lease's holder, alive throughout: the pool drops the device
    // because the lease booting it is gone.
    let mut holder = Command::new("/bin/sleep").arg("600").spawn().unwrap();
    let booted = host.dir.join("booted");
    let mut killed = held_lease(
        &host,
        "killed",
        &booted,
        &["--holder", &holder.id().to_string()],
    );
    until("the killed lease's boot to begin", || {
        host.calls("began-boot").len() == 1
    });
    killed.kill().unwrap();
    killed.wait().unwrap();
    // Its boot, the stand-in's, still runs: only the lease was killed.
    let mut next = host.command(&["simulator", "lease"]);
    let mut next = next.stdout(Stdio::piped()).spawn().unwrap();
    until("the next lease to answer", || {
        next.try_wait().unwrap().is_some()
    });
    let udid = leased(next);
    let created = host.calls("create");
    assert_eq!(created.len(), 2, "{:?}", host.calls(""));
    assert_eq!(
        host.calls("delete"),
        [created[0].replace("create", "delete")]
    );
    // The killed lease's boot ends, so nothing outlives the test.
    fs::write(&booted, "").unwrap();
    holder.kill().unwrap();
    holder.wait().unwrap();
    host.end(&udid);
}

/// The gate dies while its lease still boots the device: the pool leaves the
/// device to that lease until it has ended, then to the next one.
#[test]
fn a_device_a_lease_is_booting_stays_its_own_when_the_gate_dies() {
    let host = Host::new("gatedies");
    let mut gate = Command::new("/bin/sleep").arg("600").spawn().unwrap();
    let booted = host.dir.join("booted");
    let holder = gate.id().to_string();
    let lease = held_lease(&host, "lease", &booted, &["--holder", &holder]);
    until("the lease's boot to begin", || {
        host.calls("began-boot").len() == 1
    });
    gate.kill().unwrap();
    gate.wait().unwrap();
    let (answer, code) = host.run(&["simulator", "reap"]);
    fs::write(&booted, "").unwrap();
    assert_eq!((answer, code), (serde_json::json!({"reaped": []}), 0));
    let udid = leased(lease);
    assert_eq!(host.lease(), udid);
    assert_eq!(host.calls(&format!("privacy {udid} reset all")).len(), 1);
    host.end(&udid);
}

/// A lease of another kind settles the pool as a release does: of the idle
/// device and one a dead gate left, the one of the default kind stays.
#[test]
fn a_lease_of_another_kind_keeps_the_idle_device_of_the_default_one() {
    let host = Host::new("otherkind");
    let mut gate = Command::new("/bin/sleep").arg("600").spawn().unwrap();
    let holder = gate.id().to_string();
    let lease = |device_type: &str, more: &[&str]| {
        let args = ["simulator", "lease", "--device-type", device_type];
        let (answer, code) = host.run(&[&args, more].concat());
        assert_eq!(code, 0, "{answer}");
        answer["udid"].as_str().unwrap().to_owned()
    };
    let release = |udid: &str, more: &[&str]| {
        let args = ["simulator", "release", udid, "--idle", "120"];
        let (answer, code) = host.run(&[&args, more].concat());
        assert_eq!(code, 0, "{answer}");
    };
    let ipad = lease(IPAD, &[]);
    release(&ipad, &["--off"]);
    let iphone = lease(IPHONE, &[]);
    let left = lease(PRO_MAX, &["--holder", &holder]);
    release(&iphone, &[]);
    gate.kill().unwrap();
    gate.wait().unwrap();
    assert_eq!(lease(IPAD, &[]), ipad);
    assert_eq!(host.calls("delete"), [format!("delete {left}")]);
    assert_eq!(host.lease(), iphone);
    release(&iphone, &["--off"]);
    host.remove();
}

#[test]
fn a_released_device_is_reset_and_leased_again_without_a_boot() {
    let host = Host::new("again");
    let udid = host.lease();
    // What the lease installed: the stand-in's app, beside the one the
    // device listed at its lease.
    fs::write(host.device(&udid).join("apps/com.example.tally"), "").unwrap();
    let (answer, code) = host.run(&["simulator", "release", &udid, "--idle", "5"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer,
        serde_json::json!({"released": udid, "uninstalled": ["com.example.tally"]})
    );
    assert!(
        host.device(&udid)
            .join("apps/com.apple.mobilesafari")
            .exists()
    );
    for reset in [
        format!("privacy {udid} reset all"),
        format!("keychain {udid} reset"),
        format!("ui {udid} appearance light"),
        format!("pbcopy {udid}"),
        format!("spawn {udid} launchctl kickstart -k user/"),
    ] {
        assert_eq!(host.calls(&reset).len(), 1, "{reset}: {:?}", host.calls(""));
    }
    let (status, _) = host.run(&["simulator", "status"]);
    assert_eq!(status["devices"][0]["state"], "idle", "{status}");
    assert_eq!(status["devices"][0]["idle_for"], 5, "{status}");
    assert_eq!(host.lease(), udid);
    assert_eq!(host.calls("create").len(), 1);
    assert_eq!(host.calls("boot").len(), 1);
    host.end(&udid);
}

#[test]
fn a_device_whose_testmanagerd_does_not_restart_is_deleted_at_its_release() {
    let host = Host::new("unkillable");
    let udid = host.lease();
    fs::write(host.device(&udid).join("unkillable"), "").unwrap();
    let (answer, code) = host.run(&["simulator", "release", &udid]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "simulator_failed");
    let message = answer["faults"][0]["message"].as_str().unwrap();
    assert!(message.contains("com.apple.testmanagerd"), "{answer}");
    assert!(!host.device(&udid).exists());
    assert!(host.drained(), "the pool still holds {}", host.pool());
    host.remove();
}

#[test]
fn a_dead_holders_lease_is_reset_and_leased_again() {
    let host = Host::new("dead");
    let mut gone = Command::new("/usr/bin/true").spawn().unwrap();
    let holder = gone.id().to_string();
    gone.wait().unwrap();
    let (answer, code) = host.run(&["simulator", "lease", "--holder", &holder]);
    assert_eq!(code, 0, "{answer}");
    let udid = answer["udid"].as_str().unwrap().to_owned();
    fs::write(host.device(&udid).join("apps/com.example.tally"), "").unwrap();
    assert_eq!(host.lease(), udid);
    assert_eq!(host.calls("create").len(), 1);
    assert_eq!(
        host.calls("uninstall"),
        [format!("uninstall {udid} com.example.tally")]
    );
    assert_eq!(host.calls(&format!("privacy {udid} reset all")).len(), 1);
    assert_eq!(host.calls(&format!("spawn {udid} launchctl")).len(), 1);
    let (status, _) = host.run(&["simulator", "status"]);
    assert_eq!(status["devices"][0]["leased_by"], std::process::id());
    host.end(&udid);
}

#[test]
fn a_device_the_pool_lost_is_deleted_once_its_holder_is_gone() {
    let host = Host::new("lost");
    let udid = host.lease();
    let mut gone = Command::new("/usr/bin/true").spawn().unwrap();
    gone.wait().unwrap();
    let dead = format!("agent-xcode pool {}", gone.id());
    // Devices the pool's file does not hold.
    let lost = |udid: &str, name: &str| {
        fs::create_dir_all(host.device(udid)).unwrap();
        fs::write(host.device(udid).join("state"), "Booted").unwrap();
        fs::write(host.device(udid).join("name"), name).unwrap();
    };
    let alive = format!("agent-xcode pool {}", std::process::id());
    lost("ALIVE", &alive);
    lost("OTHER", "iPhone 18 Pro");
    let commands: [&[&str]; 3] = [
        &["simulator", "release", &udid, "--idle", "120"],
        &["simulator", "lease"],
        &["simulator", "reap"],
    ];
    for command in commands {
        lost("LOST", &dead);
        let (answer, code) = host.run(command);
        assert_eq!(code, 0, "{answer}");
        assert!(!host.device("LOST").exists(), "after {command:?}");
        assert!(host.device("ALIVE").exists(), "after {command:?}");
        assert!(host.device("OTHER").exists(), "after {command:?}");
        if command[1] == "reap" {
            assert_eq!(answer, serde_json::json!({"reaped": ["LOST"]}));
        }
    }
    assert!(host.device(&udid).exists(), "the pool's own device stays");
    host.end(&udid);
}

#[test]
fn a_device_idle_past_its_time_is_deleted_with_no_command_run() {
    let host = Host::new("idle");
    let udid = host.lease();
    let (answer, code) = host.run(&["simulator", "release", &udid, "--idle", "1"]);
    assert_eq!(code, 0, "{answer}");
    // Only the pool's file and the stand-in's state are read from here: the
    // reaper the release started deletes the device. The test waits on the
    // stand-in's record of that delete, the reaper's last step, not on a
    // time: under load the reaper starts late, and between writing the pool
    // drained and deleting the device it can stall.
    host.deleted();
    assert!(host.drained(), "the pool still holds {}", host.pool());
    assert!(!host.device(&udid).exists());
    assert_eq!(host.calls("delete"), [format!("delete {udid}")]);
    host.remove();
}

#[test]
fn of_three_types_released_only_the_default_one_stays_booted_until_another_is_created() {
    let host = Host::new("types");
    let lease = |device_type: &str| {
        let (answer, code) = host.run(&["simulator", "lease", "--device-type", device_type]);
        assert_eq!(code, 0, "{answer}");
        answer["udid"].as_str().unwrap().to_owned()
    };
    // The devices the stand-in still has, and the pool's with their states.
    let held = || {
        let (status, _) = host.run(&["simulator", "status"]);
        let devices = status["devices"].as_array().unwrap().clone();
        let pool: Vec<(String, String)> = devices
            .iter()
            .map(|device| {
                let text = |key: &str| device[key].as_str().unwrap().to_owned();
                (text("udid"), text("state"))
            })
            .collect();
        assert!(pool.iter().all(|(udid, _)| host.device(udid).exists()));
        let made = fs::read_dir(host.dir.join("xcrun/devices")).unwrap();
        assert_eq!(made.count(), pool.len(), "{status}");
        pool
    };
    let udids = [IPHONE, PRO_MAX, IPAD].map(lease);
    assert_eq!(held().len(), 3);
    for udid in &udids {
        let (answer, code) = host.run(&["simulator", "release", udid, "--idle", "120"]);
        assert_eq!(code, 0, "{answer}");
    }
    assert_eq!(held(), [(udids[0].clone(), String::from("idle"))]);
    let ipad = lease(IPAD);
    assert_eq!(held(), [(ipad.clone(), String::from("leased"))]);
    host.end(&ipad);
}

#[test]
fn a_device_released_off_is_shut_down_and_booted_again_by_the_next_lease_of_its_kind() {
    let host = Host::new("off");
    let lease = || {
        let (answer, code) = host.run(&["simulator", "lease", "--device-type", PRO_MAX]);
        assert_eq!(code, 0, "{answer}");
        answer["udid"].as_str().unwrap().to_owned()
    };
    let udid = lease();
    let (answer, code) = host.run(&["simulator", "release", &udid, "--off", "--idle", "120"]);
    assert_eq!(code, 0, "{answer}");
    let state = fs::read_to_string(host.device(&udid).join("state")).unwrap();
    assert_eq!(state.trim(), "Shutdown");
    assert_eq!(host.pool()["devices"][0]["state"], "off");
    assert_eq!(lease(), udid);
    assert_eq!(host.calls("create").len(), 1);
    assert_eq!(host.calls("boot").len(), 2);
    host.end(&udid);
}

/// A newer agent-xcode, one not yet released among them, shares the pool: a
/// device in a state only it knows is left to it, even of the kind asked for
/// and past its idle time, and the lease goes on.
#[test]
fn a_lease_leaves_a_device_in_a_state_it_does_not_know_as_it_is() {
    let host = Host::new("newer");
    let newer = serde_json::json!({
        "udid": "NEWER",
        "runtime": RUNTIME,
        "device_type": IPHONE,
        "state": "hibernating",
        "idle_since": 1,
        "idle_for": 1,
        "apps": ["com.apple.mobilesafari"],
    });
    host.write_pool(&serde_json::json!({"devices": [newer]}).to_string());
    let udid = host.lease();
    assert_ne!(udid, "NEWER");
    assert_eq!(host.pool()["devices"][0], newer);
    let (status, code) = host.run(&["simulator", "status"]);
    assert_eq!((&status["devices"][0], code), (&newer, 0));
    let (answer, code) = host.run(&["simulator", "release", &udid, "--idle", "0"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(host.pool()["devices"], serde_json::json!([newer]));
    assert_eq!(host.calls("delete"), [format!("delete {udid}")]);
    host.remove();
}

#[test]
fn a_pool_s_file_that_does_not_parse_is_refused_with_a_fix_that_fits_and_left_as_it_is() {
    let host = Host::new("unparsed");
    host.write_pool("{\"devices\": 2}");
    let (answer, code) = host.run(&["simulator", "lease"]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "simulator_failed");
    let fix = answer["faults"][0]["fix"].as_str().unwrap();
    let file = host.caches.join("agent-xcode/simulators.json");
    for needed in [
        "brew upgrade sunfmin/tap/agent-xcode",
        file.to_str().unwrap(),
    ] {
        assert!(fix.contains(needed), "{answer}");
    }
    assert!(!fix.contains("writable"), "{answer}");
    assert_eq!(host.pool(), serde_json::json!({"devices": 2}));
    assert!(host.calls("create").is_empty());
    host.remove();
}

#[test]
fn a_device_that_no_longer_answers_is_deleted_and_replaced() {
    let host = Host::new("broken");
    let udid = host.lease();
    let (answer, code) = host.run(&["simulator", "release", &udid, "--idle", "30"]);
    assert_eq!(code, 0, "{answer}");
    fs::write(host.device(&udid).join("state"), "Shutdown\n").unwrap();
    let replaced = host.lease();
    assert_ne!(replaced, udid);
    assert!(!host.device(&udid).exists());
    let (status, _) = host.run(&["simulator", "status"]);
    assert_eq!(status["devices"].as_array().unwrap().len(), 1, "{status}");
    host.end(&replaced);
}

#[test]
fn a_release_of_a_device_not_leased_is_refused_with_its_fix() {
    let host = Host::new("unleased");
    let (answer, code) = host.run(&["simulator", "release", "0000-NOT-LEASED"]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "not_leased");
    assert!(
        answer["faults"][0]["fix"]
            .as_str()
            .unwrap()
            .contains("simulator lease"),
        "{answer}"
    );
    fs::remove_dir_all(&host.dir).unwrap();
}

#[test]
fn a_lease_with_no_ios_runtime_is_refused_with_its_fix() {
    let host = Host::new("none");
    let mut command = host.command(&["simulator", "lease"]);
    command.env("FAKE_XCRUN_NO_RUNTIMES", "1");
    let (answer, code) = answer(command);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "no_simulator");
    assert!(
        answer["faults"][0]["fix"]
            .as_str()
            .unwrap()
            .contains("xcodebuild -downloadPlatform iOS"),
        "{answer}"
    );
    assert!(host.calls("create").is_empty());
    fs::remove_dir_all(&host.dir).unwrap();
}

#[test]
fn a_device_whose_launchd_does_not_answer_is_deleted_and_replaced() {
    let host = Host::new("silent");
    let udid = host.lease();
    let (answer, code) = host.run(&["simulator", "release", &udid, "--idle", "30"]);
    assert_eq!(code, 0, "{answer}");
    // Booted, and listing its apps, but its launchd tells nothing.
    fs::write(host.device(&udid).join("silent"), "").unwrap();
    let replaced = host.lease();
    assert_ne!(replaced, udid);
    assert!(!host.device(&udid).exists());
    host.end(&replaced);
}

#[test]
fn a_command_that_outlives_the_stand_in_never_runs_the_real_xcrun() {
    let host = Host::new("outlives");
    fs::remove_file(host.dir.join("bin/xcrun")).unwrap();
    // A runtime no `simctl` lists, so even the real one would only list.
    let (answer, _) = host.run(&["simulator", "lease", "--runtime", "none"]);
    assert_eq!(answer["faults"][0]["code"], "simulator_failed", "{answer}");
    host.remove();
}

#[test]
fn a_lease_of_a_runtime_simctl_does_not_list_is_refused_with_its_fix() {
    let host = Host::new("unknown");
    let (answer, code) = host.run(&[
        "simulator",
        "lease",
        "--runtime",
        "com.apple.CoreSimulator.SimRuntime.iOS-99-0",
    ]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "no_simulator");
    assert!(
        answer["faults"][0]["message"]
            .as_str()
            .unwrap()
            .contains("iOS-99-0"),
        "{answer}"
    );
    assert!(host.calls("create").is_empty());
    fs::remove_dir_all(&host.dir).unwrap();
}

#[test]
fn an_empty_xdg_cache_home_keeps_the_pool_under_library_caches() {
    let host = Host::empty_xdg_cache("emptyxdg");
    let udid = host.lease();
    assert_eq!(host.pool()["devices"][0]["udid"], udid.as_str());
    host.end(&udid);
}

#[test]
fn a_boot_slower_than_its_bound_is_refused_naming_the_boot() {
    let host = Host::new("slowboot");
    let mut command = host.command(&["simulator", "lease", "--boot-within", "1"]);
    // A boot that never ends: the lease answers only because each of its two
    // tries is stopped at its bound. It waits on the lease's exit, at most
    // PATIENCE, which a lease that waited out a boot would never reach.
    command.env("FAKE_XCRUN_BOOTED_WHEN", host.dir.join("never"));
    let mut lease = command.stdout(Stdio::piped()).spawn().unwrap();
    until("the lease to stop its boots", || {
        lease.try_wait().unwrap().is_some()
    });
    let output = lease.wait_with_output().unwrap();
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let code = output.status.code().unwrap();
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "simulator_failed");
    let message = answer["faults"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("did not finish booting within 1s"),
        "{answer}"
    );
    assert!(
        answer["faults"][0]["fix"]
            .as_str()
            .unwrap()
            .contains("--boot-within"),
        "{answer}"
    );
    assert_eq!(host.calls("delete").len(), 2, "{answer}");
    assert!(host.drained(), "the pool still holds {}", host.pool());
    fs::remove_dir_all(&host.dir).unwrap();
}

#[test]
fn a_boot_that_fails_is_refused_with_what_simctl_said() {
    let host = Host::new("failboot");
    let mut command = host.command(&["simulator", "lease"]);
    command.env("FAKE_XCRUN_BOOT_FAILS", "1");
    let (answer, code) = answer(command);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "simulator_failed");
    let message = answer["faults"][0]["message"].as_str().unwrap();
    assert!(message.contains("bootstatus"), "{answer}");
    assert!(message.contains("the stand-in refuses"), "{answer}");
    assert!(host.drained(), "the pool still holds {}", host.pool());
    fs::remove_dir_all(&host.dir).unwrap();
}
