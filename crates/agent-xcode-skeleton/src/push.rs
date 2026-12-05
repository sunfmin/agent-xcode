//! The notifications `--with push` writes, on `consent` and `auth`: the
//! package's `PushNotifications`, which asks quietly (provisional) once the
//! user agreed to reporting and with the system's prompt only when a feature
//! asks, registers the device's token for the signed-in user through
//! `AuthClient` only when the backend does not hold it, unregisters it before
//! signing out, and says where an opened notification leads; the app's
//! delegate handing it the token and the notification; and the entitlement,
//! its key by platform and its environment by configuration in `project.yml`.

use agent_xcode_core::{Fault, Refusal};

/// What `push` needs of the app, `given` naming where its choices came
/// from (`--with`, or the app's record): `consent`, whose gate registration
/// goes through, and `auth`, whose signed-in user the token is registered for.
pub(crate) fn needs(consent: bool, auth: bool, given: &str) -> Vec<Fault> {
    let lacks: Vec<&str> = [("consent", consent), ("auth", auth)]
        .into_iter()
        .filter(|(_, has)| !has)
        .map(|(name, _)| name)
        .collect();
    if lacks.is_empty() {
        return Vec::new();
    }
    vec![crate::fault(
        Refusal::BadPush,
        format!(
            "{given} has `push` but no `{}`: the device's token is registered only once the user agreed to reporting, for the signed-in user, through their client",
            lacks.join("` or `")
        ),
        "add `consent` and `auth` to --with (`--with l10n,consent,auth,push`), or `agent-xcode add` each first",
    )]
}

/// Each finding `add push` leaves by hand, and its fix.
pub(crate) const BY_HAND: [(&str, &str); 2] = [
    (
        "the app's entitlements and project.yml have no push notifications yet",
        "in each `.entitlements` file, add `<key>$(APS_ENTITLEMENT)</key><string>$(APS_ENVIRONMENT)</string>`; in project.yml, add `APS_ENTITLEMENT: aps-environment` to each iOS app target's settings, `APS_ENTITLEMENT: com.apple.developer.aps-environment` to each macOS one's, and to the project's settings `configs:` `Debug: {APS_ENVIRONMENT: development}` and `Release: {APS_ENVIRONMENT: production}`; as `agent-xcode new --with l10n,consent,auth,push` writes them",
    ),
    (
        "no app's entry registers the device yet, and signing out leaves its token at the backend",
        "give each entry `@UIApplicationDelegateAdaptor(PushDelegate.self) private var delegate` (`@NSApplicationDelegateAdaptor` on macOS), run `delegate.push.start(for: account, consent: consent)` in a `.task` of the signed-in screen, and hand `delegate.push` to the account screen through `.environment`; sign out there with `push.signOut(account)`; then compare with what `agent-xcode new --with l10n,consent,auth,push` writes (`agent-xcode help push`)",
    ),
];

#[cfg(test)]
mod tests;
