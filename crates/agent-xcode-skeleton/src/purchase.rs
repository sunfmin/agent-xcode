//! The purchases `--with purchase` writes, on `auth`: the package's
//! `PurchaseClient` and its StoreKit 2 implementation, and the
//! `EntitlementStore`, which shows what the backend says the signed-in user
//! may use and hands it each transaction before finishing it; the paywall
//! around the App Store's subscription store, the StoreKit configuration and
//! the tests StoreKitTest runs on a simulator with no account. Its screens
//! are SwiftUI and its words keys of the catalog `l10n` seeds.

use agent_xcode_core::{Fault, Refusal};

use crate::capability::SwiftuiScreens;

/// What `purchase` needs of the app, `given` naming where its choices came
/// from (`--with`, or the app's record): `auth`, whose user each purchase is
/// tied to and whose client reports it.
pub(crate) fn needs(auth: bool, given: &str) -> Vec<Fault> {
    if auth {
        return Vec::new();
    }
    vec![crate::fault(
        Refusal::BadPurchase,
        format!(
            "{given} has `purchase` but no `auth`: each purchase is tied to the signed-in user, and reported to the backend through its client"
        ),
        "add `auth` to --with (`--with l10n,auth,purchase`), or `agent-xcode add auth` first",
    )]
}

/// What `purchase` is to `add`: its screens' keys in the catalog, and what it
/// leaves to be done by hand in the app's own files.
pub(crate) const SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "purchase",
    refusal: Refusal::BadPurchase,
    screens: "the paywall",
    model: "EntitlementStore",
    topic: "purchases",
    by_hand: &BY_HAND,
};

/// Each finding `add purchase` leaves by hand, and its fix.
const BY_HAND: [(&str, &str); 3] = [
    (
        "the package's AuthClient keeps its refusal to itself, which the backend's entitlements answer with",
        "in Packages/<Name>Kit/Sources/<Name>Kit/Auth/AuthClient.swift, make `expectOK` internal (`static func expectOK`), as `agent-xcode new --with l10n,auth,purchase` writes it",
    ),
    (
        "project.yml builds no StoreKit tests yet, and no scheme runs the app with the StoreKit configuration",
        "in project.yml, add `Tests/StoreKit` to each iOS render-test target's `sources`, with `Tests/StoreKit/<Name>.storekit` in its resources, and `run: storeKitConfiguration: Tests/StoreKit/<Name>.storekit` to each scheme, as `agent-xcode new --with l10n,auth,purchase` writes them",
    ),
    (
        "no app's entry keeps the entitlements yet, and the account reaches no paywall",
        "give each entry `@State private var entitlements = EntitlementStore(client: StoreKitPurchaseClient())`, run `entitlements.start(for: account)` in a `.task` of the signed-in screen, and hand `entitlements` to the account screen through `.environment`; then compare with what `agent-xcode new --with l10n,auth,purchase` writes (`agent-xcode help purchases`)",
    ),
];

#[cfg(test)]
mod tests;
