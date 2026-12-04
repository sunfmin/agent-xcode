//! `agent-xcode doctor`: lists the repository's files, reads the text of each
//! one the rules read, and answers what `agent_xcode_doctor` judges of them.
//! It writes nothing and runs nothing but `git ls-files`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use agent_xcode_core::{Answer, Doctor, Fault, Refusal};
use agent_xcode_doctor::{File, doctor as judge, reads};

/// A file past this many bytes is listed, its text not read: no file a rule
/// reads is near it.
const LARGEST: u64 = 8 * 1024 * 1024;

/// Directories a walk does not enter, where git does not say what the
/// repository holds: git's own, and builds'.
const UNWALKED: [&str; 5] = [".git", ".build", "DerivedData", "node_modules", ".swiftpm"];

/// Answers `agent-xcode doctor`.
pub fn doctor(asked: &Doctor) -> Answer {
    let dir = PathBuf::from(asked.dir.as_deref().unwrap_or("."));
    if !dir.is_dir() {
        return Answer::refused(vec![Fault {
            code: Refusal::NoRepository,
            message: format!("{} is no directory", dir.display()),
            fix: String::from("give `--dir` the app's repository, a directory"),
        }]);
    }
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

/// Each file under `dir`, its path from the walk's root prefixed by
/// `prefix`, into `files`; links are not followed.
fn walk(dir: &Path, prefix: &str, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && !UNWALKED.contains(&name.as_str()) => {
                walk(&entry.path(), &format!("{path}/"), files);
            }
            Ok(kind) if kind.is_file() => files.push(path),
            _ => {}
        }
    }
}

/// The text of the file at `path`, when it is small and UTF-8.
fn read(path: &Path) -> Option<String> {
    let size = fs::metadata(path).ok()?.len();
    if size > LARGEST {
        return None;
    }
    String::from_utf8(fs::read(path).ok()?).ok()
}
