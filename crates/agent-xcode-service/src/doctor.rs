//! `agent-xcode doctor`: lists the repository's files, reads the text of each
//! one the rules read, and answers what `agent_xcode_doctor` judges of them.
//! It writes nothing and runs nothing but `git ls-files` and, where the
//! repository has a `factorium.toml` whose gate holds a resource, the
//! factorium question that changes nothing (`resources`).

use std::{fs, path::Path, process::Command};

use agent_xcode_core::{Answer, Doctor, Drift, Rule};
use agent_xcode_doctor::{File, doctor as judge, reads};

use crate::{repository, resources, walk::walk};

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
    let mut findings = judge(&files);
    findings.extend(undeclared(&dir));
    // Stable: the doctor's own order of files and lines holds within a rule.
    findings.sort_by_key(|drift| drift.rule);
    Answer::Doctor { findings }
}

/// Each resource the gate of the repository's `factorium.toml` holds that
/// this host's factorium declares none of.
fn undeclared(dir: &Path) -> Vec<Drift> {
    let Some(text) = read(&dir.join(resources::FILE)) else {
        return Vec::new();
    };
    resources::undeclared(resources::FACTORIUM, &text)
        .into_iter()
        .map(|undeclared| Drift {
            rule: Rule::GateResource,
            file: String::from(resources::FILE),
            line: undeclared.line,
            finding: undeclared.finding,
            fix: undeclared.fix,
        })
        .collect()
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

/// The text of the file at `path`, when it is small and UTF-8.
fn read(path: &Path) -> Option<String> {
    let size = fs::metadata(path).ok()?.len();
    if size > LARGEST {
        return None;
    }
    fs::read_to_string(path).ok()
}
