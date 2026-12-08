//! The consent `--with consent` writes: the package's `Consent`, the one
//! gate between the app and whatever leaves the device, the consent screen
//! and the privacy settings, and the terms each edition's users agree to.
//! Its screens are SwiftUI and its words keys of the catalog `l10n` seeds.

use agent_xcode_core::Refusal;

use crate::capability::SwiftuiScreens;

/// What `consent` is to the check of what its screens need, and what
/// `add consent` leaves to be done by hand.
pub(crate) const SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "consent",
    refusal: Refusal::BadConsent,
    screens: "the consent screen and the privacy settings",
    model: "Consent",
    topic: "privacy",
    by_hand: &[(
        "no app's entry asks for consent yet, and what the app sends off the device does not go through `Consent`",
        "give each entry `@State private var consent = Consent(terms: appTerms)` and show `ConsentScreen(consent:)` while `consent.state == .undecided`; reach `PrivacySettings` from a screen on iOS and from a `Settings` scene on macOS; start each module that reports through `consent.whenAllowed` and send through `consent.uplink`; then compare with what `agent-xcode new --with l10n,consent` writes (`agent-xcode help privacy`)",
    )],
};

#[cfg(test)]
mod tests;
