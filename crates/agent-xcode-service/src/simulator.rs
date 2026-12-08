//! `agent-xcode simulator`: the pool of booted simulators gates lease, its
//! file under the user's cache directory, changed under a lock of its own.
//! What each action decides is `agent_xcode_core::pool`'s; this reads the
//! file, the clock and which holders run, and does it through `simctl`.

use std::{
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use agent_xcode_core::{
    Answer, Fault, Refusal, Simulator,
    pool::{self, Kind, Lease, Pool},
};

use crate::simctl;

/// The pool's file, in its directory.
const FILE: &str = "simulators.json";

/// How many devices one lease tries before it gives up: one that fails its
/// boot, its check or its reset is deleted and replaced, once.
const TRIES: usize = 2;

/// Answers `agent-xcode simulator`.
pub fn simulator(asked: &Simulator) -> Answer {
    match asked {
        Simulator::Lease {
            runtime,
            device_type,
            holder,
            boot_within,
        } => lease(
            runtime.as_deref(),
            device_type.as_deref(),
            holder.unwrap_or_else(parent),
            *boot_within,
        ),
        Simulator::Release { udid, idle, off } => release(udid, *idle, *off),
        Simulator::Status => locked(|pool| Ok(pool.clone())).map_or_else(
            |fault| Answer::refused(vec![fault]),
            |pool| Answer::Pool {
                devices: pool.devices,
            },
        ),
        Simulator::Reap { after } => {
            thread::sleep(Duration::from_secs(*after));
            match settle() {
                Ok(reaped) => Answer::Reaped { reaped },
                Err(fault) => Answer::refused(vec![fault]),
            }
        }
    }
}

/// The process that ran this one, the lease's holder when none is given. Only
/// Unix names it; elsewhere, where no `simctl` runs and every lease is refused,
/// this process stands in.
fn parent() -> u32 {
    #[cfg(unix)]
    return std::os::unix::process::parent_id();
    #[cfg(not(unix))]
    return std::process::id();
}

/// Leases a booted device of `runtime` and `device_type` to `holder`, a
/// device it creates booted within `boot_within` seconds.
fn lease(
    runtime: Option<&str>,
    device_type: Option<&str>,
    holder: u32,
    boot_within: u64,
) -> Answer {
    let kind = match kind(runtime, device_type) {
        Ok(kind) => kind,
        Err(fault) => return Answer::refused(vec![fault]),
    };
    let likely = match (runtime, device_type) {
        (None, None) => Some(kind.clone()),
        _ => likely(),
    };
    let mut said = Vec::new();
    for _ in 0..TRIES {
        let (turn, dropped, lease, udid) = match take(&kind, likely.as_ref(), holder) {
            Ok(taken) => taken,
            Err(fault) => return Answer::refused(vec![fault]),
        };
        delete_all(&dropped);
        let ready = match lease {
            Lease::Ready(_) => simctl::answers(&udid),
            Lease::Reset { apps, .. } => reset(&udid, &apps).and_then(|_| simctl::answers(&udid)),
            Lease::Create(_) | Lease::Boot(_) => {
                simctl::boot(&udid, boot_within).and_then(|()| simctl::answers(&udid))
            }
        }
        .and_then(|()| simctl::apps(&udid));
        drop(turn);
        match ready {
            Ok(apps) => {
                let recorded = locked(|pool| Ok(pool.leased(&udid, command(), holder, apps)));
                return match recorded {
                    Ok(true) => Answer::Leased { udid },
                    Ok(false) => Answer::refused(vec![failed(
                        format!("{udid} left the pool while it was leased"),
                        "run `agent-xcode simulator lease` again",
                    )]),
                    Err(fault) => Answer::refused(vec![fault]),
                };
            }
            Err(why) => {
                said.push(why);
                if let Err(fault) = discard(&udid) {
                    return Answer::refused(vec![fault]);
                }
            }
        }
    }
    Answer::refused(vec![failed(
        format!(
            "no device of the pool booted and answered: {}",
            said.join("; ")
        ),
        "see that `xcrun simctl bootstatus <udid> -b` boots a simulator here; on a loaded host give a boot longer with `--boot-within <seconds>`; each device that failed is deleted",
    )])
}

/// The process at work on a device, this one: the pool leases the device to
/// it until it hands it over or frees it ([`pool::Device::leased_by`]).
fn command() -> u32 {
    std::process::id()
}

/// A device of `kind` for `holder` from the pool, an idle or a stale one as
/// [`Pool::lease`] decides, else one kept off or created, and of the others
/// free the one [`Pool::keep_one`] keeps, `likely` its kind: the pool's turn to
/// boot, held when it boots one, the devices dropped, to delete, the lease and
/// its udid. A lease that has to boot a device waits for the turn first, and
/// then looks at the pool again: one may have been released meanwhile.
#[allow(clippy::type_complexity)]
fn take(
    kind: &Kind,
    likely: Option<&Kind>,
    holder: u32,
) -> Result<(Option<File>, Vec<String>, Lease, String), Fault> {
    let mut turn = None;
    loop {
        let waited = turn.is_some();
        let taken = locked(|pool| {
            let mut dropped = expired(pool);
            let before = pool.clone();
            let lease = pool.lease(kind, command());
            let udid = match &lease {
                Lease::Ready(udid) | Lease::Reset { udid, .. } => udid.clone(),
                Lease::Create(_) | Lease::Boot(_) if !waited => {
                    *pool = before;
                    dropped.extend(pool.keep_one(likely));
                    return Ok(Err(dropped));
                }
                Lease::Boot(udid) => udid.clone(),
                Lease::Create(unusable) => {
                    dropped.extend_from_slice(unusable);
                    let udid =
                        simctl::create(&pool::name(holder), &kind.device_type, &kind.runtime)
                            .map_err(|why| {
                                failed(why, "see that `xcrun simctl create` works here")
                            })?;
                    pool.booting(udid.clone(), kind, command());
                    udid
                }
            };
            dropped.extend(pool.keep_one(likely));
            Ok(Ok((dropped, lease, udid)))
        })?;
        match taken {
            Ok((dropped, lease, udid)) => {
                let turn = turn.filter(|_| matches!(lease, Lease::Create(_) | Lease::Boot(_)));
                return Ok((turn, dropped, lease, udid));
            }
            Err(dropped) => {
                delete_all(&dropped);
                turn = Some(boot_turn()?);
            }
        }
    }
}

/// The pool's turn to boot a device, its lock `simulators.boot.lock` held
/// until the file is dropped, or its process ends: waits while another lease
/// holds it, saying so on stderr. Only the creation and the boot of a device
/// take it, since boots at once are what load the host most; nothing else of
/// the pool waits for it.
fn boot_turn() -> Result<File, Fault> {
    let lock = opened("simulators.boot.lock")?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => {
            eprintln!(
                "{}",
                serde_json::json!({"waiting": "another lease of the pool is booting a device: this one looks at the pool again once that boot ends, and boots one only if it still has to"})
            );
            lock.lock()
                .map_err(|error| unwritable(format!("could not be locked: {error}")))?;
            Ok(lock)
        }
        Err(TryLockError::Error(error)) => Err(unwritable(format!("could not be locked: {error}"))),
    }
}

/// The runtime and the device type a lease asks for, each checked; the
/// newest iOS runtime and the first iPhone when not given.
fn kind(runtime: Option<&str>, device_type: Option<&str>) -> Result<Kind, Fault> {
    let none = |what: String| Fault {
        code: Refusal::NoSimulator,
        message: what,
        fix: String::from(
            "install an iOS simulator runtime, `xcodebuild -downloadPlatform iOS`, or name one `xcrun simctl list runtimes available` and `xcrun simctl list devicetypes` list",
        ),
    };
    let listed = |found: Result<Option<String>, String>, what: &str| match found {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err(none(format!(
            "this Xcode has no {what} (`xcrun simctl list`)"
        ))),
        Err(why) => Err(failed(why, "see that `xcrun simctl list` works here")),
    };
    let given = |given: &str| match simctl::knows(given) {
        Ok(true) => Ok(String::from(given)),
        Ok(false) => Err(none(format!("`xcrun simctl list` lists no `{given}`"))),
        Err(why) => Err(failed(why, "see that `xcrun simctl list` works here")),
    };
    let runtime = match runtime {
        Some(runtime) => given(runtime)?,
        None => listed(simctl::newest_ios(), "iOS simulator runtime")?,
    };
    let device_type = match device_type {
        Some(device_type) => given(device_type)?,
        None => listed(simctl::first_iphone(), "iPhone device type")?,
    };
    Ok(Kind {
        runtime,
        device_type,
    })
}

/// The kind the next lease most likely asks for, the one a lease given none
/// takes; none when `simctl` does not list it.
fn likely() -> Option<Kind> {
    kind(None, None).ok()
}

/// Releases `udid`: resets it, marks it idle for `idle` seconds, deletes the
/// devices the pool then drops, and starts the reaper that deletes it if it is
/// still idle then; or, `off`, shuts it down and keeps it that long, which the
/// next lease's or release's settling deletes once past.
fn release(udid: &str, idle: u64, off: bool) -> Answer {
    let likely = likely();
    let apps = locked(|pool| {
        let dropped = settled(pool, likely.as_ref());
        Ok((dropped, pool.releasing(udid, command())))
    });
    let (dropped, apps) = match apps {
        Ok(found) => found,
        Err(fault) => return Answer::refused(vec![fault]),
    };
    delete_all(&dropped);
    let Some(apps) = apps else {
        return Answer::refused(vec![Fault {
            code: Refusal::NotLeased,
            message: format!("the pool holds no lease of {udid}"),
            fix: String::from(
                "release only the udid `agent-xcode simulator lease` answered, once; `agent-xcode simulator status` lists the pool",
            ),
        }]);
    };
    let uninstalled = match reset(udid, &apps).and_then(|uninstalled| {
        if off {
            simctl::shutdown(udid)?;
        }
        Ok(uninstalled)
    }) {
        Ok(uninstalled) => uninstalled,
        Err(why) => {
            let _ = discard(udid);
            return Answer::refused(vec![failed(
                format!("{udid} could not be reset or shut down, so it was deleted: {why}"),
                "nothing to do: the next lease makes a device in its place",
            )]);
        }
    };
    match locked(|pool| Ok(pool.release(udid, command(), now(), idle, off, likely.as_ref()))) {
        Ok(dropped) => delete_all(&dropped),
        Err(fault) => return Answer::refused(vec![fault]),
    }
    if !off {
        reaper(idle);
    }
    Answer::Released {
        released: String::from(udid),
        uninstalled,
    }
}

/// Resets `udid` to what a fresh device has: each app it lists that `apps`,
/// what it listed at its lease, does not, uninstalled, then the rest of
/// [`simctl::reset`]. Answers the apps uninstalled.
fn reset(udid: &str, apps: &[String]) -> Result<Vec<String>, String> {
    let installed: Vec<String> = simctl::apps(udid)?
        .into_iter()
        .filter(|app| !apps.contains(app))
        .collect();
    for app in &installed {
        simctl::uninstall(udid, app)?;
    }
    simctl::reset(udid)?;
    Ok(installed)
}

/// Starts `agent-xcode simulator reap --after <idle>`, detached: in a
/// process group of its own, so the gate's end does not end it, with nothing
/// to read or write.
fn reaper(idle: u64) {
    let Ok(binary) = std::env::current_exe() else {
        return;
    };
    let mut reap = Command::new(binary);
    reap.args(["simulator", "reap", "--after", &idle.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut reap, 0);
    let _ = reap.spawn();
}

/// Settles the pool and deletes what it dropped ([`Pool::settle`]). A pool
/// with no file holds nothing, and is left without one.
fn settle() -> Result<Vec<String>, Fault> {
    if !directory().join(FILE).exists() {
        return Ok(Vec::new());
    }
    let likely = likely();
    let dropped = locked(|pool| Ok(settled(pool, likely.as_ref())))?;
    delete_all(&dropped);
    Ok(dropped)
}

/// Settles `pool` now, as [`Pool::settle`] does: [`expired`], then of the
/// devices free the one that stays. Answers the devices to delete once the
/// lock is let go.
fn settled(pool: &mut Pool, likely: Option<&Kind>) -> Vec<String> {
    let mut dropped = expired(pool);
    dropped.extend(pool.keep_one(likely));
    dropped
}

/// Expires `pool` now, with the holders that no longer run: the devices it
/// dropped and those it lost ([`Pool::lost`]), to delete once the lock is let
/// go. A lease creates its device and records it under one hold of the lock,
/// so none is lost for being created now. When `simctl` lists no devices, the
/// lost ones wait for the next settling.
fn expired(pool: &mut Pool) -> Vec<String> {
    let lost = pool.lost(simctl::devices().unwrap_or_default());
    let mut dropped = pool.expire(now(), &dead(&pool.holders()));
    for (udid, holder) in lost {
        if !dead(&[holder]).is_empty() {
            dropped.push(udid);
        }
    }
    dropped
}

/// Drops `udid`, which failed its check or its reset, from the pool, and
/// deletes it if this process still held it. One stopped between the two
/// leaves a device the pool lost ([`Pool::lost`]).
fn discard(udid: &str) -> Result<(), Fault> {
    if locked(|pool| Ok(pool.remove(udid, command())))? {
        let _ = simctl::delete(udid);
    }
    Ok(())
}

/// Deletes each of `udids`, which the pool no longer holds.
fn delete_all(udids: &[String]) {
    for udid in udids {
        let _ = simctl::delete(udid);
    }
}

/// Which of `holders` no longer run.
fn dead(holders: &[u32]) -> Vec<u32> {
    holders
        .iter()
        .copied()
        .filter(|holder| {
            !Command::new("kill")
                .args(["-0", &holder.to_string()])
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
        .collect()
}

/// Seconds since the epoch.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The pool's directory: `agent-xcode` under the user's cache directory,
/// `XDG_CACHE_HOME` when set, else `~/Library/Caches`.
fn directory() -> PathBuf {
    let cache = match std::env::var_os("XDG_CACHE_HOME") {
        Some(cache) if !cache.is_empty() => PathBuf::from(cache),
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Caches"),
    };
    cache.join("agent-xcode")
}

/// Runs `change` on the pool under its lock, and writes the pool back whole
/// when `change` succeeds.
fn locked<T>(change: impl FnOnce(&mut Pool) -> Result<T, Fault>) -> Result<T, Fault> {
    let dir = directory();
    let lock = opened("simulators.lock")?;
    lock.lock()
        .map_err(|error| unwritable(format!("could not be locked: {error}")))?;
    let file = dir.join(FILE);
    let mut pool: Pool = match fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| unreadable(&file, &error))?,
        Err(_) => Pool::default(),
    };
    let answer = change(&mut pool)?;
    let text = serde_json::to_string_pretty(&pool)
        .map_err(|error| unwritable(format!("could not be written: {error}")))?;
    let beside = dir.join("simulators.json.new");
    fs::write(&beside, text)
        .and_then(|()| fs::rename(&beside, &file))
        .map_err(|error| unwritable(format!("could not be written: {error}")))?;
    Ok(answer)
}

/// The lock file `name` in the pool's directory, both made when missing.
fn opened(name: &str) -> Result<File, Fault> {
    let dir = directory();
    fs::create_dir_all(&dir).map_err(|error| unwritable(format!("could not be made: {error}")))?;
    File::create(dir.join(name))
        .map_err(|error| unwritable(format!("could not be locked: {error}")))
}

/// The fault of the pool's `file` when it does not parse.
fn unreadable(file: &Path, error: &serde_json::Error) -> Fault {
    let file = file.display();
    failed(
        format!("the pool's file {file} is not one this agent-xcode reads: {error}"),
        &format!(
            "a newer agent-xcode may have written it: run `brew upgrade sunfmin/tap/agent-xcode`, then this again; if the newest does not read it either, delete {file} while no gate runs: the next lease starts an empty pool and deletes the devices the file held"
        ),
    )
}

/// A fault of writing or locking the pool's files: `why` it failed.
fn unwritable(why: String) -> Fault {
    failed(
        format!("the pool's file in {} {why}", directory().display()),
        "see that the user's cache directory is writable",
    )
}

/// A `simulator_failed` fault: `why`, and its fix.
fn failed(why: String, fix: &str) -> Fault {
    Fault {
        code: Refusal::SimulatorFailed,
        message: why,
        fix: String::from(fix),
    }
}
