//! A tree moved or copied with its `target/` still builds: cargo reuses a
//! compiled build script there, so one that fixed its own directory with
//! `env!` when it was compiled reads a path that is gone.

use std::path::Path;

#[test]
fn build_script_reads_its_directory_when_it_runs() {
    // Read when the test runs, for the same reason.
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let script = std::fs::read_to_string(Path::new(&dir).join("build.rs")).expect("build.rs");
    assert!(
        !script.contains(concat!("env!", "(\"CARGO_MANIFEST_DIR\")")),
        "build.rs fixes CARGO_MANIFEST_DIR when it is compiled: read it with std::env::var_os when it runs"
    );
}
