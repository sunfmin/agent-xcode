import AgentXcodeRenderTesting
import Foundation
import Synchronization
import SwiftUI
import Testing
import {{Name}}Kit

#if os(iOS)
@testable import {{Name}}
#else
@testable import {{Name}}Mac
#endif

/// An App Store on no network that holds nothing and counts each restore.
final class RestoringAppStore: PurchaseClient {
    private let restores = Mutex(0)

    var restored: Int { restores.withLock { $0 } }

    func updates() -> AsyncStream<PurchasedTransaction> { AsyncStream { _ in } }
    func purchase(_ productID: String, appAccountToken: UUID) async throws -> PurchaseOutcome { .cancelled }
    func restore() async throws { restores.withLock { $0 += 1 } }
    func currentEntitlements() async -> [PurchasedTransaction] { [] }
}

/// The paywall's footer across `agent-xcode help render`'s matrix, on each platform: restoring
/// purchases, managing the subscription, closing it, the terms and the privacy policy, and
/// restoring through accessibility. The store above it is the App Store's own, drawn from the App
/// Store's answer, which no render waits for (`agent-xcode help purchases`).
@MainActor
@Suite(.serialized)
struct PaywallRenderTests {
    @Test(arguments: Case.all)
    func thePaywallRestoresAndLinksTheTermsAndThePrivacyPolicy(_ row: Case) async {
        let store = RestoringAppStore()
        let entitlements = EntitlementStore(client: store)
        let restore = word(.restorePurchases, in: row.language)
        let rendered = await render(
            "paywall-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate(restore)
                await screen.settle(Settle { _ in store.restored == 1 })
            },
            of: { shown(PaywallFooter(entitlements: entitlements), in: row) })

        #expect(store.restored == 1)
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == ["paywall.restore", "paywall.manage", "paywall.done", "paywall.terms", "paywall.privacy"],
            "\(rendered.identified)")
        let controls = [restore] + [LocalizedStringResource.manageSubscription, .done, .terms, .privacyPolicy].map {
            word($0, in: row.language)
        }
        expectLaidOut(rendered, in: row.size, controls: controls, minimumControl: minimumControl, scrolls: true)
    }
}
