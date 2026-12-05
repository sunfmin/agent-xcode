import Foundation

/// A session the backend issued, as agent-cli's `session` capability answers it: a short access
/// token, sent with every request, and a refresh token, traded once for the next pair. Times are
/// milliseconds since the epoch (`agent-xcode help accounts`).
public struct AuthSession: Codable, Equatable, Sendable {
    public let user: String
    public let access: String
    public let accessExpires: Int64
    public let refresh: String
    public let refreshExpires: Int64
    /// How the user signed in (`apple`, `google`, `anonymous`): the app's to keep, never the
    /// backend's answer.
    public var provider: String?

    public init(
        user: String, access: String, accessExpires: Int64, refresh: String, refreshExpires: Int64,
        provider: String? = nil
    ) {
        self.user = user
        self.access = access
        self.accessExpires = accessExpires
        self.refresh = refresh
        self.refreshExpires = refreshExpires
        self.provider = provider
    }

    enum CodingKeys: String, CodingKey {
        case user, access, refresh, provider
        case accessExpires = "access_expires"
        case refreshExpires = "refresh_expires"
    }
}

/// What a provider got on the device to prove who the user is, handed to the backend's
/// `auth <provider>` as it is: an identity token and a code, a device's key.
public struct AuthCredential: Equatable, Sendable {
    /// The provider's name, the backend's path `/auth/<provider>`.
    public let provider: String
    public let fields: [String: String]

    public init(provider: String, fields: [String: String]) {
        self.provider = provider
        self.fields = fields
    }
}

/// One way to sign in: it only gets a credential on the device (Sign in with Apple's identity
/// token and code, Google's ID token, an anonymous device key) and never talks to the backend,
/// which `AuthClient` does.
public protocol AuthProvider: Sendable {
    var name: String { get }
    @MainActor func credential() async throws -> AuthCredential
}

/// Why the backend did not do what the app asked.
public enum AuthFailure: Error, Equatable, Sendable {
    /// No session, or the backend refused its refresh token: the user signs in again.
    case signedOut
    /// The backend refused the command, with the status and its first fault's code.
    case refused(status: Int, code: String?)
}

/// Adds the headers proving a request comes from the app on a real device (App Attest's
/// assertion): none where the device cannot.
public protocol Attestor: Sendable {
    func headers(for body: Data) async throws -> [String: String]
}

/// Sends a request and answers what came back: `URLSession`'s, or a test's fake.
public typealias Network = @Sendable (URLRequest) async throws -> (Data, URLResponse)

/// The app's client of the backend's sessions: signs in with a provider's credential, sends each
/// request with the access token, refreshes it once when the backend answers 401, however many
/// requests got 401 at once, and retries each once; signing out forgets the session even when the
/// backend cannot be reached (`agent-xcode help accounts`).
public actor AuthClient {
    public let backend: URL
    private let store: any TokenStore
    private let attestor: (any Attestor)?
    private let network: Network
    /// The network of a device: `URLSession`'s.
    public static let urlSession: Network = { try await URLSession.shared.data(for: $0) }

    /// The refresh in flight, which every request that got 401 meanwhile waits for.
    private var refreshing: Task<AuthSession, any Error>?

    public init(
        backend: URL, store: any TokenStore, attestor: (any Attestor)? = nil,
        network: @escaping Network = AuthClient.urlSession
    ) {
        self.backend = backend
        self.store = store
        self.attestor = attestor
        self.network = network
    }

    /// The session kept in the store; nil when signed out.
    public var session: AuthSession? { try? store.load() }

    /// Hands `credential` to the backend's `auth <provider>` and keeps the session it answers.
    @discardableResult
    public func signIn(_ credential: AuthCredential) async throws -> AuthSession {
        let fields = credential.fields.merging(["command": "auth", "verb": credential.provider]) { $1 }
        let (data, response) = try await post("auth/\(credential.provider)", fields)
        try Self.expectOK(data, response)
        var session = try JSONDecoder().decode(AuthSession.self, from: data)
        session.provider = credential.provider
        try store.save(session)
        return session
    }

    /// Sends `request` with the access token; on 401, refreshes the session and sends it once
    /// more. Throws `signedOut` when there is no session or the backend refused its refresh.
    public func send(_ request: URLRequest) async throws -> (Data, HTTPURLResponse) {
        guard let session else { throw AuthFailure.signedOut }
        let answered = try await authorized(request, access: session.access)
        guard answered.1.statusCode == 401 else { return answered }
        let renewed = try await renewed(after: session)
        return try await authorized(request, access: renewed.access)
    }

    /// Trades the refresh token for the next pair, once however many callers ask meanwhile.
    public func refresh() async throws -> AuthSession {
        if let refreshing { return try await refreshing.value }
        guard let current = session else { throw AuthFailure.signedOut }
        let task = Task { try await rotate(current) }
        refreshing = task
        defer { refreshing = nil }
        return try await task.value
    }

    /// Ends the session: forgotten here first, then logged out at the backend if it answers.
    public func signOut() async {
        let ended = session
        try? store.clear()
        guard let ended else { return }
        _ = try? await post("session/logout", ["command": "session", "verb": "logout", "refresh": ended.refresh])
    }

    /// Asks the backend's `account delete` to delete the user's account and everything it holds
    /// (revoking the Sign in with Apple token too, which only the backend holds), then forgets the
    /// session.
    public func deleteAccount() async throws {
        let (data, response) = try await send(
            commandRequest(backend, "account/delete", ["command": "account", "verb": "delete"]))
        try Self.expectOK(data, response)
        try? store.clear()
    }

    /// The session another caller refreshed since `stale` got 401, else a refresh of its own.
    private func renewed(after stale: AuthSession) async throws -> AuthSession {
        if let current = session, current.access != stale.access { return current }
        return try await refresh()
    }

    private func rotate(_ current: AuthSession) async throws -> AuthSession {
        let (data, response) = try await post(
            "session/refresh", ["command": "session", "verb": "refresh", "refresh": current.refresh])
        guard (200..<300).contains(response.statusCode) else {
            // A refresh token refused (expired, ended, reused) is a session gone for good.
            if (400..<500).contains(response.statusCode) {
                try? store.clear()
                throw AuthFailure.signedOut
            }
            try Self.expectOK(data, response)
            throw AuthFailure.refused(status: response.statusCode, code: nil)
        }
        var renewed = try JSONDecoder().decode(AuthSession.self, from: data)
        renewed.provider = current.provider
        try store.save(renewed)
        return renewed
    }

    /// Sends agent-cli's command `fields` to `path`, with no access token: a sign-in or a session's.
    private func post(_ path: String, _ fields: [String: String]) async throws -> (Data, HTTPURLResponse) {
        try await authorized(commandRequest(backend, path, fields), access: nil)
    }

    private func authorized(_ request: URLRequest, access: String?) async throws -> (Data, HTTPURLResponse) {
        var request = request
        if let access { request.setValue("Bearer \(access)", forHTTPHeaderField: "Authorization") }
        if let attestor {
            for (name, value) in try await attestor.headers(for: request.httpBody ?? Data()) {
                request.setValue(value, forHTTPHeaderField: name)
            }
        }
        let (data, response) = try await network(request)
        guard let response = response as? HTTPURLResponse else { throw URLError(.badServerResponse) }
        return (data, response)
    }

    /// Throws the refusal `data` holds unless `response` is a success.
    private static func expectOK(_ data: Data, _ response: HTTPURLResponse) throws {
        guard !(200..<300).contains(response.statusCode) else { return }
        if response.statusCode == 401 { throw AuthFailure.signedOut }
        let refused = try? JSONDecoder().decode(Refused.self, from: data)
        throw AuthFailure.refused(status: response.statusCode, code: refused?.faults.first?.code)
    }

    /// agent-cli's refused shape, `{"error", "faults": [{"code", …}]}`, as much as the app reads.
    private struct Refused: Decodable {
        struct Fault: Decodable { let code: String }
        let faults: [Fault]
    }
}

/// A `POST` of agent-cli's command `fields` to `path` of `backend`, as JSON: what every command
/// the app sends the backend's sessions and App Attest is.
func commandRequest(_ backend: URL, _ path: String, _ fields: [String: String]) throws -> URLRequest {
    var request = URLRequest(url: backend.appending(path: path))
    request.httpMethod = "POST"
    request.setValue("application/json", forHTTPHeaderField: "Content-Type")
    request.httpBody = try JSONEncoder().encode(fields)
    return request
}
