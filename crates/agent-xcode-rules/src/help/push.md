How an app takes push notifications: asked for quietly once the user agreed and with the system's prompt only when a feature that notifies is used, the device's token registered at the backend for the signed-in user once per change and unregistered when they sign out, an opened notification leading to its page, and the entitlement by platform and configuration. Use it before an app asks to notify, registers for remote notifications, or handles an opened notification.

## Asking

- The user is never asked at launch. Once they agreed to reporting ([privacy](help:privacy)), the app asks quietly, provisional authorization, which delivers to the notification center without a prompt; the system's prompt comes only when a feature that notifies is used, through `PushNotifications.ask()`, and only when the user was not asked before. With `support`, a sent feedback asks: its answer comes by notification ([support](help:support)).
- Registration is reporting: it starts through `consent.whenAllowed(.reporting)`, so before the user agrees nothing is asked of the system and no token is sent; each registration is sent only while `consent.allows(.reporting)`.

## The token

- `PushNotifications`, `@Observable`, in the package (`agent-xcode new --with push` writes it, on `consent` and `auth`): `start(for: account, consent:)` in a `.task` of the signed-in screen, `received(_:)` with each token Apple's push service hands the app, `signOut(_:)` in place of the account's, `ask()`, and `route`, where the notification the user opened leads.
- The token is the signed-in user's: `AuthClient` registers it with the access token, as it sends the sessions' and the support's commands ([accounts](help:accounts)). It is sent only when the backend does not hold it for this user, the one it holds kept in `UserDefaults` across launches, so a token handed over at each launch is registered once, a new one once more, replacing the old.
- Signing out unregisters the token first, while the session still says whose it is, then signs out: none of the user's notifications reaches the device after. Unreachable, the backend still holds it until the token is registered by the next user, which takes it over.
- `Apps/Shared/PushDelegate.swift` is the application's delegate (`@UIApplicationDelegateAdaptor`, `@NSApplicationDelegateAdaptor` on macOS), the one place told the token and the notification opened; `SystemNotifier`, `UNUserNotificationCenter` and the application's registration. A test's `Notifier` is a fake.
- The device token is personal data: with `telemetry`, list it in `data-inventory.yaml` ([telemetry](help:telemetry)).

## Where a notification leads

- The payload's `route` names a page: `PushRoute(payload:)` answers it, nil for one the app has no page of. With `support`, `"route": "inbox"` opens the inbox over the signed-in screen. The app's own pages are cases it adds.

## The entitlement

- Each app's `.entitlements` holds `<key>$(APS_ENTITLEMENT)</key>` with `$(APS_ENVIRONMENT)`, which Xcode fills from `project.yml`: the key by the target's platform, `aps-environment` on iOS and `com.apple.developer.aps-environment` on macOS, and the environment by the configuration, `development` in Debug and `production` in Release. The App ID needs the Push Notifications capability too.

## The backend's commands

Each `POST` with the access token, as agent-cli's request: `/push/register` (`{"command": "push", "verb": "register", "token", "topic", "environment", "replaces"}`: the token in hex; `topic`, the app's bundle identifier, the edition's; `environment`, `development` from a debug build, else `production`, the APNs host to send it to; `replaces`, the device's token before, only when there was one) and `/push/unregister` (`token`, `topic`, `environment`). The backend sends each notification to APNs itself, its `route` in the payload, and drops a token APNs answers is no longer valid.

## The checks

The package's tests hold, on the host against a fake system and a fake backend: before the user agrees nothing is asked or registered; launch asks only provisionally and a feature with the prompt, once; a token is registered once however often it is handed over, a changed one once more across launches; signing out unregisters it with the session's access token before the session ends; a payload's route leads to its page.
