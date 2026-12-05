import SwiftUI
import {{Name}}Kit

/// The account: signing out, and deleting it, which App Review asks the app itself to offer
/// (Guideline 5.1.1(v)): first that a subscription is Apple's to cancel, then the last question,
/// then what came of it (`agent-xcode help accounts`).
{{#purchase}}
/// With the entitlements in its environment, it reaches the paywall (`agent-xcode help purchases`).
{{/purchase}}
{{#support}}
/// It reaches support: the feedback form, the inbox in its environment, and the edition's own way
/// (`agent-xcode help support`).
{{/support}}
struct AccountScreen: View {
    let account: Account
{{#purchase}}
    @Environment(EntitlementStore.self) private var entitlements: EntitlementStore?
    @State private var showsPaywall = false
{{/purchase}}
{{#push}}
    /// The notifications, whose device token the backend forgets before the user signs out.
    @Environment(PushNotifications.self) private var push: PushNotifications?
{{/push}}

    var body: some View {
        AuthPage {
            Text(.account)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("account.title")
            switch account.deletion {
            case nil:
{{#purchase}}
                if let entitlements {
                    Button { showsPaywall = true } label: {
                        Text(.subscription).frame(maxWidth: .infinity, minHeight: 44)
                    }
                    .buttonStyle(.borderedProminent)
                    .accessibilityIdentifier("account.subscription")
                    .sheet(isPresented: $showsPaywall) { Paywall(entitlements: entitlements) }
                }
{{/purchase}}
{{#support}}
{{#telemetry}}
                SupportSection(account: account, log: { LogBuffer.shared.lines })
{{/telemetry}}
{{^telemetry}}
                SupportSection(account: account, log: nil)
{{/telemetry}}
{{/support}}
{{#push}}
                Button { Task { if let push { await push.signOut(account) } else { await account.signOut() } } } label: {
{{/push}}
{{^push}}
                Button { Task { await account.signOut() } } label: {
{{/push}}
                    Text(.signOut).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.bordered)
                .accessibilityIdentifier("account.signOut")
                Button(role: .destructive) { account.startDeletion() } label: {
                    Text(.deleteAccount).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.bordered)
                .accessibilityIdentifier("account.delete")
            case .subscriptionNotice:
                Text(.deleteSubscription)
                    .accessibilityIdentifier("delete.subscription")
                Button { account.acknowledgeSubscription() } label: {
                    Text(.deleteContinue).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("delete.continue")
                cancel
            case .confirm, .failed:
                Text(account.deletion == .failed ? LocalizedStringResource.deleteFailed : .deleteConfirm)
                    .accessibilityIdentifier("delete.confirm")
                Button(role: .destructive) { Task { await account.confirmDeletion() } } label: {
                    Text(.deleteForever).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("delete.forever")
                cancel
            case .deleting:
                ProgressView()
                    .frame(maxWidth: .infinity)
                    .accessibilityIdentifier("delete.deleting")
            case .deleted:
                Text(.deleted)
                    .accessibilityIdentifier("delete.deleted")
                Button { account.endDeletion() } label: {
                    Text(.done).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("delete.done")
            }
        }
    }

    private var cancel: some View {
        Button { account.endDeletion() } label: {
            Text(.cancel).frame(maxWidth: .infinity, minHeight: 44)
        }
        .buttonStyle(.bordered)
        .accessibilityIdentifier("delete.cancel")
    }
}

#Preview { AccountScreen(account: Account(backend: appBackend, store: MemoryTokenStore())) }
