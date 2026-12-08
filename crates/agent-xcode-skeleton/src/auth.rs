//! The accounts `--with auth` writes: the package's `AuthClient`, the one
//! client of the backend's sessions, its `TokenStore`s, the `Account` the
//! screens see and App Attest; the sign-in and account screens, the
//! providers (Sign in with Apple, Google) and how each edition's users
//! sign in. Its screens are SwiftUI and its words keys of the catalog
//! `l10n` seeds.
//!
//! `auth-cn` builds on it, for the whole app or one edition (`auth-cn@cn`):
//! a phone number and the code texted to it, WeChat through its SDK, which
//! only that edition's iOS app links, and the binding of a phone number every
//! account of that edition must have.

use agent_xcode_core::{Fault, Refusal};

use crate::capability::SwiftuiScreens;

/// What `auth` is to the check of what its screens need, and what `add
/// auth` leaves to be done by hand.
pub(crate) const SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "auth",
    refusal: Refusal::BadAuth,
    screens: "the sign-in and account screens",
    model: "Account",
    topic: "accounts",
    by_hand: &[
        (
            "project.yml builds neither the GoogleSignIn package, nor Sign in with Apple's entitlement, nor Google's URL scheme yet",
            "in project.yml, add the package `GoogleSignIn` (`url: https://github.com/google/GoogleSignIn-iOS`, `from: 9.2.0`) to `packages:` and to each app target's dependencies, and to each app target's settings `CODE_SIGN_ENTITLEMENTS: Apps/Shared/<Name>.entitlements` and `INFOPLIST_FILE: Apps/Shared/Info.plist` (with editions, put the `GIDClientID` and `CFBundleURLTypes` of Apps/Shared/Info.plist into each edition's Info.plist and delete it), and `ENABLE_OUTGOING_NETWORK_CONNECTIONS: YES` to the macOS one; as `agent-xcode new --with l10n,auth` writes them",
        ),
        (
            "no app's entry signs the user in yet, and no screen reaches the account",
            "give each entry `@State private var account = Account(backend: appBackend, store: KeychainTokenStore(service: …), attestor: AppAttestor(backend: appBackend))` and show `SignInScreen(account:)` while `account.state == .signedOut` (after the consent screen, with `consent`); reach `AccountScreen` from a screen on iOS and from the `Settings` scene on macOS; send each request to the backend through `account.client.send`; then compare with what `agent-xcode new --with l10n,auth` writes (`agent-xcode help accounts`)",
        ),
    ],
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

/// What `auth-cn` needs of the app, `given` naming where its choices came
/// from (`--with`, or the app's record): `auth`, which `auth` says it has.
pub(crate) fn china_needs(auth: bool, given: &str) -> Vec<Fault> {
    if auth {
        return Vec::new();
    }
    vec![crate::fault(
        Refusal::BadAuth,
        format!("{given} has `auth-cn` but no `auth`, which it builds on"),
        "add `auth` to --with (`--with l10n,auth,auth-cn@cn`), or `agent-xcode add auth` first",
    )]
}

/// What `auth-cn` is to `add`: its screens' keys in the catalog, and what it
/// leaves to be done by hand in the files `auth` wrote, which `add` never
/// rewrites.
pub(crate) const CHINA_SCREENS: SwiftuiScreens = SwiftuiScreens {
    capability: "auth-cn",
    refusal: Refusal::BadAuth,
    screens: "the phone number's sign-in and binding",
    model: "Account",
    topic: "accounts",
    by_hand: &CHINA_BY_HAND,
};

/// Each finding `add auth-cn` leaves by hand, and its fix.
const CHINA_BY_HAND: [(&str, &str); 3] = [
    (
        "project.yml links no WeChat SDK yet, and sets neither WeChat's AppID nor its Universal Link",
        "in project.yml, give each iOS app target of the editions with WeChat the dependency `package: AgentXcodeRuntime`, `product: WechatOpenSDK` and `OTHER_LDFLAGS: $(inherited) -ObjC`, and each of their app targets `WECHAT_APP_ID`, `WECHAT_LINK_HOST` and `CODE_SIGN_ENTITLEMENTS` naming entitlements with `applinks:$(WECHAT_LINK_HOST)`; put WeChat's URL scheme, `WeChatAppID`, `WeChatUniversalLink` and `LSApplicationQueriesSchemes` into their Info.plist; as `agent-xcode new --with l10n,auth,auth-cn` writes them",
    ),
    (
        "the package's AuthClient and Account keep no phone number, and the sign-in screen offers neither the phone number nor WeChat",
        "give `AuthSession` its `phone`, `AuthClient` `requiresPhone`, `sendCode` and `bindPhone`, `Account` the state `mustBindPhone` and `bindPhone(with:)`, `SignInMethod` the cases `phone` and `wechat`, and each edition's AppAuth.swift `appRequiresPhone` and `appWeChat`, as `agent-xcode new --with l10n,auth,auth-cn` writes them (`agent-xcode help accounts`)",
    ),
    (
        "no app's entry shows the binding of a phone number yet",
        "give each entry's `Account` `requiresPhone: appRequiresPhone`, and show `BindPhoneScreen(account:)` while `account.state.needsPhone`, after the sign-in screen",
    ),
];

/// What `auth-cn` adds to the app's record: WeChat's SDK declared, as doctor
/// asks of a third-party package, though the runtime carries it.
pub(crate) const CHINA_DEPENDENCY: &str = "
# Sign in with WeChat (`agent-xcode help accounts`), its SDK through the runtime's product WechatOpenSDK.
[[dependency]]
name = \"WechatOpenSDK\"
why = \"Apple's frameworks have no WeChat sign-in; Tencent's OpenSDK is the one way WeChat supports\"
license = \"Proprietary, Tencent's WeChat Open Platform terms\"
";

#[cfg(test)]
mod tests;
