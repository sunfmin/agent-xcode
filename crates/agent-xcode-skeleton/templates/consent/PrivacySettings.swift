import SwiftUI
import {{Name}}Kit

/// The privacy settings: the terms and the privacy policy, the AI processing turned on or off, and
/// the consent withdrawn, or given after it was declined (`agent-xcode help privacy`).
struct PrivacySettings: View {
    let consent: Consent

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text(.privacy)
                    .font(.largeTitle.bold())
                    .accessibilityIdentifier("privacy.title")
                PolicyLinks(terms: consent.terms, screen: "privacy")
                if case .agreed(let aiProcessing) = consent.state {
                    AIProcessingChoice(
                        isOn: Binding(get: { aiProcessing }, set: { consent.agree(aiProcessing: $0) }),
                        processor: consent.terms.aiProcessor
                    )
                    .accessibilityIdentifier("privacy.ai")
                    Button(role: .destructive) { consent.withdraw() } label: {
                        Text(.withdraw).frame(maxWidth: .infinity, minHeight: 44)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier("privacy.withdraw")
                } else {
                    Button { consent.agree(aiProcessing: false) } label: {
                        Text(.agree).frame(maxWidth: .infinity, minHeight: 44)
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("privacy.agree")
                }
            }
            .padding()
            .frame(maxWidth: 560)
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
    }
}

#Preview { PrivacySettings(consent: Consent(terms: appTerms)) }
