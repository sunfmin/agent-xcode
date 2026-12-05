import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help purchases` holds of the entitlements, on the host, against a fake App Store
// and a fake backend: the backend's answer wins over the device's, a transaction is finished only
// once the backend has it, and a refund the backend reports takes the entitlement away.

/// An App Store on no network: what it holds on the device, the updates it is told to send, and
/// what was finished, bought and restored.
final class FakeAppStore: PurchaseClient {
    private let state = Mutex<(current: [PurchasedTransaction], finished: [UInt64], bought: [UUID], restored: Int)>(
        ([], [], [], 0))
    private let stream = AsyncStream<PurchasedTransaction>.makeStream()

    /// Holds `current` on the device.
    func hold(_ current: [PurchasedTransaction]) { state.withLock { $0.current = current } }

    var finished: [UInt64] { state.withLock { $0.finished } }
    var bought: [UUID] { state.withLock { $0.bought } }
    var restored: Int { state.withLock { $0.restored } }

    /// A transaction of `product`, numbered `id`, its JWS naming both.
    func transaction(_ id: UInt64, _ product: String, verified: Bool = true, revoked: Bool = false)
        -> PurchasedTransaction
    {
        PurchasedTransaction(
            id: id, productID: product, jws: "jws-\(id)-\(product)\(revoked ? "-revoked" : "")",
            verified: verified, revoked: revoked,
            finish: { self.state.withLock { $0.finished.append(id) } })
    }

    func send(_ transaction: PurchasedTransaction) { stream.continuation.yield(transaction) }

    func updates() -> AsyncStream<PurchasedTransaction> { stream.stream }

    func purchase(_ productID: String, appAccountToken: UUID) async throws -> PurchaseOutcome {
        let transaction = transaction(7, productID)
        state.withLock {
            $0.bought.append(appAccountToken)
            $0.current.append(transaction)
        }
        return .purchased(transaction)
    }

    func restore() async throws { state.withLock { $0.restored += 1 } }

    func currentEntitlements() async -> [PurchasedTransaction] { state.withLock { $0.current } }
}

/// A backend that entitles to each product it was reported a transaction of, until one revoked,
/// or answers `refusing` to everything; it keeps each JWS it was sent.
final class FakeEntitlementServer: EntitlementServer {
    private let state = Mutex<(reported: [String], entitled: [Entitlement])>(([], []))
    private let refusing: (any Error)?

    init(entitled: [Entitlement] = [], refusing: (any Error)? = nil) {
        self.refusing = refusing
        state.withLock { $0.entitled = entitled }
    }

    var reported: [String] { state.withLock { $0.reported } }

    func report(_ jws: String) async throws -> [Entitlement] {
        if let refusing { throw refusing }
        let parts = jws.split(separator: "-").map(String.init)
        return state.withLock {
            $0.reported.append(jws)
            $0.entitled.removeAll { $0.product == parts[2] }
            if parts.last != "revoked" { $0.entitled.append(Entitlement(product: parts[2], expires: nil)) }
            return $0.entitled
        }
    }

    func entitlements() async throws -> [Entitlement] {
        if let refusing { throw refusing }
        return state.withLock { $0.entitled }
    }
}

let monthly = "pro.monthly"

@MainActor
@Test func theBackendsAnswerWinsOverTheDevices() async {
    let store = FakeAppStore()
    store.hold([store.transaction(1, monthly)])
    let entitlements = EntitlementStore(client: store)
    let running = Task { await entitlements.start(server: FakeEntitlementServer(), user: "u1") }
    await until { entitlements.confirmed }

    #expect(entitlements.products.isEmpty)
    running.cancel()
}

@MainActor
@Test func untilTheBackendAnswersTheDevicesVerifiedEntitlementsAreShown() async {
    let store = FakeAppStore()
    store.hold([store.transaction(1, monthly), store.transaction(2, "pro.yearly", verified: false)])
    let entitlements = EntitlementStore(client: store)
    let running = Task {
        await entitlements.start(server: FakeEntitlementServer(refusing: URLError(.notConnectedToInternet)), user: "u1")
    }
    await until { entitlements.failure != nil }

    #expect(entitlements.products == [monthly])
    #expect(entitlements.confirmed == false)
    running.cancel()
}

@MainActor
@Test func aPurchaseIsTiedToTheUserAndFinishedOnlyOnceTheBackendHasIt() async {
    let store = FakeAppStore()
    let server = FakeEntitlementServer()
    let entitlements = EntitlementStore(client: store)
    let running = Task { await entitlements.start(server: server, user: "u1") }
    await until { entitlements.confirmed }

    await entitlements.purchase(monthly)

    #expect(store.bought == [EntitlementStore.token("u1")])
    #expect(server.reported == ["jws-7-\(monthly)"])
    #expect(store.finished == [7])
    #expect(entitlements.products == [monthly])
    #expect(entitlements.confirmed)
    running.cancel()
}

@MainActor
@Test func aTransactionTheBackendDidNotTakeStaysUnfinished() async {
    let store = FakeAppStore()
    let entitlements = EntitlementStore(client: store)
    let running = Task {
        await entitlements.start(server: FakeEntitlementServer(refusing: URLError(.timedOut)), user: "u1")
    }
    await until { entitlements.failure != nil }

    await entitlements.purchase(monthly)

    #expect(store.finished.isEmpty)
    #expect(entitlements.products == [monthly])
    #expect(entitlements.confirmed == false)
    running.cancel()
}

@MainActor
@Test func aRefundTheBackendReportsTakesTheEntitlementAway() async {
    let store = FakeAppStore()
    let entitlements = EntitlementStore(client: store)
    let running = Task { await entitlements.start(server: FakeEntitlementServer(), user: "u1") }
    await until { entitlements.confirmed }
    store.send(store.transaction(1, monthly))
    await until { entitlements.isEntitled }

    store.send(store.transaction(2, monthly, revoked: true))
    await until { !entitlements.isEntitled }

    #expect(store.finished == [1, 2])
    running.cancel()
}

@MainActor
@Test func restoringHandsTheBackendEachTransactionTheDeviceHolds() async {
    let store = FakeAppStore()
    store.hold([store.transaction(3, monthly)])
    let server = FakeEntitlementServer()
    let entitlements = EntitlementStore(client: store)
    let running = Task { await entitlements.start(server: server, user: "u1") }
    await until { entitlements.confirmed }

    await entitlements.restore()

    #expect(store.restored == 1)
    #expect(server.reported == ["jws-3-\(monthly)"])
    #expect(entitlements.products == [monthly])
    running.cancel()
}

@MainActor
@Test func signedOutTheEntitlementsAreForgotten() async {
    let store = FakeAppStore()
    let entitlements = EntitlementStore(client: store)
    let running = Task {
        await entitlements.start(server: FakeEntitlementServer(entitled: [.init(product: monthly, expires: nil)]), user: "u1")
    }
    await until { entitlements.isEntitled }

    running.cancel()
    await until { !entitlements.isEntitled }

    #expect(entitlements.appAccountToken == nil)
}

@MainActor
@Test func anExpiredEntitlementEntitlesToNothing() async {
    let entitlements = EntitlementStore(client: FakeAppStore())
    let running = Task {
        await entitlements.start(server: FakeEntitlementServer(entitled: [.init(product: monthly, expires: 1)]), user: "u1")
    }
    await until { entitlements.confirmed }

    #expect(entitlements.products.isEmpty)
    running.cancel()
}

@Test func theAccountTokenIsTheUsersIdAsAUUIDTheSameEachTime() {
    let id = UUID()
    #expect(EntitlementStore.token(id.uuidString) == id)
    #expect(EntitlementStore.token("u1") == EntitlementStore.token("u1"))
    #expect(EntitlementStore.token("u1") != EntitlementStore.token("u2"))
}

@Test func theBackendIsReportedEachTransactionWithTheAccessToken() async throws {
    let fake = FakeBackend { request in
        (200, #"{"entitlements":[{"product":"pro.monthly","expires":null}]}"#)
    }
    let store = MemoryTokenStore(try JSONDecoder().decode(AuthSession.self, from: Data(issued("a1", "r1").utf8)))
    let client = AuthClient(backend: backend, store: store, network: fake.network)

    let entitled = try await client.report("jws-1")
    _ = try await client.entitlements()

    #expect(entitled == [Entitlement(product: monthly, expires: nil)])
    let reported = try #require(fake.requests(to: "/purchase/report").first)
    #expect(body(reported) == ["command": "purchase", "verb": "report", "jws": "jws-1"])
    #expect(bearer(reported) == "Bearer a1")
    #expect(body(try #require(fake.requests(to: "/purchase/entitlements").first))["verb"] == "entitlements")
}

/// Waits, up to two seconds, until `condition` holds.
func until(_ condition: @MainActor () async -> Bool) async {
    for _ in 0..<200 where !(await condition()) { try? await Task.sleep(for: .milliseconds(10)) }
}

