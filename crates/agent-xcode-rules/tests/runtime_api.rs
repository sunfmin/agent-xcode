//! The help is the only manual of the Swift runtime (ADR 0001): every
//! declaration an app calls is written in its topic with its signature, so an
//! app's agent never reads the runtime's source to learn it.
//!
//! The declarations are read from the source: each `public` one of the
//! runtime's products `AgentXcodeRenderTesting` (`help render`) and
//! `AgentXcodeHTTP` (`help backend`), and each top-level one of the render
//! helpers the skeleton writes into every app. One the help lacks, signature
//! and all, fails here, naming it.

use std::path::Path;

/// A topic, and the Swift whose declarations it is the manual of.
struct Manual {
    topic: &'static str,
    help: &'static str,
    /// The Swift files, from this crate's directory, and whether only their
    /// `public` declarations count (the runtime's) or every top-level one (the
    /// skeleton's helpers, internal to the app's test target).
    sources: &'static [(&'static str, Scope)],
    /// The fewest declarations the sources hold: fewer read, and they moved.
    least: usize,
}

const MANUALS: &[Manual] = &[
    Manual {
        topic: "render",
        help: include_str!("../src/help/render.md"),
        sources: &[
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
        ],
        least: 20,
    },
    Manual {
        topic: "backend",
        help: include_str!("../src/help/backend.md"),
        sources: &[(
            "../../swift/AgentXcodeRuntime/Sources/AgentXcodeHTTP",
            Scope::Public,
        )],
        least: 10,
    },
];

#[derive(Clone, Copy)]
enum Scope {
    Public,
    TopLevel,
}

#[test]
fn help_writes_every_declaration_of_the_runtime_an_app_calls() {
    let mut missing = Vec::new();
    for manual in MANUALS {
        let topic = manual.topic;
        let help = normalize(manual.help);
        let mut found = 0;
        for (source, scope) in manual.sources {
            for (file, text) in swift_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(source)) {
                for declaration in declarations(&text, *scope) {
                    found += 1;
                    if !help.contains(&declaration) {
                        missing.push(format!("help {topic}: {file}: {declaration}"));
                    }
                }
            }
        }
        assert!(
            found >= manual.least,
            "only {found} declarations read for help {topic}: has the runtime moved?"
        );
    }
    assert!(
        missing.is_empty(),
        "`agent-xcode help` lacks these declarations, as their source writes them; add each to its topic's API with what it does:\n{}",
        missing.join("\n")
    );
}

#[test]
fn help_sends_no_one_to_the_runtimes_source() {
    for Manual { topic, help, .. } in MANUALS {
        let help = help.to_lowercase();
        for pointer in [
            "agent-xcode's repository",
            "github.com/sunfmin",
            "sources/agentxcode",
            "render.swift",
            "transport.swift",
            "read the source",
        ] {
            assert!(
                !help.contains(pointer),
                "help {topic} points at agent-xcode's source: {pointer:?}"
            );
        }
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
