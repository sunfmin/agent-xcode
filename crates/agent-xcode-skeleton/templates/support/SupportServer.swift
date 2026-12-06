import Foundation

/// What the user sends support: their words, and only the attachments they ticked
/// (`agent-xcode help support`).
public struct Feedback: Equatable, Sendable {
    public let text: String
    /// The screenshots the user picked, each its file's bytes, in order; none unless they ticked them.
    public let screenshots: [Data]
    /// The app's log, redacted as it was written, sent as the diagnostics file; nil unless they
    /// ticked it.
    public let log: [String]?

    public init(text: String, screenshots: [Data] = [], log: [String]? = nil) {
        self.text = text
        self.screenshots = screenshots
        self.log = log
    }
}

/// A message of the user's inbox: support's reply to their feedback, or one of the backend's own (a
/// renewal's reminder, a notice).
public struct SupportMessage: Codable, Equatable, Identifiable, Sendable {
    public let id: Int64
    /// `reply`, support's answer to the ticket `ticket`; `system`, the backend's own.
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

/// The backend's support: it keeps each feedback as a ticket its operators answer, and the inbox of
/// each user (`agent-xcode help support`).
public protocol SupportServer: Sendable {
    /// Hands the backend `feedback`; answers the ticket it opened.
    func submit(_ feedback: Feedback) async throws -> Int64
    /// The user's messages, oldest first.
    func inbox() async throws -> [SupportMessage]
    /// Records that the user read the message `id`.
    func markRead(_ id: Int64) async throws
}

extension AuthClient: SupportServer {
    /// The backend's `support feedback`, with the access token: `multipart/form-data`, the request
    /// in its part `request`, each screenshot a part `screenshot` and the log the part
    /// `diagnostics`, a text file, each there only when the feedback holds it.
    public func submit(_ feedback: Feedback) async throws -> Int64 {
        var request = try commandRequest(backend, "support/feedback", [:])
        let form = SupportForm(feedback)
        request.setValue("multipart/form-data; boundary=\(form.boundary)", forHTTPHeaderField: "Content-Type")
        request.httpBody = form.body
        return try await answer(request, as: Submitted.self).submitted
    }

    /// The backend's `support inbox`, with the access token.
    public func inbox() async throws -> [SupportMessage] {
        try await answer(supportRequest("inbox", [:]), as: Messages.self).messages
    }

    /// The backend's `support read`, with the access token.
    public func markRead(_ id: Int64) async throws {
        _ = try await answer(supportRequest("read", ["message": id, "dry_run": false]), as: Read.self)
    }

    /// A `POST` of the backend's `support <verb>`, `fields` beside it, to the verb's path, as JSON.
    private func supportRequest(_ verb: String, _ fields: [String: Any]) throws -> URLRequest {
        var request = try commandRequest(backend, "support/\(verb)", [:])
        request.httpBody = try JSONSerialization.data(
            withJSONObject: fields.merging(["command": "support", "verb": verb]) { $1 }, options: .sortedKeys)
        return request
    }

    /// What the backend answered `request`, a refusal thrown.
    private func answer<Answer: Decodable>(_ request: URLRequest, as: Answer.Type) async throws -> Answer {
        let (data, response) = try await send(request)
        try Self.expectOK(data, response)
        return try JSONDecoder().decode(Answer.self, from: data)
    }

    private struct Submitted: Decodable { let submitted: Int64 }
    private struct Messages: Decodable { let messages: [SupportMessage] }
    private struct Read: Decodable { let read: Int64 }
}

/// A feedback as agent-cli's `support feedback` takes it over HTTP: the part `request`, the command
/// naming each file by its part's name, then each file's part, with its name and type.
struct SupportForm {
    let boundary = "support-\(UUID().uuidString)"
    private let feedback: Feedback

    init(_ feedback: Feedback) { self.feedback = feedback }

    /// The command, as the part `request` holds it.
    var command: [String: Any] {
        var command: [String: Any] = ["command": "support", "verb": "feedback", "text": feedback.text]
        if !feedback.screenshots.isEmpty { command["screenshot"] = feedback.screenshots.map { _ in "screenshot" } }
        if feedback.log != nil { command["diagnostics"] = "diagnostics" }
        return command
    }

    /// The whole body.
    var body: Data {
        var body = Data()
        let json = (try? JSONSerialization.data(withJSONObject: command, options: .sortedKeys)) ?? Data()
        append(&body, part: "request", file: nil, type: "application/json", json)
        for (index, screenshot) in feedback.screenshots.enumerated() {
            let type = imageType(screenshot)
            let file = "screenshot-\(index + 1).\(type.suffix)"
            append(&body, part: "screenshot", file: file, type: type.name, screenshot)
        }
        if let log = feedback.log {
            let lines = Data(log.joined(separator: "\n").utf8)
            append(&body, part: "diagnostics", file: "log.txt", type: "text/plain; charset=utf-8", lines)
        }
        body.append(Data("--\(boundary)--\r\n".utf8))
        return body
    }

    private func append(_ body: inout Data, part: String, file: String?, type: String, _ contents: Data) {
        let filename = file.map { "; filename=\"\($0)\"" } ?? ""
        body.append(Data("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(part)\"\(filename)\r\n".utf8))
        body.append(Data("Content-Type: \(type)\r\n\r\n".utf8))
        body.append(contents)
        body.append(Data("\r\n".utf8))
    }
}

/// The image type a picked screenshot's bytes begin with, and the suffix of its file's name: PNG,
/// JPEG, GIF or HEIC, and JPEG when they say none of them.
func imageType(_ image: Data) -> (name: String, suffix: String) {
    let head = [UInt8](image.prefix(12))
    if head.starts(with: [0x89, 0x50, 0x4e, 0x47]) { return ("image/png", "png") }
    if head.starts(with: [0x47, 0x49, 0x46]) { return ("image/gif", "gif") }
    if head.count == 12, String(decoding: head[4..<12], as: UTF8.self).hasPrefix("ftyphei") {
        return ("image/heic", "heic")
    }
    return ("image/jpeg", "jpg")
}
