//! The backend's OpenAPI document: `fetch` reads it from a path or an
//! `http(s)` URL (through `curl`) and checks it is one, for `new --with api`
//! and `add api`; `api` fetches it again into an app, then builds the app's
//! package, where the client is generated from it.

use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

use agent_xcode_core::{Answer, Api, Fault, Finding, Refusal};
use agent_xcode_skeleton::{Document, Pulled, pull, recorded_source, unparsable};

use crate::add::put_and_stage;

/// The longest a fetch of a URL may take, in seconds.
const FETCH_SECONDS: &str = "30";

/// The document at `source`, a path or an `http(s)` URL, checked, for the
/// app at `app`: a relative path is read from `base` and recorded from
/// `app`. Else the fault that names why it is none.
fn fetch(source: &str, base: &Path, app: &Path) -> Result<Document, Fault> {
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
        let unreadable = |error: std::io::Error| unread(format!("could not be read: {error}"));
        let joined = base.join(source);
        let path = fs::canonicalize(&joined).map_err(unreadable)?;
        let contents = fs::read_to_string(&path).map_err(unreadable)?;
        let recorded = if Path::new(source).is_absolute() {
            path.display().to_string()
        } else {
            let cwd = std::env::current_dir().map_err(unreadable)?;
            recorded(&cwd, app, &joined)
        };
        (recorded, contents)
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
    if let Some(at) = unparsable(&value) {
        return Err(Fault {
            code: Refusal::BadOpenapi,
            message: format!(
                "--openapi `{source}` holds a boolean schema at `{at}`, which swift-openapi-generator cannot parse: the app's package would not build"
            ),
            fix: String::from(
                "have the backend write an object schema there, `{}` in place of `true` and `{\"not\": {}}` in place of `false`, then write its document again",
            ),
        });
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

/// The document `given` names for the app at `app`, none when it is empty.
pub(crate) fn given(openapi: &str, app: &Path) -> Option<Result<Document, Fault>> {
    (!openapi.is_empty()).then(|| fetch(openapi, Path::new("."), app))
}

/// `source`, a path relative to `cwd`, as a path relative to `app`, itself
/// relative to `cwd` or absolute: read lexically, `/`-separated.
fn recorded(cwd: &Path, app: &Path, source: &Path) -> String {
    let from = lexical(&cwd.join(app));
    let to = lexical(&cwd.join(source));
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(one, other)| one == other)
        .count();
    let mut parts = vec![String::from(".."); from.len().saturating_sub(shared)];
    parts.extend(to.into_iter().skip(shared));
    parts.join("/")
}

/// The parts of `path` with each `.` dropped and each `..` taken back.
fn lexical(path: &Path) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            other => parts.push(other.as_os_str().to_string_lossy().into_owned()),
        }
    }
    parts
}

/// Answers `agent-xcode api`.
pub fn api(asked: &Api) -> Answer {
    let dir = PathBuf::from(asked.dir.clone().unwrap_or_else(|| String::from(".")));
    let record = fs::read_to_string(dir.join("agent-xcode.toml")).ok();
    // A path the record holds is relative to the app; one given, to the
    // current directory.
    let (source, base) = match asked.openapi.as_str() {
        "" => (record.as_deref().and_then(recorded_source), dir.as_path()),
        given => (Some(String::from(given)), Path::new(".")),
    };
    let fetched = source.as_deref().map(|source| fetch(source, base, &dir));
    let Pulled { files, package } =
        match pull(&dir.display().to_string(), record.as_deref(), fetched) {
            Ok(pulled) => pulled,
            Err(faults) => return Answer::refused(faults),
        };
    let written = files
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    let mut findings = put_and_stage(&dir, &files, "api");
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
    Some(Finding {
        finding: format!(
            "{package} no longer builds against the backend's document: {}",
            first_error(&said)
        ),
        fix,
    })
}

/// The line of a failed build's output `said` that names why: the compiler's
/// own diagnostic, `<file>:<line>:<column>: error: …`, before the build
/// system's line that a compile failed, else its last line that says
/// anything.
fn first_error(said: &str) -> &str {
    said.lines()
        .find(|line| line.contains(": error: "))
        .or_else(|| said.lines().find(|line| line.contains("error:")))
        .or_else(|| said.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("it said nothing")
        .trim()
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

    #[test]
    fn a_build_without_an_error_line_is_named_by_its_last_line() {
        assert_eq!(
            super::first_error("Building for debugging...\n  linker command failed\n\n  \n"),
            "linker command failed"
        );
        assert_eq!(super::first_error("\n"), "it said nothing");
    }

    /// `swift build` that cannot start, here in a directory that is not
    /// there, is the finding that it could not run, its fix to install Xcode.
    #[test]
    fn a_build_that_cannot_start_names_where_and_asks_for_xcode() {
        let dir =
            std::env::temp_dir().join(format!("agent-xcode-service-no-dir-{}", std::process::id()));
        let found = super::build(&dir, "Packages/Backend").unwrap();
        assert!(
            found.finding.starts_with(&format!(
                "`swift build` could not run in {}: ",
                dir.display()
            )),
            "{}",
            found.finding
        );
        assert_eq!(
            found.fix,
            "install Xcode 27 or newer, then `xcode-select --switch /Applications/Xcode.app`"
        );
    }

    /// `fetch` refuses a document it cannot read, and one lacking either half
    /// of what makes it an OpenAPI 3 document, the other half there.
    #[test]
    fn a_document_unread_or_lacking_its_version_or_its_paths_is_refused() {
        let dir =
            std::env::temp_dir().join(format!("agent-xcode-service-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, contents) in [
            ("no-paths.json", r#"{"openapi":"3.1.0","paths":[]}"#),
            ("swagger.json", r#"{"swagger":"2.0","paths":{}}"#),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, contents).unwrap();
            let fault = super::fetch(&path.display().to_string(), &dir, &dir).unwrap_err();
            assert!(
                fault.message.contains("is no OpenAPI 3 document"),
                "{name}: {}",
                fault.message
            );
        }
        let fault = super::fetch("none.json", &dir, &dir).unwrap_err();
        assert_eq!(fault.code, agent_xcode_core::Refusal::BadOpenapi);
        assert!(
            fault
                .message
                .starts_with("--openapi `none.json` could not be read: "),
            "{}",
            fault.message
        );
        let path = dir.join("good.json");
        std::fs::write(&path, r#"{"openapi":"3.1.0","paths":{}}"#).unwrap();
        let fetched = super::fetch(&path.display().to_string(), &dir, &dir).unwrap();
        assert_eq!(
            fetched.source,
            path.canonicalize().unwrap().display().to_string()
        );
        // One given relative is read from `base` and recorded from the app.
        let fetched = super::fetch("good.json", &dir, &dir.join("apps/ios")).unwrap();
        assert_eq!(fetched.source, "../../good.json");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A document holding a boolean schema, which the generator cannot
    /// parse, is refused before anything is written, naming its place.
    #[test]
    fn a_document_the_generator_cannot_parse_is_refused_naming_its_place() {
        let dir = std::env::temp_dir().join(format!(
            "agent-xcode-service-boolean-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("openapi.json");
        std::fs::write(
            &path,
            r#"{"openapi":"3.1.0","paths":{},"components":{"schemas":{"Answer":{"properties":{"tables":true}}}}}"#,
        )
        .unwrap();
        let fault = super::fetch(&path.display().to_string(), &dir, &dir).unwrap_err();
        assert_eq!(fault.code, agent_xcode_core::Refusal::BadOpenapi);
        assert!(
            fault
                .message
                .contains("`components.schemas.Answer.properties.tables`")
                && fault.message.contains("swift-openapi-generator"),
            "{}",
            fault.message
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A relative path is recorded from the app's directory, so the record
    /// holds in every checkout of the repository; an absolute one as it is.
    #[test]
    fn a_relative_path_is_recorded_from_the_app() {
        use std::path::Path;
        let cwd = Path::new("/work/repo");
        let recorded =
            |app: &str, source: &str| super::recorded(cwd, Path::new(app), Path::new(source));
        assert_eq!(
            recorded("apps", "server/target/openapi.json"),
            "../server/target/openapi.json"
        );
        assert_eq!(
            recorded("./apps/ios/", "./server/../server/openapi.json"),
            "../../server/openapi.json"
        );
        assert_eq!(recorded(".", "openapi.json"), "openapi.json");
        assert_eq!(recorded("apps", "apps/openapi.json"), "openapi.json");
        assert_eq!(
            recorded("/elsewhere/app", "openapi.json"),
            "../../work/repo/openapi.json"
        );
    }
}
