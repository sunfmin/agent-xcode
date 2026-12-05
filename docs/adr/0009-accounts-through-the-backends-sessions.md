# Accounts through the backend's sessions

The owner decided it (2026-12-04, for iMealAgent's production release): the global edition signs in with Sign in with Apple and Google, and the app may be used without an account (an anonymous account made on the device); App Review asks that an app offering Google also offer Sign in with Apple (Guideline 4.8), and that the account can be deleted from inside the app, the Sign in with Apple token revoked by the server (5.1.1(v)). The backend's sessions are agent-cli's `session`: a short access token and a refresh token, rotated.

- **One client, in the package**: `agent-xcode new --with auth` writes `AuthClient`, an actor, the one client of the backend's sessions. It refreshes once however many requests got 401, and retries each once, so no screen or module handles a token; host tests against a fake backend hold it.
- **One home for the token**: `TokenStore`, the Keychain on a device and memory in a test.
- **A provider only gets a credential**: Sign in with Apple's identity token and code, Google's ID token, an anonymous device key, each handed to the backend's `auth <provider>`, which verifies it. The backend, not the app, decides who the user is and keeps Apple's refresh token to revoke.
- **Each edition its ways**: `AppAuth.swift` lists them per edition (`Apps/Shared` for an app of one edition), since the China edition will offer other providers; `auth` is the whole app's.
- **Anonymous accounts attested**: every request carries App Attest's assertion where the device supports it, so the backend can refuse a script.
- **The deletion in steps**: the subscription notice, the last question, the backend's `account delete`, the result; the backend deletes everything and revokes the Apple token.
- **Its words and screens**: keys of the String Catalog, so `auth` needs `l10n`; SwiftUI, and `--ui native` refused, as `consent`.

## Considered Options

- **The client in the agent-xcode runtime package**: one copy for every app, but the app could no longer change how it signs in or what its deletion asks without a fork; a seed in the app's package is the app's own, as `consent` is.
- **The generated OpenAPI client for the sessions**: the session paths are the runtime's, the same in every backend, so the client writes them once without a document; the app's own commands stay the generated client's, sent through `account.client.send`.
- **GoogleSignIn only in the editions that offer Google**: an edition's providers are Swift; project.yml would need a second list of them. Every edition links it, and `appSignIn` decides.

## Consequences

The skeleton is 12; an app without `auth` is written as before but for the header and its counter's render test, which lists its identifiers one per line. The slow gate's editions sample is made `--with l10n,consent,auth` and renders both screens in each edition on iOS and macOS, fetching GoogleSignIn-iOS; `gate.sh`'s samples are unchanged.
