//! `agent-xcode simulator` on a real device, from this user's pool, as a
//! gate leases one: what a lease leaves on it, its release takes away. It
//! needs Xcode and an iOS simulator runtime, as the gate's iOS tests do, and
//! runs under the gate's hold of the host resource `ios-simulator`.

mod scratch;

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use scratch::Scratch;

/// The binary cargo built for these tests.
const BINARY: &str = env!("CARGO_BIN_EXE_agent-xcode");

/// The app this test installs.
const PROBE: &str = "dev.agent-xcode.pool-probe";

/// Runs `program` with `args`; panics, naming what it said, when it fails.
fn ran(program: &str, args: &[&str]) -> Output {
    let output = Command::new(program).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "`{program} {}` failed: {}{}",
        args.join(" "),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// The binary's answer to `args`, which must succeed. Its environment names
/// `dir`, so the reaper a release starts on the user's pool ends with the
/// test: the device stays idle for the next lease, and the next command of
/// the pool deletes it once past its time.
fn agent_xcode(dir: &Scratch, args: &[&str]) -> serde_json::Value {
    let output = Command::new(BINARY)
        .args(args)
        .env("AGENT_XCODE_TEST", dir.join("device"))
        .output()
        .unwrap();
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{answer}");
    answer
}

/// The one number `query` counts in the SQLite database at `db`.
fn count(db: &Path, query: &str) -> u64 {
    let output = ran("sqlite3", &[&db.display().to_string(), query]);
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap()
}

/// An app for the simulator in `dir`, signed ad hoc, as `simctl install`
/// takes it. Nothing launches it, so its executable is an empty C `main`,
/// which clang builds in a third of the CPU time `swiftc` takes.
fn probe_app(dir: &Path) -> String {
    let app = dir.join("Probe.app");
    fs::create_dir_all(&app).unwrap();
    fs::write(
        app.join("Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{PROBE}</string>
<key>CFBundleExecutable</key><string>Probe</string>
<key>CFBundleName</key><string>Probe</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>1</string>
</dict></plist>
"#
        ),
    )
    .unwrap();
    let main = dir.join("main.c");
    fs::write(&main, "int main(void) { return 0; }\n").unwrap();
    let target = format!(
        "{}-apple-ios18.0-simulator",
        std::env::consts::ARCH.replace("aarch64", "arm64")
    );
    let executable = app.join("Probe").display().to_string();
    let main = main.display().to_string();
    ran(
        "xcrun",
        &[
            "--sdk",
            "iphonesimulator",
            "clang",
            "-target",
            &target,
            &main,
            "-o",
            &executable,
        ],
    );
    let app = app.display().to_string();
    ran("codesign", &["--force", "--sign", "-", &app]);
    app
}

/// What the device `udid` holds of this test: whether the probe is
/// installed, its privacy grants, and the certificates in its keychain.
fn held(udid: &str, data: &Path) -> (bool, u64, u64) {
    let installed = Command::new("xcrun")
        .args(["simctl", "get_app_container", udid, PROBE])
        .output()
        .unwrap()
        .status
        .success();
    let grants = count(
        &data.join("Library/TCC/TCC.db"),
        &format!("select count(*) from access where client = '{PROBE}'"),
    );
    let certificates = count(
        &data.join("Library/Keychains/keychain-2-debug.db"),
        "select count(*) from cert",
    );
    (installed, grants, certificates)
}

/// The process id of the `testmanagerd` the device `udid` runs, as its
/// launchd lists it (`"PID" = 123;`); none when it runs none, since launchd
/// starts it on demand and may end it.
fn testmanagerd(udid: &str) -> Option<u32> {
    let listed = ran(
        "xcrun",
        &[
            "simctl",
            "spawn",
            udid,
            "launchctl",
            "list",
            "com.apple.testmanagerd",
        ],
    );
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .find_map(|line| line.trim().strip_prefix("\"PID\" = ")?.strip_suffix(';'))
        .map(|pid| pid.parse().unwrap())
}

/// Whether this test was built from cargo-mutants' copy of the tree
/// (`cargo-mutants-<root>-*.tmp`, `slimfit help costs`), so the binary it
/// runs is a mutant's. A mutated pool works on the user's real pool: it
/// could delete its devices and boot new ones, one per mutant. The pool's
/// logic is held without a device by `agent_xcode_core::pool`'s tests and
/// tests/simulator.rs, which a mutant still runs.
fn a_mutants_build() -> bool {
    env!("CARGO_MANIFEST_DIR").contains("/cargo-mutants-")
}

#[test]
fn a_release_takes_away_the_app_the_keychain_item_and_the_grant_its_lease_left() {
    if a_mutants_build() {
        return;
    }
    let dir = Scratch::new("device");
    let app = probe_app(&dir);
    let certificate = dir.join("certificate.pem").display().to_string();
    let key = dir.join("key.pem").display().to_string();
    ran(
        "openssl",
        &[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=agent-xcode pool probe",
            "-keyout",
            &key,
            "-out",
            &certificate,
        ],
    );

    let leased = agent_xcode(&dir, &["simulator", "lease"]);
    let udid = leased["udid"].as_str().unwrap().to_owned();
    let home = ran("xcrun", &["simctl", "getenv", &udid, "HOME"]);
    let data = std::path::PathBuf::from(String::from_utf8_lossy(&home.stdout).trim());

    ran("xcrun", &["simctl", "install", &udid, &app]);
    ran(
        "xcrun",
        &["simctl", "privacy", &udid, "grant", "photos", PROBE],
    );
    ran(
        "xcrun",
        &["simctl", "keychain", &udid, "add-cert", &certificate],
    );
    let (installed, grants, certificates) = held(&udid, &data);
    assert!(
        installed && grants == 1 && certificates >= 1,
        "the lease left {:?}",
        (installed, grants, certificates)
    );

    let served = testmanagerd(&udid);

    let released = agent_xcode(&dir, &["simulator", "release", &udid]);
    assert_eq!(
        released["uninstalled"],
        serde_json::json!([PROBE]),
        "{released}"
    );
    // What the next lease of this device sees.
    assert_eq!(held(&udid, &data), (false, 0, 0));
    let next = testmanagerd(&udid);
    assert!(
        next.is_some() && next != served,
        "{served:?}, then {next:?}"
    );
}
