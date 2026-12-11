// The app side of the slow gate's `support` sample: agent-xcode's slow gate copies this into the
// sample's package tests, serves a demo backend, an agent-cli tool made `--with support`, on
// loopback, and names it in SUPPORT_BACKEND, with an operator's credential of the role `admin`
// in SUPPORT_OPERATOR. The test signs its user in through the backend's `login`, a session of its
// own; the app's own `AuthClient` sends the feedback and reads the inbox; the operator answers
// through the backend's HTTP, as its CLI would.
import Foundation
import Testing

@testable import SampleKit

/// What the slow gate named in the environment variable `name`.
private func given(_ name: String) throws -> String {
    try #require(ProcessInfo.processInfo.environment[name], "\(name) is unset: agent-xcode's slow gate sets it")
}

/// The operator's call of the backend's `path` with `fields`, its JSON answer: refused, it fails.
private func operate(_ path: String, _ fields: [String: Any]) async throws -> [String: Any] {
    let backend = try #require(URL(string: try given("SUPPORT_BACKEND")))
    var request = URLRequest(url: backend.appending(path: path))
    request.httpMethod = "POST"
    request.setValue("application/json", forHTTPHeaderField: "Content-Type")
    request.setValue(try given("SUPPORT_OPERATOR"), forHTTPHeaderField: "X-Operator-Token")
    request.httpBody = try JSONSerialization.data(withJSONObject: fields)
    let (data, response) = try await URLSession.shared.data(for: request)
    let status = (response as? HTTPURLResponse)?.statusCode
    let said = String(decoding: data, as: UTF8.self)
    try #require(status == 200, "\(path) answered \(String(describing: status)): \(said)")
    return try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
}

/// A session the backend's `login` issues this test's user, kept as the app keeps it: a client
/// that refreshes it saves the new pair here, and every client after shares this store. Each test
/// process signs in for itself: a refresh token is traded once, so one shared across processes
/// (the gate runs this suite more than once) would be `refresh_reused` in the second.
private func signedIn() async throws -> MemoryTokenStore {
    let issued = try await operate("login", ["command": "login", "user": "sample"])
    return MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: try JSONSerialization.data(withJSONObject: issued)))
}

/// The app's client of the served backend, signed in as the session `store` holds.
private func client(_ store: MemoryTokenStore) throws -> AuthClient {
    AuthClient(backend: try #require(URL(string: try given("SUPPORT_BACKEND"))), store: store)
}

/// The operator's `support reply` to `ticket`: its plan, then the plan confirmed.
private func reply(to ticket: Int64, _ text: String) async throws {
    let asked: [String: Any] = ["command": "support", "verb": "reply", "ticket": ticket, "text": text]
    let plan = try #require(try await operate("support/reply", asked)["plan_id"] as? String, "support reply answered no plan")
    _ = try await operate("support/reply", asked.merging(["confirm": plan]) { $1 })
}

@MainActor
@Test func feedbackOpensATicketItsConfirmedReplyReachesTheInboxAndAReadHolds() async throws {
    let session = try await signedIn()
    let app = try client(session)
    let form = FeedbackForm(log: { ["launched", "counted twice"] })
    form.text = "It counts twice."
    form.screenshots = [Data([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), Data([0xff, 0xd8, 0xff, 0xe0])]
    form.attachesLog = true

    await form.send(to: app)
    guard case .sent(let ticket) = form.phase else {
        Issue.record("the backend opened no ticket: \(form.phase)")
        return
    }
    try await reply(to: ticket, "Fixed in the next version.")

    let inbox = Inbox()
    let running = Task { await inbox.start(server: app, every: .seconds(3600)) }
    for _ in 0..<100 where inbox.messages.isEmpty { try await Task.sleep(for: .milliseconds(20)) }
    let replied = try #require(inbox.messages.first { $0.ticket == ticket }, "no reply to \(ticket): \(inbox.messages)")
    #expect(replied.kind == "reply" && replied.text == "Fixed in the next version." && !replied.read)

    await inbox.read(replied)
    #expect(inbox.failure == nil)
    #expect(inbox.messages.first { $0.id == replied.id }?.read == true)
    running.cancel()
    // Read again from the backend, by a client of its own on the session the app keeps: the mark
    // held there.
    #expect(try await client(session).inbox().first { $0.id == replied.id }?.read == true)
}
