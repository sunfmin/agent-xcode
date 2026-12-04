//! The backend's OpenAPI document: `fetch` reads it from a path or an
//! `http(s)` URL (through `curl`) and checks it is one, for `new --with api`
//! and `add api`; `api` fetches it again into an app, then builds the app's
//! package, where the client is generated from it.

use std::{fs, path::PathBuf, process::Command};

use agent_xcode_core::{Answer, Api, Fault, Finding, Refusal};
use agent_xcode_skeleton::{Document, Pulled, pull, recorded_source};

use crate::{add::replace, new::run};

/// The longest a fetch of a URL may take, in seconds.
const FETCH_SECONDS: &str = "30";

/// The document at `source`, a path or an `http(s)` URL, checked; else the
/// fault that names why it is none.
pub(crate) fn fetch(source: &str) -> Result<Document, Fault> {
    let unread = |why: String| Fault {
        code: Refusal::BadOpenapi,
        message: format!("--openapi `{source}` {why}"),
        fix: String::from(
            "give --openapi a file or URL holding the backend's document, such as `<tool> help openapi > openapi.json` writes",
        ),
    };
    let remote = source.starts_with("http://") || source.starts_with("https://");
    let (recorded, contents) = if remote {
        let output = Command::new("curl")
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--max-time", FETCH_SECONDS, source])
            .output()
            .map_err(|error| unread(format!("could not be fetched: curl: {error}")))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(unread(format!("could not be fetched: {}", said.trim())));
        }
        let contents =
            String::from_utf8(output.stdout).map_err(|_| unread(String::from("is not UTF-8")))?;
        (String::from(source), contents)
    } else {
        let path = fs::canonicalize(source)
            .map_err(|error| unread(format!("could not be read: {error}")))?;
        let contents = fs::read_to_string(&path)
            .map_err(|error| unread(format!("could not be read: {error}")))?;
        (path.display().to_string(), contents)
    };
    let value: serde_json::Value =
        serde_json::from_str(&contents).map_err(|error| unread(format!("is not JSON: {error}")))?;
    let three = value["openapi"]
        .as_str()
        .is_some_and(|version| version.starts_with("3."));
    if !three || !value["paths"].is_object() {
        return Err(unread(String::from(
            "is no OpenAPI 3 document: it lacks an `openapi` starting `3.` or its `paths`",
        )));
    }
    let version = value["info"]["version"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    Ok(Document {
        source: recorded,
        version,
        contents,
    })
}

/// The document `given` names, none when it is empty.
pub(crate) fn given(openapi: &str) -> Option<Result<Document, Fault>> {
    (!openapi.is_empty()).then(|| fetch(openapi))
}

/// Answers `agent-xcode api`.
pub fn api(asked: &Api) -> Answer {
    let dir = PathBuf::from(asked.dir.clone().unwrap_or_else(|| String::from(".")));
    let record = fs::read_to_string(dir.join("agent-xcode.toml")).ok();
    let source = match asked.openapi.as_str() {
        "" => record.as_deref().and_then(recorded_source),
        given => Some(String::from(given)),
    };
    let fetched = source.as_deref().map(fetch);
    let Pulled { files, package } =
        match pull(&dir.display().to_string(), record.as_deref(), fetched) {
            Ok(pulled) => pulled,
            Err(faults) => return Answer::refused(faults),
        };
    let written = files
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    let mut findings = Vec::new();
    for file in &files {
        if let Err(error) = replace(&dir, file) {
            findings.push(Finding {
                finding: format!(
                    "{} could not be written: {error}",
                    dir.join(&file.path).display()
                ),
                fix: String::from("make it writable, then run `agent-xcode api` again"),
            });
        }
    }
    let mut args = vec!["add", "--"];
    args.extend(files.iter().map(|file| file.path.as_str()));
    if let Err(finding) = run(&dir, "git", &args, "run `git add --all`") {
        findings.push(finding);
    }
    findings.extend(build(&dir, &package));
    Answer::New { written, findings }
}

/// Builds `package` in `dir` with its tests, which generates the client from
/// the document again: the finding that it no longer builds, naming the
/// compiler's first error.
fn build(dir: &std::path::Path, package: &str) -> Option<Finding> {
    let args = ["build", "--build-tests", "--package-path", package];
    let fix = format!(
        "the backend's document changed what the app reads: fix the app's code where `swift build --build-tests --package-path {package}` names it, never openapi.json"
    );
    let output = match Command::new("swift").args(args).current_dir(dir).output() {
        Ok(output) => output,
        Err(error) => {
            return Some(Finding {
                finding: format!("`swift build` could not run in {}: {error}", dir.display()),
                fix: String::from(
                    "install Xcode 27 or newer, then `xcode-select --switch /Applications/Xcode.app`",
                ),
            });
        }
    };
    if output.status.success() {
        return None;
    }
    let said = [output.stdout, output.stderr]
        .iter()
        .map(|bytes| plain(&String::from_utf8_lossy(bytes)))
        .collect::<Vec<_>>()
        .join("\n");
    // The compiler's own diagnostic, `<file>:<line>:<column>: error: …`,
    // before the build system's line that a compile failed.
    let first = said
        .lines()
        .find(|line| line.contains(": error: "))
        .or_else(|| said.lines().find(|line| line.contains("error:")))
        .or_else(|| said.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("it said nothing");
    Some(Finding {
        finding: format!(
            "{package} no longer builds against the backend's document: {}",
            first.trim()
        ),
        fix,
    })
}

/// `text` without its terminal's colour codes, `ESC [ … m`.
fn plain(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' {
            for inside in characters.by_ref() {
                if inside.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            kept.push(character);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    #[test]
    fn colour_codes_are_left_out() {
        assert_eq!(
            super::plain("T.swift:3:9: \u{1b}[1;31merror: \u{1b}[0;0mno member 'findings'"),
            "T.swift:3:9: error: no member 'findings'"
        );
    }
}
