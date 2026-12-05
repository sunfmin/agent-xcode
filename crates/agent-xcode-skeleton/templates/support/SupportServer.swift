import Foundation

/// What the user sends support: their words, and only the attachments they ticked
/// (`agent-xcode help support`).
public struct Feedback: Equatable, Sendable {
    public let text: String
    /// The screenshot the user picked, as its file's bytes; nil unless they ticked it.
    public let screenshot: Data?
    /// The app's log, redacted as it was written; nil unless they ticked it.
    public let log: [String]?

    public init(text: String, screenshot: Data? = nil, log: [String]? = nil) {
        self.text = text
        self.screenshot = screenshot
        self.log = log
    }
}

/// A message of the user's inbox: an operator's reply to their feedback, or one the system sent (a
/// renewal's reminder, a notice).
public struct SupportMessage: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    /// `reply`, an operator's answer; `system`, the system's.
    public let kind: String
    public let title: String
    public let body: String
    /// When it was sent, in milliseconds since the epoch.
    public let sent: Int64
    /// Whether the user has read it: the backend's record, the same on each of their devices.
    public var read: Bool

    public init(id: String, kind: String, title: String, body: String, sent: Int64, read: Bool) {
        self.id = id
        self.kind = kind
        self.title = title
        self.body = body
        self.sent = sent
        self.read = read
    }
}

/// The backend's support: it keeps each feedback as a ticket its operators read, and the inbox of
/// each user (`agent-xcode help support`).
public protocol SupportServer: Sendable {
    /// Hands the backend `feedback`; answers its ticket's id.
    func submit(_ feedback: Feedback) async throws -> String
    /// The user's messages, newest first.
    func inbox() async throws -> [SupportMessage]
    /// Records that the user read the message `id`; answers their messages as the backend now
    /// holds them.
    func markRead(_ id: String) async throws -> [SupportMessage]
}

extension AuthClient: SupportServer {
    /// The backend's `support feedback`, with the access token: each attachment a field only when
    /// the feedback holds it, the screenshot in base64 and the log one line after another.
    public func submit(_ feedback: Feedback) async throws -> String {
        var fields = ["command": "support", "verb": "feedback", "text": feedback.text]
        fields["screenshot"] = feedback.screenshot?.base64EncodedString()
        fields["log"] = feedback.log?.joined(separator: "\n")
        return try await answer("support/feedback", fields, as: Ticket.self).ticket
    }

    /// The backend's `support inbox`, with the access token.
    public func inbox() async throws -> [SupportMessage] {
        try await answer("support/inbox", ["command": "support", "verb": "inbox"], as: Messages.self).messages
    }

    /// The backend's `support read`, with the access token.
    public func markRead(_ id: String) async throws -> [SupportMessage] {
        try await answer("support/read", ["command": "support", "verb": "read", "id": id], as: Messages.self).messages
    }

    /// What the backend answered `fields` sent to `path`, a refusal thrown.
    private func answer<Answer: Decodable>(
        _ path: String, _ fields: [String: String], as: Answer.Type
    ) async throws -> Answer {
        let (data, response) = try await send(commandRequest(backend, path, fields))
        try Self.expectOK(data, response)
        return try JSONDecoder().decode(Answer.self, from: data)
    }

    private struct Ticket: Decodable { let ticket: String }
    private struct Messages: Decodable { let messages: [SupportMessage] }
}
