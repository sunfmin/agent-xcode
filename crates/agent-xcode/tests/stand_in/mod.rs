//! The stand-in `xcrun` (tests/fake/xcrun) on a `PATH` of its own.

use std::{os::unix::fs::symlink, path::Path};

/// Links into `bin` all the pool runs: the stand-in `xcrun`, and the system's
/// `id`, `kill` and `plutil`. A test gives the binary `bin` alone as its
/// `PATH`: a lease or a reaper can outlive its test and the tree the stand-in
/// is in (a killed run whose copy of the repo is removed), and with
/// `/usr/bin` behind `bin` it would then run the real `xcrun`, boot a real
/// device, and delete the real pool's as lost to its own.
pub fn link(bin: &Path) {
    let xcrun = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake/xcrun");
    symlink(xcrun, bin.join("xcrun")).unwrap();
    symlink("/usr/bin/id", bin.join("id")).unwrap();
    symlink("/bin/kill", bin.join("kill")).unwrap();
    symlink("/usr/bin/plutil", bin.join("plutil")).unwrap();
}
