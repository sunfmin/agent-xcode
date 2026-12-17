//! The stand-in `xcrun` (tests/fake/xcrun) on a `PATH` of its own.

use std::{os::unix::fs::symlink, path::Path};

/// Links the stand-in `xcrun` into `bin`. A test gives the binary `bin`
/// alone as its `PATH`, so no real `xcrun` or `simhangar` runs in it.
pub fn link(bin: &Path) {
    let xcrun = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake/xcrun");
    symlink(xcrun, bin.join("xcrun")).unwrap();
}
