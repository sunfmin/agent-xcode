import AgentXcodeRenderTesting
import Foundation
import SwiftUI
import Testing
import {{Name}}Kit

@testable import {{Name}}Mac

/// Defaults of their own, empty, as on a first launch.
func firstLaunch() -> UserDefaults {
    let name = "render-\(UUID().uuidString)"
    let defaults = UserDefaults(suiteName: name)!
    defaults.removePersistentDomain(forName: name)
    return defaults
}

/// The consent screen and the privacy settings across `agent-xcode help render`'s matrix, the
/// counter's rows, each window at least the consent screen's smallest (`agent-xcode help privacy`).
@MainActor
@Suite(.serialized)
struct ConsentScreenRenderTests {
    @Test(arguments: Case.all)
    func theConsentScreenSaysWhatIsSentAndToWhomAndTakesTheAnswer(_ row: Case) async {
        let consent = Consent(terms: appTerms, defaults: firstLaunch())
        let (agree, decline) = (word(.agree, in: row.language), word(.decline, in: row.language))
        let ai = word(.consentAI(appTerms.aiProcessor), in: row.language)
        let rendered = await render(
            "consent-\(row.name)", size: size(row), style: row.style, into: pictures,
            interact: { screen in
                screen.activate(ai)
                screen.activate(agree)
                await screen.settle(Settle { _ in consent.state != .undecided })
            },
            of: { ConsentScreen(consent: consent).environment(\.locale, Locale(identifier: row.language)) })

        #expect(consent.state == .agreed(aiProcessing: true))
        #expect(rendered.says(ai))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == [
                "consent.title", "consent.body", "consent.ai", "consent.terms", "consent.privacyPolicy",
                "consent.agree", "consent.decline",
            ], "\(rendered.identified)")
        expectLaidOut(rendered, in: size(row), controls: [agree, decline], minimumControl: nil, scrolls: true)
    }

    @Test(arguments: Case.all)
    func thePrivacySettingsWithdrawTheConsent(_ row: Case) async {
        let consent = Consent(terms: appTerms, defaults: firstLaunch())
        consent.agree(aiProcessing: true)
        let withdraw = word(.withdraw, in: row.language)
        let rendered = await render(
            "privacy-\(row.name)", size: size(row), style: row.style, into: pictures,
            interact: { screen in
                screen.activate(withdraw)
                await screen.settle(Settle { _ in consent.state == .undecided })
            },
            of: {
                PrivacySettings(consent: consent).environment(\.locale, Locale(identifier: row.language))
            })

        #expect(consent.state == .undecided)
        #expect(rendered.says(word(.agree, in: row.language)))
{{^compliance}}
        #expect(Set(rendered.identifiers) == ["privacy.title", "privacy.terms", "privacy.privacyPolicy", "privacy.agree"], "\(rendered.identified)")
{{/compliance}}
{{#compliance}}
        // With a compliance page, the edition reaches it from here (`agent-xcode help compliance`).
        let compliance: Set<String> = appCompliance == nil ? [] : ["privacy.compliance"]
        #expect(
            Set(rendered.identifiers) == compliance.union(["privacy.title", "privacy.terms", "privacy.privacyPolicy", "privacy.agree"]),
            "\(rendered.identified)")
{{/compliance}}
        expectLaidOut(rendered, in: size(row), controls: [word(.agree, in: row.language)], minimumControl: nil, scrolls: true)
    }
}

/// The row's window, at least the consent screen's smallest.
func size(_ row: Case) -> CGSize {
    CGSize(width: max(row.size.width, ConsentScreen.minimumSize.width), height: max(row.size.height, ConsentScreen.minimumSize.height))
}
