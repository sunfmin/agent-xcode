//! The Metal Toolchain an app that builds Metal needs: Xcode downloads it as
//! a component of its own, and an Xcode update can leave it uninstalled, so
//! every build of a Metal source fails "missing Metal Toolchain" until
//! it is downloaded again. `doctor` names it, asking `xcodebuild` only of a
//! repository that builds Metal (`agent_xcode_doctor::metal`).

use std::process::Command;

/// The component `xcodebuild -showComponent` names.
const COMPONENT: &str = "MetalToolchain";

/// What is wrong, and its fix, when this host's Xcode has not installed its
/// Metal Toolchain, which the repository needs to build Metal. None where `xcodebuild` is not on the `PATH`,
/// fails, or names no `Status:` (an Xcode with no such component).
pub(crate) fn missing() -> Option<(String, String)> {
    let output = Command::new("xcodebuild")
        .args(["-showComponent", COMPONENT])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let answer = String::from_utf8_lossy(&output.stdout);
    let status = status(&answer)?;
    (status != "installed").then(|| {
        (
            format!(
                "`xcodebuild -showComponent {COMPONENT}` answers `Status: {status}` on this host, so no build of the Metal the app compiles succeeds: it fails 'missing Metal Toolchain'"
            ),
            format!(
                "download it (about 0.9 GB, no sudo): `xcodebuild -downloadComponent {COMPONENT}`; then `xcrun metal --version` answers"
            ),
        )
    })
}

/// The `Status:` line of `xcodebuild -showComponent`'s answer.
fn status(answer: &str) -> Option<&str> {
    answer
        .lines()
        .find_map(|line| line.trim().strip_prefix("Status:"))
        .map(str::trim)
}
