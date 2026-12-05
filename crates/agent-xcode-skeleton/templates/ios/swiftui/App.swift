import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}App: App {
{{#consent}}
    /// The user's consent: until they answer, the consent screen, and nothing that reports starts
    /// (`agent-xcode help privacy`).
{{^telemetry}}
    @State private var consent = Consent(terms: appTerms)
{{/telemetry}}
{{#telemetry}}
    @State private var consent: Consent
    /// The events of tracking-plan.yaml and MetricKit's diagnostics, collected and sent only once
    /// the user agreed (`agent-xcode help telemetry`).
    @State private var telemetry: Telemetry
    @State private var diagnostics: Diagnostics
{{/telemetry}}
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
{{#support}}
    /// The user's messages, the operators' replies and the system's, as the backend holds them:
    /// kept while they are signed in (`agent-xcode help support`).
    @State private var inbox = Inbox()
{{/support}}
{{#push}}
    /// The notifications: asked for quietly once the user agreed, the device registered while they
    /// are signed in, and where an opened one leads (`agent-xcode help push`).
    @UIApplicationDelegateAdaptor(PushDelegate.self) private var delegate
{{/push}}
{{#telemetry}}

    init() {
        let consent = Consent(terms: appTerms)
        let telemetry = Telemetry(consent: consent, endpoint: appTelemetry, network: URLSessionUplink())
        _consent = State(initialValue: consent)
        _telemetry = State(initialValue: telemetry)
        _diagnostics = State(initialValue: Diagnostics(telemetry: telemetry, consent: consent))
    }
{{/telemetry}}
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
{{#push}}
                    .environment(delegate.push)
                    .task { delegate.push.start(for: account, consent: consent) }
{{#support}}
                    .sheet(item: Bindable(delegate.push).route) { route in
                        switch route {
                        case .inbox: InboxScreen(inbox: inbox)
                        }
                    }
{{/support}}
{{/push}}
{{#purchase}}
                    .environment(entitlements)
                    .task { await entitlements.start(for: account) }
{{/purchase}}
{{#support}}
                    .environment(inbox)
                    .task { await inbox.start(for: account) }
{{/support}}
{{#telemetry}}
                    .environment(telemetry)
                    .task { telemetry.track(.appOpened(platform: "ios")) }
{{/telemetry}}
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
{{#support}}
                    .environment(inbox)
                    .task { await inbox.start(for: account) }
{{/support}}
            }
        }
{{/auth}}
{{^auth}}
        WindowGroup { CounterScreen() }
{{/auth}}
{{/consent}}
    }
}
