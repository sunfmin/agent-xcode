//! `agent-xcode doctor`: lists the repository's files, reads the text of each
//! one the rules read, and answers what `agent_xcode_doctor` judges of them.
//! It writes nothing and runs nothing but `git ls-files`.

use std::{fs, path::Path, process::Command};

use agent_xcode_core::{Answer, Doctor};
use agent_xcode_doctor::{File, doctor as judge, reads};

use crate::{repository, walk::walk};

/// A file past this many bytes is listed, its text not read: no file a rule
/// reads is near it.
const LARGEST: u64 = 8 * 1024 * 1024;

/// Answers `agent-xcode doctor`.
pub fn doctor(asked: &Doctor) -> Answer {
    let dir = match repository(asked.dir.as_deref()) {
        Ok(dir) => dir,
        Err(refused) => return refused,
    };
    let files = listed(&dir)
        .into_iter()
        .map(|path| {
            let text = reads(&path).then(|| read(&dir.join(&path))).flatten();
            File { path, text }
        })
        .collect::<Vec<_>>();
    Answer::Doctor {
        findings: judge(&files),
    }
}

/// The repository's files, `/`-separated from `dir`: what git tracks and
/// would track there, else every file under it.
fn listed(dir: &Path) -> Vec<String> {
    let git = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(dir)
        .output();
    let mut files = match git {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .split('\0')
            .filter(|path| !path.is_empty() && dir.join(path).is_file())
            .map(String::from)
            .collect(),
        _ => {
            let mut files = Vec::new();
            walk(dir, "", &mut files);
            files
        }
    };
    files.sort();
    files.dedup();
    files
}

/// The text of the file at `path`, when it is small and UTF-8.
fn read(path: &Path) -> Option<String> {
    let size = fs::metadata(path).ok()?.len();
    if size > LARGEST {
        return None;
    }
    fs::read_to_string(path).ok()
}
