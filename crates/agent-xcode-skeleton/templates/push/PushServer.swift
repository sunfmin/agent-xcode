import Foundation

/// A device's token for Apple's push service, as the backend sends a notification with it: the
/// token in hex, the app's bundle identifier (the edition's, the topic it is sent on) and the
/// environment it was issued in, `development` in a debug build, else `production`
/// (`agent-xcode help push`).
public struct DeviceToken: Codable, Equatable, Sendable {
    public let token: String
    public let topic: String
    public let environment: String

    public init(token: String, topic: String, environment: String) {
        self.token = token
        self.topic = topic
        self.environment = environment
    }

    /// The token Apple's push service handed this device, for the app running it.
    public init(_ token: Data, topic: String = Bundle.main.bundleIdentifier ?? "") {
        self.token = token.map { String(format: "%02x", $0) }.joined()
        self.topic = topic
#if DEBUG
        environment = "development"
#else
        environment = "production"
#endif
    }
}

/// The backend's push: it keeps each device token of each user, sends their notifications to
/// Apple's push service with it, and forgets it when asked (`agent-xcode help push`).
public protocol PushServer: Sendable {
    /// Keeps `token` for the signed-in user, in place of `replacing`, the device's token before it.
    func register(_ token: DeviceToken, replacing: DeviceToken?) async throws
    /// Forgets `token`: the user signs out on this device.
    func unregister(_ token: DeviceToken) async throws
}

extension AuthClient: PushServer {
    /// The backend's `push register`, with the access token: `replaces` only when the device had
    /// another token before.
    public func register(_ token: DeviceToken, replacing: DeviceToken?) async throws {
        var fields = pushFields("register", token)
        fields["replaces"] = replacing?.token
        try await pushCommand("push/register", fields)
    }

    /// The backend's `push unregister`, with the access token.
    public func unregister(_ token: DeviceToken) async throws {
        try await pushCommand("push/unregister", pushFields("unregister", token))
    }

    private func pushFields(_ verb: String, _ token: DeviceToken) -> [String: String] {
        ["command": "push", "verb": verb, "token": token.token, "topic": token.topic, "environment": token.environment]
    }

    /// Sends `fields` to `path`, a refusal thrown.
    private func pushCommand(_ path: String, _ fields: [String: String]) async throws {
        let (data, response) = try await send(commandRequest(backend, path, fields))
        try Self.expectOK(data, response)
    }
}
