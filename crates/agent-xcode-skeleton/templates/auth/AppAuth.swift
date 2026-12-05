import Foundation

/// The backend that signs this app's users in and keeps their sessions: an agent-cli tool made
/// `--with session`, answering `auth <provider>`, `session refresh`, `session logout`, `account
/// delete` and App Attest's `attest challenge` and `attest key` (`agent-xcode help accounts`).
let appBackend = URL(string: backendAddress)!

/// Where the backend is served.
let backendAddress = "https://api.example.com"

/// How the users sign in, in the order the sign-in screen offers them. Wherever Google (or any
/// other provider) is offered, Sign in with Apple is too (App Review Guideline 4.8); `anonymous`
/// lets the app be used with no account at all.
let appSignIn: [SignInMethod] = [.apple, .google, .anonymous]
