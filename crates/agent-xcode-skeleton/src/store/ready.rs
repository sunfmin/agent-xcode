//! Whether App Store Connect holds each material App Review needs of an
//! edition: every listing field of every language, the screenshots of each
//! display, the review details, the age rating, the storefronts its file
//! says, and a version to hold them. Each one not ready is a finding with its fix, a person's step
//! named as such.

use agent_xcode_core::{Fault, Finding, Material};

use super::{
    DIR, Display, EDITABLE, EDITION_FILE, FIELDS, Field, Held, HeldVersion, Level, Listing,
    editable,
    review::{self, Review},
    single,
    storefronts::{self, Difference},
};

/// A material judged: where it is and whether it is ready, and, when not,
/// its finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    pub material: Material,
    pub finding: Option<Finding>,
}

/// The materials of `judged`, and the findings of those not ready.
pub fn split(judged: Vec<Judged>) -> (Vec<Material>, Vec<Finding>) {
    let mut materials = Vec::new();
    let mut findings = Vec::new();
    for one in judged {
        materials.push(one.material);
        findings.extend(one.finding);
    }
    (materials, findings)
}

/// Where a material is: its edition, its platform (none for the app
/// info's) and its language (none for what every language shares).
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    pub edition: &'a str,
    pub platform: Option<&'a str>,
    pub locale: Option<&'a str>,
}

impl Place<'_> {
    fn judged(self, material: String, lack: Option<(String, String)>) -> Judged {
        Judged {
            material: Material {
                edition: String::from(self.edition),
                platform: self.platform.map(String::from),
                locale: self.locale.map(String::from),
                material,
                ready: lack.is_none(),
            },
            finding: lack.map(|(finding, fix)| Finding { finding, fix }),
        }
    }

    /// Where it is, as a finding says it: `main's en-US listing on IOS`.
    fn said(self, what: &str) -> String {
        let locale = self.locale.map(|l| format!(" {l}")).unwrap_or_default();
        let platform = self
            .platform
            .map(|p| format!(" on {p}"))
            .unwrap_or_default();
        format!("{}'s{locale} {what}{platform}", self.edition)
    }
}

/// What makes App Store Connect hold what the app's `store/` says.
const PUSH: &str = "run `agent-xcode store push`";

/// The fields App Review takes a listing without.
const OPTIONAL: [Field; 1] = [Field::SUBTITLE];

/// Each field of `level` of `listing`, its language, at `place`, App
/// Store Connect holding `there` of that language: ready when it holds it
/// as the file says, or, where the file gives none, holds it at all (an
/// optional field held or not).
pub fn listing(place: Place, level: Level, listing: &Listing, there: Option<&Held>) -> Vec<Judged> {
    let file = format!("{DIR}/{}/{}.toml", place.edition, listing.locale);
    FIELDS
        .iter()
        .filter_map(|field| {
            if field.level != level {
                return None;
            }
            let given = listing
                .values
                .iter()
                .find(|(f, _)| f == field)
                .map(|(_, value)| value.as_str());
            let held = there
                .and_then(|h| h.values.iter().find(|(f, _)| f == field))
                .and_then(|(_, value)| value.as_deref())
                .filter(|value| !value.is_empty());
            let said = place.said(&format!("`{}`", field.key));
            let lack = match (given, held) {
                (Some(given), Some(held)) if given != held => Some((
                    format!("App Store Connect holds {said} other than {file} gives it"),
                    String::from(PUSH),
                )),
                (Some(_), None) => Some((
                    format!("App Store Connect holds no {said}"),
                    String::from(PUSH),
                )),
                (None, None) if !OPTIONAL.contains(field) => Some((
                    format!("App Store Connect holds no {said}, and {file} gives none"),
                    format!("give `{}` in {file}, then {PUSH}", field.key),
                )),
                _ => None,
            };
            Some(place.judged(String::from(field.key), lack))
        })
        .collect()
}

/// The screenshots of a language on `display`, at `place`, of which App
/// Store Connect holds `held`: ready when it holds one or more.
pub fn screenshots(place: Place, display: Display, held: usize) -> Judged {
    let material = format!("screenshots {}", display.connect());
    let lack = (held == 0).then(|| {
        let fix = match display {
            Display::Desktop => format!(
                "put the Mac's screenshots under .build/store/shots/{}/APP_DESKTOP/, then {PUSH}",
                place.locale.unwrap_or_default()
            ),
            _ => format!("run `agent-xcode store shots`, then {PUSH}"),
        };
        (
            format!("App Store Connect holds no {}", place.said(&material)),
            fix,
        )
    });
    place.judged(material, lack)
}

/// The review details at `place`, as `review` gives them and App Store
/// Connect holds them (`review::lacking`).
pub fn details(place: Place, review: Option<&Review>, held: Option<&review::Held>) -> Judged {
    let lacking = review::lacking(review, held);
    let lack = (!lacking.is_empty()).then(|| {
        (
            format!("{}: {}", place.said("review details"), lacking.join("; ")),
            format!(
                "give the contact and the notes in {DIR}/{}/{} (`agent-xcode store --help`), and the review account's variables when a reviewer signs in, then {PUSH}",
                place.edition,
                review::FILE
            ),
        )
    });
    place.judged(String::from("review details"), lack)
}

/// The age rating of `place`'s app info: ready when declared.
pub fn age_rating(place: Place, declared: bool) -> Judged {
    let lack = (!declared).then(|| {
        (
            format!("{} is not declared", place.said("age rating")),
            String::from(
                "a person answers the age rating questionnaire in App Store Connect (App Information, Age Rating): agent-xcode never answers it",
            ),
        )
    });
    place.judged(String::from("age rating"), lack)
}

/// The storefronts of `place`'s edition, `difference` how App Store
/// Connect's differ from what its file says, none when it holds none yet:
/// ready when they do not.
pub fn storefronts(place: Place, difference: Option<&Difference>) -> Judged {
    let edition = place.edition;
    let lack = match difference {
        None => Some((
            format!("App Store Connect holds no storefronts of {edition}"),
            String::from(PUSH),
        )),
        Some(Difference { change, later, .. }) => {
            let change = change.as_ref().map(|change| {
                (
                    format!(
                        "App Store Connect's storefronts of {edition} are {}, and {DIR}/{edition}/{EDITION_FILE} says {}",
                        change.was.as_deref().unwrap_or_default(),
                        change.now
                    ),
                    String::from(PUSH),
                )
            });
            let later = later.clone().map(|later| (later.finding, later.fix));
            match (change, later) {
                (Some((change, push)), Some((later, person))) => Some((
                    format!("{change}; {later}"),
                    format!("{push}, then {person}"),
                )),
                (change, later) => change.or(later),
            }
        }
    };
    place.judged(String::from(storefronts::ONLY), lack)
}

/// A version at `place` to hold the materials, of `versions`: ready, and
/// the version, when one is in a state App Store Connect takes changes of.
pub fn version<'a>(place: Place, versions: &'a [HeldVersion]) -> (Judged, Option<&'a HeldVersion>) {
    let picked = editable(versions);
    let lack = picked.is_none().then(|| {
        let newest = versions
            .first()
            .map(|v| format!(" (its newest, {}, is {})", v.version, v.state))
            .unwrap_or_default();
        (
            format!(
                "{} has no version on {} in {}{newest}, so its version's materials were not read",
                place.edition,
                place.platform.unwrap_or_default(),
                EDITABLE.join(" or ")
            ),
            String::from(
                "a person makes the next version in App Store Connect (+ Version), then run `agent-xcode store status` again",
            ),
        )
    });
    (place.judged(String::from("version"), lack), picked)
}

/// The questions of the age rating, as App Store Connect's API names them:
/// declared when none is unanswered.
const QUESTIONS: [&str; 14] = [
    "alcoholTobaccoOrDrugUseOrReferences",
    "contests",
    "gambling",
    "gamblingSimulated",
    "horrorOrFearThemes",
    "matureOrSuggestiveThemes",
    "medicalOrTreatmentInformation",
    "profanityOrCrudeHumor",
    "sexualContentGraphicAndNudity",
    "sexualContentOrNudity",
    "unrestrictedWebAccess",
    "violenceCartoonOrFantasy",
    "violenceRealistic",
    "violenceRealisticProlongedGraphicOrSadistic",
];

/// The path reading the age rating declaration of the app info `info`.
pub fn age_rating_path(info: &str) -> String {
    format!("/v1/appInfos/{info}/ageRatingDeclaration")
}

/// Whether the declaration `answer` holds answers every question; not when
/// App Store Connect holds none.
pub fn declared(answer: &str) -> Result<bool, Fault> {
    let declaration = single(answer, "reading the age rating")?;
    Ok(declaration.is_some_and(|declaration| {
        QUESTIONS
            .iter()
            .all(|question| !declaration["attributes"][*question].is_null())
    }))
}

#[cfg(test)]
mod tests;
