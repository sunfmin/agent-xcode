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
{{#auth-cn}}
    /// Then, while it has no phone number and the edition requires one, the binding.
{{/auth-cn}}
    @State private var account = Account(
        backend: appBackend, store: KeychainTokenStore(service: Bundle.main.bundleIdentifier ?? "{{Name}}"),
        attestor: AppAttestor(backend: appBackend),
{{#auth-cn}}
        requiresPhone: appRequiresPhone,
{{/auth-cn}}
    )
{{/auth}}
{{#purchase}}
    /// What the user may use, as the backend says: kept while they are signed in, each
    /// transaction reported before it is finished (`agent-xcode help purchases`).
    @State private var entitlements = EntitlementStore(client: StoreKitPurchaseClient())
{{/purchase}}
{{#consent}}

{{/consent}}
{{^consent}}
{{#auth}}

{{/auth}}
{{/consent}}
    var body: some Scene {
{{#consent}}
        WindowGroup {
            if consent.state == .undecided {
                ConsentScreen(consent: consent)
{{#auth}}
            } else if account.state == .signedOut {
                SignInScreen(account: account)
{{#auth-cn}}
            } else if account.state.needsPhone {
                BindPhoneScreen(account: account)
{{/auth-cn}}
{{/auth}}
            } else {
                CounterScreen(consent: consent)
{{#auth}}
                    .environment(account)
{{/auth}}
{{#purchase}}
                    .environment(entitlements)
                    .task { await entitlements.start(for: account) }
{{/purchase}}
            }
        }
{{/consent}}
{{^consent}}
{{#auth}}
        WindowGroup {
            if account.state == .signedOut {
                SignInScreen(account: account)
{{#auth-cn}}
            } else if account.state.needsPhone {
                BindPhoneScreen(account: account)
{{/auth-cn}}
            } else {
                CounterScreen().environment(account)
{{#purchase}}
                    .environment(entitlements)
                    .task { await entitlements.start(for: account) }
{{/purchase}}
            }
        }
{{/auth}}
{{^auth}}
        WindowGroup { CounterScreen() }
{{/auth}}
{{/consent}}
    }
}
