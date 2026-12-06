import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help support` holds of the feedback and the inbox, on the host, against a fake
// backend: an attachment goes only while its box is ticked, the inbox's unread count is the
// backend's record of what the user read, and `AuthClient` speaks agent-cli's `help support`.

/// A support backend on no network: it keeps each feedback it was sent, holds `messages`, marks one
/// read when asked, or answers `refusing` to everything (with `onlyReads`, to marking one read).
final class FakeSupportServer: SupportServer {
    private let state = Mutex<(sent: [Feedback], messages: [SupportMessage])>(([], []))
    private let refusing: (any Error)?
    private let onlyReads: Bool

    init(messages: [SupportMessage] = [], refusing: (any Error)? = nil, onlyReads: Bool = false) {
        self.refusing = refusing
        self.onlyReads = onlyReads
        state.withLock { $0.messages = messages }
    }

    var sent: [Feedback] { state.withLock { $0.sent } }

    func submit(_ feedback: Feedback) async throws -> Int64 {
        if let refusing, !onlyReads { throw refusing }
        return state.withLock {
            $0.sent.append(feedback)
            return Int64($0.sent.count)
        }
    }

    func inbox() async throws -> [SupportMessage] {
        if let refusing, !onlyReads { throw refusing }
        return state.withLock { $0.messages }
    }

    func markRead(_ id: Int64) async throws {
        if let refusing { throw refusing }
        state.withLock {
            for index in $0.messages.indices where $0.messages[index].id == id { $0.messages[index].read = true }
        }
    }
}

let renewalNotice = SupportMessage(id: 1, kind: "system", text: "Your plan renews soon.", at: 1, read: true)
let operatorReply = SupportMessage(id: 2, kind: "reply", ticket: 1, text: "Fixed.", at: 2, read: false)
let pickedScreenshot = Data([0x89, 0x50, 0x4e, 0x47])
let anotherScreenshot = Data([0xff, 0xd8, 0xff, 0xe0])

@MainActor
@Test func pickedScreenshotsAndTheLogGoOnlyWhileTheirBoxesAreTicked() async {
    let server = FakeSupportServer()
    let form = FeedbackForm(log: { ["line 1", "line 2"] })
    form.text = "  It counts twice.\n"
    form.screenshots = [pickedScreenshot, anotherScreenshot]

    #expect(form.attachesScreenshots)
    #expect(form.attachesLog == false)
    form.attachesScreenshots = false
    await form.send(to: server)
    form.attachesScreenshots = true
    form.attachesLog = true
    await form.send(to: server)

    #expect(
        server.sent == [
            Feedback(text: "It counts twice."),
            Feedback(
                text: "It counts twice.", screenshots: [pickedScreenshot, anotherScreenshot],
                log: ["line 1", "line 2"]),
        ])
    #expect(form.phase == .sent(ticket: 2))
}

@MainActor
@Test func anAppWithoutALogAttachesNoneAndNothingEmptyIsSent() async {
    let server = FakeSupportServer()
    let form = FeedbackForm()
    form.attachesLog = true
    form.text = " \n"

    #expect(form.canSend == false)
    await form.send(to: server)
    form.text = "Hello"
    await form.send(to: server)

    #expect(server.sent == [Feedback(text: "Hello")])
}

@MainActor
@Test func feedbackTheBackendRefusedCanBeSentAgain() async {
    let form = FeedbackForm()
    form.text = "Hello"

    await form.send(to: FakeSupportServer(refusing: URLError(.notConnectedToInternet)))

    #expect(form.phase == .failed)
    #expect(form.canSend)
}

@MainActor
@Test func theInboxCountsWhatTheUserHasNotReadAndReadingItTellsTheBackend() async throws {
    let server = FakeSupportServer(messages: [renewalNotice, operatorReply])
    let inbox = Inbox()
    let running = Task { await inbox.start(server: server) }
    await waitFor { inbox.messages.count == 2 }

    #expect(inbox.messages.map(\.id) == [2, 1])
    #expect(inbox.unread == 1)
    await inbox.read(operatorReply)

    #expect(inbox.unread == 0)
    #expect(try await server.inbox().allSatisfy(\.read))
    running.cancel()
}

@MainActor
@Test func aReadTheBackendRefusedLeavesTheMessageUnread() async {
    let server = FakeSupportServer(messages: [operatorReply], refusing: URLError(.timedOut), onlyReads: true)
    let inbox = Inbox()
    let running = Task { await inbox.start(server: server) }
    await waitFor { inbox.unread == 1 }

    await inbox.read(operatorReply)

    #expect(inbox.unread == 1)
    #expect(inbox.failure != nil)
    running.cancel()
}

@MainActor
@Test func signedOutTheMessagesAreForgotten() async {
    let inbox = Inbox()
    let running = Task { await inbox.start(server: FakeSupportServer(messages: [operatorReply])) }
    await waitFor { inbox.unread == 1 }

    running.cancel()
    await waitFor { inbox.messages.isEmpty }

    #expect(inbox.unread == 0)
}

/// A backend answering agent-cli's `support` commands in its shapes (agent-cli's `help support`):
/// each feedback opens the next ticket, and the inbox holds `messages` until one is read.
final class ContractBackend: Sendable {
    private let held: Mutex<(tickets: Int64, messages: [SupportMessage])>

    init(messages: [SupportMessage]) {
        held = Mutex((0, messages))
    }

    var fake: FakeBackend {
        FakeBackend { request in self.answer(request) }
    }

    private func answer(_ request: URLRequest) -> (Int, String) {
        switch request.url?.path() {
        case "/support/feedback":
            let ticket = held.withLock { $0.tickets += 1; return $0.tickets }
            let files = formParts(request).count - 1
            let opened = #"{"submitted":\#(ticket),"attachments":\#(files),"changed":true,"undo":null"#
            return (200, opened + #","irreversible":"feedback is never withdrawn"}"#)
        case "/support/inbox":
            let messages = held.withLock { $0.messages }
            let listed = messages.map { message in
                let ticket = message.ticket.map(String.init) ?? "null"
                let what = #""kind":"\#(message.kind)","ticket":\#(ticket),"text":"\#(message.text)""#
                return #"{"id":\#(message.id),\#(what),"at":\#(message.at),"read":\#(message.read)}"#
            }
            let unread = messages.count(where: { !$0.read })
            return (200, #"{"messages":[\#(listed.joined(separator: ","))],"unread":\#(unread)}"#)
        case "/support/read":
            let id = (json(request)["message"] as? NSNumber)?.int64Value
            let found = held.withLock { held in
                guard let index = held.messages.firstIndex(where: { $0.id == id }) else { return false }
                held.messages[index].read = true
                return true
            }
            guard found else {
                return (404, #"{"error":"no such message","faults":[{"code":"no_message","message":"","fix":""}]}"#)
            }
            return (200, #"{"read":\#(id ?? 0),"changed":true,"undo":null,"irreversible":"read"}"#)
        default:
            return (404, #"{"error":"no such path","faults":[{"code":"unknown_path","message":"","fix":""}]}"#)
        }
    }
}

@MainActor
@Test func theFormSendsSeveralScreenshotsAndTheLogAsFilesOfAgentCliSupportFeedback() async throws {
    let fake = ContractBackend(messages: []).fake
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    let client = AuthClient(backend: backend, store: store, network: fake.network)
    let form = FeedbackForm(log: { ["launched", "counted twice"] })
    form.text = "It counts twice."
    form.screenshots = [pickedScreenshot, anotherScreenshot]
    form.attachesLog = true

    await form.send(to: client)
    form.attachesScreenshots = false
    form.attachesLog = false
    await form.send(to: client)

    #expect(form.phase == .sent(ticket: 2))
    let sent = fake.requests(to: "/support/feedback")
    #expect(sent.allSatisfy { bearer($0) == "Bearer a1" })
    let all = formParts(sent[0])
    #expect(all.map(\.name) == ["request", "screenshot", "screenshot", "diagnostics"])
    #expect(
        NSDictionary(dictionary: try #require(all.first).object)
            == [
                "command": "support", "verb": "feedback", "text": "It counts twice.",
                "screenshot": ["screenshot", "screenshot"], "diagnostics": "diagnostics",
            ])
    #expect(all[1].data == pickedScreenshot && all[1].type == "image/png")
    #expect(all[2].data == anotherScreenshot && all[2].type == "image/jpeg")
    #expect(all[3].data == Data("launched\ncounted twice".utf8) && all[3].file == "log.txt")
    #expect(all.dropFirst().allSatisfy { $0.file != nil })
    let bare = formParts(sent[1])
    #expect(bare.map(\.name) == ["request"])
    #expect(
        NSDictionary(dictionary: try #require(bare.first).object)
            == ["command": "support", "verb": "feedback", "text": "It counts twice."])
}

@MainActor
@Test func theInboxReadsAgentCliSupportInboxAndMarksAMessageReadThere() async throws {
    let fake = ContractBackend(messages: [renewalNotice, operatorReply]).fake
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    let client = AuthClient(backend: backend, store: store, network: fake.network)
    let inbox = Inbox()
    let running = Task { await inbox.start(server: client) }
    await waitFor { inbox.messages.count == 2 }

    #expect(inbox.messages == [operatorReply, renewalNotice])
    await inbox.read(operatorReply)

    #expect(inbox.unread == 0)
    #expect(
        NSDictionary(dictionary: json(try #require(fake.requests(to: "/support/read").first)))
            == ["command": "support", "verb": "read", "message": 2, "dry_run": false])
    let listed = try #require(fake.requests(to: "/support/inbox").first)
    #expect(NSDictionary(dictionary: json(listed)) == ["command": "support", "verb": "inbox"])
    #expect(fake.requests(to: "/support/inbox").allSatisfy { bearer($0) == "Bearer a1" })
    running.cancel()
}

/// The JSON object a request's body holds.
func json(_ request: URLRequest) -> [String: Any] {
    json(request.httpBody ?? Data())
}

func json(_ data: Data) -> [String: Any] {
    (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
}

/// One part of a `multipart/form-data` body: its name, its file's name, its type and its bytes.
struct FormPart {
    let name: String
    let file: String?
    let type: String?
    let data: Data

    var object: [String: Any] { json(data) }
}

/// The parts of a `multipart/form-data` request, as a server reads them.
func formParts(_ request: URLRequest) -> [FormPart] {
    let type = request.value(forHTTPHeaderField: "Content-Type") ?? ""
    guard let boundary = type.components(separatedBy: "boundary=").last, type.hasPrefix("multipart/form-data"),
        let body = request.httpBody
    else { return [] }
    let delimiter = Data("--\(boundary)".utf8)
    var parts: [FormPart] = []
    var rest = body[...]
    while let start = rest.range(of: delimiter) {
        rest = rest[start.upperBound...]
        guard rest.starts(with: Data("\r\n".utf8)), let end = rest.range(of: delimiter) else { break }
        let part = rest[rest.startIndex + 2..<end.lowerBound].dropLast(2)
        guard let split = part.range(of: Data("\r\n\r\n".utf8)) else { break }
        let head = String(decoding: part[..<split.lowerBound], as: UTF8.self)
        let field = { (key: String) in
            head.components(separatedBy: "\(key)=\"").dropFirst().first?.components(separatedBy: "\"").first
        }
        let type = head.components(separatedBy: "\r\n").first { $0.hasPrefix("Content-Type: ") }?.dropFirst(14)
        parts.append(
            FormPart(
                name: field("name") ?? "", file: field("filename"), type: type.map(String.init),
                data: Data(part[split.upperBound...])))
    }
    return parts
}

/// Waits, a second at most, until `condition` holds.
@MainActor
private func waitFor(_ condition: @MainActor () -> Bool) async {
    for _ in 0..<100 where !condition() { try? await Task.sleep(for: .milliseconds(10)) }
}
