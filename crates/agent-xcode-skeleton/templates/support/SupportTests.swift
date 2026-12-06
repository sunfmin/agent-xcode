import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help support` holds of the feedback and the inbox, on the host, against a fake
// backend: an attachment goes only while its box is ticked, and the inbox's unread count is the
// backend's record of what the user read.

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

    func markRead(_ id: Int64) async throws -> [SupportMessage] {
        if let refusing { throw refusing }
        return state.withLock {
            for index in $0.messages.indices where $0.messages[index].id == id { $0.messages[index].read = true }
            return $0.messages
        }
    }
}

let operatorReply = SupportMessage(id: 2, kind: "reply", ticket: 1, text: "Fixed.", at: 2, read: false)
let renewalNotice = SupportMessage(id: 1, kind: "system", text: "Renewal soon.", at: 1, read: true)
let pickedScreenshot = Data([0x89, 0x50, 0x4e, 0x47])

@MainActor
@Test func aPickedScreenshotAndTheLogGoOnlyWhileTheirBoxesAreTicked() async {
    let server = FakeSupportServer()
    let form = FeedbackForm(log: { ["line 1", "line 2"] })
    form.text = "  It counts twice.\n"
    form.screenshot = pickedScreenshot

    #expect(form.attachesScreenshot)
    #expect(form.attachesLog == false)
    form.attachesScreenshot = false
    await form.send(to: server)
    form.attachesScreenshot = true
    form.attachesLog = true
    await form.send(to: server)

    #expect(
        server.sent == [
            Feedback(text: "It counts twice."),
            Feedback(text: "It counts twice.", screenshot: pickedScreenshot, log: ["line 1", "line 2"]),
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
    let server = FakeSupportServer(messages: [operatorReply, renewalNotice])
    let inbox = Inbox()
    let running = Task { await inbox.start(server: server) }
    await waitFor { inbox.messages.count == 2 }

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

@Test func theBackendIsSentEachAttachmentOnlyWhenTheFeedbackHoldsIt() async throws {
    let fake = FakeBackend { request in
        (200, request.url?.path() == "/support/feedback" ? #"{"submitted":7,"attachments":0,"changed":true}"# : "{}")
    }
    let client = try signedIn(fake)

    #expect(try await client.submit(Feedback(text: "Hi")) == 7)
    _ = try await client.submit(Feedback(text: "Hi", screenshot: pickedScreenshot, log: ["a", "b"]))

    // agent-cli's `support feedback`: the command's JSON in the part `request`, each file a part.
    let sent = fake.requests(to: "/support/feedback")
    let bare = parts(sent[0])
    #expect(bare.map(\.name) == ["request"])
    #expect(json(bare[0].bytes) == ["command": "support", "verb": "feedback", "text": "Hi"])
    let attached = parts(sent[1])
    #expect(attached.map(\.name) == ["request", "screenshot", "diagnostics"])
    #expect(
        json(attached[0].bytes) == [
            "command": "support", "verb": "feedback", "text": "Hi", "screenshot": ["screenshot"], "diagnostics": "diagnostics",
        ])
    #expect(attached[1].type == "image/png" && attached[1].bytes == pickedScreenshot)
    #expect(attached[2].type == "text/plain" && attached[2].bytes == Data("a\nb".utf8))
    #expect(sent.allSatisfy { bearer($0) == "Bearer a1" })
}

@Test func theInboxIsTheBackendsNewestFirstAndAReadNamesTheMessage() async throws {
    let fake = FakeBackend { request in
        let inbox = #"""
            {"messages": [
              {"id": 1, "kind": "system", "ticket": null, "text": "Renewal soon.", "at": 1, "read": true},
              {"id": 2, "kind": "reply", "ticket": 1, "text": "Fixed.", "at": 2, "read": false}
            ], "unread": 1}
            """#
        return (200, request.url?.path() == "/support/read" ? #"{"read":2,"changed":true}"# : inbox)
    }
    let client = try signedIn(fake)

    #expect(try await client.inbox() == [operatorReply, renewalNotice])
    _ = try await client.markRead(2)

    let read = fake.requests(to: "/support/read")
    #expect(json(read[0].httpBody ?? Data()) == ["command": "support", "verb": "read", "message": 2, "dry_run": false])
}

/// An `AuthClient` of `fake`, signed in with the access token `a1`.
private func signedIn(_ fake: FakeBackend) throws -> AuthClient {
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    return AuthClient(backend: backend, store: store, network: fake.network)
}

/// `bytes` as JSON, to compare whatever its values' types.
private func json(_ bytes: Data) -> NSDictionary? {
    try? JSONSerialization.jsonObject(with: bytes) as? NSDictionary
}

/// The parts of `request`'s multipart body: each one's name, its type and its bytes.
private func parts(_ request: URLRequest) -> [(name: String, type: String, bytes: Data)] {
    guard let header = request.value(forHTTPHeaderField: "Content-Type"),
        let boundary = header.components(separatedBy: "boundary=").last, let body = request.httpBody
    else { return [] }
    let delimiter = Data("--\(boundary)".utf8)
    var found: [(name: String, type: String, bytes: Data)] = []
    var rest = body[...]
    while let start = rest.range(of: delimiter) {
        rest = rest[start.upperBound...]
        guard let headEnd = rest.range(of: Data("\r\n\r\n".utf8)), let next = rest.range(of: delimiter) else { break }
        let head = String(decoding: rest[..<headEnd.lowerBound], as: UTF8.self)
        let name = head.components(separatedBy: "name=\"").dropFirst().first?.components(separatedBy: "\"").first ?? ""
        let type = head.components(separatedBy: "Content-Type: ").last ?? ""
        found.append((name, type, Data(rest[headEnd.upperBound..<next.lowerBound].dropLast(2))))
        rest = rest[next.lowerBound...]
    }
    return found
}

/// Waits, a second at most, until `condition` holds.
@MainActor
private func waitFor(_ condition: @MainActor () -> Bool) async {
    for _ in 0..<100 where !condition() { try? await Task.sleep(for: .milliseconds(10)) }
}
