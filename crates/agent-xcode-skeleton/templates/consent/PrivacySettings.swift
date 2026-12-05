import SwiftUI
import {{Name}}Kit

/// The privacy settings: the terms and the privacy policy, the AI processing turned on or off, and
/// the consent withdrawn, or given after it was declined (`agent-xcode help privacy`).
struct PrivacySettings: View {
    let consent: Consent

    var body: some View {
        Form {
            Section { PolicyLinks(terms: consent.terms, screen: "privacy") }
            Section {
                if case .agreed(let aiProcessing) = consent.state {
                    Toggle(isOn: Binding(get: { aiProcessing }, set: { consent.agree(aiProcessing: $0) })) {
                        Text(.consentAI(consent.terms.aiProcessor))
                    }
                    .accessibilityIdentifier("privacy.ai")
                    Button(role: .destructive) { consent.withdraw() } label: { Text(.withdraw) }
                        .accessibilityIdentifier("privacy.withdraw")
                } else {
                    Button { consent.agree(aiProcessing: false) } label: { Text(.agree) }
                        .accessibilityIdentifier("privacy.agree")
                }
            }
        }
        .formStyle(.grouped)
        .navigationTitle(Text(.privacy))
    }
}

#Preview { PrivacySettings(consent: Consent(terms: appTerms)) }
