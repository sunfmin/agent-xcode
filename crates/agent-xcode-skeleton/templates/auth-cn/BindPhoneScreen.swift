import SwiftUI
import {{Name}}Kit

/// Shown while the account has no phone number and the edition requires one: binding one is all
/// the user can do, or sign out (`agent-xcode help accounts`).
struct BindPhoneScreen: View {
    let account: Account
    @State private var phone: PhoneOTPProvider

    init(account: Account, now: @escaping @Sendable () -> Date = { Date() }) {
        self.account = account
        _phone = State(initialValue: PhoneOTPProvider(client: account.client, now: now))
    }

    var body: some View {
        AuthPage {
            Text(.bindPhoneTitle)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("bindPhone.title")
            Text(.bindPhoneBody)
                .accessibilityIdentifier("bindPhone.body")
            PhoneForm(phone: phone, screen: "bindPhone", confirm: .bindPhone) {
                Task { await account.bindPhone(with: phone) }
            }
            if account.failure != nil {
                Text(.signInFailed)
                    .foregroundStyle(.red)
                    .accessibilityIdentifier("bindPhone.failed")
            }
            Button { Task { await account.signOut() } } label: {
                Text(.signOut).frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.borderless)
            .accessibilityIdentifier("bindPhone.signOut")
        }
    }
}

#Preview { BindPhoneScreen(account: Account(backend: appBackend, store: MemoryTokenStore(), requiresPhone: true)) }
