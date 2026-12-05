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

    var body: some Scene {
        WindowGroup {
{{#consent}}
            if consent.state == .undecided {
                ConsentScreen(consent: consent)
                    .frame(minWidth: ConsentScreen.minimumSize.width, minHeight: ConsentScreen.minimumSize.height)
            } else {
                CounterScreen(model: model)
                    .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
            }
{{/consent}}
{{^consent}}
            CounterScreen(model: model)
                .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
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
        // The privacy settings, in the app's Settings window (`agent-xcode help privacy`).
        Settings { PrivacySettings(consent: consent).frame(minWidth: 420, minHeight: 280) }
{{/consent}}
    }
}
