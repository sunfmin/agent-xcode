import SwiftUI
import {{Name}}Kit

/// A way to sign in the sign-in screen offers, as `appSignIn` lists them (`agent-xcode help
/// accounts`).
enum SignInMethod: String, CaseIterable, Sendable {
{{#auth-cn}}
    case apple, google, anonymous, phone, wechat
{{/auth-cn}}
{{^auth-cn}}
    case apple, google, anonymous
{{/auth-cn}}

{{#auth-cn}}
    /// The provider of a way signed in with at a tap; none for the phone number and WeChat, whose
    /// providers the screen holds.
    var provider: (any AuthProvider)? {
        switch self {
        case .apple: SignInWithAppleProvider()
        case .google: GoogleProvider()
        case .anonymous: AnonymousProvider()
        case .phone, .wechat: nil
        }
    }
{{/auth-cn}}
{{^auth-cn}}
    var provider: any AuthProvider {
        switch self {
        case .apple: SignInWithAppleProvider()
        case .google: GoogleProvider()
        case .anonymous: AnonymousProvider()
        }
    }
{{/auth-cn}}
}

/// Shown while the user is signed out: a button for each way `methods` lists, Sign in with Apple
{{#auth-cn}}
/// as Apple draws it, the phone number's form, WeChat only where `wechat` is installed, and why the
/// last sign-in failed.
{{/auth-cn}}
{{^auth-cn}}
/// as Apple draws it, and why the last sign-in failed.
{{/auth-cn}}
struct SignInScreen: View {
    let account: Account
    var methods: [SignInMethod] = appSignIn
{{#auth-cn}}
    var wechat: (any WeChatLogin)? = appWeChat
    @State private var phone: PhoneOTPProvider

    init(account: Account, methods: [SignInMethod] = appSignIn, wechat: (any WeChatLogin)? = appWeChat) {
        self.account = account
        self.methods = methods
        self.wechat = wechat
        _phone = State(initialValue: PhoneOTPProvider(client: account.client))
    }

{{/auth-cn}}
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        AuthPage {
            // Each element a script finds has an identifier, `<screen>.<element>`
            // (`agent-xcode help render`).
            Text(.signInTitle)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("signIn.title")
            Text(.signInBody)
                .accessibilityIdentifier("signIn.body")
            VStack(spacing: 12) {
                ForEach(methods, id: \.self) { method in
                    switch method {
                    case .apple:
                        AppleIDButton(dark: colorScheme == .dark) { signIn(with: method) }
                            .id(colorScheme)
                            .frame(maxWidth: .infinity, minHeight: 44, maxHeight: 44)
                    case .google:
                        Button { signIn(with: method) } label: {
                            Text(.signInGoogle).frame(maxWidth: .infinity, minHeight: 44)
                        }
                        .buttonStyle(.bordered)
                        .accessibilityIdentifier("signIn.google")
                    case .anonymous:
                        Button { signIn(with: method) } label: {
                            Text(.signInAnonymous).frame(maxWidth: .infinity, minHeight: 44)
                        }
                        .buttonStyle(.borderless)
                        .accessibilityIdentifier("signIn.anonymous")
{{#auth-cn}}
                    case .phone:
                        PhoneForm(phone: phone, screen: "signIn", confirm: .phoneSignIn) {
                            Task { await account.signIn(with: phone) }
                        }
                    case .wechat:
                        if let wechat, wechat.isInstalled {
                            Button { Task { await account.signIn(with: wechat) } } label: {
                                Text(.signInWeChat).frame(maxWidth: .infinity, minHeight: 44)
                            }
                            .buttonStyle(.bordered)
                            .accessibilityIdentifier("signIn.wechat")
                        }
{{/auth-cn}}
                    }
                }
            }
            if account.failure != nil {
                Text(.signInFailed)
                    .foregroundStyle(.red)
                    .accessibilityIdentifier("signIn.failed")
            }
        }
{{#auth-cn}}
        .onOpenURL { url in
            if wechat?.handle(url) != true { GoogleProvider.handle(url) }
        }
        .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { _ = wechat?.handle($0) }
{{/auth-cn}}
{{^auth-cn}}
        .onOpenURL { GoogleProvider.handle($0) }
{{/auth-cn}}
    }

    private func signIn(with method: SignInMethod) {
{{#auth-cn}}
        guard let provider = method.provider else { return }
        Task { await account.signIn(with: provider) }
{{/auth-cn}}
{{^auth-cn}}
        Task { await account.signIn(with: method.provider) }
{{/auth-cn}}
    }
}

/// The sign-in and account screens' page: their words in a column, scrolling when, at an
/// accessibility text size, they are longer than the screen; its indicator hidden, being elements
/// that overlap the words (`agent-xcode help render`).
struct AuthPage<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) { content }
                .padding()
                .frame(maxWidth: 560)
                .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
    }
}

#Preview { SignInScreen(account: Account(backend: appBackend, store: MemoryTokenStore())) }
