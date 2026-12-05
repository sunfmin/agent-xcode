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

    func submit(_ feedback: Feedback) async throws -> String {
        if let refusing, !onlyReads { throw refusing }
        return state.withLock {
            $0.sent.append(feedback)
            return "t\($0.sent.count)"
        }
    }

    func inbox() async throws -> [SupportMessage] {
        if let refusing, !onlyReads { throw refusing }
        return state.withLock { $0.messages }
    }

    func markRead(_ id: String) async throws -> [SupportMessage] {
        if let refusing { throw refusing }
        return state.withLock {
            for index in $0.messages.indices where $0.messages[index].id == id { $0.messages[index].read = true }
            return $0.messages
        }
    }
}

let operatorReply = SupportMessage(id: "m2", kind: "reply", title: "Re: the count", body: "Fixed.", sent: 2, read: false)
let renewalNotice = SupportMessage(id: "m1", kind: "system", title: "Renewal", body: "Soon.", sent: 1, read: true)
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
    #expect(form.phase == .sent(ticket: "t2"))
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
        (200, request.url?.path() == "/support/feedback" ? #"{"ticket":"t1"}"# : "{}")
    }
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    let client = AuthClient(backend: backend, store: store, network: fake.network)

    #expect(try await client.submit(Feedback(text: "Hi")) == "t1")
    _ = try await client.submit(Feedback(text: "Hi", screenshot: pickedScreenshot, log: ["a", "b"]))

    let sent = fake.requests(to: "/support/feedback")
    #expect(body(sent[0]) == ["command": "support", "verb": "feedback", "text": "Hi"])
    #expect(
        body(sent[1]) == [
            "command": "support", "verb": "feedback", "text": "Hi", "screenshot": pickedScreenshot.base64EncodedString(),
            "log": "a\nb",
        ])
    #expect(sent.allSatisfy { bearer($0) == "Bearer a1" })
}

/// Waits, a second at most, until `condition` holds.
@MainActor
private func waitFor(_ condition: @MainActor () -> Bool) async {
    for _ in 0..<100 where !condition() { try? await Task.sleep(for: .milliseconds(10)) }
}
