//! The rules of the project's and the packages' settings: the language mode
//! and strict concurrency, each platform's deployment target, and the
//! platforms an `#available` names.

use agent_xcode_core::{Drift, Rule};
use regex::Regex;

use crate::{Repo, at, base, comment, inside, line_of, numbered, project::Project};

/// Each `Package.swift` the repository wrote, with its text.
pub(crate) fn manifests<'a>(repo: &'a Repo) -> Vec<(&'a str, &'a str)> {
    let mut found = repo.swift();
    found.retain(|(path, _)| base(path) == "Package.swift");
    found
}

/// The major version `found` starts with, when it is a number.
fn major(found: Option<regex::Match>) -> Option<u32> {
    found?.as_str().parse().ok()
}

/// `language_mode`: each setting of a project file and each line of a
/// `Package.swift` that lowers the language mode or strict concurrency.
pub(crate) fn language_mode(repo: &Repo, projects: &[Project]) -> Vec<Drift> {
    let (Ok(version), Ok(strict), Ok(flag), Ok(tools), Ok(modes)) = (
        Regex::new(r#"\bSWIFT_VERSION\s*[:=]\s*"?(\d+)"#),
        Regex::new(r#"\bSWIFT_STRICT_CONCURRENCY\s*[:=]\s*"?(\w+)"#),
        Regex::new(r#"-strict-concurrency=(minimal|targeted)|-swift-version\W+[345]\b"#),
        Regex::new(r"^//\s*swift-tools-version:\s*(\d+)"),
        Regex::new(
            r"swiftLanguage(Modes|Versions)\s*:\s*\[[^\]]*\.v[345]\b|\.swiftLanguageMode\(\s*\.v[345]\b",
        ),
    ) else {
        return Vec::new();
    };
    let fix = "raise it to Swift 6 and `complete`, and fix what the checker then names; where an old mode is truly needed, departing needs a decision";
    let mut drifts = Vec::new();
    let mut found = |path: &str, number: usize, line: &str, what: &str| {
        let finding = format!("`{}` {what}", line.trim());
        drifts.push(at(
            Rule::LanguageMode,
            path,
            Some(number),
            finding,
            String::from(fix),
        ));
    };
    for project in projects {
        let text = repo.text(&project.file).unwrap_or_default();
        for (number, line) in numbered(text).filter(|(_, line)| !comment(line)) {
            let lowered = version
                .captures(line)
                .and_then(|captures| major(captures.get(1)))
                .is_some_and(|major| major < 6);
            let loose = strict
                .captures(line)
                .and_then(|captures| captures.get(1))
                .is_some_and(|level| level.as_str() != "complete");
            if lowered {
                found(
                    &project.file,
                    number,
                    line,
                    "sets a Swift language mode below 6",
                );
            } else if loose {
                found(
                    &project.file,
                    number,
                    line,
                    "sets strict concurrency below `complete`",
                );
            } else if flag.is_match(line) {
                found(
                    &project.file,
                    number,
                    line,
                    "passes a flag that lowers the checks",
                );
            }
        }
    }
    for (path, text) in manifests(repo) {
        for (number, line) in numbered(text) {
            let old_tools = tools
                .captures(line)
                .and_then(|captures| major(captures.get(1)))
                .is_some_and(|major| major < 6);
            if old_tools {
                found(
                    path,
                    number,
                    line,
                    "builds the package in Swift 5's language mode",
                );
            } else if !comment(line) && (modes.is_match(line) || flag.is_match(line)) {
                found(
                    path,
                    number,
                    line,
                    "lowers the package's language mode or checks",
                );
            }
        }
    }
    drifts
}

/// A version as its numbers, trailing zeros dropped, so `18` is `18.0`.
fn numbers(version: &str) -> Vec<u32> {
    let mut numbers: Vec<u32> = version
        .split(['.', '_'])
        .map(|part| part.parse().unwrap_or(u32::MAX))
        .collect();
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    numbers
}

/// `deployment_target`: each version a local package's `platforms` names
/// that differs from its project's deployment target for that platform.
pub(crate) fn deployment_target(repo: &Repo, projects: &[Project]) -> Vec<Drift> {
    let (Ok(list), Ok(entry)) = (
        Regex::new(r"platforms\s*:\s*\[([^\]]*)\]"),
        Regex::new(r#"\.(iOS|macOS)\(\s*(?:"([\d.]+)"|\.v(\d+(?:_\d+)*))\s*\)"#),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for project in projects {
        for package in project.packages.iter().filter(|package| package.there) {
            let path = inside(&package.dir, "Package.swift");
            let text = repo.text(&path).unwrap_or_default();
            let Some(platforms) = list.captures(text).and_then(|captures| captures.get(1)) else {
                continue;
            };
            let line = Some(line_of(text, platforms.start()));
            for captures in entry.captures_iter(platforms.as_str()) {
                let platform = match captures.get(1).map(|name| name.as_str()) {
                    Some("iOS") => "ios",
                    _ => "macos",
                };
                let named = captures.get(2).or(captures.get(3));
                let named = named.map(|version| version.as_str()).unwrap_or_default();
                let project_says = project
                    .deployment
                    .iter()
                    .find(|(each, _)| *each == platform);
                if let Some((_, target)) = project_says
                    && numbers(named) != numbers(target)
                {
                    drifts.push(at(
                        Rule::DeploymentTarget,
                        &path,
                        line,
                        format!("{path} names {} {named}, and {}'s deploymentTarget {target}", captures.get(1).map(|name| name.as_str()).unwrap_or_default(), project.file),
                        format!("make the package's platforms and {}'s deploymentTarget name the same version, changed together", project.file),
                    ));
                }
            }
        }
    }
    drifts
}

/// `available_platforms`: in an app with targets for iOS and for macOS,
/// each `#available` or `#unavailable` that names only one of them.
pub(crate) fn available_platforms(repo: &Repo, projects: &[Project]) -> Vec<Drift> {
    let both = ["ios", "macos"].iter().all(|platform| {
        projects
            .iter()
            .any(|project| project.platforms.contains(platform))
    });
    let (true, Ok(check), Ok(ios), Ok(macos)) = (
        both,
        Regex::new(r"#(un)?available\s*\(([^)]*)\)"),
        Regex::new(r"\biOS"),
        Regex::new(r"\bmacOS"),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for (path, text) in repo.swift() {
        for (number, line) in numbered(text).filter(|(_, line)| !comment(line)) {
            for captures in check.captures_iter(line) {
                let named = captures
                    .get(2)
                    .map(|named| named.as_str())
                    .unwrap_or_default();
                if ios.is_match(named) != macos.is_match(named) {
                    drifts.push(at(
                        Rule::AvailablePlatforms,
                        path,
                        Some(number),
                        format!("`{}` names one of iOS and macOS, and the app has targets for both", captures.get(0).map(|all| all.as_str()).unwrap_or_default()),
                        String::from("name both, `#available(iOS <n>, macOS <n>, *)`, even in a file only one target compiles, so the file can move"),
                    ));
                }
            }
        }
    }
    drifts
}
