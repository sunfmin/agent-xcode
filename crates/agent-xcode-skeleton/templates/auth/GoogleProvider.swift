import Foundation
import GoogleSignIn
import {{Name}}Kit

/// Sign in with Google (GoogleSignIn-iOS): its ID token, handed to the backend's `auth google`,
/// which verifies it. The client ID is `GIDClientID` in the app's Info.plist, beside the URL
/// scheme Google answers to, its reverse (`agent-xcode help accounts`).
struct GoogleProvider: AuthProvider {
    let name = "google"

    @MainActor
    func credential() async throws -> AuthCredential {
        #if canImport(UIKit)
        guard let presenting = presentingWindow()?.rootViewController else { throw NoWindow() }
        #else
        guard let presenting = presentingWindow() else { throw NoWindow() }
        #endif
        let result = try await GIDSignIn.sharedInstance.signIn(withPresenting: presenting)
        guard let token = result.user.idToken?.tokenString else { throw NoWindow() }
        return AuthCredential(provider: name, fields: ["id_token": token])
    }

    /// Hands Google the URL it opened the app with, ending its sign-in.
    @MainActor
    static func handle(_ url: URL) {
        GIDSignIn.sharedInstance.handle(url)
    }

    /// No window to show Google's sign-in over, or no token in its answer.
    struct NoWindow: Error {}
}
