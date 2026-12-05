//! An app's editions: one package, an app target per platform for each
//! edition, each with its own bundle identifier, display name, Info.plist
//! fragment and `Apps/Editions/<edition>`. An app made without
//! `--editions` is one edition, unnamed: its targets are named for the app
//! alone, and its App Store listing is the edition `main`.
//!
//! A template repeats a block once per edition: a line ending in
//! `{{*editions}}` opens it, `{{/*editions}}` closes it, and inside it
//! `{{Edition}}` is the edition's name as a target takes it (`Cn`; nothing
//! for the unnamed one), `{{edition}}` its name (`cn`; `main`), and
//! `{{edition_bundle_id}}` its bundle identifier. Its sections are kept as
//! the edition chose: a capability one edition takes alone is on in that
//! edition's block only, and `<capability>@app` is on in every block when
//! any edition takes it, for what the other editions need of it.

use agent_xcode_core::{Fault, Refusal};

use crate::{CAPABILITIES, fault, recorded_list, sections};

/// The capabilities one edition may take alone, as `<capability>@<edition>`:
/// those whose targets, settings or SDK are an app target's. What one of
/// them writes in the package or `Apps/Shared`, which every edition shares,
/// is written when any edition takes it.
pub const OF_AN_EDITION: [&str; 3] = ["appstore", "auth-cn", "compliance"];

/// The capabilities of the package, which are the whole app's.
pub const WHOLE_APP: [&str; 9] = [
    "store",
    "l10n",
    "api",
    "consent",
    "auth",
    "purchase",
    "telemetry",
    "support",
    "push",
];

/// The longest name an edition may have.
const MAX_EDITION: usize = 16;

/// Swift's keywords an edition, a case of the package's `Edition`, cannot
/// be called without backticks.
pub(crate) const KEYWORDS: [&str; 24] = [
    "as", "case", "catch", "class", "default", "defer", "do", "else", "enum", "false", "for",
    "func", "if", "import", "in", "init", "is", "let", "nil", "return", "self", "switch", "true",
    "var",
];

/// An edition the app chose: its name, and each capability it takes alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edition {
    pub(crate) name: String,
    pub(crate) with: Vec<&'static str>,
}

/// One edition as a template fills it: its placeholders' values, and the
/// capabilities of [`OF_AN_EDITION`] on in it, the whole app's among them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Each {
    pub(crate) values: Vec<(&'static str, String)>,
    pub(crate) with: Vec<&'static str>,
}

impl Each {
    /// Whether `name` is on in this edition, `on` saying it for the app:
    /// `<capability>@app` asks it of the app.
    pub(crate) fn on(&self, name: &str, on: &impl Fn(&str) -> bool) -> bool {
        if let Some(name) = name.strip_suffix("@app") {
            return on(name);
        }
        if OF_AN_EDITION.contains(&name) {
            self.with.contains(&name)
        } else {
            on(name)
        }
    }

    /// Its values as [`crate::fill`] takes them.
    pub(crate) fn filled(&self) -> Vec<(&str, &str)> {
        self.values
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect()
    }
}

/// Each edition of an app called `name` whose first edition's bundle
/// identifier is `bundle_id`, `whole` the capabilities it takes whole: the
/// one unnamed edition when `editions` is empty. The first edition takes
/// `bundle_id`, each other `<bundle_id>.<edition>`.
pub(crate) fn each(bundle_id: &str, whole: &[&'static str], editions: &[Edition]) -> Vec<Each> {
    let whole: Vec<&'static str> = OF_AN_EDITION
        .into_iter()
        .filter(|capability| whole.contains(capability))
        .collect();
    if editions.is_empty() {
        return vec![Each {
            values: vec![
                ("{{Edition}}", String::new()),
                ("{{edition}}", String::from("main")),
                ("{{edition_bundle_id}}", String::from(bundle_id)),
            ],
            with: whole,
        }];
    }
    let mut all = Vec::new();
    for (index, edition) in editions.iter().enumerate() {
        let bundle_id = if index == 0 {
            String::from(bundle_id)
        } else {
            format!("{bundle_id}.{}", edition.name)
        };
        let with: Vec<&'static str> = OF_AN_EDITION
            .into_iter()
            .filter(|capability| whole.contains(capability) || edition.with.contains(capability))
            .collect();
        all.push(Each {
            values: vec![
                ("{{Edition}}", titled(&edition.name)),
                ("{{edition}}", edition.name.clone()),
                ("{{edition_bundle_id}}", bundle_id),
            ],
            with,
        });
    }
    all
}

/// The directory of the edition `name`'s own files.
pub(crate) fn dir(name: &str) -> String {
    format!("Apps/Editions/{name}")
}

/// `name` with its first letter upper-cased: `cn` as a target takes it, `Cn`.
pub(crate) fn titled(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

/// Whether an edition can be called `name`: an ASCII letter, then
/// lowercase letters and digits, at most [`MAX_EDITION`], no Swift keyword.
pub(crate) fn is_edition(name: &str) -> bool {
    name.len() <= MAX_EDITION
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && !KEYWORDS.contains(&name)
}

/// The refusal of an edition's name.
pub(crate) fn bad_name(name: &str) -> Fault {
    fault(
        Refusal::BadEdition,
        format!("`{name}` is no edition's name"),
        "name an edition with a lowercase ASCII letter, then lowercase letters and digits, at most 16, and no Swift keyword, such as `global` or `cn`",
    )
}

/// The editions `list` names, comma-separated (none when it is empty), each
/// taking alone what `alone` gives it as `(capability, edition)`; a fault for
/// each bad name, each named twice, and each of `alone` naming an edition
/// the list lacks or a capability of the package.
pub(crate) fn chosen(
    list: &str,
    alone: &[(&'static str, &str)],
    faults: &mut Vec<Fault>,
) -> Vec<Edition> {
    let mut editions: Vec<Edition> = Vec::new();
    for name in list
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        if !is_edition(name) {
            faults.push(bad_name(name));
        } else if editions.iter().any(|edition| edition.name == name) {
            faults.push(fault(
                Refusal::BadEdition,
                format!("--editions names `{name}` twice"),
                "name each edition once",
            ));
        } else {
            editions.push(Edition {
                name: String::from(name),
                with: Vec::new(),
            });
        }
    }
    for (capability, name) in alone {
        if !OF_AN_EDITION.contains(capability) {
            faults.push(fault(
                Refusal::BadEdition,
                format!("--with names `{capability}@{name}`, but `{capability}` is the package's, which every edition shares"),
                &format!("give `{capability}` to the whole app, without `@{name}`; one edition takes alone only {}", quoted(&OF_AN_EDITION)),
            ));
            continue;
        }
        match editions.iter_mut().find(|edition| edition.name == *name) {
            Some(edition) => {
                if !edition.with.contains(capability) {
                    edition.with.push(capability);
                }
            }
            None => faults.push(fault(
                Refusal::BadEdition,
                format!("--with names `{capability}@{name}`, but --editions names no `{name}`"),
                "name the edition in --editions too, such as `--editions global,cn`",
            )),
        }
    }
    editions
}

/// `list`, `--with`'s capabilities comma-separated, split into those of the
/// whole app and those of one edition, `(capability, edition)`, the latter
/// each a capability there is (a fault for one there is not; an empty name
/// is no choice, and the whole app's are checked by their caller).
pub(crate) fn split<'a>(
    list: &'a str,
    faults: &mut Vec<Fault>,
) -> (Vec<&'a str>, Vec<(&'static str, &'a str)>) {
    let (mut whole, mut alone) = (Vec::new(), Vec::new());
    for item in list
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
    {
        let Some((name, edition)) = item.split_once('@') else {
            whole.push(item);
            continue;
        };
        match CAPABILITIES.iter().find(|capability| **capability == name) {
            Some(capability) => alone.push((*capability, edition)),
            None => faults.push(crate::unknown_capability(name)),
        }
    }
    (whole, alone)
}

/// The editions a record lists on its line `editions = [...]`, each taking
/// alone what its line `with = [...]` gives it as `<capability>@<edition>`.
pub(crate) fn recorded(record: &str) -> Vec<Edition> {
    let with = recorded_list(record, "with");
    recorded_list(record, "editions")
        .into_iter()
        .map(|name| Edition {
            name: String::from(name),
            with: OF_AN_EDITION
                .into_iter()
                .filter(|capability| with.contains(&format!("{capability}@{name}").as_str()))
                .collect(),
        })
        .collect()
}

/// Each edition's capabilities taken alone, as the record's `with` lists
/// them after the whole app's: `"appstore@cn"`.
pub(crate) fn alone_toml(editions: &[Edition]) -> Vec<String> {
    let mut listed = Vec::new();
    for edition in editions {
        for capability in &edition.with {
            listed.push(format!("{capability}@{}", edition.name));
        }
    }
    listed
}

/// The editions as the record's list: `"global", "cn"`.
pub(crate) fn editions_toml(editions: &[Edition]) -> String {
    crate::toml_list(editions.iter().map(|edition| edition.name.as_str()))
}

/// The package's `Edition` cases: a line `    case <edition>` each.
pub(crate) fn cases(editions: &[Edition]) -> String {
    editions
        .iter()
        .map(|edition| format!("    case {}\n", edition.name))
        .collect()
}

/// `names` as the manual and a fix write them: `` `appstore` ``,
/// comma-separated.
pub fn quoted(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    quoted.join(", ")
}

/// `template` with each block `{{*editions}}`…`{{/editions}}` repeated once
/// per edition of `each`, filled with its values, its sections kept as the
/// edition chose and `on` says for the app.
pub(crate) fn repeated(template: &str, each: &[Each], on: &impl Fn(&str) -> bool) -> String {
    let mut written = String::new();
    let mut block = String::new();
    let mut inside = false;
    for line in template.split_inclusive('\n') {
        let marker = line.trim_end();
        if marker.ends_with("{{*editions}}") {
            inside = true;
            block.clear();
        } else if marker.ends_with("{{/*editions}}") {
            inside = false;
            for edition in each {
                let filled = crate::fill(&block, &edition.filled());
                written.push_str(&sections(&filled, &|name| edition.on(name, on)));
            }
        } else if inside {
            block.push_str(line);
        } else {
            written.push_str(line);
        }
    }
    written
}
