import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}MacApp: App {
    @State private var model = CounterModel({{model_args}})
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
    @NSApplicationDelegateAdaptor(PushDelegate.self) private var delegate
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

    var body: some Scene {
        WindowGroup {
{{#consent}}
            if consent.state == .undecided {
                ConsentScreen(consent: consent)
                    .frame(minWidth: ConsentScreen.minimumSize.width, minHeight: ConsentScreen.minimumSize.height)
            } else {
{{/consent}}
{{#auth}}
            if account.state == .signedOut {
                SignInScreen(account: account)
                    .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
{{#auth-cn}}
            } else if account.state.needsPhone {
                BindPhoneScreen(account: account)
                    .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
{{/auth-cn}}
            } else {
{{/auth}}
            CounterScreen(model: model)
                .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
{{#purchase}}
                .task { await entitlements.start(for: account) }
{{/purchase}}
{{#support}}
                .task { await inbox.start(for: account) }
{{/support}}
{{#push}}
                .task { delegate.push.start(for: account, consent: consent) }
{{#support}}
                .sheet(item: Bindable(delegate.push).route) { route in
                    switch route {
                    case .inbox: InboxScreen(inbox: inbox)
                    }
                }
{{/support}}
{{/push}}
{{#telemetry}}
                .environment(telemetry)
                .task { telemetry.track(.appOpened(platform: "macos")) }
{{/telemetry}}
{{#auth}}
            }
{{/auth}}
{{#consent}}
            }
{{/consent}}
        }
        .defaultSize(width: 480, height: 320)
        .commands {
{{#l10n}}
            CommandMenu(Text(.countMenu)) {
                Button(.addOne) { model.add() }.keyboardShortcut("=")
                Button(.removeOne) { model.remove() }.keyboardShortcut("-")
            }
{{/l10n}}
{{^l10n}}
            CommandMenu("Count") {
                Button("Add One") { model.add() }.keyboardShortcut("=")
                Button("Remove One") { model.remove() }.keyboardShortcut("-")
            }
{{/l10n}}
        }
{{#consent}}
{{#auth}}
        // The privacy settings and the account, in the app's Settings window (`agent-xcode help
        // privacy`, `agent-xcode help accounts`).
        Settings {
            TabView {
                Tab { PrivacySettings(consent: consent) } label: { Label(.privacy, systemImage: "hand.raised") }
                Tab {
                    AccountScreen(account: account)
{{#purchase}}
                        .environment(entitlements)
{{/purchase}}
{{#support}}
                        .environment(inbox)
{{/support}}
{{#push}}
                        .environment(delegate.push)
{{/push}}
                } label: { Label(.account, systemImage: "person.crop.circle") }
            }
            .frame(minWidth: 420, minHeight: 280)
        }
{{/auth}}
{{^auth}}
        // The privacy settings, in the app's Settings window (`agent-xcode help privacy`).
        Settings { PrivacySettings(consent: consent).frame(minWidth: 420, minHeight: 280) }
{{/auth}}
{{/consent}}
{{^consent}}
{{#auth}}
        // The account, in the app's Settings window (`agent-xcode help accounts`).
        Settings {
            AccountScreen(account: account)
{{#purchase}}
                .environment(entitlements)
{{/purchase}}
{{#support}}
                .environment(inbox)
{{/support}}
                .frame(minWidth: 420, minHeight: 280)
        }
{{/auth}}
{{/consent}}
    }
}
