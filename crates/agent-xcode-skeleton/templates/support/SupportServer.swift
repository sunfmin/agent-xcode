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

/// A message of the user's inbox, as agent-cli's `support inbox` answers it: support's reply to
/// one of their tickets, or one the system sent (a renewal's reminder, a notice).
public struct SupportMessage: Codable, Equatable, Identifiable, Sendable {
    public let id: Int64
    /// `reply`, support's answer to `ticket`; `system`, the backend's own.
    public let kind: String
    /// The ticket a reply answers; nil for a system message.
    public let ticket: Int64?
    public let text: String
    /// When it was sent, in milliseconds since the epoch.
    public let at: Int64
    /// Whether the user has read it: the backend's record, the same on each of their devices.
    public var read: Bool

    public init(id: Int64, kind: String, ticket: Int64? = nil, text: String, at: Int64, read: Bool) {
        self.id = id
        self.kind = kind
        self.ticket = ticket
        self.text = text
        self.at = at
        self.read = read
    }
}

/// The backend's support: it keeps each feedback as a ticket its operators read, and the inbox of
/// each user (`agent-xcode help support`).
public protocol SupportServer: Sendable {
    /// Hands the backend `feedback`; answers its ticket's id.
    func submit(_ feedback: Feedback) async throws -> Int64
    /// The user's messages, newest first.
    func inbox() async throws -> [SupportMessage]
    /// Records that the user read the message `id`; answers their messages as the backend now
    /// holds them.
    func markRead(_ id: Int64) async throws -> [SupportMessage]
}

extension AuthClient: SupportServer {
    /// The backend's `support feedback`, with the access token: agent-cli's multipart request, a
    /// file part for each attachment only when the feedback holds it, the log as the diagnostics.
    public func submit(_ feedback: Feedback) async throws -> Int64 {
        var files: [SupportFile] = []
        if let screenshot = feedback.screenshot {
            files.append(SupportFile(part: "screenshot", name: "screenshot", type: imageType(screenshot), bytes: screenshot))
        }
        if let log = feedback.log {
            files.append(
                SupportFile(part: "diagnostics", name: "diagnostics.log", type: "text/plain", bytes: Data(log.joined(separator: "\n").utf8)))
        }
        let request = FeedbackRequest(
            text: feedback.text,
            screenshot: files.contains { $0.part == "screenshot" } ? ["screenshot"] : nil,
            diagnostics: files.contains { $0.part == "diagnostics" } ? "diagnostics" : nil)
        var form = try commandRequest(backend, "support/feedback", request)
        let boundary = "support-\(UUID().uuidString)"
        form.setValue("multipart/form-data; boundary=\(boundary)", forHTTPHeaderField: "Content-Type")
        form.httpBody = multipart(boundary, request: form.httpBody ?? Data(), files: files)
        return try await answer(form, as: Submitted.self).submitted
    }

    /// The backend's `support inbox`, with the access token: agent-cli answers oldest first.
    public func inbox() async throws -> [SupportMessage] {
        let request = try commandRequest(backend, "support/inbox", ["command": "support", "verb": "inbox"])
        return try await answer(request, as: Messages.self).messages.reversed()
    }

    /// The backend's `support read`, with the access token, then the inbox as it now holds it.
    public func markRead(_ id: Int64) async throws -> [SupportMessage] {
        _ = try await answer(try commandRequest(backend, "support/read", ReadRequest(message: id)), as: Read.self)
        return try await inbox()
    }

    /// What the backend answered `request`, a refusal thrown.
    private func answer<Answer: Decodable>(_ request: URLRequest, as: Answer.Type) async throws -> Answer {
        let (data, response) = try await send(request)
        try Self.expectOK(data, response)
        return try JSONDecoder().decode(Answer.self, from: data)
    }

    private struct FeedbackRequest: Encodable {
        let command = "support"
        let verb = "feedback"
        let text: String
        let screenshot: [String]?
        let diagnostics: String?
    }

    private struct ReadRequest: Encodable {
        let command = "support"
        let verb = "read"
        let message: Int64
        let dryRun = false
        enum CodingKeys: String, CodingKey { case command, verb, message, dryRun = "dry_run" }
    }

    private struct Submitted: Decodable { let submitted: Int64 }
    private struct Read: Decodable { let read: Int64 }
    private struct Messages: Decodable { let messages: [SupportMessage] }
}

/// A file part of a feedback: the part it goes in, its file's name, its type and its bytes.
private struct SupportFile {
    let part: String
    let name: String
    let type: String
    let bytes: Data
}

/// agent-cli's multipart body: the part `request`, the command's JSON, then each file's part.
private func multipart(_ boundary: String, request: Data, files: [SupportFile]) -> Data {
    var body = Data()
    func part(_ name: String, file: String?, type: String, _ bytes: Data) {
        let filename = file.map { "; filename=\"\($0)\"" } ?? ""
        body.append(Data("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(name)\"\(filename)\r\n".utf8))
        body.append(Data("Content-Type: \(type)\r\n\r\n".utf8))
        body.append(bytes)
        body.append(Data("\r\n".utf8))
    }
    part("request", file: nil, type: "application/json", request)
    for file in files { part(file.part, file: file.name, type: file.type, file.bytes) }
    body.append(Data("--\(boundary)--\r\n".utf8))
    return body
}

/// The image type of a picked screenshot's bytes, by their signature: agent-cli takes only an
/// `image/…` part as a screenshot. Photos hands HEIC when it is none of the others.
func imageType(_ bytes: Data) -> String {
    let head = [UInt8](bytes.prefix(12))
    if head.starts(with: [0x89, 0x50, 0x4e, 0x47]) { return "image/png" }
    if head.starts(with: [0xff, 0xd8, 0xff]) { return "image/jpeg" }
    if head.starts(with: Array("GIF8".utf8)) { return "image/gif" }
    if head.count == 12, head[0..<4] == [0x52, 0x49, 0x46, 0x46], head[8..<12] == [0x57, 0x45, 0x42, 0x50] {
        return "image/webp"
    }
    return "image/heic"
}
