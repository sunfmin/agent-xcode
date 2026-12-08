//! The storefronts an edition is offered in, as its `edition.toml` says
//! them: these alone, or every one but these, those Apple adds later
//! included. How they differ from the app's availability App Store Connect
//! keeps (`appAvailabilities`, a `territoryAvailabilities` of it per
//! storefront), and the requests that make it hold them.

use agent_xcode_core::{Change, Fault, Finding, Refusal};
use serde_json::Value;

use super::{DIR, EDITION_FILE, bad, id, list, single};
use crate::connect::{API, data, linked, object, parsed};

/// The keys of `edition.toml` saying them, of which it gives at most one.
pub(super) const ONLY: &str = "storefronts";
pub(super) const EXCEPT: &str = "storefronts_except";

/// The storefronts an edition is offered in, by App Store Connect's
/// territory ids (`CHN`), sorted, each once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Storefronts {
    /// These alone, none that Apple adds later.
    Only(Vec<String>),
    /// Every one but these, those Apple adds later included.
    Except(Vec<String>),
}

impl Storefronts {
    /// What `table`, the `edition.toml` at `path`, says, none when it says
    /// nothing of them.
    pub(super) fn read(path: &str, table: &toml::Table) -> Result<Option<Storefronts>, Fault> {
        match (table.get(ONLY), table.get(EXCEPT)) {
            (None, None) => Ok(None),
            (Some(_), Some(_)) => Err(bad(format!(
                "{path} gives both `{ONLY}` and `{EXCEPT}`: give the storefronts the edition is offered in alone, or those it is not offered in"
            ))),
            (Some(only), None) => match territories(only) {
                Some(named) if !named.is_empty() => Ok(Some(Storefronts::Only(named))),
                _ => Err(malformed(path, ONLY, ", at least one")),
            },
            (None, Some(except)) => match territories(except) {
                Some(named) => Ok(Some(Storefronts::Except(named))),
                None => Err(malformed(path, EXCEPT, "")),
            },
        }
    }

    /// Those of `rows` that are available, in the shorter form.
    fn held(rows: &[Row]) -> Storefronts {
        let named = |available: bool| {
            let mut named = Vec::new();
            for row in rows {
                if row.available == available {
                    named.push(row.territory.clone());
                }
            }
            named.sort();
            named
        };
        let (offered, left_out) = (named(true), named(false));
        if offered.len() > left_out.len() {
            Storefronts::Except(left_out)
        } else {
            Storefronts::Only(offered)
        }
    }

    fn named(&self) -> &[String] {
        match self {
            Storefronts::Only(named) | Storefronts::Except(named) => named,
        }
    }

    /// Whether the edition is offered in `territory`.
    fn offers(&self, territory: &str) -> bool {
        self.named().iter().any(|named| named == territory) != self.later()
    }

    /// Whether it is offered in the storefronts Apple adds later.
    fn later(&self) -> bool {
        matches!(self, Storefronts::Except(_))
    }

    /// As an answer says them.
    fn said(&self) -> String {
        match self {
            Storefronts::Only(named) if named.is_empty() => String::from("no storefront"),
            Storefronts::Only(named) => named.join(", "),
            Storefronts::Except(named) if named.is_empty() => String::from("every storefront"),
            Storefronts::Except(named) => format!("every storefront but {}", named.join(", ")),
        }
    }

    /// Nothing, or the refusal that `edition`'s file names a storefront that
    /// is none of `listed`, App Store Connect's: a misspelt one of `Except`
    /// would offer the edition where it must not be.
    fn known<'a>(
        &self,
        edition: &str,
        listed: impl Iterator<Item = &'a str> + Clone,
    ) -> Result<(), Fault> {
        let mut unknown = Vec::new();
        for named in self.named() {
            if !listed.clone().any(|territory| territory == named) {
                unknown.push(named.as_str());
            }
        }
        if unknown.is_empty() {
            return Ok(());
        }
        Err(bad(format!(
            "{} names {}, which App Store Connect lists no storefront by",
            file(edition),
            unknown.join(", ")
        )))
    }
}

/// `value` as territory ids, sorted, each once; none when it is no array of
/// them, each three capital letters.
fn territories(value: &toml::Value) -> Option<Vec<String>> {
    let mut named = Vec::new();
    for each in value.as_array()? {
        let territory = each
            .as_str()
            .filter(|t| t.len() == 3 && t.bytes().all(|b| b.is_ascii_uppercase()))?;
        named.push(String::from(territory));
    }
    named.sort();
    named.dedup();
    Some(named)
}

fn malformed(path: &str, key: &str, least: &str) -> Fault {
    bad(format!(
        "{path}'s `{key}` is no list of storefronts: give App Store Connect's territory ids{least}, three capital letters each, such as [\"CHN\"] for China mainland"
    ))
}

/// The `edition.toml` of `edition`.
fn file(edition: &str) -> String {
    format!("{DIR}/{edition}/{EDITION_FILE}")
}

/// An app's availability as App Store Connect holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    later: bool,
    rows: Vec<Row>,
}

/// A storefront of an availability: its `territoryAvailabilities`' id, its
/// territory, and whether the app is offered there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    id: String,
    territory: String,
    available: bool,
}

/// The path reading the availability of the app `app`.
pub fn path(app: &str) -> String {
    format!("/v1/apps/{app}/appAvailabilityV2")
}

/// The path listing every storefront there is.
pub const TERRITORIES: &str = "/v1/territories?limit=200";

/// The path listing the storefronts of the availability `answer` holds,
/// none when the app's is not set yet (App Store Connect answers 404).
pub fn rows_path(answer: &str) -> Result<Option<String>, Fault> {
    let held = single(answer, "reading the app's availability")?;
    Ok(held.map(|held| {
        format!(
            "/v2/appAvailabilities/{}/territoryAvailabilities?include=territory&limit=200",
            id(&held)
        )
    }))
}

/// The path of the page after `answer`'s, none when it is the last. A link
/// elsewhere than the API is kept whole, so that asking for it fails rather
/// than end the list short.
pub fn next(answer: &str) -> Result<Option<String>, Fault> {
    let page = parsed(Refusal::StoreFailed, answer, "reading the storefronts")?;
    let next = page["links"]["next"].as_str();
    Ok(next.map(|url| String::from(url.strip_prefix(API).unwrap_or(url))))
}

/// The availability `answer` holds, `pages` each page of its storefronts.
pub fn held(answer: &str, pages: &[String]) -> Result<Held, Fault> {
    let availability = single(answer, "reading the app's availability")?.unwrap_or_default();
    let mut rows = Vec::new();
    for page in pages {
        for row in &list(page, "reading the app's storefronts")? {
            rows.push(Row {
                id: id(row),
                territory: id(&row["relationships"]["territory"]["data"]),
                available: row["attributes"]["available"] == true,
            });
        }
    }
    Ok(Held {
        later: availability["attributes"]["availableInNewTerritories"] == true,
        rows,
    })
}

/// How App Store Connect's availability differs from what an edition's file
/// says: the change of the storefronts there are and the requests, each its
/// method, path and body, that make it; and what no request changes, the
/// storefronts Apple adds later, a person's step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    pub change: Option<Change>,
    pub requests: Vec<(&'static str, String, String)>,
    pub later: Option<Finding>,
}

/// How `held` differs from the storefronts `wanted` of `edition`. App Store
/// Connect's API changes a storefront at a time, and has no request that
/// changes `availableInNewTerritories` once the availability is set.
pub fn differs(edition: &str, wanted: &Storefronts, held: &Held) -> Result<Difference, Fault> {
    wanted.known(edition, held.rows.iter().map(|row| row.territory.as_str()))?;
    const KIND: &str = "territoryAvailabilities";
    let mut requests = Vec::new();
    for row in &held.rows {
        let available = wanted.offers(&row.territory);
        if available != row.available {
            let attributes = object([("available", Value::from(available))]);
            requests.push((
                "PATCH",
                format!("/v1/{KIND}/{}", row.id),
                data(KIND, Some(&row.id), attributes, None),
            ));
        }
    }
    let was = Storefronts::held(&held.rows).said();
    let later = (held.later != wanted.later()).then(|| {
        let (is, not) = if held.later { ("", "not ") } else { ("not ", "") };
        Finding {
            finding: format!(
                "App Store Connect is {is}to offer {edition} in the storefronts Apple adds later, and {} says otherwise",
                file(edition)
            ),
            fix: format!(
                "a person sets the app {not}to be made available in new countries or regions, in App Store Connect (Pricing and Availability, App Availability): its API has no request that changes it once the availability is set"
            ),
        }
    });
    Ok(Difference {
        change: (!requests.is_empty()).then(|| change(edition, Some(was), wanted)),
        requests,
        later,
    })
}

/// The difference of an availability not set yet for the app `app` from the
/// storefronts `wanted` of `edition`: one request sets it, naming every
/// storefront there is, which `pages` list.
pub fn unset(
    edition: &str,
    wanted: &Storefronts,
    app: &str,
    pages: &[String],
) -> Result<Difference, Fault> {
    let mut listed = Vec::new();
    for page in pages {
        listed.extend(list(page, "reading the storefronts")?.iter().map(id));
    }
    wanted.known(edition, listed.iter().map(String::as_str))?;
    let mut links = Vec::new();
    let mut included = Vec::new();
    for territory in &listed {
        // A resource made in the same request is named by a local id.
        let local = format!("${{{territory}}}");
        let mut row = linked("territoryAvailabilities", &local)["data"].take();
        links.push(row.clone());
        row["attributes"] = object([("available", Value::from(wanted.offers(territory)))]);
        row["relationships"] = object([("territory", linked("territories", territory))]);
        included.push(row);
    }
    let body = object([
        (
            "data",
            object([
                ("type", Value::from("appAvailabilities")),
                (
                    "attributes",
                    object([("availableInNewTerritories", Value::from(wanted.later()))]),
                ),
                (
                    "relationships",
                    object([
                        ("app", linked("apps", app)),
                        (
                            "territoryAvailabilities",
                            object([("data", Value::from(links))]),
                        ),
                    ]),
                ),
            ]),
        ),
        ("included", Value::from(included)),
    ]);
    Ok(Difference {
        change: Some(change(edition, None, wanted)),
        requests: vec![(
            "POST",
            String::from("/v2/appAvailabilities"),
            body.to_string(),
        )],
        later: None,
    })
}

fn change(edition: &str, was: Option<String>, wanted: &Storefronts) -> Change {
    Change {
        edition: String::from(edition),
        platform: None,
        locale: None,
        field: String::from(ONLY),
        was,
        now: wanted.said(),
    }
}
