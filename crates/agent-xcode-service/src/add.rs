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
        add_edition(&add.name, &shown, record.as_deref(), &exists)
    } else {
        plan(
            &add.capability,
            &add.languages,
            crate::api::given(&add.openapi, &dir),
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

#[cfg(test)]
mod tests {
    use agent_xcode_core::{Add, Answer};

    use super::add;

    /// What `add <capability> [name] --dry-run` answers on the app at `dir`:
    /// the files it would write and its findings, as `finding` then `fix`.
    fn dry_run(dir: &std::path::Path, capability: &str, name: &str) -> (Vec<String>, Vec<String>) {
        let answer = add(&Add {
            capability: String::from(capability),
            name: String::from(name),
            languages: String::from("en"),
            openapi: String::new(),
            dir: Some(dir.display().to_string()),
            dry_run: true,
        });
        let Answer::New { written, findings } = answer else {
            panic!("add {capability} {name} answered no files: {answer:?}");
        };
        let findings = findings
            .into_iter()
            .map(|found| format!("{} | {}", found.finding, found.fix))
            .collect();
        (written, findings)
    }

    /// A file of a capability or an edition the app has already is left as
    /// it is, and named with how to take by hand what it lacks: `new
    /// --with` for a capability, `new --editions` for an edition.
    #[test]
    fn a_file_the_app_has_already_is_left_and_named_with_what_new_writes() {
        for (capability, name, new) in [
            ("l10n", "", "--with l10n"),
            ("edition", "cn", "--editions cn"),
        ] {
            let dir = std::env::temp_dir().join(format!(
                "agent-xcode-service-add-{capability}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("agent-xcode.toml"),
                "name = \"Tally\"\nplatforms = [\"ios\"]\nui = \"swiftui\"\nskeleton = 3\n",
            )
            .unwrap();
            let (written, _) = dry_run(&dir, capability, name);
            let own = written
                .iter()
                .find(|path| !path.ends_with("agent-xcode.toml"))
                .unwrap_or_else(|| panic!("add {capability} writes no file of its own"));
            let own = std::path::PathBuf::from(own);
            std::fs::create_dir_all(own.parent().unwrap()).unwrap();
            std::fs::write(&own, "the app's own\n").unwrap();
            let (rewritten, findings) = dry_run(&dir, capability, name);
            std::fs::remove_dir_all(&dir).unwrap();
            let own = own.display().to_string();
            assert!(!rewritten.contains(&own), "{capability}: {rewritten:?}");
            assert!(
                findings.contains(&format!(
                    "{own} is the app's own, so `add {capability}` left it as it is | compare it with what `agent-xcode new {new}` writes there, and take what it lacks by hand"
                )),
                "{capability}: {findings:#?}"
            );
        }
    }
}
