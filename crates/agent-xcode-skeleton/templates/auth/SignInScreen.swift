import SwiftUI
import {{Name}}Kit

/// A way to sign in the sign-in screen offers, as `appSignIn` lists them (`agent-xcode help
/// accounts`).
enum SignInMethod: String, CaseIterable, Sendable {
    case apple, google, anonymous

    var provider: any AuthProvider {
        switch self {
        case .apple: SignInWithAppleProvider()
        case .google: GoogleProvider()
        case .anonymous: AnonymousProvider()
        }
    }
}

/// Shown while the user is signed out: a button for each way `methods` lists, Sign in with Apple
/// as Apple draws it, and why the last sign-in failed.
struct SignInScreen: View {
    let account: Account
    var methods: [SignInMethod] = appSignIn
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
                    }
                }
            }
            if account.failure != nil {
                Text(.signInFailed)
                    .foregroundStyle(.red)
                    .accessibilityIdentifier("signIn.failed")
            }
        }
        .onOpenURL { GoogleProvider.handle($0) }
    }

    private func signIn(with method: SignInMethod) {
        Task { await account.signIn(with: method.provider) }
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
