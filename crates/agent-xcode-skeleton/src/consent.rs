//! The consent `--with consent` writes: the package's `Consent`, the one
//! gate between the app and whatever leaves the device, the consent screen
//! and the privacy settings, and the terms each edition's users agree to.
//! Its screens are SwiftUI and its words keys of the catalog `l10n` seeds.

use agent_xcode_core::{Fault, Finding, Refusal};

use crate::{SwiftuiScreens, by_hand_findings};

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

/// What `consent` is to the check of what its screens need.
const SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "consent",
    refusal: Refusal::BadConsent,
    screens: "the consent screen and the privacy settings",
    model: "Consent",
    topic: "privacy",
};

/// What `consent` needs of an app with `l10n` or not and `native` or not:
/// `l10n` and SwiftUI, a fault for each it lacks.
pub(crate) fn needs(l10n: bool, native: bool, given: &str) -> Vec<Fault> {
    SCREENS.needs(l10n, native, given)
}

/// What `add consent` leaves to be done by hand, each with its fix.
pub(crate) fn by_hand() -> Vec<Finding> {
    by_hand_findings(&BY_HAND)
}

#[cfg(test)]
mod tests;
