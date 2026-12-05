import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}MacApp: App {
    @State private var model = CounterModel({{model_args}})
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
{{#purchase}}
                Tab { AccountScreen(account: account).environment(entitlements) } label: {
                    Label(.account, systemImage: "person.crop.circle")
                }
{{/purchase}}
{{^purchase}}
                Tab { AccountScreen(account: account) } label: { Label(.account, systemImage: "person.crop.circle") }
{{/purchase}}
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
{{#purchase}}
        Settings { AccountScreen(account: account).environment(entitlements).frame(minWidth: 420, minHeight: 280) }
{{/purchase}}
{{^purchase}}
        Settings { AccountScreen(account: account).frame(minWidth: 420, minHeight: 280) }
{{/purchase}}
{{/auth}}
{{/consent}}
    }
}
