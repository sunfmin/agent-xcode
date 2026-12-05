import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help push` holds of the notifications, on the host, against a fake system and a
// fake backend: nothing is asked or registered before the user agrees, launch asks only quietly, a
// token is registered once however often it is handed over, and signing out unregisters it.

/// The system's notifications on no device: it records what it was asked, and grants each request.
@MainActor
final class FakeNotifier: Notifier {
    var status = PushAuthorization.notDetermined
    /// Each request's `provisional`, in order.
    var asked: [Bool] = []
    var registrations = 0

    func authorization() async -> PushAuthorization { status }

    func requestAuthorization(provisional: Bool) async throws {
        asked.append(provisional)
        status = provisional ? .provisional : .authorized
    }

    func registerForRemoteNotifications() { registrations += 1 }
}

/// A push backend on no network: it records each registration it was sent.
final class FakePushServer: PushServer {
    private let sent = Mutex<[String]>([])

    var calls: [String] { sent.withLock { $0 } }

    func register(_ token: DeviceToken, replacing: DeviceToken?) async throws {
        sent.withLock { $0.append("register \(token.token)" + (replacing.map { " replacing \($0.token)" } ?? "")) }
    }

    func unregister(_ token: DeviceToken) async throws {
        sent.withLock { $0.append("unregister \(token.token)") }
    }
}

let firstToken = DeviceToken(Data([0x0a, 0xbc]), topic: "com.example.app")
let secondToken = DeviceToken(Data([0xff, 0x01]), topic: "com.example.app")

@MainActor
@Test func beforeTheUserAgreesNothingIsAskedOrRegistered() async {
    let notifier = FakeNotifier()
    let server = FakePushServer()
    let consent = Consent(terms: terms, defaults: freshDefaults())
    let push = PushNotifications(notifier: notifier, defaults: freshDefaults())

    push.start(server: server, user: "u1", consent: consent)
    await push.received(firstToken)

    #expect(server.calls.isEmpty)
    #expect(notifier.asked.isEmpty && notifier.registrations == 0)
    consent.agree(aiProcessing: false)
    await waitFor { server.calls.count == 1 }

    #expect(server.calls == ["register 0abc"])
    #expect(notifier.asked == [true])
    #expect(push.authorization == .provisional)
}

@MainActor
@Test func aTokenIsRegisteredOnceAndAChangedOneOnceMoreAcrossLaunches() async {
    let server = FakePushServer()
    let consent = Consent(terms: terms, defaults: freshDefaults())
    consent.agree(aiProcessing: false)
    let defaults = freshDefaults()
    let push = PushNotifications(notifier: FakeNotifier(), defaults: defaults)
    push.start(server: server, user: "u1", consent: consent)

    await push.received(firstToken)
    await push.received(firstToken)
    await push.received(secondToken)
    let relaunched = PushNotifications(notifier: FakeNotifier(), defaults: defaults)
    relaunched.start(server: server, user: "u1", consent: consent)
    await relaunched.received(secondToken)

    #expect(server.calls == ["register 0abc", "register ff01 replacing 0abc"])
}

@MainActor
@Test func launchAsksOnlyQuietlyAndAFeatureAsksWithThePrompt() async {
    let notifier = FakeNotifier()
    let consent = Consent(terms: terms, defaults: freshDefaults())
    consent.agree(aiProcessing: false)
    let push = PushNotifications(notifier: notifier, defaults: freshDefaults())

    push.start(server: FakePushServer(), user: "u1", consent: consent)
    await waitFor { notifier.registrations == 1 }
    #expect(notifier.asked == [true])
    await push.ask()
    await push.ask()

    #expect(notifier.asked == [true, false])
    #expect(push.authorization == .authorized)
}

@MainActor
@Test func signingOutUnregistersTheTokenWhileTheSessionStillHoldsIt() async throws {
    let fake = FakeBackend { _ in (200, "{}") }
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    let account = Account(backend: backend, store: store, network: fake.network)
    let consent = Consent(terms: terms, defaults: freshDefaults())
    consent.agree(aiProcessing: false)
    let push = PushNotifications(notifier: FakeNotifier(), defaults: freshDefaults())
    push.start(for: account, consent: consent)
    await push.received(firstToken)

    await push.signOut(account)
    await push.received(secondToken)

    let registered = fake.requests(to: "/push/register")
    let unregistered = fake.requests(to: "/push/unregister")
    #expect(registered.count == 1 && unregistered.count == 1)
    #expect(
        body(registered[0]) == [
            "command": "push", "verb": "register", "token": "0abc", "topic": "com.example.app", "environment": "development",
        ])
    #expect(body(unregistered[0])["token"] == "0abc")
    #expect(bearer(unregistered[0]) == "Bearer a1")
    #expect(fake.requests(to: "/session/logout").count == 1)
    #expect(account.state == .signedOut)
}

@Test func aNotificationLeadsToThePageItsRouteNames() {
{{#support}}
    #expect(PushRoute(payload: ["route": "inbox"]) == .inbox)
{{/support}}
    #expect(PushRoute(payload: ["route": "nowhere"]) == nil)
    #expect(PushRoute(payload: [:]) == nil)
}

/// Waits, a second at most, until `condition` holds.
@MainActor
private func waitFor(_ condition: @MainActor () -> Bool) async {
    for _ in 0..<100 where !condition() { try? await Task.sleep(for: .milliseconds(10)) }
}
