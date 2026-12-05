//! The rules of the data on the device: a store is versioned from its first
//! release. `swiftdata_version` reads each `@Model`, the `VersionedSchema`s
//! that list the models, the `SchemaMigrationPlan` and each container made;
//! `sqlite_version` reads each module that opens an SQLite database for its
//! `user_version`. Each reads the code, never a comment.

use std::collections::BTreeSet;

use agent_xcode_core::{Drift, Rule};
use regex::Regex;

use crate::{Repo, at, code, line_of, parent, swift_lines};

/// The code of the Swift `text`, its lines kept in place: a comment's line
/// is empty, and a `//` comment after code is cut.
fn code_of(text: &str) -> String {
    let kept = swift_lines(text);
    let mut out = String::new();
    let mut next = 1_usize;
    for (number, line) in kept {
        while next < number {
            out.push('\n');
            next = next.saturating_add(1);
        }
        out.push_str(code(line));
        out.push('\n');
        next = number.saturating_add(1);
    }
    out
}

/// The text from `open`, the byte after a `(`, to its matching `)`: the rest
/// of `text` when it has none.
fn arguments(text: &str, open: usize) -> &str {
    let rest = text.get(open..).unwrap_or_default();
    let mut depth = 0_usize;
    for (offset, character) in rest.char_indices() {
        match character {
            '(' => depth = depth.saturating_add(1),
            ')' if depth == 0 => return rest.get(..offset).unwrap_or(rest),
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    rest
}

/// The patterns `swiftdata_version` reads.
struct Patterns {
    import: Regex,
    model: Regex,
    schema: Regex,
    models: Regex,
    listed: Regex,
    plan: Regex,
    container: Regex,
}

impl Patterns {
    fn new() -> Option<Self> {
        Some(Self {
            import: Regex::new(r"(?m)^\s*(?:@\w+\s+)*import\s+SwiftData\b").ok()?,
            // `@Model`, then the class it marks, its modifiers between.
            model: Regex::new(r"@Model\b[^{]*?\bclass\s+(\w+)").ok()?,
            schema: Regex::new(r"\b(?:enum|struct|class)\s+\w+\s*:[^{]*\bVersionedSchema\b").ok()?,
            // `static var models: [any PersistentModel.Type] { [A.self] }`
            // or `= [A.self]`, across lines.
            models: Regex::new(r"static\s+(?:var|let)\s+models\b[^\]]*\]\s*(?:\{\s*(?:return\s+)?|=\s*)\[([^\]]*)\]").ok()?,
            listed: Regex::new(r"(\w+)\s*\.self\b").ok()?,
            plan: Regex::new(r"\b(?:enum|struct|class)\s+\w+\s*:[^{]*\bSchemaMigrationPlan\b").ok()?,
            container: Regex::new(r"\bModelContainer\(|\.modelContainer\(\s*for:").ok()?,
        })
    }
}

/// `swiftdata_version`: each `@Model` no `VersionedSchema` lists, the first
/// `@Model` when no `SchemaMigrationPlan` is declared, and each container
/// made with no `migrationPlan:`.
pub(crate) fn swiftdata_version(repo: &Repo) -> Vec<Drift> {
    let Some(patterns) = Patterns::new() else {
        return Vec::new();
    };
    // Only a file that imports SwiftData: MLX names a type `ModelContainer` too.
    let sources: Vec<(&str, String)> = repo
        .swift()
        .into_iter()
        .map(|(path, text)| (path, code_of(text)))
        .filter(|(_, text)| patterns.import.is_match(text))
        .collect();
    let mut listed: BTreeSet<&str> = BTreeSet::new();
    let mut planned = false;
    for (_, text) in &sources {
        planned |= patterns.plan.is_match(text);
        if !patterns.schema.is_match(text) {
            continue;
        }
        for models in patterns.models.captures_iter(text) {
            if let Some(models) = models.get(1) {
                for name in patterns.listed.captures_iter(models.as_str()) {
                    listed.extend(name.get(1).map(|name| name.as_str()));
                }
            }
        }
    }
    let mut drifts = Vec::new();
    let mut first = None;
    for (path, text) in &sources {
        for model in patterns.model.captures_iter(text) {
            let (Some(whole), Some(name)) = (model.get(0), model.get(1)) else {
                continue;
            };
            let line = line_of(text, whole.start());
            first.get_or_insert((*path, line));
            if !listed.contains(name.as_str()) {
                drifts.push(at(
                    Rule::SwiftdataVersion,
                    path,
                    Some(line),
                    format!("the `@Model` `{}` is in no `VersionedSchema`'s `models`, so a change to it has no version to migrate from", name.as_str()),
                    String::from("declare the store's models inside a `VersionedSchema` (`StoreSchemaV1`), list each in its `models`, and change a model only as a new version, as `agent-xcode help shape` says"),
                ));
            }
        }
        for container in patterns.container.find_iter(text) {
            if !arguments(text, container.end()).contains("migrationPlan:") {
                drifts.push(at(
                    Rule::SwiftdataVersion,
                    path,
                    Some(line_of(text, container.start())),
                    format!("`{}…)` opens the store with no `migrationPlan:`, so a store an older version wrote is not migrated", container.as_str()),
                    String::from("open it with `ModelContainer(for: Schema(versionedSchema: <the newest version>.self), migrationPlan: <the plan>.self, configurations: …)`, through the one path the app, its tests and its previews share"),
                ));
            }
        }
    }
    if let (Some((path, line)), false) = (first, planned) {
        drifts.push(at(
            Rule::SwiftdataVersion,
            path,
            Some(line),
            String::from("the repository has `@Model` types and no `SchemaMigrationPlan`, so no stage migrates a store an older version wrote"),
            String::from("declare a `SchemaMigrationPlan` whose `schemas` lists every version, oldest first, with a stage from each to the next, and open the store with it"),
        ));
    }
    drifts
}

/// The module the Swift file at `path` is in: the directory under a
/// `Sources` (`Packages/TallyKit/Sources/TallyKit`), else its first
/// directory (`Apps`), else the repository's root.
fn module(path: &str) -> &str {
    let dir = parent(path);
    let mut offset = 0_usize;
    let mut parts = dir.split('/');
    while let Some(part) = parts.next() {
        offset = offset.saturating_add(part.len());
        if part == "Sources"
            && let Some(name) = parts.next()
        {
            return dir
                .get(..offset.saturating_add(1).saturating_add(name.len()))
                .unwrap_or(dir);
        }
        offset = offset.saturating_add(1);
    }
    dir.split('/').next().unwrap_or_default()
}

/// Whether `path` is test code: under a directory named `Tests` or ending in
/// it (`Tests/TallyKitTests`, `App/ScreenTests`).
fn test(path: &str) -> bool {
    parent(path).split('/').any(|part| part.ends_with("Tests"))
}

/// `sqlite_version`: each module whose code opens an SQLite database
/// (`sqlite3_open`) and reads or writes no `user_version`, at its first open.
/// Test code is skipped: a test opens a database to seed or break it, the
/// store's own module keeps its version.
pub(crate) fn sqlite_version(repo: &Repo) -> Vec<Drift> {
    let (Ok(open), Ok(version)) = (
        Regex::new(r"\bsqlite3_open(?:_v2)?\b"),
        Regex::new(r"(?i)\buser_version\b"),
    ) else {
        return Vec::new();
    };
    let mut opened: Vec<(&str, &str, usize)> = Vec::new();
    let mut versioned: BTreeSet<&str> = BTreeSet::new();
    for (path, text) in repo.swift() {
        if test(path) {
            continue;
        }
        let text = code_of(text);
        let module = module(path);
        if version.is_match(&text) {
            versioned.insert(module);
        }
        if let Some(found) = open.find(&text)
            && !opened.iter().any(|(seen, _, _)| *seen == module)
        {
            opened.push((module, path, line_of(&text, found.start())));
        }
    }
    let mut drifts = Vec::new();
    for (module, path, line) in opened {
        if !versioned.contains(module) {
            let name = if module.is_empty() { "." } else { module };
            drifts.push(at(
                Rule::SqliteVersion,
                path,
                Some(line),
                format!("{name} opens an SQLite database and never reads or writes its `user_version`, so it cannot tell which version wrote the file"),
                String::from("on open, read `PRAGMA user_version`, run each migration above it in one transaction, and set `PRAGMA user_version` to the newest, as `agent-xcode help shape` says; a test opens a database the version before wrote"),
            ));
        }
    }
    drifts
}
