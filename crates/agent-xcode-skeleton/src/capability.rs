//! What the app's capabilities are, each by the name `new --with` and `add`
//! take: which there are, whose each may be, what it needs of the app, what
//! it declares in the app's record and what `add` leaves of it by hand. A
//! capability's own words for these are its module's; which capability has
//! which is asked only here, so `new` and `add` hold it to the same.

use agent_xcode_core::{Fault, Finding, Refusal};

use crate::{api, auth, compliance, consent, fault, l10n, purchase, push, support, telemetry};

/// Each capability `new --with` and `add` take, as they name it.
pub(crate) const CAPABILITIES: [&str; 12] = [
    "store",
    "l10n",
    "api",
    "appstore",
    "consent",
    "auth",
    "auth-cn",
    "purchase",
    "telemetry",
    "support",
    "push",
    "compliance",
];

/// The capabilities one edition may take alone, as `<capability>@<edition>`:
/// those whose targets, settings or SDK are an app target's. What one of
/// them writes in the package or `Apps/Shared`, which every edition shares,
/// is written when any edition takes it.
pub const OF_AN_EDITION: [&str; 3] = ["appstore", "auth-cn", "compliance"];

/// The capabilities of the package, which are the whole app's: every one no
/// edition may take alone.
pub fn whole_app() -> Vec<&'static str> {
    CAPABILITIES
        .into_iter()
        .filter(|capability| !OF_AN_EDITION.contains(capability))
        .collect()
}

/// [`CAPABILITIES`] as the manual and a fix write them: `` `store` ``,
/// comma-separated.
pub fn listed() -> String {
    quoted(&CAPABILITIES)
}

/// `names` as the manual and a fix write them: `` `appstore` ``,
/// comma-separated.
pub fn quoted(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    quoted.join(", ")
}

/// The capability called `name`; a fault when there is none.
pub(crate) fn named(name: &str, faults: &mut Vec<Fault>) -> Option<&'static str> {
    let found = CAPABILITIES
        .into_iter()
        .find(|capability| *capability == name);
    if found.is_none() {
        faults.push(fault(
            Refusal::UnknownCapability,
            format!("`{name}` is no capability"),
            &format!("choose from {}", listed()),
        ));
    }
    found
}

/// Each capability of `names` in [`CAPABILITIES`]' order; a fault for each
/// that is none. An empty name is no choice.
pub(crate) fn chosen(names: &[&str], faults: &mut Vec<Fault>) -> Vec<&'static str> {
    let mut chosen: Vec<&'static str> = Vec::new();
    for name in names {
        if !name.is_empty() {
            chosen.extend(named(name, faults));
        }
    }
    CAPABILITIES
        .into_iter()
        .filter(|capability| chosen.contains(capability))
        .collect()
}

/// A fault for what `capability` needs and the app lacks, `has` saying which
/// capabilities the whole app has, `native` whether its UI is, and `given`
/// naming where its choices came from (`--with`, or the app's record).
pub(crate) fn needs(
    capability: &str,
    has: &impl Fn(&str) -> bool,
    native: bool,
    given: &str,
) -> Vec<Fault> {
    match capability {
        "consent" => consent::SCREENS.needs(has("l10n"), native, given),
        "auth" => auth::SCREENS.needs(has("l10n"), native, given),
        "auth-cn" => auth::china_needs(has("auth"), given),
        "purchase" => purchase::needs(has("auth"), given),
        "telemetry" => telemetry::needs(has("consent"), given),
        "support" => support::needs(has("auth"), given),
        "push" => push::needs(has("consent"), has("auth"), given),
        "compliance" => compliance::needs(has("telemetry"), given),
        _ => Vec::new(),
    }
}

/// What `capability` adds to the end of the app's record: each third-party
/// package it fetches, declared; nothing when it fetches none.
pub(crate) fn dependencies(capability: &str) -> &'static str {
    match capability {
        "auth" => auth::DEPENDENCY,
        "auth-cn" => auth::CHINA_DEPENDENCY,
        _ => "",
    }
}

/// What `add` leaves of `capability` to be done by hand in the files the app
/// called `name` has, which it never writes, `ios` saying whether the app is
/// for iOS: each finding, and its fix.
pub(crate) fn by_hand(capability: &str, name: &str, ios: bool) -> Vec<Finding> {
    match capability {
        "l10n" => findings(&l10n::BY_HAND),
        "api" => api::by_hand(name),
        "appstore" if ios => findings(&APPSTORE_BY_HAND),
        "consent" => consent::SCREENS.by_hand(),
        "auth" => auth::SCREENS.by_hand(),
        "auth-cn" => auth::CHINA_SCREENS.by_hand(),
        "purchase" => purchase::SCREENS.by_hand(),
        "telemetry" => findings(&telemetry::BY_HAND),
        "support" => support::SCREENS.by_hand(),
        "push" => findings(&push::BY_HAND),
        "compliance" => compliance::SCREENS.by_hand(),
        _ => Vec::new(),
    }
}

/// What `add appstore` leaves to be done by hand in an app for iOS, whose
/// screenshots it takes: the finding, and its fix.
const APPSTORE_BY_HAND: [(&str, &str); 1] = [(
    "project.yml has no screenshot test yet: Tests/Screenshots/iOS is in no target, and no scheme runs it",
    "in project.yml, add the target `<Name>Screenshots` (`type: bundle.ui-testing`, `platform: iOS`, `sources: [Tests/Screenshots/iOS]`, depending on the iOS app) and the scheme `<Name>Screenshots` testing it, as `agent-xcode new --with appstore` writes them",
)];

/// A capability whose screens are SwiftUI and whose words are keys of the
/// String Catalog `l10n` seeds: what the check of what it needs names.
pub(crate) struct SwiftuiScreens {
    /// The capability, as `--with` names it.
    pub(crate) capability: &'static str,
    /// Its refusal when the app lacks what it needs.
    pub(crate) refusal: Refusal,
    /// Its screens, as a refusal names them.
    pub(crate) screens: &'static str,
    /// The package's type a native app writes its own screens on.
    pub(crate) model: &'static str,
    /// The help topic that says how.
    pub(crate) topic: &'static str,
    /// What `add` leaves to be done by hand in the app's own files beyond
    /// its keys in the catalog: each finding, and its fix.
    pub(crate) by_hand: &'static [(&'static str, &'static str)],
}

impl SwiftuiScreens {
    /// What the capability needs of an app with `l10n` or not and `native`
    /// or not, as `given` names where they came from: `l10n`, whose
    /// catalog holds its words, and SwiftUI, which its screens are written
    /// in; a fault for each it lacks.
    pub(crate) fn needs(&self, l10n: bool, native: bool, given: &str) -> Vec<Fault> {
        let Self {
            capability,
            refusal,
            screens,
            model,
            topic,
            ..
        } = self;
        let mut faults = Vec::new();
        if !l10n {
            faults.push(fault(
                *refusal,
                format!("{given} has `{capability}` but no `l10n`: the words of {screens} are keys of the String Catalog"),
                &format!("add `l10n` to --with (`--with l10n,{capability}`), or `agent-xcode add l10n` first"),
            ));
        }
        if native {
            faults.push(fault(
                *refusal,
                format!("{given} has `{capability}` with the native UI: {screens} are SwiftUI"),
                &format!("make the app `--ui swiftui` to take `{capability}`, or write {screens} in UIKit or AppKit by hand on the package's `{model}` (`agent-xcode help {topic}`)"),
            ));
        }
        faults
    }

    /// What `add` leaves to be done by hand, since it writes only files the
    /// app lacks: the capability's keys in the catalog, then its own.
    pub(crate) fn by_hand(&self) -> Vec<Finding> {
        let Self {
            capability,
            screens,
            by_hand,
            ..
        } = self;
        let keys: Vec<String> = l10n::keys_of(capability)
            .iter()
            .map(|key| format!("`{key}`"))
            .collect();
        let none = String::new();
        let (last, rest) = keys.split_last().unwrap_or((&none, &[]));
        let mut left = vec![Finding {
            finding: format!(
                "Apps/Shared/Localizable.xcstrings has none of the keys of {screens} yet, so the app does not build"
            ),
            fix: format!(
                "add the keys {} and {last}, each translated into every language of the catalog, as `agent-xcode new --with l10n,{capability}` writes them",
                rest.join(", ")
            ),
        }];
        left.extend(findings(by_hand));
        left
    }
}

/// Each finding of `by_hand` and its fix, as `add` answers them.
fn findings(by_hand: &[(&str, &str)]) -> Vec<Finding> {
    by_hand
        .iter()
        .map(|(finding, fix)| Finding {
            finding: String::from(*finding),
            fix: String::from(*fix),
        })
        .collect()
}
