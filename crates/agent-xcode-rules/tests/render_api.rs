//! `help render` is the only manual of the render harness (ADR 0001): every
//! declaration a render test calls is written there with its signature, so an
//! app's agent never reads the runtime's source to learn it.
//!
//! The declarations are read from the source: each `public` one of the
//! runtime's product `AgentXcodeRenderTesting`, and each top-level one of the
//! render helpers the skeleton writes into every app. One the help lacks,
//! signature and all, fails here, naming it.

use std::path::Path;

/// The Swift files whose declarations a render test calls, from this crate's
/// directory, and whether only their `public` declarations count (the
/// runtime's) or every top-level one (the skeleton's helpers, internal to the
/// app's test target).
const SOURCES: &[(&str, Scope)] = &[
    (
        "../../swift/AgentXcodeRuntime/Sources/AgentXcodeRenderTesting",
        Scope::Public,
    ),
    (
        "../agent-xcode-skeleton/templates/render/Layout.swift",
        Scope::TopLevel,
    ),
    (
        "../agent-xcode-skeleton/templates/l10n/Languages.swift",
        Scope::TopLevel,
    ),
];

#[derive(Clone, Copy)]
enum Scope {
    Public,
    TopLevel,
}

#[test]
fn help_render_writes_every_declaration_a_render_test_calls() {
    let help = normalize(include_str!("../src/help/render.md"));
    let mut missing = Vec::new();
    let mut found = 0;
    for (source, scope) in SOURCES {
        for (file, text) in swift_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(source)) {
            for declaration in declarations(&text, *scope) {
                found += 1;
                if !help.contains(&declaration) {
                    missing.push(format!("{file}: {declaration}"));
                }
            }
        }
    }
    assert!(
        found >= 20,
        "only {found} declarations read: has the runtime moved?"
    );
    assert!(
        missing.is_empty(),
        "`agent-xcode help render` lacks these declarations, as their source writes them; add each to its section \"The harness's API\" with what it does:\n{}",
        missing.join("\n")
    );
}

#[test]
fn help_render_sends_no_one_to_agent_xcodes_source() {
    let help = include_str!("../src/help/render.md").to_lowercase();
    for pointer in [
        "agent-xcode's repository",
        "github.com/sunfmin",
        "sources/agentxcode",
        "render.swift",
        "read the source",
    ] {
        assert!(
            !help.contains(pointer),
            "help render points at agent-xcode's source: {pointer:?}"
        );
    }
}

/// Each declaration as the help must hold it: without `public` and without a
/// body, its whitespace collapsed (`normalize`). A `public` declaration in
/// the `Public` scope; one at column 0 starting `func` or `let` in the
/// `TopLevel` scope, a `let` only up to its `=`.
fn declarations(text: &str, scope: Scope) -> Vec<String> {
    let mut found = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let start = match scope {
            Scope::Public => line.trim_start().strip_prefix("public ").map(str::to_owned),
            Scope::TopLevel if line.starts_with("func ") => Some(line.to_owned()),
            Scope::TopLevel if line.starts_with("let ") => {
                found.push(normalize(line.split('=').next().unwrap_or(line)));
                None
            }
            Scope::TopLevel => None,
        };
        let Some(mut declaration) = start else {
            continue;
        };
        // Up to its body's `{` outside any parentheses, or the end of a line
        // that closes them all.
        loop {
            if let Some(end) = body(&declaration) {
                declaration.truncate(end);
                break;
            }
            if depth(&declaration) == 0 {
                break;
            }
            match lines.next() {
                Some(next) => {
                    declaration.push(' ');
                    declaration.push_str(next);
                }
                None => break,
            }
        }
        found.push(normalize(&declaration));
    }
    found
}

/// Where a declaration's body opens: the first `{` outside parentheses and
/// brackets.
fn body(declaration: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (at, c) in declaration.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '{' if depth == 0 => return Some(at),
            _ => {}
        }
    }
    None
}

fn depth(text: &str) -> i32 {
    text.chars()
        .map(|c| match c {
            '(' | '[' => 1,
            ')' | ']' => -1,
            _ => 0,
        })
        .sum()
}

/// Whitespace collapsed to one space, none just inside parentheses, none
/// before a comma, and no trailing comma: one declaration reads the same
/// written on one line or on several.
fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(" ,", ",")
        .replace(",)", ")")
}

/// The Swift files at `path` (one file, or every file of a directory),
/// sorted, each with its name.
fn swift_files(path: &Path) -> Vec<(String, String)> {
    let mut paths = if path.is_dir() {
        std::fs::read_dir(path)
            .unwrap_or_else(|e| panic!("{} cannot be read: {e}", path.display()))
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "swift"))
            .collect()
    } else {
        vec![path.to_path_buf()]
    };
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{} cannot be read: {e}", path.display()));
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                text,
            )
        })
        .collect()
}
