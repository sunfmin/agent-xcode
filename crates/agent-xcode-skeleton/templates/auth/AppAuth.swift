import Foundation
{{#auth-cn@app}}
import {{Name}}Kit
{{/auth-cn@app}}

/// The backend that signs this app's users in and keeps their sessions: an agent-cli tool made
/// `--with session`, answering `auth <provider>`, `session refresh`, `session logout`, `account
/// delete` and App Attest's `attest challenge` and `attest key` (`agent-xcode help accounts`).
let appBackend = URL(string: backendAddress)!

/// Where the backend is served.
let backendAddress = "https://api.example.com"

{{#auth-cn}}
/// How the users sign in, in the order the sign-in screen offers them: a phone number and the code
/// texted to it, WeChat where it is installed, and Sign in with Apple, offered wherever WeChat is
/// (App Review Guideline 4.8).
let appSignIn: [SignInMethod] = [.phone, .wechat, .apple]

/// Every account has a phone number: one signed in without one binds one before anything else.
let appRequiresPhone = true

/// WeChat's sign-in, through its SDK, which this edition links.
@MainActor let appWeChat: (any WeChatLogin)? = WeChatProvider.configured
{{/auth-cn}}
{{^auth-cn}}
/// How the users sign in, in the order the sign-in screen offers them. Wherever Google (or any
/// other provider) is offered, Sign in with Apple is too (App Review Guideline 4.8); `anonymous`
/// lets the app be used with no account at all.
let appSignIn: [SignInMethod] = [.apple, .google, .anonymous]
{{#auth-cn@app}}

/// An account needs no phone number in this edition.
let appRequiresPhone = false

/// This edition links no WeChat: its sign-in screen offers none.
@MainActor let appWeChat: (any WeChatLogin)? = nil
{{/auth-cn@app}}
{{/auth-cn}}
