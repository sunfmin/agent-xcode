//! The support `--with support` writes, on `auth`: the package's
//! `SupportServer`, the backend's support commands sent through `AuthClient`
//! with the signed-in user's access token, the `FeedbackForm`, which sends
//! an attachment only when the user ticked it, and the `Inbox`, the
//! operators' replies and the system's messages with their unread count; the
//! feedback and inbox screens the account reaches, and each edition's
//! `AppSupport.swift`, its extra way to reach support (the China edition's
//! WeChat customer service). Its screens are SwiftUI and its words keys of
//! the catalog `l10n` seeds.

use agent_xcode_core::{Fault, Refusal};

use crate::capability::SwiftuiScreens;

/// What `support` needs of the app, `given` naming where its choices came
/// from (`--with`, or the app's record): `auth`, whose signed-in user each
/// feedback comes from and each message is for, and whose client sends them.
pub(crate) fn needs(auth: bool, given: &str) -> Vec<Fault> {
    if auth {
        return Vec::new();
    }
    vec![crate::fault(
        Refusal::BadSupport,
        format!(
            "{given} has `support` but no `auth`: each feedback comes from the signed-in user, and the inbox holds their messages, both sent through its client"
        ),
        "add `auth` to --with (`--with l10n,auth,support`), or `agent-xcode add auth` first",
    )]
}

/// What `support` is to `add`: its screens' keys in the catalog, and what it
/// leaves to be done by hand in the app's own files.
pub(crate) const SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "support",
    refusal: Refusal::BadSupport,
    screens: "the feedback form and the inbox",
    model: "FeedbackForm` and `Inbox",
    topic: "support",
    by_hand: &BY_HAND,
};

/// Each finding `add support` leaves by hand, and its fix.
const BY_HAND: [(&str, &str); 1] = [(
    "no app's entry keeps the inbox yet, and the account reaches no support",
    "give each entry `@State private var inbox = Inbox()`, run `inbox.start(for: account)` in a `.task` of the signed-in screen, hand `inbox` to the account screen through `.environment`, and put `SupportSection(account: account, log: nil)` in the account screen (with `telemetry`, `log: { LogBuffer.shared.lines }`); then compare with what `agent-xcode new --with l10n,auth,support` writes (`agent-xcode help support`)",
)];

#[cfg(test)]
mod tests;
