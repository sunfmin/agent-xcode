import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}App: App {
{{#consent}}
    /// The user's consent: until they answer, the consent screen, and nothing that reports starts
    /// (`agent-xcode help privacy`).
    @State private var consent = Consent(terms: appTerms)

{{/consent}}
    var body: some Scene {
{{#consent}}
        WindowGroup {
            if consent.state == .undecided {
                ConsentScreen(consent: consent)
            } else {
                CounterScreen(consent: consent)
            }
        }
{{/consent}}
{{^consent}}
        WindowGroup { CounterScreen() }
{{/consent}}
    }
}
