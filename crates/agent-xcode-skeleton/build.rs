//! The agent-xcode commit this binary is built from, which a new app pins its
//! Swift runtime package to, read from its one home at build time: git.

use std::{path::Path, process::Command};

fn main() {
    println!("cargo:rustc-env=AGENT_XCODE_COMMIT={}", commit());
}

/// `AGENT_XCODE_COMMIT` when a build outside a git checkout sets it, else
/// git's `HEAD`. Outside a checkout and without it, a release build refuses,
/// and any other (a mutant's, in cargo-mutants' copy of the tree) pins
/// [`UNPINNED`].
fn commit() -> String {
    println!("cargo:rerun-if-env-changed=AGENT_XCODE_COMMIT");
    if let Ok(commit) = std::env::var("AGENT_XCODE_COMMIT") {
        return commit;
    }
    // Read when the script runs: cargo reuses a compiled build script in a
    // tree moved with its target/, where a path fixed by `env!` is gone.
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let root = Path::new(&dir).join("../..");
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    // HEAD moves on a commit or a checkout: either file changes then.
    for file in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--git-path", file]) {
            println!("cargo:rerun-if-changed={}", root.join(path).display());
        }
    }
    // Unpinned is never cached: with only the directives above, cargo would
    // keep it until AGENT_XCODE_COMMIT changes, even once git answers. A
    // path that never exists is stale to cargo at every build.
    let pinned = git(&["rev-parse", "HEAD"]);
    if pinned.is_none() {
        println!("cargo:rerun-if-changed={}", root.join(NEVER).display());
    }
    pinned
        .or_else(|| {
            (std::env::var("PROFILE").as_deref() != Ok("release")).then(|| UNPINNED.to_owned())
        })
        .expect(
            "agent-xcode is built from a git checkout, or with AGENT_XCODE_COMMIT=<the commit it is built from>",
        )
}

/// A path no tree holds, which makes cargo run this script at every build
/// while it pins no commit.
const NEVER: &str = ".agent-xcode-unpinned-runs-again";

/// What a build that is not a release pins outside a git checkout: no commit,
/// so an app it writes fails at its first fetch of the runtime.
const UNPINNED: &str = "unpinned-not-a-release-build-outside-git";
