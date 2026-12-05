# Push registered through consent, for the signed-in user

The owner decided it (2026-12-04, for iMealAgent's production release): the backend sends notifications to APNs itself, for support's replies and renewal reminders; the permission is asked with context, or provisionally, never at first launch.

- **`push`, on `consent` and `auth`**: registering the device's token is reporting, started through `consent.whenAllowed(.reporting)` and sent only while it allows; the token is the signed-in user's, sent by `AuthClient` with the access token. Without either it is refused `bad_push`; it is the whole app's.
- **Provisional at start, the prompt from a feature**: once the user agreed, the app asks provisionally, with no prompt; `PushNotifications.ask()` shows the system's prompt, called when a feature that notifies is used (with `support`, a sent feedback).
- **Once per change**: the token the backend holds for the user is kept across launches, so a token handed over at every launch is registered once, and a new one replaces it.
- **Unregistered before signing out**: while the session still says whose the token is.
- **One entitlements file for both platforms**: its key and value are build settings, `APS_ENTITLEMENT` by platform and `APS_ENVIRONMENT` by configuration, which Xcode expands in an entitlement's key as in its value (measured: a macOS build signed ad hoc carried `com.apple.developer.aps-environment` = `production` in Release).

## Considered Options

- **Sending through `consent.uplink`**: the uplink answers nothing and sends no access token; the registration needs both, so it goes through `AuthClient`, checking the consent before each send.
- **A file of entitlements per platform**: iOS and macOS name the entitlement differently, but a second file would repeat Sign in with Apple's and WeChat's entitlements.
- **Unregistering when the user withdraws consent**: the gate then sends nothing at all; the token stays until sign-out, or until the next user's registration takes it over.

## Consequences

The skeleton is 20: `--with push` writes the package's `PushServer` and `PushNotifications` with host tests, the app's `PushDelegate`, each entry registering the device while signed in, the account signing out through it, and the entitlement with its settings. The slow gate's editions sample takes `push`.
