//! `agent-xcode add`: reads the app's record and which of a capability's
//! files it has, asks the skeleton what to write, writes each file beside its
//! place then moves it there, and stages what it wrote.

use std::{
    fs,
    path::{Path, PathBuf},
};

use agent_xcode_core::{Add, Answer, Finding};
use agent_xcode_skeleton::{Added, File, add as plan, add_edition};

use crate::new::{put, run};

/// Answers `agent-xcode add`.
pub fn add(add: &Add) -> Answer {
    let dir = PathBuf::from(add.dir.clone().unwrap_or_else(|| String::from(".")));
    let record = fs::read_to_string(dir.join("agent-xcode.toml")).ok();
    let project = fs::read_to_string(dir.join("project.yml")).ok();
    let exists = |path: &str| dir.join(path).exists();
    let shown = dir.display().to_string();
    let edition = add.capability == "edition";
    if !edition && !add.name.is_empty() {
        return Answer::usage(format!(
            "`add {}` takes no name; only `add edition <name>` does",
            add.capability
        ));
    }
    let planned = if edition {
        add_edition(
            &add.name,
            &shown,
            record.as_deref(),
            project.as_deref(),
            &exists,
        )
    } else {
        plan(
            &add.capability,
            &add.languages,
            crate::api::given(&add.openapi),
            &shown,
            record.as_deref(),
            project.as_deref(),
            &exists,
        )
    };
    let Added {
        files,
        kept,
        by_hand,
    } = match planned {
        Ok(added) => added,
        Err(faults) => return Answer::refused(faults),
    };
    let written: Vec<String> = files
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    let mut findings: Vec<Finding> = kept
        .iter()
        .map(|path| Finding {
            finding: format!(
                "{} is the app's own, so `add {}` left it as it is",
                dir.join(path).display(),
                add.capability
            ),
            fix: format!(
                "compare it with what `agent-xcode new {}` writes there, and take what it lacks by hand",
                if edition {
                    format!("--editions {}", add.name)
                } else {
                    format!("--with {}", add.capability)
                }
            ),
        })
        .collect();
    findings.extend(by_hand);
    if add.dry_run {
        return Answer::New { written, findings };
    }
    findings.extend(put_and_stage(&dir, &files, "add"));
    Answer::New { written, findings }
}

/// Writes each of `files` into `dir` in its place, then stages them: a
/// finding for each that could not be written, naming `command` to run
/// again, and for a failed `git add`.
pub(crate) fn put_and_stage(dir: &Path, files: &[File], command: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    for file in files {
        if let Err(error) = replace(dir, file, command) {
            findings.push(Finding {
                finding: format!(
                    "{} could not be written: {error}",
                    dir.join(&file.path).display()
                ),
                fix: format!("make it writable, then run `agent-xcode {command}` again"),
            });
        }
    }
    if !files.is_empty() {
        let mut args = vec!["add", "--"];
        args.extend(files.iter().map(|file| file.path.as_str()));
        if let Err(finding) = run(dir, "git", &args, "run `git add --all`") {
            findings.push(finding);
        }
    }
    findings
}

/// Writes `file` into `dir` beside its place, then moves it there: a kill
/// midway leaves the old file or the new one.
fn replace(dir: &Path, file: &File, command: &str) -> std::io::Result<()> {
    let beside = File {
        path: format!("{}.agent-xcode-{command}-{}", file.path, std::process::id()),
        ..file.clone()
    };
    put(dir, &beside)?;
    fs::rename(dir.join(&beside.path), dir.join(&file.path))
}
