//! `agent-xcode upgrade`: reads the app's record and the skeleton's files it
//! holds, asks the skeleton what brings it to this skeleton, writes each file
//! beside its place then moves it there, the record last, and stages what it
//! wrote.

use std::{fs, path::PathBuf};

use agent_xcode_core::{Answer, Upgrade};
use agent_xcode_skeleton::{COMMIT, Upgraded, upgrade as plan};

use crate::add::put_and_stage;

/// Answers `agent-xcode upgrade`.
pub fn upgrade(asked: &Upgrade) -> Answer {
    let dir = PathBuf::from(asked.dir.clone().unwrap_or_else(|| String::from(".")));
    let record = fs::read_to_string(dir.join("agent-xcode.toml")).ok();
    let read = |path: &str| fs::read_to_string(dir.join(path)).ok();
    let runtime = (!COMMIT.starts_with("unpinned")).then_some(COMMIT);
    let Upgraded {
        files,
        mut findings,
    } = match plan(
        &dir.display().to_string(),
        record.as_deref(),
        runtime,
        &read,
    ) {
        Ok(upgraded) => upgraded,
        Err(faults) => return Answer::refused(faults),
    };
    let written = files
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    if !asked.dry_run {
        findings.extend(put_and_stage(&dir, &files, "upgrade"));
    }
    Answer::New { written, findings }
}
