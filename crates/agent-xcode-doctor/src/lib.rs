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

use agent_xcode_core::{Drift, MARK, REQUIRED_SKELETON, Rule, SKELETON, Task};
use regex::Regex;
use yaml_rust2::{Yaml, YamlLoader};

mod committed;
mod dependency;
mod gate;
mod privacy;
mod project;
mod settings;
mod stored;
mod telemetry;
#[cfg(test)]
mod tests;
mod written;

use project::{Project, projects};

/// A file of the repository: its path there, `/`-separated; its text when
/// [`reads`] asked for it and it is UTF-8; its size in bytes; and whether it
/// is executable (git's `100755`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub text: Option<String>,
    pub size: u64,
    pub executable: bool,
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
        || name == "Package.resolved"
        || path.ends_with(".xcprivacy")
        || path.ends_with(".plist")
        || path.ends_with(".xcstrings")
        || path.ends_with(".strings")
        || path == RECORD
        || path == agent_xcode_skeleton::TRACKING_PLAN
        || path == agent_xcode_skeleton::DATA_INVENTORY
        || path == agent_xcode_skeleton::SDK_INVENTORY
}

/// What [`doctor`] finds: each drift that fails the app's gate, in the
/// order of the rules, then of the files, then of the lines; and the debt,
/// in the same order, which fails nothing: each file of an older skeleton
/// the app may still be at, which `agent-xcode upgrade` clears, and each
/// drift of a rule a skeleton newer than the app's brought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    pub findings: Vec<Drift>,
    pub debt: Vec<Drift>,
}

/// Every drift of the repository whose files are `files`.
pub fn doctor(files: &[File]) -> Judged {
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
    let packages = packages(&projects);
    drifts.extend(imports(
        &repo,
        &packages,
        "Sources",
        "SwiftUI|UIKit|AppKit",
        Rule::UiImport,
    ));
    drifts.extend(stored::swiftdata_version(&repo));
    drifts.extend(stored::sqlite_version(&repo));
    drifts.extend(unsafe_concurrency(&repo));
    drifts.extend(written::gcd(&repo));
    drifts.extend(current_swiftui(&repo));
    drifts.extend(written::swiftui_state(&repo));
    let gate = gate::Gate::of(&repo);
    drifts.extend(gate::render_gate(&repo, &gate));
    drifts.extend(scheme_tests(&projects));
    drifts.extend(imports(&repo, &packages, "Tests", "XCTest", Rule::Xctest));
    drifts.extend(written::swift_testing(&repo));
    drifts.extend(written::ui_test_query(&repo));
    drifts.extend(settings::language_mode(&repo, &projects));
    drifts.extend(settings::deployment_target(&repo, &projects));
    drifts.extend(settings::available_platforms(&repo, &projects));
    drifts.extend(committed::storyboard(&repo));
    drifts.extend(committed::committed_data(&repo));
    drifts.extend(gate::gate_isolation(&gate));
    drifts.extend(gate::gate_signing(&gate));
    drifts.extend(gate::gate_executable(&repo, &gate));
    let (below, mut debt) = skeleton_version(&repo, REQUIRED_SKELETON);
    drifts.extend(below);
    let remotes = dependency::remotes(&repo, &projects);
    drifts.extend(gate::snapshot_record(&gate, &remotes));
    let record = record(&repo);
    let table = record.as_ref().cloned().unwrap_or_default();
    drifts.extend(dependency::third_party(&repo, &remotes, &table));
    drifts.extend(telemetry::plan(&repo, &table));
    drifts.extend(telemetry::declarations(&repo));
    drifts.extend(privacy::required_reason(&repo));
    drifts.extend(privacy::collected_data(&repo));
    drifts.extend(privacy::sdk_inventory(&repo));
    drifts.extend(privacy::usage_description(&repo));
    drifts.extend(privacy::overseas_sdk(&repo, &table));
    drifts.extend(privacy::tracking_description(&repo));
    let (departed, declared) = departures(&repo, record);
    drifts.retain(|drift| !departed.contains(&drift.rule));
    debt.retain(|drift| !departed.contains(&drift.rule));
    drifts.extend(declared);
    let (mut findings, not_taken) = not_taken_yet(drifts, &table);
    debt.extend(not_taken);
    findings.sort_by(|a, b| (a.rule, &a.file, a.line).cmp(&(b.rule, &b.file, b.line)));
    debt.sort_by(|a, b| (a.rule, &a.file, a.line).cmp(&(b.rule, &b.file, b.line)));
    Judged { findings, debt }
}

/// `drifts` parted into the findings and the debt: a drift of a rule a
/// skeleton newer than the one `agent-xcode.toml`, read as `record`,
/// records brought ([`Rule::since`]) is debt, which says so, until the app
/// takes that skeleton. An app whose record records none is held to every
/// rule.
fn not_taken_yet(drifts: Vec<Drift>, record: &toml::Table) -> (Vec<Drift>, Vec<Drift>) {
    let taken = record
        .get("skeleton")
        .and_then(toml::Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .unwrap_or(SKELETON);
    let mut findings = Vec::new();
    let mut debt = Vec::new();
    for mut drift in drifts {
        let since = drift.rule.since();
        if since <= taken {
            findings.push(drift);
        } else {
            drift.finding = format!(
                "{}; a rule skeleton {since} brought, and {RECORD} records skeleton {taken}: debt to schedule, failing no gate until the app takes skeleton {since} (`agent-xcode upgrade`), when it fails",
                drift.finding
            );
            debt.push(drift);
        }
    }
    (findings, debt)
}

/// `judged` as tasks of `next`, one per drift that lands alone: every file
/// of an older skeleton, a finding or debt, is rewritten by one
/// `agent-xcode upgrade`, so they are one task.
pub fn tasks(judged: &Judged) -> Vec<Task> {
    let mut tasks: Vec<Task> = Vec::new();
    let skeleton = kind(Rule::SkeletonVersion);
    for drift in judged.findings.iter().chain(&judged.debt) {
        let merged = tasks
            .iter_mut()
            .find(|task| drift.rule == Rule::SkeletonVersion && task.kind == skeleton);
        match merged {
            Some(task) => {
                task.files.push(drift.file.clone());
                task.evidence.push(drift.finding.clone());
                task.summary = format!(
                    "{} files are an older skeleton's than {SKELETON}",
                    task.evidence.len()
                );
            }
            None => tasks.push(Task {
                kind: kind(drift.rule),
                summary: drift.finding.clone(),
                files: vec![drift.file.clone()],
                evidence: vec![drift.finding.clone()],
                steps: format!("{}; then run `./gate.sh` and commit", drift.fix),
                accept: format!(
                    "`agent-xcode doctor` answers no `{}` finding of these files, and writes no debt of them on stderr",
                    drift.rule.code()
                ),
            }),
        }
    }
    tasks
}

/// A rule's task kind.
fn kind(rule: Rule) -> String {
    format!("drift-{}", rule.code())
}

/// The files, as the rules ask for them.
struct Repo<'a> {
    files: &'a [File],
}

impl Repo<'_> {
    /// The file at `path`, when the repository holds one.
    fn file(&self, path: &str) -> Option<&File> {
        self.files.iter().find(|file| file.path == path)
    }

    /// Whether the repository holds a file at `path`.
    fn has(&self, path: &str) -> bool {
        self.file(path).is_some()
    }

    /// The text of the file at `path`, when it was read.
    fn text(&self, path: &str) -> Option<&str> {
        self.file(path).and_then(|file| file.text.as_deref())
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

/// The number of the line of `text` that holds its byte `offset`, counted
/// from 1.
fn line_of(text: &str, offset: usize) -> usize {
    let before = text.get(..offset).unwrap_or_default();
    before.matches('\n').count().saturating_add(1)
}

/// Each line of `text` with its number, counted from 1.
fn numbered(text: &str) -> impl Iterator<Item = (usize, &str)> {
    (1..).zip(text.lines())
}

/// Whether `line` is a comment of Swift or a shell, or inside a block
/// comment's lines that start with `*`.
fn comment(line: &str) -> bool {
    swift_comment(line) || line.trim_start().starts_with('#')
}

/// Whether `line` is a comment of Swift, or inside a block comment's lines
/// that start with `*`: a line starting with `#` is Swift's macro or
/// directive (`#expect`, `#Preview`, `#if`).
fn swift_comment(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("//") || line.starts_with("/*") || line.starts_with('*')
}

/// The code of `line`: what comes before a `//` comment.
fn code(line: &str) -> &str {
    line.split_once("//").map_or(line, |(code, _)| code)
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

/// `skeleton_version`: each file headed as the skeleton's whose version is
/// below the skeleton this agent-xcode writes, at its header's line: those
/// below `required` first, the findings, then the rest, the debt.
fn skeleton_version(repo: &Repo, required: u32) -> (Vec<Drift>, Vec<Drift>) {
    let mut below = Vec::new();
    let mut debt = Vec::new();
    for (path, text) in repo.read(|path| !vendored(path)) {
        // The header is a script's second line at most, after its `#!`.
        for (number, line) in numbered(text).take(2) {
            if let Some((_, after)) = line.split_once(MARK)
                && let Ok(version) = after
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse::<u32>()
                && version < SKELETON
            {
                let required_now = version < required;
                let gained = if required_now {
                    format!(
                        "skeleton {required}'s change, which an app must take at once, among them"
                    )
                } else {
                    String::from("debt to schedule, failing no gate")
                };
                let drift = at(
                    Rule::SkeletonVersion,
                    path,
                    Some(number),
                    format!(
                        "{path} is skeleton {version}'s, and this agent-xcode writes skeleton {SKELETON}: it lacks what the skeleton gained since, {gained}"
                    ),
                    format!(
                        "run `agent-xcode upgrade` in the app's directory: it writes {path} as skeleton {SKELETON} writes it, unless the app edited it under its header, which it names"
                    ),
                );
                if required_now {
                    below.push(drift);
                } else {
                    debt.push(drift);
                }
            }
        }
    }
    (below, debt)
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
fn packages(projects: &[Project]) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for project in projects {
        for package in &project.packages {
            if package.there && !dirs.contains(&package.dir) {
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

/// A drift of `rule` at each line of the Swift files `files` that is no
/// comment and whose [`code`] `matches`: its finding the line, then `said`.
fn lines(
    rule: Rule,
    files: &[(&str, &str)],
    matches: impl Fn(&str) -> bool,
    said: &str,
    fix: &str,
) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for (path, text) in files {
        for (number, line) in swift_lines(text) {
            if matches(code(line)) {
                drifts.push(found(rule, path, number, line, said, fix));
            }
        }
    }
    drifts
}

/// Each line of the Swift `text` that is no comment, with its number.
fn swift_lines(text: &str) -> Vec<(usize, &str)> {
    let mut lines = Vec::new();
    for (number, line) in numbered(text) {
        if !swift_comment(line) {
            lines.push((number, line));
        }
    }
    lines
}

/// A drift of `rule` at `path`'s `line`, numbered `number`: its finding the
/// line, then `said`.
fn found(rule: Rule, path: &str, number: usize, line: &str, said: &str, fix: &str) -> Drift {
    let finding = format!("`{}`{said}", line.trim());
    at(rule, path, Some(number), finding, String::from(fix))
}

/// `ui_import` and `xctest`: a drift of `rule` at each import of one of
/// `modules` (its attributes and kind allowed: `@preconcurrency import
/// UIKit`, `import struct SwiftUI.Color`) in the directory `sub` of a local
/// package.
fn imports(repo: &Repo, packages: &[String], sub: &str, modules: &str, rule: Rule) -> Vec<Drift> {
    let (said, fix) = match rule {
        Rule::Xctest => (
            ": the package's tests are XCTest",
            "rewrite them with Swift Testing: `import Testing`, `@Test`, `#expect` and `#require`, setup in `init`",
        ),
        _ => (
            ": the logic package imports a UI framework",
            "move the code that needs it into the app target, behind a protocol the package defines, so the package's tests run on the host",
        ),
    };
    let import = format!(r"^\s*(@\w+(\([^)]*\))?\s+)*import\s+(\w+\s+)?({modules})\b");
    let Ok(pattern) = Regex::new(&import) else {
        return Vec::new();
    };
    let files = under(repo, packages, sub);
    lines(rule, &files, |line| pattern.is_match(line), said, fix)
}

/// `unsafe_concurrency`: each escape from the concurrency checker, or from
/// the caller's actor, with no comment on its line or on the line above it.
fn unsafe_concurrency(repo: &Repo) -> Vec<Drift> {
    let Ok(pattern) = Regex::new(
        r"@unchecked\s+Sendable|nonisolated\(unsafe\)|@preconcurrency|\bMainActor\.assumeIsolated\b|\bTask\.detached\b",
    ) else {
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
                        format!("`{}` escapes the concurrency checker or the caller's actor with no comment saying why it is right", found.as_str()),
                        String::from("fix the isolation as `agent-xcode help concurrency` says (`@concurrent` or an actor for work off the main actor); where the escape is truly right, write above it the invariant that makes it so, and a test that exercises it from several tasks"),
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

/// The scan of `current_swiftui`: a pattern for each API of
/// [current-swiftui]'s table that a line alone shows.
const SCAN: [&str; 14] = [
    r"\bNavigationView\b",
    r"\.foregroundColor\(",
    r"\.cornerRadius\(",
    r"\.tabItem *\{",
    r"\bObservableObject\b",
    r"@Published\b",
    r"@StateObject\b",
    r"@ObservedObject\b",
    r"\bPreviewProvider\b",
    r"Task\.sleep\(nanoseconds:",
    r"\bUIScreen\.main",
    r"\bNSScreen\.main",
    r"\bAnyView\b",
    r"onChange\(of:[^)]*\) *\{ *[A-Za-z_]+ +in",
];

/// [`SCAN`]'s patterns, compiled.
fn scan() -> Vec<Regex> {
    SCAN.iter()
        .filter_map(|pattern| Regex::new(pattern).ok())
        .collect()
}

/// `current_swiftui`: each line the scan finds, but comments.
fn current_swiftui(repo: &Repo) -> Vec<Drift> {
    let patterns = scan();
    lines(
        Rule::CurrentSwiftui,
        &repo.swift(),
        |line| patterns.iter().any(|pattern| pattern.is_match(line)),
        " uses an API with a current replacement",
        "replace it as `agent-xcode help current-swiftui` says; where it is right (an `#available` fallback), departing needs a decision",
    )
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

/// `agent-xcode.toml` as TOML, empty when there is none, or what is wrong
/// with it when it does not parse.
fn record(repo: &Repo) -> Result<toml::Table, String> {
    let text = repo.text(RECORD).unwrap_or_default();
    text.parse::<toml::Table>()
        .map_err(|error| String::from(error.message()))
}

/// The rules `agent-xcode.toml`, read as `record`, departs from, each by a
/// `[[departure]]` whose `adr` is a file; and a drift for each `[[departure]]`
/// that declares nothing, or for a record that does not parse.
fn departures(repo: &Repo, record: Result<toml::Table, String>) -> (Vec<Rule>, Vec<Drift>) {
    let mut departed = Vec::new();
    let mut drifts = Vec::new();
    let text = repo.text(RECORD).unwrap_or_default();
    let fix = |why: &str| {
        format!(
            "{why}: a `[[departure]]` has `rule`, one of `agent-xcode doctor --help`'s rules, and `adr`, the path of the decision record that decides it"
        )
    };
    let record = match record {
        Ok(record) => record,
        Err(error) => {
            drifts.push(at(
                Rule::Departure,
                RECORD,
                None,
                format!("agent-xcode.toml does not parse: {error}"),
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
        .map(Vec::as_slice)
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
