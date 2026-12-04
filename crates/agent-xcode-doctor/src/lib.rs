//! How far an app's repository has drifted from the rules: what
//! `agent-xcode doctor` answers. Pure: the effect crate lists the
//! repository's files, reads the text of each one [`reads`] asks for, and
//! [`doctor`] judges them, each drift with its rule, its file, its line where
//! one line is it, and its fix.
//!
//! An app's project is read from its `project.yml` where it has one, else from
//! its `.xcodeproj` and the shared schemes beside it, so a repository made by
//! hand is read as well as one `agent-xcode new` made. A rule the repository's
//! `agent-xcode.toml` declares a `[[departure]]` from, with an `adr` that is
//! one of its files, is no drift.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use agent_xcode_core::{Drift, Rule};
use regex::Regex;
use yaml_rust2::{Yaml, YamlLoader};

mod project;
#[cfg(test)]
mod tests;

use project::{Project, projects};

/// A file of the repository: its path there, `/`-separated, and its text
/// when [`reads`] asked for it and it is UTF-8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub text: Option<String>,
}

/// The record of what the app chose and where it departs from the rules.
const RECORD: &str = "agent-xcode.toml";

/// The gate, the definition of "may land".
const GATE: &str = "gate.sh";

/// Directories of code the repository did not write, or builds made: no
/// rule reads a file under one.
const VENDORED: [&str; 8] = [
    ".build",
    ".swiftpm",
    "Carthage",
    "DerivedData",
    "Pods",
    "SourcePackages",
    "checkouts",
    "node_modules",
];

/// Whether the effect crate reads the text of the file at `path`: a rule
/// reads only these.
pub fn reads(path: &str) -> bool {
    let name = base(path);
    path.ends_with(".swift")
        || path.ends_with(".sh")
        || path.ends_with(".xcscheme")
        || name == "project.yml"
        || name == "project.pbxproj"
        || path == RECORD
}

/// Every drift of the repository whose files are `files`, in the order of
/// the rules, then of the files, then of the lines.
pub fn doctor(files: &[File]) -> Vec<Drift> {
    let repo = Repo { files };
    let projects = projects(&repo);
    let mut drifts = Vec::new();
    if projects.is_empty() {
        drifts.push(Drift {
            rule: Rule::Project,
            file: String::from("."),
            line: None,
            finding: String::from(
                "the repository holds no project.yml and no .xcodeproj, so there is no app to read",
            ),
            fix: String::from(
                "run `agent-xcode doctor --dir <the app's repository>`, or make the app with `agent-xcode new`",
            ),
        });
    }
    drifts.extend(pbxproj(&repo));
    drifts.extend(logic_package(&projects));
    let packages = packages(&repo, &projects);
    drifts.extend(ui_import(&repo, &packages));
    drifts.extend(unsafe_concurrency(&repo));
    drifts.extend(current_swiftui(&repo));
    drifts.extend(render_gate(&repo));
    drifts.extend(scheme_tests(&projects));
    drifts.extend(xctest(&repo, &packages));
    let (departed, declared) = departures(&repo);
    drifts.retain(|drift| !departed.contains(&drift.rule));
    drifts.extend(declared);
    drifts.sort_by(|a, b| (a.rule, &a.file, a.line).cmp(&(b.rule, &b.file, b.line)));
    drifts
}

/// The files, as the rules ask for them.
struct Repo<'a> {
    files: &'a [File],
}

impl Repo<'_> {
    /// Whether the repository holds a file at `path`.
    fn has(&self, path: &str) -> bool {
        self.files.iter().any(|file| file.path == path)
    }

    /// The text of the file at `path`, when it was read.
    fn text(&self, path: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|file| file.path == path)
            .and_then(|file| file.text.as_deref())
    }

    /// Each file read whose path passes `keep`, with its text.
    fn read(&self, keep: impl Fn(&str) -> bool) -> Vec<(&str, &str)> {
        let mut read = Vec::new();
        for file in self.files {
            if let Some(text) = file.text.as_deref()
                && keep(&file.path)
            {
                read.push((file.path.as_str(), text));
            }
        }
        read
    }

    /// Each Swift source the repository wrote, with its text.
    fn swift(&self) -> Vec<(&str, &str)> {
        self.read(|path| path.ends_with(".swift") && !vendored(path))
    }
}

/// Whether `path` is under a directory of [`VENDORED`].
fn vendored(path: &str) -> bool {
    path.split('/').any(|part| VENDORED.contains(&part))
}

/// The last part of `path`.
fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The directory `path` is in, `""` for the repository's root.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// `relative`, a path from the directory `dir`, as a path from the root:
/// none when it climbs out of the repository or is absolute.
fn join(dir: &str, relative: &str) -> Option<String> {
    if relative.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in dir.split('/').chain(relative.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// `name` in the directory `dir`.
fn inside(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        String::from(name)
    } else {
        format!("{dir}/{name}")
    }
}

/// Each line of `text` with its number, counted from 1.
fn numbered(text: &str) -> impl Iterator<Item = (usize, &str)> {
    (1..).zip(text.lines())
}

/// Whether `line` is a comment of Swift or a shell, or inside a block
/// comment's lines that start with `*`.
fn comment(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("//")
        || line.starts_with("/*")
        || line.starts_with('*')
        || line.starts_with('#')
}

/// A drift of `rule` at `file`'s `line`.
fn at(rule: Rule, file: &str, line: Option<usize>, finding: String, fix: String) -> Drift {
    Drift {
        rule,
        file: String::from(file),
        line,
        finding,
        fix,
    }
}

/// `pbxproj`: each `project.pbxproj` committed beside a `project.yml`.
fn pbxproj(repo: &Repo) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for file in repo.files {
        let xcodeproj = parent(&file.path);
        let yml = inside(parent(xcodeproj), "project.yml");
        if base(&file.path) == "project.pbxproj" && repo.has(&yml) {
            drifts.push(at(
                    Rule::Pbxproj,
                    &file.path,
                    None,
                    format!("{} is committed, and {yml} generates it", file.path),
                    format!(
                        "`git rm -r --cached {xcodeproj}`, add `*.xcodeproj` to `.gitignore`, and let `./gate.sh` run `xcodegen generate` before it builds"
                    ),
            ));
        }
    }
    drifts
}

/// `logic_package`: each project with no local package, and each local
/// package it names that is not there.
fn logic_package(projects: &[Project]) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for project in projects {
        if project.packages.is_empty() {
            drifts.push(at(
                Rule::LogicPackage,
                &project.file,
                None,
                format!("{} depends on no local Swift package, so the app's logic has no package its tests run on the host", project.file),
                String::from("move the logic into a local Swift package (`Packages/<Name>Kit`) whose platforms include macOS and which imports no SwiftUI, UIKit or AppKit, and make each app target depend on it"),
            ));
        }
        for package in &project.packages {
            if package.there {
                continue;
            }
            drifts.push(at(
                Rule::LogicPackage,
                &project.file,
                package.line,
                format!(
                    "{} names the local package {}, which holds no Package.swift",
                    project.file, package.dir
                ),
                format!(
                    "point it at the package's directory, or put the package at {}",
                    package.dir
                ),
            ));
        }
    }
    drifts
}

/// The directory of each local package a project depends on that is there,
/// once each.
fn packages(repo: &Repo, projects: &[Project]) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for project in projects {
        for package in &project.packages {
            if package.there
                && !dirs.contains(&package.dir)
                && repo.has(&inside(&package.dir, "Package.swift"))
            {
                dirs.push(package.dir.clone());
            }
        }
    }
    dirs
}

/// Each Swift file under the directory `sub` (`Sources`, `Tests`) of one of
/// `packages`, with its text.
fn under<'a>(repo: &'a Repo, packages: &[String], sub: &str) -> Vec<(&'a str, &'a str)> {
    let roots: Vec<String> = packages
        .iter()
        .map(|dir| format!("{}/", inside(dir, sub)))
        .collect();
    let mut found = repo.swift();
    found.retain(|(path, _)| roots.iter().any(|root| path.starts_with(root.as_str())));
    found
}

/// Each line of the Swift files `files` that matches `pattern` and is no
/// comment, with its path and number.
fn hits<'a>(files: &[(&'a str, &'a str)], pattern: &Regex) -> Vec<(&'a str, usize, &'a str)> {
    let mut found = Vec::new();
    for (path, text) in files {
        for (number, line) in numbered(text) {
            if !comment(line) && pattern.is_match(line) {
                found.push((*path, number, line));
            }
        }
    }
    found
}

/// An import of a module, its attributes and kind allowed: `@preconcurrency
/// import UIKit`, `import struct SwiftUI.Color`.
fn import(modules: &str) -> Option<Regex> {
    Regex::new(&format!(
        r"^\s*(@\w+(\([^)]*\))?\s+)*import\s+(\w+\s+)?({modules})\b"
    ))
    .ok()
}

/// `ui_import`: each import of a UI framework in a local package's sources.
fn ui_import(repo: &Repo, packages: &[String]) -> Vec<Drift> {
    let Some(pattern) = import("SwiftUI|UIKit|AppKit") else {
        return Vec::new();
    };
    hits(&under(repo, packages, "Sources"), &pattern)
        .into_iter()
        .map(|(path, number, line)| {
            at(
                Rule::UiImport,
                path,
                Some(number),
                format!("`{}`: the logic package imports a UI framework", line.trim()),
                String::from("move the code that needs it into the app target, behind a protocol the package defines, so the package's tests run on the host"),
            )
        })
        .collect()
}

/// `xctest`: each import of XCTest in a local package's tests.
fn xctest(repo: &Repo, packages: &[String]) -> Vec<Drift> {
    let Some(pattern) = import("XCTest") else {
        return Vec::new();
    };
    hits(&under(repo, packages, "Tests"), &pattern)
        .into_iter()
        .map(|(path, number, line)| {
            at(
                Rule::Xctest,
                path,
                Some(number),
                format!("`{}`: the package's tests are XCTest", line.trim()),
                String::from("rewrite them with Swift Testing: `import Testing`, `@Test`, `#expect` and `#require`, setup in `init`"),
            )
        })
        .collect()
}

/// `unsafe_concurrency`: each escape from the concurrency checker with no
/// comment on its line or on the line above it.
fn unsafe_concurrency(repo: &Repo) -> Vec<Drift> {
    let Ok(pattern) = Regex::new(r"@unchecked\s+Sendable|nonisolated\(unsafe\)|@preconcurrency")
    else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for (path, text) in repo.swift() {
        let mut above = "";
        for (number, line) in numbered(text) {
            if let Some(found) = pattern.find(line).filter(|_| !comment(line)) {
                let beside = line[found.end()..].contains("//");
                let over = above.trim_end().ends_with("*/") || comment(above);
                if !beside && !over {
                    drifts.push(at(
                        Rule::UnsafeConcurrency,
                        path,
                        Some(number),
                        format!("`{}` silences the concurrency checker with no comment saying why it is safe", found.as_str()),
                        String::from("fix the isolation the checker names; where the escape is truly right, write above it the invariant that makes it safe, and a test that exercises it from several tasks"),
                    ));
                }
            }
            if !line.trim().is_empty() {
                above = line;
            }
        }
    }
    drifts
}

/// The patterns of [current-swiftui]'s scan, as its Markdown writes them:
/// each `-e '<pattern>'` of its `sh` block.
fn scan() -> Vec<Regex> {
    let help = agent_xcode_rules::CURRENT_SWIFTUI;
    let block = help
        .split("```sh")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .unwrap_or_default();
    let Ok(argument) = Regex::new(r"-e '([^']*)'") else {
        return Vec::new();
    };
    let mut patterns = Vec::new();
    for captures in argument.captures_iter(block) {
        if let Some(pattern) = captures
            .get(1)
            .and_then(|found| Regex::new(found.as_str()).ok())
        {
            patterns.push(pattern);
        }
    }
    patterns
}

/// `current_swiftui`: each line the scan finds, but comments.
fn current_swiftui(repo: &Repo) -> Vec<Drift> {
    let patterns = scan();
    let mut drifts = Vec::new();
    for (path, text) in repo.swift() {
        for (number, line) in numbered(text) {
            if !comment(line) && patterns.iter().any(|pattern| pattern.is_match(line)) {
                drifts.push(at(
                    Rule::CurrentSwiftui,
                    path,
                    Some(number),
                    format!("`{}` uses an API with a current replacement", line.trim()),
                    String::from("replace it as `agent-xcode help current-swiftui` says; where it is right (an `#available` fallback), departing needs a decision"),
                ));
            }
        }
    }
    drifts
}

/// `render_gate`: no `gate.sh`, or none of the scripts it reaches runs
/// `xcodebuild test`.
fn render_gate(repo: &Repo) -> Vec<Drift> {
    let fix = String::from(
        "make `./gate.sh` run each platform's render tests: `xcodebuild test -scheme <scheme> -only-testing:<render test target>`, as `agent-xcode help render` says",
    );
    if !repo.has(GATE) {
        return vec![at(
            Rule::RenderGate,
            GATE,
            None,
            String::from("there is no gate.sh, so no gate runs the render tests"),
            fix,
        )];
    }
    let Ok(pattern) = Regex::new(r"\bxcodebuild\b.*\btest(-without-building)?\b") else {
        return Vec::new();
    };
    let scripts = repo.read(|path| path.ends_with(".sh") && !vendored(path));
    let mut reached: Vec<&str> = vec![GATE];
    let mut next = 0;
    while let Some(script) = reached.get(next).copied() {
        next = next.saturating_add(1);
        let text = repo.text(script).unwrap_or_default();
        if logical(text)
            .iter()
            .any(|line| !comment(line) && pattern.is_match(line))
        {
            return Vec::new();
        }
        for (path, _) in &scripts {
            if !reached.contains(path) && names(text, script, path) {
                reached.push(path);
            }
        }
    }
    vec![at(
        Rule::RenderGate,
        GATE,
        None,
        format!(
            "no `xcodebuild test` in gate.sh or the scripts it runs ({}), so no gate runs the render tests",
            reached.join(", ")
        ),
        fix,
    )]
}

/// The lines of the shell script `text`, each continued line (ending in
/// `\`) joined to the next.
fn logical(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut pending = String::new();
    for line in text.lines() {
        match line.strip_suffix('\\') {
            Some(continued) => pending.push_str(continued),
            None => {
                pending.push_str(line);
                lines.push(std::mem::take(&mut pending));
            }
        }
    }
    if !pending.is_empty() {
        lines.push(pending);
    }
    lines
}

/// Whether the script at `script`, whose text is `text`, names the script at
/// `path`: by its path from the root, or from beside it.
fn names(text: &str, script: &str, path: &str) -> bool {
    text.contains(path)
        || (parent(script) == parent(path) && text.contains(&format!("/{}", base(path))))
}

/// `scheme_tests`: each test target no scheme's test action names.
fn scheme_tests(projects: &[Project]) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for project in projects {
        for (target, line) in &project.tests {
            if !project.schemed.contains(target) {
                drifts.push(at(
                    Rule::SchemeTests,
                    &project.file,
                    *line,
                    format!("the test target {target} is in no scheme's test action, so no `xcodebuild test -scheme` runs it"),
                    String::from(project.add_to_scheme()),
                ));
            }
        }
    }
    drifts
}

/// The rules `agent-xcode.toml` departs from, each by a `[[departure]]` whose
/// `adr` is a file; and a drift for each `[[departure]]` that declares
/// nothing.
fn departures(repo: &Repo) -> (Vec<Rule>, Vec<Drift>) {
    let mut departed = Vec::new();
    let mut drifts = Vec::new();
    let Some(text) = repo.text(RECORD) else {
        return (departed, drifts);
    };
    let fix = |why: &str| {
        format!(
            "{why}: a `[[departure]]` has `rule`, one of `agent-xcode doctor --help`'s rules, and `adr`, the path of the decision record that decides it"
        )
    };
    let record: toml::Table = match text.parse() {
        Ok(record) => record,
        Err(error) => {
            drifts.push(at(
                Rule::Departure,
                RECORD,
                None,
                format!("agent-xcode.toml does not parse: {}", error.message()),
                fix("make it TOML"),
            ));
            return (departed, drifts);
        }
    };
    let mut lines: Vec<usize> = Vec::new();
    for (number, line) in numbered(text) {
        if line.trim_start().starts_with("[[departure]]") {
            lines.push(number);
        }
    }
    let declared = record
        .get("departure")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (index, departure) in declared.iter().enumerate() {
        let line = lines.get(index).copied();
        let rule = departure.get("rule").cloned();
        let named = rule.clone().and_then(|rule| rule.try_into::<Rule>().ok());
        let adr = departure.get("adr").and_then(toml::Value::as_str);
        match (named, adr) {
            (Some(rule), Some(adr)) if repo.has(adr.trim_start_matches("./")) => {
                departed.push(rule)
            }
            (None, _) => drifts.push(at(
                Rule::Departure,
                RECORD,
                line,
                format!(
                    "a [[departure]] names the rule {}, which is none of doctor's",
                    rule.map_or_else(|| String::from("nothing"), |rule| rule.to_string())
                ),
                fix("name the rule as doctor's answer does"),
            )),
            (Some(_), adr) => drifts.push(at(
                Rule::Departure,
                RECORD,
                line,
                format!(
                    "a [[departure]]'s adr, {}, is no file of the repository",
                    adr.unwrap_or("not given")
                ),
                fix("write the decision record, or point `adr` at it"),
            )),
        }
    }
    (departed, drifts)
}

/// `project.yml`'s YAML, or none when it does not parse.
fn yaml(text: &str) -> Option<Yaml> {
    YamlLoader::load_from_str(text).ok()?.into_iter().next()
}
