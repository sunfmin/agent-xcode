import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help accounts` holds of the session, on the host, against a fake backend: a
// refresh is sent once however many requests got 401 at once, each is retried once with the new
// token, and signing out empties the store even when the backend cannot be reached.

/// A backend on no network: it answers each path as `answer` says and keeps what it was sent.
final class FakeBackend: Sendable {
    private let sent = Mutex<[URLRequest]>([])
    private let answer: @Sendable (URLRequest) async throws -> (Int, String)

    init(answer: @escaping @Sendable (URLRequest) async throws -> (Int, String)) {
        self.answer = answer
    }

    /// What was sent to `path`.
    func requests(to path: String) -> [URLRequest] {
        sent.withLock { $0.filter { $0.url?.path() == path } }
    }

    var network: Network {
        { request in
            self.sent.withLock { $0.append(request) }
            let (status, body) = try await self.answer(request)
            let response = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: nil, headerFields: nil)!
            return (Data(body.utf8), response)
        }
    }
}

let backend = URL(string: "https://backend.example.com")!

/// The session agent-cli answers, with `access` and `refresh` tokens.
func issued(_ access: String, _ refresh: String) -> String {
    #"{"user":"u1","access":"\#(access)","access_expires":1,"refresh":"\#(refresh)","refresh_expires":2}"#
}

func bearer(_ request: URLRequest) -> String? {
    request.value(forHTTPHeaderField: "Authorization")
}

func body(_ request: URLRequest) -> [String: String] {
    (try? JSONDecoder().decode([String: String].self, from: request.httpBody ?? Data())) ?? [:]
}

let notes = URLRequest(url: backend.appending(path: "notes/list"))

/// A backend whose access token `a1` has expired: `refresh` trades `r1` for `a2`, slowly enough
/// that every request that got 401 meanwhile is waiting for it.
func expired() -> FakeBackend {
    FakeBackend { request in
        switch request.url?.path() {
        case "/session/refresh":
            try await Task.sleep(for: .milliseconds(50))
            return body(request)["refresh"] == "r1" ? (200, issued("a2", "r2")) : (401, "{}")
        default:
            return bearer(request) == "Bearer a2" ? (200, "{}") : (401, "{}")
        }
    }
}

@Test func requestsThatGet401AtOnceRefreshOnceAndEachIsRetried() async throws {
    let fake = expired()
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    let client = AuthClient(backend: backend, store: store, network: fake.network)

    let statuses = try await withThrowingTaskGroup(of: Int.self) { group in
        for _ in 0..<8 { group.addTask { try await client.send(notes).1.statusCode } }
        return try await group.reduce(into: []) { $0.append($1) }
    }

    #expect(statuses == Array(repeating: 200, count: 8))
    #expect(fake.requests(to: "/session/refresh").count == 1)
    #expect(fake.requests(to: "/notes/list").count == 16)
    #expect(try store.load()?.refresh == "r2")
}

@Test func aRefusedRefreshSignsTheUserOut() async throws {
    let fake = FakeBackend { _ in (401, #"{"error":"reused","faults":[{"code":"refresh_reused"}]}"#) }
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r0").utf8)))
    let client = AuthClient(backend: backend, store: store, network: fake.network)

    await #expect(throws: AuthFailure.signedOut) { try await client.send(notes) }
    #expect(try store.load() == nil)
    #expect(fake.requests(to: "/notes/list").count == 1)
}

@Test func signingInKeepsTheSessionAndSigningOutEmptiesTheStore() async throws {
    let fake = FakeBackend { request in
        request.url?.path() == "/auth/apple" ? (200, issued("a1", "r1")) : (503, "{}")
    }
    let store = MemoryTokenStore()
    let client = AuthClient(backend: backend, store: store, network: fake.network)

    let session = try await client.signIn(AuthCredential(provider: "apple", fields: ["identity_token": "t"]))

    #expect(session.provider == "apple")
    #expect(try store.load() == session)
    #expect(body(fake.requests(to: "/auth/apple")[0]) == ["command": "auth", "verb": "apple", "identity_token": "t"])

    await client.signOut()

    #expect(try store.load() == nil)
    #expect(body(fake.requests(to: "/session/logout")[0])["refresh"] == "r1")
    await #expect(throws: AuthFailure.signedOut) { try await client.send(notes) }
}

/// Adds a header the test can find.
struct FakeAttestor: Attestor {
    func headers(for body: Data) async throws -> [String: String] { ["X-App-Attest-Assertion": "\(body.count)"] }
}

@Test func anAnonymousAccountIsMadeOnTheDeviceAndEachRequestIsAttested() async throws {
    let fake = FakeBackend { _ in (200, issued("a1", "r1")) }
    let client = AuthClient(backend: backend, store: MemoryTokenStore(), attestor: FakeAttestor(), network: fake.network)

    let first = try await AnonymousProvider().credential()
    try await client.signIn(first)
    _ = try await client.send(notes)

    #expect(first.fields["device_key"] != (try await AnonymousProvider().credential().fields["device_key"]))
    #expect(fake.requests(to: "/auth/anonymous").count == 1)
    for request in fake.requests(to: "/auth/anonymous") + fake.requests(to: "/notes/list") {
        #expect(request.value(forHTTPHeaderField: "X-App-Attest-Assertion") != nil)
    }
}

@MainActor
@Test func theDeletionWarnsOfTheSubscriptionAsksAgainThenDeletesAndSignsOut() async throws {
    let fake = FakeBackend { request in
        request.url?.path() == "/account/delete" ? (200, "{}") : (200, issued("a1", "r1"))
    }
    let store = MemoryTokenStore()
    let account = Account(backend: backend, store: store, network: fake.network)
    await account.signIn(with: AnonymousProvider())
    #expect(account.state == .signedIn(user: "u1", provider: "anonymous"))

    account.startDeletion()
    #expect(account.deletion == .subscriptionNotice)
    await account.confirmDeletion()
    #expect(fake.requests(to: "/account/delete").isEmpty)

    account.acknowledgeSubscription()
    #expect(account.deletion == .confirm)
    await account.confirmDeletion()

    #expect(account.deletion == .deleted)
    #expect(bearer(fake.requests(to: "/account/delete")[0]) == "Bearer a1")
    #expect(try store.load() == nil)
    account.endDeletion()
    #expect(account.state == .signedOut)
}

@MainActor
@Test func aDeletionTheBackendRefusesKeepsTheAccount() async throws {
    let fake = FakeBackend { request in
        request.url?.path() == "/account/delete" ? (500, #"{"error":"down","faults":[{"code":"store"}]}"#) : (200, issued("a1", "r1"))
    }
    let account = Account(backend: backend, store: MemoryTokenStore(), network: fake.network)
    await account.signIn(with: AnonymousProvider())

    account.startDeletion()
    account.acknowledgeSubscription()
    await account.confirmDeletion()
    #expect(account.deletion == .failed)
    account.endDeletion()

    #expect(account.deletion == nil)
    #expect(account.state == .signedIn(user: "u1", provider: "anonymous"))
}
