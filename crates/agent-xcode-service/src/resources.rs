//! The resources an app's `factorium.toml` has its gate hold that this
//! host's factorium declares none of: factorium refuses such a gate before
//! it runs a test, so `new` and `doctor` each name one, with the line that
//! declares it. They only name it: declaring a resource is the host owner's.

use std::process::Command;

/// The file whose `[gate] resources` a gate holds.
pub(crate) const FILE: &str = "factorium.toml";

/// The resource factorium's load rule is, never declared.
const HOST: &str = "host";

/// A resource the gate holds and the host declares not: its line in
/// [`FILE`] where one line names it, what is wrong, and the fix.
pub(crate) struct Undeclared {
    pub line: Option<usize>,
    pub finding: String,
    pub fix: String,
}

/// Each resource `[gate] resources` of `text`, a `factorium.toml`, names
/// that this host's factorium declares none of. None where factorium is not
/// on the `PATH` or does not answer (as it answers no worker of its own).
pub(crate) fn undeclared(text: &str) -> Vec<Undeclared> {
    let table = text.parse::<toml::Table>().unwrap_or_default();
    let held = held(&table);
    let Some(first) = held.first() else {
        return Vec::new();
    };
    let Some(answer) = declared(first) else {
        return Vec::new();
    };
    let Some(declared) = answer["resources"].as_object() else {
        return Vec::new();
    };
    held.into_iter()
        .filter(|name| !declared.contains_key(*name))
        .map(|name| Undeclared {
            line: line(text, name),
            finding: format!(
                "this host's factorium declares no resource {name}, which {FILE}'s [gate] resources holds: factorium refuses the app's gate before it runs a test"
            ),
            fix: format!(
                "the host's owner declares it: `factorium settings --resource {name} --slots {} --note \"{}\"` (`--slots`, how many gates hold it at once)",
                slots(name),
                note(name)
            ),
        })
        .collect()
}

/// The resources `[gate] resources` of `table` names, but [`HOST`], each
/// once, in its order.
fn held(table: &toml::Table) -> Vec<&str> {
    let mut held: Vec<&str> = Vec::new();
    let names = table
        .get("gate")
        .and_then(|gate| gate.get("resources"))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str);
    for name in names {
        if name != HOST && !held.contains(&name) {
            held.push(name);
        }
    }
    held
}

/// factorium's answer to `settings --resource <asked>`, which, with neither
/// `--slots` nor `--remove`, changes nothing and answers
/// `{"resources": {"<name>": {…}}}`, every resource declared.
fn declared(asked: &str) -> Option<serde_json::Value> {
    let output = Command::new("factorium")
        .args(["settings", "--resource", asked])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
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
        "simhangar" => "the iOS simulators of simhangar's pool the app's render tests run on",
        _ => "<what it is>",
    }
}

/// How many slots the resource `name` is declared with: simhangar's as many
/// as its pool leases at once, which `simhangar doctor` checks.
fn slots(name: &str) -> &'static str {
    match name {
        "simhangar" => "<the limit `simhangar limit` answers>",
        _ => "1",
    }
}
