How an app signs its users in and keeps their session: one client of the backend's sessions in the package, the token in the Keychain, a provider for each way to sign in that only gets a credential on the device, an anonymous account beside them, China's phone number and WeChat, and the account's deletion inside the app. Use it before an app has accounts, a login, a token, a phone number, WeChat or a request on the user's behalf.

## The session

- The backend is an agent-cli tool with `session` (`agent-cli help sessions`): its login answers a short access token and a refresh token, `session refresh` trades the refresh token once for the next pair, and a token used twice ends the whole session.
- The package's `AuthClient` (`agent-xcode new --with auth` writes it) is the one client of it, an actor. It sends each request with `Authorization: Bearer <access>`; when the backend answers 401 it refreshes once, however many requests got 401 meanwhile (the refresh in flight is shared), and sends each once more with the new token. A refresh the backend refuses signs the user out: `AuthFailure.signedOut`, and the sign-in screen.
- The session has one home, the `TokenStore`: `KeychainTokenStore` on a device (readable after the first unlock, never backed up to another device), `MemoryTokenStore` in a test. Nothing else keeps a token: not `UserDefaults`, not a file, not a view.
- Signing out forgets the session first, then logs it out at the backend (`session logout`) if the backend answers, so a user offline is still signed out.
- Every request to the backend that needs the user goes through `account.client.send`, or, with `api`, the generated client on a transport that refreshes the same session ([backend](help:backend), Calling as the signed-in user); a module that builds its own request with a token escapes the refresh.

## The providers

- A provider (`AuthProvider`) only gets a credential on the device, and the client hands it to the backend's `auth <provider>` at `POST /auth/<provider>`, the fields as they are: `SignInWithAppleProvider` the identity token and the authorization code (`identity_token`, `authorization_code`), `GoogleProvider` (GoogleSignIn-iOS, through Swift Package Manager) its ID token (`id_token`). The backend verifies each and issues the session; the app never decides who the user is.
- The backend trades Sign in with Apple's authorization code for Apple's refresh token and keeps it: deleting the account revokes it (App Review Guideline 5.1.1(v)).
- Wherever an app offers Google, WeChat or any other provider's login, it offers Sign in with Apple too (Guideline 4.8), drawn as Apple draws it (`ASAuthorizationAppleIDButton`).
- How each edition's users sign in is its `appSignIn`, and its backend `appBackend`: in `Apps/Shared/AppAuth.swift` or, with editions, each edition's `Apps/Editions/<edition>/AppAuth.swift` ([platforms](help:platforms)). `auth` is the whole app's, never one edition's. `auth-cn` may be one edition's.
- Sign in with Apple's entitlement is `Apps/Shared/<Name>.entitlements`, and the App ID needs the capability too. Google's client ID is `GIDClientID` in the app's Info.plist (`Apps/Shared/Info.plist`, or each edition's), beside the URL scheme its sign-in answers to, the ID reversed; the sign-in screen hands Google the URL it opens the app with.

## China: the phone number and WeChat

`--with auth-cn` (on `auth`), for the whole app or one edition (`--with l10n,auth,auth-cn@cn --editions global,cn`), is how users in China sign in: a phone number and the code texted to it, WeChat, and Sign in with Apple beside it; and every account has a phone number.

- `PhoneOTPProvider` (the package) holds the number and the code the user types; it asks the backend's `sms send` for a code through `AuthClient.sendCode`, counts down until another may be asked as the backend answered, and says so when the backend refused one for asking too often (429 with `Retry-After`). Its credential, the number and the code, goes to `auth phone`.
- WeChat's OpenSDK ships for CocoaPods and by hand only, so agent-xcode's runtime package carries it, pinned by URL and checksum: the product `WechatOpenSDK`, iOS only. Only the edition taking `auth-cn` links it, from its iOS app target in project.yml, with `OTHER_LDFLAGS: $(inherited) -ObjC`; no CocoaPods. Its `WeChatProvider` (`Apps/Editions/<edition>/`, or `Apps/Shared/` for an app of one edition) registers the AppID and the Universal Link, asks WeChat for a code and hands it to `auth wechat`; the backend trades it with the AppSecret, which never enters the app. Where WeChat is not installed, and on the Mac, the sign-in screen offers no WeChat.
- The AppID and the Universal Link's host are project.yml's `WECHAT_APP_ID` and `WECHAT_LINK_HOST`, that edition's settings, which its Info.plist (`WeChatAppID`, `WeChatUniversalLink`, the AppID's URL scheme, `LSApplicationQueriesSchemes`) and its entitlements (`applinks:$(WECHAT_LINK_HOST)`) read: one home each. The sign-in screen hands WeChat the URL or Universal Link it opens the app with.
- Every account has a phone number where `appRequiresPhone` (its AppAuth.swift) says so: an account the backend answers without `phone` is `AccountState.mustBindPhone`, the entry shows only `BindPhoneScreen`, and `AuthClient.send` refuses every request but the binding and the deletion (`AuthFailure.phoneRequired`). The binding, `account phone`, keeps the number in the session.
- An edition without `auth-cn` keeps `auth`'s ways, `appRequiresPhone = false` and `appWeChat = nil`, and links no SDK.

## Anonymous accounts

- An app may be used with no provider: `AnonymousProvider` makes a key on the device, and the backend's `auth anonymous` makes an account of it. Signed out or deleted, the account is gone with its key.
- So that no script can make accounts by the thousand, every request the client sends carries App Attest's assertion (`AppAttestor`): a key made once in the Secure Enclave and attested through the backend's `attest challenge` and `attest key`, then `X-App-Attest-Key` and `X-App-Attest-Assertion` over each body. Where App Attest is unsupported (a simulator, some Macs) no header is sent, and the backend decides.

## Deleting the account

- The account can be deleted from inside the app, as App Review asks (Guideline 5.1.1(v)): from the account screen, reached from a screen on iOS and the `Settings` scene on macOS.
- The deletion is the package's `Account.deletion`, in steps: first that a subscription goes on until the user cancels it with Apple, then the last question, then the backend's `account delete` (`POST /account/delete`, with the access token), which deletes everything the account holds, revokes the Apple token and ends every session; then what came of it. Refused, the account stays as it was and the user may try again.

## The backend's commands

What the app calls, each `POST` with the agent-cli tool's request as its JSON body, `{"command": …, "verb": …}` as the runtime's `session` command is tagged: `/auth/<provider>`, `/session/refresh`, `/session/logout`, `/account/delete`, `/attest/challenge` (answering `{"challenge": <base64>}`) and `/attest/key`. A refusal is agent-cli's shape, `{"error", "faults": [{"code", …}]}`.

With `auth-cn`: `/sms/send` (`phone`; answering `{"retry_after": <seconds>}`, or 429 with `Retry-After`), `/auth/phone` (`phone`, `code`), `/auth/wechat` (`code`) and `/account/phone` (`phone`, `code`, with the access token; answering `{"phone"}`). Its logins answer the session with `"phone"`, the number bound or `null`.

## The screens

- `SignInScreen` (each way `appSignIn` lists, and why the last sign-in failed) and `AccountScreen` (signing out, the deletion's steps) are SwiftUI, their words keys of the String Catalog ([l10n](help:l10n)); `--with auth` needs `l10n`, and a native app writes its own on the same `Account`. The entry shows the sign-in screen while `account.state == .signedOut`, after the consent screen with `consent` ([privacy](help:privacy)).
- With `purchase`, the account screen reaches the paywall ([purchases](help:purchases)).
- With `support`, it reaches the feedback form and the inbox ([support](help:support)).
- With `push`, signing out unregisters the device's token first ([push](help:push)).
- Each is drawn by render tests across the matrix against a fake backend: the sign-in screen signing in without an account through accessibility, and the deletion's last question reached from its first step ([render](help:render)).

## The checks

The package's tests hold the client on the host against a fake backend: requests that got 401 at once send one refresh and are each retried; a refused refresh empties the store; signing in keeps the session and signing out empties the store; each request is attested; the deletion asks twice, then deletes and signs out, and a refused one keeps the account. With `auth-cn`: what the phone number's and WeChat's providers hand the backend, the wait before another code and the refusal for asking too often, and an account without its phone number reaching only the binding. Its render tests draw the phone number's sign-in, the binding, and the sign-in screen without WeChat installed (on a simulator, the SDK's own answer).
