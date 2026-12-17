//! `xcrun simctl`, the one place that builds its command lines: the device
//! types `store shots` picks its displays' devices from, before simhangar
//! leases them.

use std::process::{Command, Stdio};

/// `xcrun simctl list -j devicetypes`, read as JSON: what it said when it
/// failed.
fn device_types() -> Result<serde_json::Value, String> {
    let output = Command::new("xcrun")
        .args(["simctl", "list", "-j", "devicetypes"])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("`xcrun simctl list -j devicetypes` could not run: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "`xcrun simctl list -j devicetypes` failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("`xcrun simctl list -j devicetypes` is not JSON: {error}"))
}

/// The first device type `simctl` lists whose name holds `named`: the
/// newest of its kind, since it lists them newest first.
pub(crate) fn device_type(named: &str) -> Result<Option<String>, String> {
    let listed = device_types()?;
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
