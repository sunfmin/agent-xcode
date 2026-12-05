import SwiftUI
import {{Name}}Kit

/// The first launch's screen, shown before anything that reports starts: what stays on the
/// device, what is sent and to whom, the terms and the privacy policy, and the user's answer. The
/// AI processing is asked apart, off until the user turns it on (`agent-xcode help privacy`).
struct ConsentScreen: View {
    /// The smallest window the Mac shows it in, which its render tests draw too.
    nonisolated static let minimumSize = CGSize(width: 480, height: 560)

    let consent: Consent
    @State private var aiProcessing = false

    var body: some View {
        // At an accessibility text size it is longer than the screen, and scrolls; its indicator
        // is hidden, being elements that overlap the words (`agent-xcode help render`).
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                // Each element a script finds has an identifier, `<screen>.<element>`
                // (`agent-xcode help render`).
                Text(.consentTitle)
                    .font(.largeTitle.bold())
                    .accessibilityIdentifier("consent.title")
                Text(.consentBody)
                    .accessibilityIdentifier("consent.body")
                AIProcessingChoice(isOn: $aiProcessing, processor: consent.terms.aiProcessor)
                    .accessibilityIdentifier("consent.ai")
                PolicyLinks(terms: consent.terms, screen: "consent")
                VStack(spacing: 12) {
                    Button { consent.agree(aiProcessing: aiProcessing) } label: {
                        Text(.agree).frame(maxWidth: .infinity, minHeight: 44)
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("consent.agree")
                    Button { consent.decline() } label: {
                        Text(.decline).frame(maxWidth: .infinity, minHeight: 44)
                    }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier("consent.decline")
                }
            }
            .padding()
            .frame(maxWidth: 560)
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
    }
}

/// Whether the user's photos go to the AI processor, a box they tick: one element, its words
/// naming who receives them, selected while on.
struct AIProcessingChoice: View {
    @Binding var isOn: Bool
    let processor: String

    var body: some View {
        Button { isOn.toggle() } label: {
            Label {
                Text(.consentAI(processor)).multilineTextAlignment(.leading)
            } icon: {
                Image(systemName: isOn ? "checkmark.square.fill" : "square")
            }
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        }
        .buttonStyle(.borderless)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The terms and the privacy policy, each opened in the browser: on the consent screen and in the
/// settings, `screen` naming their identifiers.
struct PolicyLinks: View {
    let terms: ConsentTerms
    let screen: String

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Link(destination: terms.terms) { Text(.terms).frame(minHeight: 44) }
                .accessibilityIdentifier("\(screen).terms")
            Link(destination: terms.privacyPolicy) { Text(.privacyPolicy).frame(minHeight: 44) }
                .accessibilityIdentifier("\(screen).privacyPolicy")
        }
    }
}

#Preview { ConsentScreen(consent: Consent(terms: appTerms)) }
