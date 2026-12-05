//! The resources an app's `factorium.toml` has its gate hold that this
//! host's factorium declares none of: factorium refuses such a gate before
//! it runs a test, so `new` and `doctor` each name one, with the line that
//! declares it. They only name it: declaring a resource is the host owner's.

use std::{collections::BTreeSet, process::Command};

/// The file whose `[gate] resources` a gate holds.
pub(crate) const FILE: &str = "factorium.toml";

/// The program asked what the host declares; none on the `PATH`, nothing
/// is asked or found.
pub(crate) const FACTORIUM: &str = "factorium";

/// The resource factorium's load rule is, never declared.
const HOST: &str = "host";

/// A resource the gate holds and the host declares not: its line in
/// [`FILE`] where one line names it, what is wrong, and the fix.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Undeclared {
    pub line: Option<usize>,
    pub finding: String,
    pub fix: String,
}

/// Each resource `[gate] resources` of `text`, a `factorium.toml`, names
/// that the factorium at `program` declares none of. None where `program`
/// is not there or does not answer: there is no factorium to gate the app.
pub(crate) fn undeclared(program: &str, text: &str) -> Vec<Undeclared> {
    let held = held(text);
    let Some(first) = held.first() else {
        return Vec::new();
    };
    let Some(declared) = declared(program, first) else {
        return Vec::new();
    };
    held.iter()
        .filter(|name| !declared.contains(*name))
        .map(|name| Undeclared {
            line: line(text, name),
            finding: format!(
                "this host's factorium declares no resource {name}, which {FILE}'s [gate] resources holds: factorium refuses the app's gate before it runs a test"
            ),
            fix: format!(
                "the host's owner declares it: `factorium settings --resource {name} --slots 1 --note \"{}\"` (`--slots`, how many gates hold it at once)",
                note(name)
            ),
        })
        .collect()
}

/// The resources `[gate] resources` of `text` names, but [`HOST`], each
/// once; none where it does not parse.
fn held(text: &str) -> Vec<String> {
    let table = text.parse::<toml::Table>().unwrap_or_default();
    let mut held: Vec<String> = Vec::new();
    let names = table
        .get("gate")
        .and_then(|gate| gate.get("resources"))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str);
    for name in names {
        if name != HOST && !held.iter().any(|seen| seen == name) {
            held.push(String::from(name));
        }
    }
    held
}

/// What the factorium at `program` declares: `settings --resource <asked>`,
/// with neither `--slots` nor `--remove`, changes nothing and answers
/// `{"resources": {"<name>": {…}}}`, every resource declared.
fn declared(program: &str, asked: &str) -> Option<BTreeSet<String>> {
    let output = Command::new(program)
        .args(["settings", "--resource", asked])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    Some(answer["resources"].as_object()?.keys().cloned().collect())
}

/// The line of `text`, counted from 1, that names `name` as a string.
fn line(text: &str, name: &str) -> Option<usize> {
    let quoted = [format!("\"{name}\""), format!("'{name}'")];
    text.lines()
        .position(|line| quoted.iter().any(|quoted| line.contains(quoted.as_str())))
        .map(|index| index + 1)
}

/// What the resource `name` is, for its declaration's note.
fn note(name: &str) -> &'static str {
    match name {
        "ios-simulator" => "the iOS simulator the app's render tests run on",
        _ => "<what it is>",
    }
}

#[cfg(test)]
mod tests;
