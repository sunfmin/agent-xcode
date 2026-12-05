import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}App: App {
{{#consent}}
    /// The user's consent: until they answer, the consent screen, and nothing that reports starts
    /// (`agent-xcode help privacy`).
    @State private var consent = Consent(terms: appTerms)
{{/consent}}
{{#auth}}
    /// The user's account: until they sign in, the sign-in screen (`agent-xcode help accounts`).
    @State private var account = Account(
        backend: appBackend, store: KeychainTokenStore(service: Bundle.main.bundleIdentifier ?? "{{Name}}"),
        attestor: AppAttestor(backend: appBackend))
{{/auth}}
{{#consent}}

{{/consent}}
{{^consent}}
{{#auth}}

{{/auth}}
{{/consent}}
    var body: some Scene {
{{#consent}}
{{#auth}}
        WindowGroup {
            if consent.state == .undecided {
                ConsentScreen(consent: consent)
            } else if account.state == .signedOut {
                SignInScreen(account: account)
            } else {
                CounterScreen(consent: consent).environment(account)
            }
        }
{{/auth}}
{{^auth}}
        WindowGroup {
            if consent.state == .undecided {
                ConsentScreen(consent: consent)
            } else {
                CounterScreen(consent: consent)
            }
        }
{{/auth}}
{{/consent}}
{{^consent}}
{{#auth}}
        WindowGroup {
            if account.state == .signedOut {
                SignInScreen(account: account)
            } else {
                CounterScreen().environment(account)
            }
        }
{{/auth}}
{{^auth}}
        WindowGroup { CounterScreen() }
{{/auth}}
{{/consent}}
    }
}
