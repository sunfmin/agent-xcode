import StoreKit
import SwiftUI
import {{Name}}Kit

/// The paywall: the App Store's own subscription store for `group`, which draws each plan's
/// price, period and free trial as App Review asks (Guideline 3.1.2), under the app's own words;
/// beneath it, always, the paywall's footer. Each purchase is tied to the signed-in user and
/// handed to the backend through `entitlements` (`agent-xcode help purchases`).
struct Paywall: View {
    let entitlements: EntitlementStore
    var group = appSubscriptionGroup
    var title: LocalizedStringResource = .paywallTitle
    var message: LocalizedStringResource = .paywallBody

    /// The least a Mac's sheet holds it at: the store's plans above the footer.
    nonisolated static let minimumSize = CGSize(width: 480, height: 560)

    var body: some View {
        // The footer beneath the store, never over it: the Mac's store fills the window.
        VStack(spacing: 0) {
            SubscriptionStoreView(groupID: group) {
                VStack(spacing: 8) {
                    Text(title)
                        .font(.title.bold())
                        .accessibilityIdentifier("paywall.title")
                    Text(message)
                        .accessibilityIdentifier("paywall.body")
                }
                .multilineTextAlignment(.center)
                .padding()
            }
            // Restoring goes through the backend, and closing is the footer's.
            .storeButton(.hidden, for: .restorePurchases, .cancellation)
            .inAppPurchaseOptions { _ in entitlements.appAccountToken.map { [.appAccountToken($0)] } ?? [] }
            .onInAppPurchaseCompletion { _, result in
                if case .success(let purchase) = result {
                    await entitlements.completed(StoreKitPurchaseClient.outcome(of: purchase))
                }
            }
            PaywallFooter(entitlements: entitlements)
        }
        #if os(macOS)
        .frame(minWidth: Self.minimumSize.width, minHeight: Self.minimumSize.height)
        #endif
    }
}

/// What the paywall always shows, whether the App Store answered or not: restoring purchases
/// (through the backend), managing the subscription, closing it, the terms of use and the privacy
/// policy (Guideline 3.1.2).
struct PaywallFooter: View {
    let entitlements: EntitlementStore
    @State private var managing = false
    @Environment(\.dismiss) private var dismiss

    #if os(macOS)
    /// Where a Mac user manages their subscriptions: the Mac has no sheet for it.
    private let subscriptionsPage = "https://apps.apple.com/account/subscriptions"
    #endif

    var body: some View {
        VStack(spacing: 4) {
            Button { Task { await entitlements.restore() } } label: { label(.restorePurchases) }
                .accessibilityIdentifier("paywall.restore")
            #if os(iOS)
            Button { managing = true } label: { label(.manageSubscription) }
                .accessibilityIdentifier("paywall.manage")
            #else
            Link(destination: URL(string: subscriptionsPage)!) { label(.manageSubscription) }
                .accessibilityIdentifier("paywall.manage")
            #endif
            // In a row while it fits, else a column: at the largest text sizes no word breaks.
            ViewThatFits {
                HStack(spacing: 16) { closeAndPolicies }
                VStack(spacing: 4) { closeAndPolicies }
            }
        }
        .buttonStyle(.borderless)
        .font(.footnote)
        .frame(maxWidth: .infinity)
        .padding(.bottom, 8)
        .background(.bar)
        #if os(iOS)
        .manageSubscriptionsSheet(isPresented: $managing)
        #endif
    }

    @ViewBuilder private var closeAndPolicies: some View {
        Button { dismiss() } label: { label(.done) }
            .accessibilityIdentifier("paywall.done")
        Link(destination: appPolicies.terms) { label(.terms) }
            .accessibilityIdentifier("paywall.terms")
        Link(destination: appPolicies.privacyPolicy) { label(.privacyPolicy) }
            .accessibilityIdentifier("paywall.privacy")
    }

    /// Each control's words, at least 44 points both ways, with room so the pixel grid never
    /// rounds one under.
    private func label(_ words: LocalizedStringResource) -> some View {
        Text(words).frame(minWidth: 48, minHeight: 48)
    }
}

#Preview { Paywall(entitlements: EntitlementStore(client: StoreKitPurchaseClient())) }
