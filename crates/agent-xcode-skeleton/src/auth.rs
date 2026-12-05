//! The accounts `--with auth` writes: the package's `AuthClient`, the one
//! client of the backend's sessions, its `TokenStore`s, the `Account` the
//! screens see and App Attest; the sign-in and account screens, the
//! providers (Sign in with Apple, Google) and how each edition's users
//! sign in. Its screens are SwiftUI and its words keys of the catalog
//! `l10n` seeds.

use agent_xcode_core::{Fault, Finding, Refusal};

use crate::{SwiftuiScreens, by_hand_findings};

/// What `auth` is to the check of what its screens need.
const SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "auth",
    refusal: Refusal::BadAuth,
    screens: "the sign-in and account screens",
    model: "Account",
    topic: "accounts",
};

/// What `auth` adds to the app's record, `agent-xcode.toml`: GoogleSignIn
/// declared, as doctor asks of a third-party package.
pub(crate) const DEPENDENCY: &str = "
# Sign in with Google (`agent-xcode help accounts`).
[[dependency]]
name = \"GoogleSignIn\"
why = \"Apple's frameworks have no Google sign-in; Google's own SDK is the one it supports\"
license = \"Apache-2.0\"
";

/// What `add auth` leaves to be done by hand, since it writes only files
/// the app lacks: the finding, and its fix.
const BY_HAND: [(&str, &str); 3] = [
    (
        "Apps/Shared/Localizable.xcstrings has none of the sign-in and account screens' keys yet, so the app does not build",
        "add the keys `account`, `cancel`, `deleteAccount`, `deleteConfirm`, `deleteContinue`, `deleteFailed`, `deleteForever`, `deleteSubscription`, `deleted`, `done`, `signInAnonymous`, `signInBody`, `signInFailed`, `signInGoogle`, `signInTitle` and `signOut`, each translated into every language of the catalog, as `agent-xcode new --with l10n,auth` writes them",
    ),
    (
        "project.yml builds neither the GoogleSignIn package, nor Sign in with Apple's entitlement, nor Google's URL scheme yet",
        "in project.yml, add the package `GoogleSignIn` (`url: https://github.com/google/GoogleSignIn-iOS`, `from: 9.2.0`) to `packages:` and to each app target's dependencies, and to each app target's settings `CODE_SIGN_ENTITLEMENTS: Apps/Shared/<Name>.entitlements` and `INFOPLIST_FILE: Apps/Shared/Info.plist` (with editions, put the `GIDClientID` and `CFBundleURLTypes` of Apps/Shared/Info.plist into each edition's Info.plist and delete it), and `ENABLE_OUTGOING_NETWORK_CONNECTIONS: YES` to the macOS one; as `agent-xcode new --with l10n,auth` writes them",
    ),
    (
        "no app's entry signs the user in yet, and no screen reaches the account",
        "give each entry `@State private var account = Account(backend: appBackend, store: KeychainTokenStore(service: …), attestor: AppAttestor(backend: appBackend))` and show `SignInScreen(account:)` while `account.state == .signedOut` (after the consent screen, with `consent`); reach `AccountScreen` from a screen on iOS and from the `Settings` scene on macOS; send each request to the backend through `account.client.send`; then compare with what `agent-xcode new --with l10n,auth` writes (`agent-xcode help accounts`)",
    ),
];

/// What `auth` needs of an app with `l10n` or not and `native` or not:
/// `l10n` and SwiftUI, a fault for each it lacks.
pub(crate) fn needs(l10n: bool, native: bool, given: &str) -> Vec<Fault> {
    SCREENS.needs(l10n, native, given)
}

/// What `add auth` leaves to be done by hand, each with its fix.
pub(crate) fn by_hand() -> Vec<Finding> {
    by_hand_findings(&BY_HAND)
}

#[cfg(test)]
mod tests;
