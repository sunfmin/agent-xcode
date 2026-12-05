//! The consent `--with consent` writes: the package's `Consent`, the one
//! gate between the app and whatever leaves the device, the consent screen
//! and the privacy settings, and the terms each edition's users agree to.
//! Its screens are SwiftUI and its words keys of the catalog `l10n` seeds.

use agent_xcode_core::{Fault, Finding, Refusal};

use crate::fault;

/// What `add consent` leaves to be done by hand, since it writes only files
/// the app lacks: the finding, and its fix.
const BY_HAND: [(&str, &str); 2] = [
    (
        "Apps/Shared/Localizable.xcstrings has none of the consent screen's keys yet, so the app does not build",
        "add the keys `agree`, `consentAI`, `consentBody`, `consentTitle`, `decline`, `privacy`, `privacyPolicy`, `terms` and `withdraw`, each translated into every language of the catalog, as `agent-xcode new --with l10n,consent` writes them",
    ),
    (
        "no app's entry asks for consent yet, and what the app sends off the device does not go through `Consent`",
        "give each entry `@State private var consent = Consent(terms: appTerms)` and show `ConsentScreen(consent:)` while `consent.state == .undecided`; reach `PrivacySettings` from a screen on iOS and from a `Settings` scene on macOS; start each module that reports through `consent.whenAllowed` and send through `consent.uplink`; then compare with what `agent-xcode new --with l10n,consent` writes (`agent-xcode help privacy`)",
    ),
];

/// What `consent` needs of the app `with` its capabilities and `native`
/// or not, as `given` names where they came from: `l10n`, whose catalog
/// holds its words, and SwiftUI, which its screens are written in; a fault
/// for each it lacks. Nothing without `consent`.
pub(crate) fn needs(with: &[&str], native: bool, given: &str) -> Vec<Fault> {
    let mut faults = Vec::new();
    if !with.contains(&"consent") {
        return faults;
    }
    if !with.contains(&"l10n") {
        faults.push(fault(
            Refusal::BadConsent,
            format!("{given} has `consent` but no `l10n`: the consent screen's words are keys of the String Catalog"),
            "add `l10n` to --with (`--with l10n,consent`), or `agent-xcode add l10n` first",
        ));
    }
    if native {
        faults.push(fault(
            Refusal::BadConsent,
            format!("{given} has `consent` with the native UI: the consent screen and the privacy settings are SwiftUI"),
            "make the app `--ui swiftui` to take `consent`, or write its consent screen in UIKit or AppKit by hand on the package's `Consent` (`agent-xcode help privacy`)",
        ));
    }
    faults
}

/// What `add consent` leaves to be done by hand, each with its fix.
pub(crate) fn by_hand() -> Vec<Finding> {
    BY_HAND
        .iter()
        .map(|(finding, fix)| Finding {
            finding: String::from(*finding),
            fix: String::from(*fix),
        })
        .collect()
}

#[cfg(test)]
mod tests;
