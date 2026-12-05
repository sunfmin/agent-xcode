import SwiftUI
import {{Name}}Kit

/// The count, and a button for each intent: layout only, the model decides
/// (`agent-xcode help shape`).
struct CounterScreen: View {
    @State private var model = CounterModel({{model_args}})
{{#consent}}
    let consent: Consent
    @State private var showsPrivacy = false
{{/consent}}
{{#auth}}
    @Environment(Account.self) private var account
    @State private var showsAccount = false
{{/auth}}
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // At an accessibility text size the buttons stack, so neither label breaks mid-word.
        let buttons = textSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 16)) : AnyLayout(HStackLayout(spacing: 16))
        VStack(spacing: 24) {
            // Each element a script finds has an identifier, `<screen>.<element>`
            // (`agent-xcode help render`).
{{#l10n}}
            Text(.count(model.count.value))
{{/l10n}}
{{^l10n}}
            Text(model.label)
{{/l10n}}
                .font(.largeTitle)
                .accessibilityIdentifier("counter.count")
            buttons {
{{#l10n}}
                Button(.removeOne, systemImage: "minus") { model.remove() }
                    .accessibilityIdentifier("counter.remove")
                Button(.addOne, systemImage: "plus") { model.add() }
                    .accessibilityIdentifier("counter.add")
{{/l10n}}
{{^l10n}}
                Button("Remove one", systemImage: "minus") { model.remove() }
                    .accessibilityIdentifier("counter.remove")
                Button("Add one", systemImage: "plus") { model.add() }
                    .accessibilityIdentifier("counter.add")
{{/l10n}}
            }
            .labelStyle(.titleAndIcon)
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
{{#consent}}
            // The privacy settings: the terms, the privacy policy and the consent withdrawn
            // (`agent-xcode help privacy`).
            Button(.privacy, systemImage: "hand.raised") { showsPrivacy = true }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .accessibilityIdentifier("counter.privacy")
{{/consent}}
{{#auth}}
            // The account: signing out, and deleting it (`agent-xcode help accounts`).
            Button(.account, systemImage: "person.crop.circle") { showsAccount = true }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .accessibilityIdentifier("counter.account")
{{/auth}}
        }
        .padding()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
{{#consent}}
        .sheet(isPresented: $showsPrivacy) { PrivacySettings(consent: consent) }
{{/consent}}
{{#auth}}
        .sheet(isPresented: $showsAccount) { AccountScreen(account: account) }
{{/auth}}
    }
}

{{#consent}}
{{#auth}}
#Preview { CounterScreen(consent: Consent(terms: appTerms)).environment(Account(backend: appBackend, store: MemoryTokenStore())) }
{{/auth}}
{{^auth}}
#Preview { CounterScreen(consent: Consent(terms: appTerms)) }
{{/auth}}
{{/consent}}
{{^consent}}
{{#auth}}
#Preview { CounterScreen().environment(Account(backend: appBackend, store: MemoryTokenStore())) }
{{/auth}}
{{^auth}}
#Preview { CounterScreen() }
{{/auth}}
{{/consent}}
