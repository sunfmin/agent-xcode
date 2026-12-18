//! `agent-xcode doctor`: lists the repository's files, reads the text of each
//! one the rules read, and answers what `agent_xcode_doctor` judges of them:
//! the findings on stdout, the debt on stderr, one `{"debt": {…}}` a line.
//! `agent-xcode next` answers the same judgement as tasks.
//! It writes nothing and runs nothing but `git ls-files` and, where the
//! repository has a `factorium.toml` whose gate holds a resource, the
//! factorium question that changes nothing (`resources`); and, where it
//! builds Metal, `xcodebuild -showComponent MetalToolchain`, which
//! changes nothing either.

use std::{fs, path::Path, process::Command};

use agent_xcode_core::{Answer, BINARY, Doctor, Drift, Next, Rule, Tasks, VERSION};
use agent_xcode_doctor::{File, Judged, doctor as judge, reads, tasks};

use crate::{repository, resources, walk::walk};

/// A file past this many bytes is listed, its text not read: no file a rule
/// reads is near it.
const LARGEST: u64 = 8 * 1024 * 1024;

/// Answers `agent-xcode doctor`, and writes each debt on stderr: a warning,
/// so a gate that holds stdout to `{"findings":[]}` passes it.
pub fn doctor(asked: &Doctor) -> Answer {
    let judged = match judged(asked.dir.as_deref()) {
        Ok(judged) => judged,
        Err(refused) => return refused,
    };
    for debt in &judged.debt {
        eprintln!("{}", serde_json::json!({ "debt": debt }));
    }
    Answer::Doctor {
        findings: judged.findings,
    }
}

/// Answers `agent-xcode next`: what `doctor` judges, as tasks.
pub fn next(asked: &Next) -> Answer {
    let judged = match judged(asked.dir.as_deref()) {
        Ok(judged) => judged,
        Err(refused) => return refused,
    };
    let tasks = tasks(&judged);
    let mut counts = std::collections::BTreeMap::new();
    for task in &tasks {
        *counts.entry(task.kind.clone()).or_insert(0) += 1;
    }
    let by = format!("{BINARY} {VERSION}");
    let next = String::from(if tasks.is_empty() {
        "nothing: the app keeps every rule at this skeleton, or declares where it departs"
    } else {
        "do each task by its steps, then check its accept and commit"
    });
    let tasks = if asked.all {
        Tasks::All { tasks }
    } else {
        Tasks::First {
            task: tasks.into_iter().next().map(Box::new),
        }
    };
    Answer::Next {
        by,
        tasks,
        counts,
        next,
    }
}

/// What the doctor judges of the repository at `dir`, `.` when not given.
fn judged(dir: Option<&str>) -> Result<Judged, Answer> {
    let dir = repository(dir)?;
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
    let mut judged = judge(&files);
    judged.findings.extend(undeclared(&dir));
    judged.findings.extend(metal_toolchain(&files));
    // Stable: the doctor's own order of files and lines holds within a rule.
    judged.findings.sort_by_key(|drift| drift.rule);
    Ok(judged)
}

/// The Metal Toolchain this host's Xcode has not installed (an Xcode update
/// can leave it so), where the repository builds Metal: none where
/// `xcodebuild` is not on the `PATH` or names no `Status:` of it.
fn metal_toolchain(files: &[File]) -> Option<Drift> {
    let file = agent_xcode_doctor::metal(files)?;
    let asked = Command::new("xcodebuild")
        .args(["-showComponent", "MetalToolchain"])
        .output()
        .ok()?;
    let answer = String::from_utf8_lossy(&asked.stdout);
    let status = answer
        .lines()
        .find_map(|line| line.trim().strip_prefix("Status:"))?
        .trim();
    (status != "installed").then(|| Drift {
        rule: Rule::MetalToolchain,
        file: String::from(file),
        line: None,
        finding: format!("`xcodebuild -showComponent MetalToolchain` answers `Status: {status}` on this host, so every build of the Metal the app compiles fails 'missing Metal Toolchain'"),
        fix: String::from("download it (about 0.9 GB, no sudo): `xcodebuild -downloadComponent MetalToolchain`; then `xcrun metal --version` answers"),
    })
}

/// Each resource the gate of the repository's `factorium.toml` holds that
/// this host's factorium declares none of.
fn undeclared(dir: &Path) -> Vec<Drift> {
    let Some(text) = read(&dir.join(resources::FILE)) else {
        return Vec::new();
    };
    resources::undeclared(&text)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_up_to_the_largest_size_and_no_further() {
        let path = std::env::temp_dir().join(format!(
            "agent-xcode-service-largest-{}",
            std::process::id()
        ));
        let file = fs::File::create(&path).unwrap();
        let read_at = |size: u64| {
            file.set_len(size).unwrap();
            read(&path).map(|text| text.len() as u64)
        };
        let found = [read_at(LARGEST), read_at(LARGEST + 1)];
        fs::remove_file(&path).unwrap();
        assert_eq!(found, [Some(LARGEST), None]);
    }
}
