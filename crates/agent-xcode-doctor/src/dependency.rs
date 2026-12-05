//! The packages an app fetches from outside its repository, and the rule
//! that each third-party one is declared in `agent-xcode.toml`.

use agent_xcode_core::{Drift, RUNTIME_URL, Rule};
use regex::Regex;

use crate::{RECORD, Repo, at, line_of, numbered, project::Project, project::Remote, settings};

/// Every package fetched by URL: each project's, then each
/// `Package.swift`'s.
pub(crate) type Remotes = Vec<Remote>;

/// The packages the projects and the `Package.swift` files fetch by URL.
pub(crate) fn remotes(repo: &Repo, projects: &[Project]) -> Remotes {
    let mut found: Remotes = Vec::new();
    for project in projects {
        found.extend(project.remotes.iter().cloned());
    }
    let Ok(package) = Regex::new(r#"\.package\(\s*(?:name:\s*"[^"]*"\s*,\s*)?url:\s*"([^"]+)""#)
    else {
        return found;
    };
    for (path, text) in settings::manifests(repo) {
        for captures in package.captures_iter(text) {
            if let Some(url) = captures.get(1) {
                let line = Some(line_of(text, url.start()));
                found.push(Remote::at(None, url.as_str(), path, line));
            }
        }
    }
    found
}

/// `url` without its scheme, its user and its `.git`, lowercased:
/// `github.com/owner/name`.
fn plain(url: &str) -> String {
    let url = url.split_once("://").map_or(url, |(_, rest)| rest);
    let url = url.split_once('@').map_or(url, |(_, rest)| rest);
    url.replacen(':', "/", 1)
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase()
}

/// Whether the package at `url` is Apple's, or agent-xcode's runtime.
pub(crate) fn first_party(url: &str) -> bool {
    let url = plain(url);
    url == plain(RUNTIME_URL)
        || ["github.com/apple/", "github.com/swiftlang/"]
            .iter()
            .any(|owner| url.starts_with(owner))
}

/// `third_party`: each package from outside that is not first-party and no
/// `[[dependency]]` of `record` names, and each `[[dependency]]` that lacks
/// its name, why or license.
pub(crate) fn third_party(repo: &Repo, remotes: &Remotes, record: &toml::Table) -> Vec<Drift> {
    let declared = record
        .get("dependency")
        .and_then(toml::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut lines: Vec<usize> = Vec::new();
    for (number, line) in numbered(repo.text(RECORD).unwrap_or_default()) {
        if line.trim_start().starts_with("[[dependency]]") {
            lines.push(number);
        }
    }
    let said = |dependency: &toml::Value, key: &str| {
        dependency
            .get(key)
            .and_then(toml::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(String::from)
    };
    let mut drifts = Vec::new();
    let mut names = Vec::new();
    for (index, dependency) in declared.iter().enumerate() {
        let missing: Vec<&str> = ["name", "why", "license"]
            .into_iter()
            .filter(|key| said(dependency, key).is_none())
            .collect();
        if !missing.is_empty() {
            drifts.push(at(
                Rule::ThirdParty,
                RECORD,
                lines.get(index).copied(),
                format!("a [[dependency]] says no {}", missing.join(", no ")),
                String::from(FIX),
            ));
        }
        if let Some(name) = said(dependency, "name") {
            names.push(name.to_ascii_lowercase());
        }
    }
    for remote in remotes {
        if first_party(&remote.url) || names.contains(&remote.name.to_ascii_lowercase()) {
            continue;
        }
        drifts.push(at(
            Rule::ThirdParty,
            &remote.file,
            remote.line,
            format!("{} ({}) is a third-party package, and agent-xcode.toml declares no [[dependency]] named {}", remote.name, remote.url, remote.name),
            String::from(FIX),
        ));
    }
    drifts
}

/// How a third-party package is declared.
const FIX: &str = "use Apple's frameworks where they fit; where none does, add to agent-xcode.toml `[[dependency]]` with `name` (the package's name in project.yml, or the last part of its URL), `why` (what Apple's frameworks lack) and `license`";
