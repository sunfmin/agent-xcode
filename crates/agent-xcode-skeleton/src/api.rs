//! The backend client `--with api` writes: the backend's OpenAPI document,
//! as its agent-cli tool's `help openapi` answers it, kept in the package at
//! `Packages/<Name>Kit/Sources/<Name>Kit/openapi.json`, from which
//! swift-openapi-generator's plugin generates the client at each build. The
//! contract's one home is the backend's types: the app holds the document it
//! fetched, recorded in `agent-xcode.toml` with where it came from, and
//! `agent-xcode api` fetches it again.

use agent_xcode_core::{Fault, Finding, Refusal};

use crate::template::hash;
use crate::{File, fault, is_name, recorded_name, recorded_with};

/// The backend's OpenAPI document, as the effect crate read and checked it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// Where it was read from, as the record keeps it: a URL as given, an
    /// absolute path made canonical, a relative one from the app's directory.
    pub source: String,
    /// Its `info.version`.
    pub version: String,
    /// The document, as read.
    pub contents: String,
}

/// What `add api` leaves to be done by hand, since it writes only files the
/// app lacks: the finding, and its fix.
const BY_HAND: [(&str, &str); 2] = [
    (
        "Packages/<Name>Kit/Package.swift does not generate the client: it depends on no swift-openapi-generator, swift-openapi-runtime or AgentXcodeHTTP",
        "in Package.swift, add to `dependencies` agent-xcode's runtime at the revision project.yml pins, `https://github.com/apple/swift-openapi-generator` and `https://github.com/apple/swift-openapi-runtime`; to the `<Name>Kit` target the products `OpenAPIRuntime` and `AgentXcodeHTTP` and `plugins: [.plugin(name: \"OpenAPIGenerator\", package: \"swift-openapi-generator\")]`, and `AgentXcodeHTTP` to its tests, as `agent-xcode new --with api` writes them",
    ),
    (
        "gate.sh's `xcodebuild` runs pass no `-skipPackagePluginValidation`, so Xcode, run unattended, refuses to run the generator's plugin",
        "add `-skipPackagePluginValidation` to each `xcodebuild` of gate.sh, as `agent-xcode new --with api` writes it",
    ),
];

/// The first line of the record's table for the document.
const TABLE: &str = "[api]";

/// The document `--openapi` named, if `api` is `chosen`; a fault when one is
/// given without the other, or it could not be read.
pub(crate) fn chosen(
    chosen: bool,
    given: Option<Result<Document, Fault>>,
    faults: &mut Vec<Fault>,
) -> Option<Document> {
    match (chosen, given) {
        (true, Some(Ok(document))) => Some(document),
        (_, Some(Err(unread))) => {
            faults.push(unread);
            None
        }
        (true, None) => {
            faults.push(fault(
                Refusal::BadOpenapi,
                String::from("`api` generates its client from the backend's OpenAPI document, and no --openapi names one"),
                "give --openapi the path or URL of the backend's document, such as the file `<tool> help openapi > openapi.json` writes",
            ));
            None
        }
        (false, Some(Ok(_))) => {
            faults.push(fault(
                Refusal::BadOpenapi,
                String::from("--openapi is given without `api`"),
                "add `api` to --with, or drop --openapi",
            ));
            None
        }
        (false, None) => None,
    }
}

/// The document in the app `name`, where the generator's plugin reads it.
pub(crate) fn file(name: &str, document: &Document) -> File {
    File {
        path: format!("Packages/{name}Kit/Sources/{name}Kit/openapi.json"),
        contents: document.contents.clone(),
        executable: false,
    }
}

/// `record` with its `[api]` table recording `document`, last, in place of
/// the one it had.
pub(crate) fn rerecorded(record: &str, document: &Document) -> String {
    let mut kept = String::new();
    let mut inside = false;
    for line in record.split_inclusive('\n') {
        let trimmed = line.trim_end();
        if trimmed.starts_with('[') {
            inside = trimmed == TABLE;
        }
        if !inside {
            kept.push_str(line);
        }
    }
    if !kept.is_empty() && !kept.ends_with('\n') {
        kept.push('\n');
    }
    format!(
        "{kept}{TABLE}\n# The backend's OpenAPI document the package's client is generated from at each\n# build: where `agent-xcode api` fetches it again, and what it fetched last.\nopenapi = {}\nversion = {}\nfnv = \"{:016x}\"\n",
        quoted(&document.source),
        quoted(&document.version),
        hash(&document.contents)
    )
}

/// Where the `[api]` table of `record` says the document is fetched from;
/// none when it has none.
pub fn recorded_source(record: &str) -> Option<String> {
    let mut inside = false;
    for line in record.lines() {
        if line.starts_with('[') {
            inside = line.trim_end() == TABLE;
        } else if inside && let Some(value) = line.strip_prefix("openapi = ") {
            return unquoted(value);
        }
    }
    None
}

/// What `add api` leaves by hand, for the app `name`.
pub(crate) fn by_hand(name: &str) -> Vec<Finding> {
    BY_HAND
        .iter()
        .map(|(finding, fix)| Finding {
            finding: finding.replace("<Name>", name),
            fix: fix.replace("<Name>", name),
        })
        .collect()
}

/// What `agent-xcode api` writes into an app: the document again, and its
/// record; and the package to build, where the client is generated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pulled {
    pub files: Vec<File>,
    /// The app's package, its path in the repository.
    pub package: String,
}

/// What `agent-xcode api` writes into the app at `dir`, whose
/// `agent-xcode.toml` holds `record` (none when it has none), from the
/// document `fetched` (none when neither `--openapi` nor the record names
/// one): or every fault at once.
pub fn pull(
    dir: &str,
    record: Option<&str>,
    fetched: Option<Result<Document, Fault>>,
) -> Result<Pulled, Vec<Fault>> {
    let mut faults = Vec::new();
    let name = record.and_then(recorded_name).filter(|name| is_name(name));
    let Some((name, record)) = name.zip(record) else {
        faults.push(fault(
            Refusal::NotAnApp,
            format!("{dir} holds no agent-xcode.toml naming an app"),
            "give --dir the repository of an app `agent-xcode new` made, where its agent-xcode.toml is",
        ));
        return Err(faults);
    };
    if !recorded_with(record).contains(&"api") {
        faults.push(fault(
            Refusal::NoApi,
            format!("{dir}'s agent-xcode.toml lists no `api` in `with`"),
            "run `agent-xcode add api --openapi <path-or-url>` first",
        ));
        return Err(faults);
    }
    let document = match fetched {
        Some(Ok(document)) => document,
        Some(Err(unread)) => return Err(vec![unread]),
        None => {
            return Err(vec![fault(
                Refusal::BadOpenapi,
                format!(
                    "{dir}'s agent-xcode.toml records no `openapi` under [api], and no --openapi names the document"
                ),
                "give --openapi the path or URL of the backend's document",
            )]);
        }
    };
    Ok(Pulled {
        files: vec![
            file(name, &document),
            File {
                path: String::from("agent-xcode.toml"),
                contents: rerecorded(record, &document),
                executable: false,
            },
        ],
        package: format!("Packages/{name}Kit"),
    })
}

/// `text` as a TOML basic string.
fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// The text of the TOML basic string `value` as [`quoted`] writes it; none
/// when it is not one.
fn unquoted(value: &str) -> Option<String> {
    let inner = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut text = String::new();
    let mut escaped = false;
    for character in inner.chars() {
        match (escaped, character) {
            (false, '\\') => escaped = true,
            (true, 'n') => {
                text.push('\n');
                escaped = false;
            }
            (_, other) => {
                text.push(other);
                escaped = false;
            }
        }
    }
    Some(text)
}

/// Where the OpenAPI document `document` holds a boolean schema, `true` or
/// `false`, the first found, as `components.schemas.Answer.properties.tables`;
/// none when it holds none. OpenAPI 3.1 allows one, but swift-openapi-generator
/// parses none, so the package would not build. A schema is read where
/// `components.schemas` and each `schema` keep one, and inside it under
/// `properties`, `items`, `not`, `allOf`, `anyOf` and `oneOf`; never in an
/// example, and never as `additionalProperties`, which the generator reads
/// as a boolean too.
pub fn unparsable(document: &serde_json::Value) -> Option<String> {
    outside(document, "")
}

/// The first boolean schema in `value`, a part of the document at `at` that
/// is no schema.
fn outside(value: &serde_json::Value, at: &str) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => map.iter().find_map(|(key, inner)| {
            let here = joined(at, key);
            match key.as_str() {
                "example" | "examples" => None,
                "schema" => schema(inner, &here),
                "schemas" if at == "components" => schemas(inner, &here),
                _ => outside(inner, &here),
            }
        }),
        serde_json::Value::Array(list) => each(list, at, outside),
        _ => None,
    }
}

/// The first boolean schema in `value`, a schema at `at`: itself, or one
/// under it.
fn schema(value: &serde_json::Value, at: &str) -> Option<String> {
    let Some(map) = value.as_object() else {
        return value.is_boolean().then(|| String::from(at));
    };
    map.iter().find_map(|(key, inner)| {
        let here = joined(at, key);
        match key.as_str() {
            "items" | "not" => schema(inner, &here),
            "properties" => schemas(inner, &here),
            "allOf" | "anyOf" | "oneOf" => each(inner.as_array()?, &here, schema),
            _ => None,
        }
    })
}

/// The first place `find` answers in an item of `list`, a list at `at`.
fn each(
    list: &[serde_json::Value],
    at: &str,
    find: fn(&serde_json::Value, &str) -> Option<String>,
) -> Option<String> {
    list.iter()
        .enumerate()
        .find_map(|(index, inner)| find(inner, &format!("{at}[{index}]")))
}

/// The first boolean schema in `value`, a map of schemas by name at `at`.
fn schemas(value: &serde_json::Value, at: &str) -> Option<String> {
    value
        .as_object()?
        .iter()
        .find_map(|(name, inner)| schema(inner, &joined(at, name)))
}

/// `key` under `at`, dot-separated.
fn joined(at: &str, key: &str) -> String {
    if at.is_empty() {
        String::from(key)
    } else {
        format!("{at}.{key}")
    }
}
