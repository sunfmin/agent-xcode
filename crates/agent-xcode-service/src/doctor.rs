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
        .map(|(path, tracked)| {
            let on_disk = dir.join(&path);
            let text = reads(&path).then(|| read(&on_disk)).flatten();
            let metadata = fs::metadata(&on_disk).ok();
            let size = metadata.as_ref().map_or(0, fs::Metadata::len);
            let executable = tracked.unwrap_or_else(|| metadata.as_ref().is_some_and(executable));
            File {
                path,
                text,
                size,
                executable,
            }
        })
        .collect::<Vec<_>>();
    Answer::Doctor {
        findings: judge(&files),
    }
}

/// The repository's files, `/`-separated from `dir`: what git tracks and
/// would track there, else every file under it; each with whether git
/// records it executable (`100755`), none where git does not track it.
fn listed(dir: &Path) -> Vec<(String, Option<bool>)> {
    let git = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--stage",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(dir)
        .output();
    let mut files: Vec<(String, Option<bool>)> = match git {
        // A tracked file is `<mode> <object> <stage>\t<path>`, an untracked
        // one its path alone.
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .split('\0')
            .map(|entry| match entry.split_once('\t') {
                Some((head, path)) => (String::from(path), Some(head.starts_with("100755 "))),
                None => (String::from(entry), None),
            })
            .filter(|(path, _)| !path.is_empty() && dir.join(path).is_file())
            .collect(),
        _ => {
            let mut files = Vec::new();
            walk(dir, "", &mut files);
            files.into_iter().map(|path| (path, None)).collect()
        }
    };
    files.sort();
    files.dedup_by(|a, b| a.0 == b.0);
    files
}

/// Whether a file's own permissions let it run: on Unix its `x` bits; where
/// there are none (Windows), never.
fn executable(metadata: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        false
    }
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
    fs::read_to_string(path).ok()
}
