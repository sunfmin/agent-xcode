import AuthenticationServices
import SwiftUI
import {{Name}}Kit

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Sign in with Apple: the identity token and the authorization code, both handed to the backend's
/// `auth apple`, which verifies the token and trades the code for Apple's refresh token, the one
/// it revokes when the account is deleted (`agent-xcode help accounts`).
struct SignInWithAppleProvider: AuthProvider {
    let name = "apple"

    @MainActor
    func credential() async throws -> AuthCredential {
        let request = ASAuthorizationAppleIDProvider().createRequest()
        let authorization = try await AppleAuthorization().perform(request)
        guard let apple = authorization.credential as? ASAuthorizationAppleIDCredential,
            let token = apple.identityToken.flatMap({ String(data: $0, encoding: .utf8) }),
            let code = apple.authorizationCode.flatMap({ String(data: $0, encoding: .utf8) })
        else { throw ASAuthorizationError(.invalidResponse) }
        return AuthCredential(provider: name, fields: ["identity_token": token, "authorization_code": code])
    }
}

/// One run of Sign in with Apple's sheet, answered once.
@MainActor
private final class AppleAuthorization: NSObject, @MainActor ASAuthorizationControllerDelegate,
    @MainActor ASAuthorizationControllerPresentationContextProviding
{
    private var continuation: CheckedContinuation<ASAuthorization, any Error>?
    private var controller: ASAuthorizationController?

    func perform(_ request: ASAuthorizationRequest) async throws -> ASAuthorization {
        try await withCheckedThrowingContinuation { continuation in
            self.continuation = continuation
            let controller = ASAuthorizationController(authorizationRequests: [request])
            controller.delegate = self
            controller.presentationContextProvider = self
            self.controller = controller
            controller.performRequests()
        }
    }

    func authorizationController(
        controller: ASAuthorizationController, didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        continuation?.resume(returning: authorization)
        continuation = nil
    }

    func authorizationController(controller: ASAuthorizationController, didCompleteWithError error: any Error) {
        continuation?.resume(throwing: error)
        continuation = nil
    }

    func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
        presentingWindow() ?? ASPresentationAnchor()
    }
}

/// The window a provider's sheet is shown over: the key window.
@MainActor
func presentingWindow() -> ASPresentationAnchor? {
    #if canImport(UIKit)
    UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows).first(where: \.isKeyWindow)
    #else
    NSApplication.shared.keyWindow
    #endif
}

/// Apple's own Sign in with Apple button, as App Review asks it to look (Guideline 4.8): black,
/// or white on a dark background.
@MainActor
struct AppleIDButton {
    let dark: Bool
    let action: @MainActor () -> Void

    func makeCoordinator() -> Coordinator { Coordinator() }

    private func made(_ coordinator: Coordinator) -> ASAuthorizationAppleIDButton {
        let button = ASAuthorizationAppleIDButton(type: .continue, style: dark ? .white : .black)
        button.setAccessibilityIdentifier("signIn.apple")
        coordinator.action = action
        return button
    }

    @MainActor
    final class Coordinator: NSObject {
        var action: @MainActor () -> Void = {}
        @objc func fire() { action() }
    }
}

#if canImport(UIKit)
extension AppleIDButton: UIViewRepresentable {
    func makeUIView(context: Context) -> ASAuthorizationAppleIDButton {
        let button = made(context.coordinator)
        button.addTarget(context.coordinator, action: #selector(Coordinator.fire), for: .touchUpInside)
        return button
    }

    func updateUIView(_ button: ASAuthorizationAppleIDButton, context: Context) {
        context.coordinator.action = action
    }
}

extension UIView {
    fileprivate func setAccessibilityIdentifier(_ identifier: String) { accessibilityIdentifier = identifier }
}
#else
extension AppleIDButton: NSViewRepresentable {
    func makeNSView(context: Context) -> ASAuthorizationAppleIDButton {
        let button = made(context.coordinator)
        button.target = context.coordinator
        button.action = #selector(Coordinator.fire)
        return button
    }

    func updateNSView(_ button: ASAuthorizationAppleIDButton, context: Context) {
        context.coordinator.action = action
    }
}
#endif
