import Foundation
import Observation

/// Whether the user is signed in, as the screens show it.
public enum AccountState: Equatable, Sendable {
    case signedOut
    /// Signed in with `provider` (`anonymous` for an account of this device alone).
    case signedIn(user: String, provider: String?)
{{#auth-cn}}
    /// Signed in, but without the phone number the edition requires: only the binding is shown, and
    /// only the binding sent.
    case mustBindPhone(user: String, provider: String?)

    /// Whether the account must bind a phone number before anything else.
    public var needsPhone: Bool {
        if case .mustBindPhone = self { true } else { false }
    }
{{/auth-cn}}
}

/// Where the account's deletion is: App Review asks that it can be started in the app
/// (Guideline 5.1.1(v)), and that the user learns first that a subscription goes on until they
/// cancel it with Apple (`agent-xcode help accounts`).
public enum DeletionStep: Equatable, Sendable {
    /// A subscription is billed by Apple, and deleting the account does not cancel it.
    case subscriptionNotice
    /// The last question: deleted for good, with everything it holds.
    case confirm
    case deleting
    case deleted
    /// The backend did not delete it; the account is as it was.
    case failed
}

/// The user's account, as the screens see it: signing in with a provider, signing out, and the
/// deletion, each step of it, through the `AuthClient` (`agent-xcode help accounts`).
@MainActor
@Observable
public final class Account {
    public private(set) var state: AccountState
    /// The deletion under way; nil while none is.
    public private(set) var deletion: DeletionStep?
    /// Why the last sign-in failed; nil after one that did not.
    public private(set) var failure: (any Error)?

    @ObservationIgnored public let client: AuthClient
{{#auth-cn}}
    /// Whether every account must have a phone number (`appRequiresPhone`).
    @ObservationIgnored private let requiresPhone: Bool
{{/auth-cn}}

    /// The account whose session `store` keeps, signed in at `backend` through `network`, each
    /// request attested by `attestor` when given.
{{#auth-cn}}
    /// With `requiresPhone`, an account without a phone number must bind one first.
    public init(
        backend: URL, store: any TokenStore, attestor: (any Attestor)? = nil,
        network: @escaping Network = AuthClient.urlSession, requiresPhone: Bool = false
    ) {
        client = AuthClient(
            backend: backend, store: store, attestor: attestor, network: network, requiresPhone: requiresPhone)
        self.requiresPhone = requiresPhone
        state = Self.state(of: try? store.load(), requiresPhone: requiresPhone)
    }
{{/auth-cn}}
{{^auth-cn}}
    public init(
        backend: URL, store: any TokenStore, attestor: (any Attestor)? = nil,
        network: @escaping Network = AuthClient.urlSession
    ) {
        client = AuthClient(backend: backend, store: store, attestor: attestor, network: network)
        state = Self.state(of: try? store.load())
    }
{{/auth-cn}}

    /// Gets `provider`'s credential on the device and signs in with it at the backend.
    public func signIn(with provider: some AuthProvider) async {
        do {
            let credential = try await provider.credential()
{{#auth-cn}}
            state = Self.state(of: try await client.signIn(credential), requiresPhone: requiresPhone)
{{/auth-cn}}
{{^auth-cn}}
            state = Self.state(of: try await client.signIn(credential))
{{/auth-cn}}
            failure = nil
        } catch {
            failure = error
        }
    }

{{#auth-cn}}
    /// Binds the number `phone` holds, proved by the code texted to it, to the account: then it may
    /// do anything. Refused, the account still must bind one, and `failure` says why.
    public func bindPhone(with phone: PhoneOTPProvider) async {
        do {
            try await client.bindPhone(phone.phone, code: phone.code)
            state = Self.state(of: await client.session, requiresPhone: requiresPhone)
            failure = nil
        } catch {
            failure = error
        }
    }

{{/auth-cn}}
    public func signOut() async {
        await client.signOut()
        state = .signedOut
    }

    /// Starts the deletion at its first step.
    public func startDeletion() {
        deletion = .subscriptionNotice
    }

    /// The user read that a subscription is Apple's to cancel: the last question.
    public func acknowledgeSubscription() {
        if deletion == .subscriptionNotice { deletion = .confirm }
    }

    /// The user confirmed: the backend deletes the account, and the app signs out.
    public func confirmDeletion() async {
        guard deletion == .confirm || deletion == .failed else { return }
        deletion = .deleting
        do {
            try await client.deleteAccount()
            deletion = .deleted
        } catch {
            deletion = .failed
        }
    }

    /// Leaves the deletion: cancelled before it ran, or its result seen; once deleted, signed out.
    public func endDeletion() {
        if deletion == .deleted { state = .signedOut }
        deletion = nil
    }

{{#auth-cn}}
    private static func state(of session: AuthSession?, requiresPhone: Bool) -> AccountState {
        guard let session else { return .signedOut }
        if requiresPhone, session.phone == nil { return .mustBindPhone(user: session.user, provider: session.provider) }
        return .signedIn(user: session.user, provider: session.provider)
    }
{{/auth-cn}}
{{^auth-cn}}
    private static func state(of session: AuthSession?) -> AccountState {
        guard let session else { return .signedOut }
        return .signedIn(user: session.user, provider: session.provider)
    }
{{/auth-cn}}
}

/// An account of this device alone, with no provider (App Review lets an app be used without
/// one): a key made on the device, which the backend's `auth anonymous` makes an account of.
/// Signed out or deleted, the account is gone with its key.
public struct AnonymousProvider: AuthProvider {
    public let name = "anonymous"

    public init() {}

    public func credential() async throws -> AuthCredential {
        AuthCredential(provider: name, fields: ["device_key": UUID().uuidString])
    }
}
