# China signs in with a phone number and WeChat

The owner decided it (2026-12-04, for iMealAgent's production release): the China edition signs in with a phone number and a texted code, WeChat, and Sign in with Apple, and every account must have a phone number bound. WeChat's OpenSDK ships for CocoaPods and by hand only, not Swift Package Manager; CocoaPods' trunk went read-only on 2026-12-02; the SDK needs a Universal Link.

- **`auth-cn`, on `auth`, of one edition or the app**: `--with auth,auth-cn@cn` makes it the cn edition's alone, as `appstore@cn` is; it is the first capability an edition takes alone that writes into the package too. What it writes there and in `Apps/Shared` (`PhoneOTPProvider`, `WeChatLogin`, the phone number's form, `BindPhoneScreen`, sections of `AuthClient`, `Account` and the sign-in screen) is written when any edition takes it, and links nothing. What links the SDK is the edition's: its iOS target's dependency, its `WeChatProvider`, Info.plist keys and entitlements.
- **Each edition's values, in its AppAuth.swift**: `appRequiresPhone` and `appWeChat`, which the shared entry and sign-in screen read; an edition without `auth-cn` declares them `false` and `nil`. A template says so with `{{#auth-cn@app}}`, a section on in every edition's block when any edition takes the capability.
- **The SDK as a binary target of the runtime**: the runtime package's product `WechatOpenSDK` is Tencent's own zip (`OpenSDK<version>.zip`, its root the xcframework), pinned by URL and checksum, with the system libraries its podspec names; every app takes it from the runtime it already pins, and moving the version is one change here.
- **The AppSecret stays on the backend**: WeChat answers the app a code, which the backend's `auth wechat` trades; the AppID and the Universal Link's host are project.yml settings of the edition, which its Info.plist and entitlements read.
- **The phone number bound, held by the client**: the logins answer `phone`; while an account that must have one has none, `AuthClient.send` refuses all but the binding and the deletion, and the entry shows only the binding.

## Considered Options

- **CocoaPods or a vendored framework in the app**: CocoaPods is read-only and would be a second package manager; a vendored binary in each app is a copy per app that no checksum pins.
- **`#if` on the edition, or `canImport(WechatOpenSDK)`, in shared code**: a flag compiled away is a branch no test of the other edition builds (ADR 0007), and `canImport` sees modules another target built.
- **`auth-cn` the whole app's**: every edition would link the SDK; the global edition has no WeChat.

## Consequences

The skeleton is 14: with `auth` alone, the account's initializer and the render tests' fake backend are reshaped to take `auth-cn`'s parts. The slow gate's editions sample is made `--with l10n,consent,auth,auth-cn@cn`: both editions run the phone number's render tests, the cn one with the SDK linked, and only the cn edition's iOS archive holds WeChat's classes.
