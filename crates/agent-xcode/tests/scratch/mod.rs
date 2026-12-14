//! One test's directory, and the end of every process the test started.

use std::{
    fs,
    ops::Deref,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// A directory of one test's own, under the system's temporary directory.
pub struct Scratch(PathBuf);

impl Scratch {
    /// The empty directory of the test `name`.
    pub fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("agent-xcode-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    /// Each process that names a path in this directory, in its arguments or
    /// its environment, which a detached one inherits: its pid, and both.
    pub fn processes(&self) -> Vec<(String, String)> {
        let listed = Command::new("/bin/ps")
            .args(["-axEww", "-o", "pid=,command="])
            .output()
            .expect("ps runs");
        // The slash keeps apart two directories whose pids begin alike.
        let within = format!("{}/", self.0.display());
        String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter(|line| line.contains(&within))
            .filter_map(|line| line.trim_start().split_once(' '))
            .map(|(pid, command)| (pid.to_owned(), command.to_owned()))
            .collect()
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    /// Ends each process of the test still running, by its pid, then removes
    /// the directory. No detached reaper outlives its test: an instrumented
    /// one writes its coverage as it exits, into a worktree removed by then.
    /// One about to exit by itself is waited for, at most a minute, as one
    /// killed while it writes its coverage leaves half a file.
    fn drop(&mut self) {
        let start = Instant::now();
        loop {
            let left = self.processes();
            if left.is_empty() {
                break;
            }
            let patient = start.elapsed() < Duration::from_secs(60);
            for (pid, command) in left {
                if !(patient && due(&command)) {
                    let _ = Command::new("/bin/kill").args(["-9", &pid]).output();
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Whether `command` is a reaper that waits a second at most: what a test
/// gives one it means to run, where one it does not gets minutes.
fn due(command: &str) -> bool {
    ["0", "1"]
        .iter()
        .any(|after| command.contains(&format!(" simulator reap --after {after} ")))
}
