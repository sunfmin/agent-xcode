//! `xcrun simctl`, the one place that builds its command lines: what the
//! pool asks of a device, each call answering what it said when it fails.

use std::{
    io::{Read, Write},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

/// What the newest iOS runtime's identifier matches: `iOS-<version>` and
/// nothing after it, so a runtime for one device (`…-iPhone19-4`) is passed
/// over, as the gates' own pick did.
fn plain_ios(identifier: &str) -> bool {
    identifier
        .strip_prefix("com.apple.CoreSimulator.SimRuntime.iOS-")
        .is_some_and(|version| {
            !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '-')
        })
}

/// Runs `xcrun simctl <args>`: its output, or what it said when it failed.
fn simctl(args: &[&str]) -> Result<Output, String> {
    let output = Command::new("xcrun")
        .arg("simctl")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("`xcrun simctl {}` could not run: {error}", args.join(" ")))?;
    if output.status.success() {
        return Ok(output);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "`xcrun simctl {}` failed: {}",
        args.join(" "),
        said.trim()
    ))
}

/// `xcrun simctl list -j <what>`, read as JSON.
fn listed(what: &[&str]) -> Result<serde_json::Value, String> {
    let mut args = vec!["list", "-j"];
    args.extend(what);
    let output = simctl(&args)?;
    serde_json::from_slice(&output.stdout).map_err(|error| {
        format!(
            "`xcrun simctl list -j {}` is not JSON: {error}",
            what.join(" ")
        )
    })
}

/// The newest available iOS runtime, the last `simctl` lists.
pub(crate) fn newest_ios() -> Result<Option<String>, String> {
    let listed = listed(&["runtimes", "available"])?;
    let runtimes = listed["runtimes"].as_array().cloned().unwrap_or_default();
    Ok(runtimes
        .iter()
        .filter_map(|runtime| runtime["identifier"].as_str())
        .rfind(|identifier| plain_ios(identifier))
        .map(String::from))
}

/// The first iPhone device type `simctl` lists.
pub(crate) fn first_iphone() -> Result<Option<String>, String> {
    let listed = listed(&["devicetypes"])?;
    let types = listed["devicetypes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(types
        .iter()
        .find(|kind| {
            kind["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("iPhone"))
        })
        .and_then(|kind| kind["identifier"].as_str())
        .map(String::from))
}

/// The first device type `simctl` lists whose name holds `named`: the
/// newest of its kind, since it lists them newest first.
pub(crate) fn device_type(named: &str) -> Result<Option<String>, String> {
    let listed = listed(&["devicetypes"])?;
    let types = listed["devicetypes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(types
        .iter()
        .find(|kind| {
            kind["name"]
                .as_str()
                .is_some_and(|name| name.contains(named))
        })
        .and_then(|kind| kind["identifier"].as_str())
        .map(String::from))
}

/// Whether `simctl` lists `identifier` among its available runtimes or its
/// device types.
pub(crate) fn knows(identifier: &str) -> Result<bool, String> {
    let runtimes = listed(&["runtimes", "available"])?;
    let types = listed(&["devicetypes"])?;
    let named = |list: &serde_json::Value, key: &str| {
        list[key].as_array().is_some_and(|items| {
            items
                .iter()
                .any(|item| item["identifier"].as_str() == Some(identifier))
        })
    };
    Ok(named(&runtimes, "runtimes") || named(&types, "devicetypes"))
}

/// Every device `simctl` lists, of any runtime and in any state, as it
/// lists it.
fn listed_devices() -> Result<Vec<serde_json::Value>, String> {
    let listed = listed(&["devices"])?;
    let runtimes = listed["devices"].as_object().cloned().unwrap_or_default();
    Ok(runtimes
        .values()
        .filter_map(|devices| devices.as_array())
        .flatten()
        .cloned()
        .collect())
}

/// Every device `simctl` lists, of any runtime and in any state: its udid
/// and its name.
pub(crate) fn devices() -> Result<Vec<(String, String)>, String> {
    Ok(listed_devices()?
        .iter()
        .filter_map(|device| {
            let udid = device["udid"].as_str()?;
            Some((String::from(udid), String::from(device["name"].as_str()?)))
        })
        .collect())
}

/// Creates a device named `name`: its udid.
pub(crate) fn create(name: &str, device_type: &str, runtime: &str) -> Result<String, String> {
    let output = simctl(&["create", name, device_type, runtime])?;
    let udid = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if udid.is_empty() {
        return Err(String::from("`xcrun simctl create` answered no udid"));
    }
    Ok(udid)
}

/// Boots `udid` and waits until it has booted, at most `within` seconds:
/// past them the wait is stopped, and answered as a failure that says it
/// was the boot.
pub(crate) fn boot(udid: &str, within: u64) -> Result<(), String> {
    let line = format!("`xcrun simctl bootstatus {udid} -b`");
    let mut child = Command::new("xcrun")
        .args(["simctl", "bootstatus", udid, "-b"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{line} could not run: {error}"))?;
    let deadline = Instant::now() + Duration::from_secs(within);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                let mut said = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_string(&mut said);
                }
                return Err(format!("{line} failed: {}", said.trim()));
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{udid} did not finish booting within {within}s ({line} was still waiting; a loaded host boots slowly)"
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(error) => return Err(format!("{line} could not be waited on: {error}")),
        }
    }
}

/// Whether `udid` is booted and answers: `simctl` lists it `Booted`, and
/// its launchd tells its `HOME`. Only the listing tells the state: `getenv`
/// answers a device shut down too (truefit.toml, the contract of
/// tests/fake/xcrun).
pub(crate) fn answers(udid: &str) -> Result<(), String> {
    let devices = listed_devices()?;
    let listed = devices
        .iter()
        .find(|device| device["udid"].as_str() == Some(udid));
    match listed.map(|device| device["state"].as_str().unwrap_or("of no state")) {
        None => return Err(format!("`xcrun simctl list -j devices` lists no {udid}")),
        Some("Booted") => {}
        Some(state) => return Err(format!("{udid} is {state}, not booted")),
    }
    simctl(&["getenv", udid, "HOME"]).map(drop)
}

/// The bundle identifiers of the apps `udid` lists, its system's among them.
pub(crate) fn apps(udid: &str) -> Result<Vec<String>, String> {
    let listed = simctl(&["listapps", udid])?;
    // listapps answers an old-style property list; plutil reads it as JSON.
    let mut plutil = Command::new("plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("`plutil` could not run: {error}"))?;
    if let Some(mut stdin) = plutil.stdin.take() {
        stdin
            .write_all(&listed.stdout)
            .map_err(|error| format!("`plutil` read no apps: {error}"))?;
    }
    let output = plutil
        .wait_with_output()
        .map_err(|error| format!("`plutil` could not run: {error}"))?;
    let apps: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        format!(
            "`xcrun simctl listapps {udid}` answered no property list: {error}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
    })?;
    let mut ids: Vec<String> = apps
        .as_object()
        .map(|apps| apps.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    Ok(ids)
}

/// Uninstalls the app `bundle` from `udid`.
pub(crate) fn uninstall(udid: &str, bundle: &str) -> Result<(), String> {
    simctl(&["uninstall", udid, bundle]).map(drop)
}

/// The rest of a reset, what a fresh device has: every privacy grant
/// revoked, the keychain emptied, the light appearance, the default text
/// size, no increased contrast, no status bar override, no simulated
/// location, an empty pasteboard and a `testmanagerd` just started. The
/// record of why is
/// docs/adr/0003-a-pool-of-booted-simulators.md.
pub(crate) fn reset(udid: &str) -> Result<(), String> {
    for args in [
        &["privacy", udid, "reset", "all"][..],
        &["keychain", udid, "reset"],
        &["ui", udid, "appearance", "light"],
        &["ui", udid, "content_size", "large"],
        &["ui", udid, "increase_contrast", "disabled"],
        &["status_bar", udid, "clear"],
        &["location", udid, "clear"],
        // The pasteboard's new contents, read on stdin: none.
        &["pbcopy", udid],
    ] {
        simctl(args)?;
    }
    // The device's launchd keeps the service in the domain of the host's user.
    let service = format!("user/{}/com.apple.testmanagerd", user()?);
    simctl(&["spawn", udid, "launchctl", "kickstart", "-k", &service]).map(drop)
}

/// The numeric id of the user this runs as, as `id -u` says it.
fn user() -> Result<String, String> {
    let output = Command::new("id")
        .arg("-u")
        .output()
        .map_err(|error| format!("`id -u` could not run: {error}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Shuts `udid` down.
pub(crate) fn shutdown(udid: &str) -> Result<(), String> {
    simctl(&["shutdown", udid]).map(drop)
}

/// Shuts `udid` down, if it runs, and deletes it.
pub(crate) fn delete(udid: &str) -> Result<(), String> {
    let _ = simctl(&["shutdown", udid]);
    simctl(&["delete", udid]).map(drop)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_plain_ios_runtime_is_the_newest() {
        assert!(super::plain_ios(
            "com.apple.CoreSimulator.SimRuntime.iOS-27-2"
        ));
        assert!(!super::plain_ios(
            "com.apple.CoreSimulator.SimRuntime.iOS-27-2-iPhone19-4"
        ));
        assert!(!super::plain_ios(
            "com.apple.CoreSimulator.SimRuntime.watchOS-12-0"
        ));
    }
}
