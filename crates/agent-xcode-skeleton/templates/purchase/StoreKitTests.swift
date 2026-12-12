import Foundation
import Observation
import StoreKit
import StoreKitTest
import Synchronization
import Testing
import {{Name}}Kit

@testable import {{Name}}

/// What a reported transaction says, as the App Store signed it.
struct Reported: Sendable {
    let product: String
    let appAccountToken: String?
    let entitlement: Entitlement?
}

/// A backend that judges as one would that verifies each JWS with Apple: it reads the
/// transactions StoreKitTest signed, and entitles to each product whose newest transaction is
/// not revoked. It keeps each it was sent.
final class SignedTransactionServer: EntitlementServer {
    private let state = Mutex<[Reported]>([])

    var reported: [Reported] { state.withLock { $0 } }

    func report(_ jws: String) async throws -> [Entitlement] {
        let one = try Self.read(jws)
        return state.withLock {
            $0.append(one)
            return Self.entitled(by: $0)
        }
    }

    func entitlements() async throws -> [Entitlement] { state.withLock { Self.entitled(by: $0) } }

    /// Each product's newest transaction, if it entitles.
    private static func entitled(by reported: [Reported]) -> [Entitlement] {
        Dictionary(reported.map { ($0.product, $0.entitlement) }, uniquingKeysWith: { $1 }).values.compactMap { $0 }
    }

    /// What `jws` signs: its middle part, base64url JSON.
    private static func read(_ jws: String) throws -> Reported {
        let parts = jws.split(separator: ".")
        var base64 = String(try #require(parts.dropFirst().first))
            .replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        base64 += String(repeating: "=", count: (4 - base64.count % 4) % 4)
        let data = try #require(Data(base64Encoded: base64))
        let payload = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        let product = try #require(payload["productId"] as? String)
        let expires = (payload["expiresDate"] as? NSNumber)?.int64Value
        return Reported(
            product: product, appAccountToken: payload["appAccountToken"] as? String,
            entitlement: payload["revocationDate"] == nil ? Entitlement(product: product, expires: expires) : nil)
    }
}

/// Whether a listener got a purchase yet.
final class Delivered: Sendable {
    private let state = Mutex(false)

    var yet: Bool { state.withLock { $0 } }

    func mark() { state.withLock { $0 = true } }
}

/// Each transaction StoreKit delivered to the app through `Transaction.updates`, and each the
/// app finished, refunded or not: the steps a refund takes, for a test to wait on each by itself.
@MainActor
@Observable
final class SeenTransactions {
    private(set) var delivered: [Bool] = []
    private(set) var finished: [Bool] = []

    func deliver(revoked: Bool) { delivered.append(revoked) }

    func finish(revoked: Bool) { finished.append(revoked) }
}

/// StoreKit 2, as the app has it, telling `seen` what reached the app and what it finished.
struct SeenPurchaseClient: PurchaseClient {
    let client = StoreKitPurchaseClient()
    let seen: SeenTransactions

    func updates() -> AsyncStream<PurchasedTransaction> {
        let (client, seen) = (client, seen)
        return AsyncStream { continuation in
            let task = Task {
                for await update in client.updates() {
                    await seen.deliver(revoked: update.revoked)
                    continuation.yield(PurchasedTransaction(
                        productID: update.productID, jws: update.jws, verified: update.verified,
                        revoked: update.revoked,
                        finish: {
                            await update.finish()
                            await seen.finish(revoked: update.revoked)
                        }))
                }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    func purchase(_ productID: String, appAccountToken: UUID) async throws -> PurchaseOutcome {
        try await client.purchase(productID, appAccountToken: appAccountToken)
    }

    func restore() async throws { try await client.restore() }

    func currentEntitlements() async -> [PurchasedTransaction] { await client.currentEntitlements() }
}

/// A backend slower than any budget the tests once held to: it answers each report only after
/// `delay`.
struct SlowServer: EntitlementServer {
    let server = SignedTransactionServer()
    let delay: Duration

    func report(_ jws: String) async throws -> [Entitlement] {
        try await Task.sleep(for: delay)
        return try await server.report(jws)
    }

    func entitlements() async throws -> [Entitlement] { try await server.entitlements() }
}

/// StoreKit 2 against the StoreKit configuration Tests/StoreKit/{{Name}}.storekit, on a
/// simulator with no account and no dialog: a purchase reported, restored, and refunded
/// (`agent-xcode help purchases`). Each is bought by the session, as a store view, Ask to Buy or
/// another device buys, and reaches the app through `Transaction.updates`: StoreKit's in-app
/// purchase waits, the first time a test process calls it, on a sheet no test can answer. A test
/// that still waits fails within three minutes rather than holding the simulator.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct PurchaseStoreKitTests {
    let session: SKTestSession

    /// Whether this test process's StoreKit has delivered a purchase to a listener yet.
    private static var delivering = false

    init() async throws {
        session = try SKTestSession(configurationFileNamed: "{{Name}}")
        session.resetToDefaultState()
        session.disableDialogs = true
        session.askToBuyEnabled = false
        try await Self.untilDelivering(session)
        session.clearTransactions()
    }

    @Test func aPurchaseTiedToTheUserIsReportedToTheBackend() async throws {
        let server = SignedTransactionServer()
        let entitlements = EntitlementStore(client: StoreKitPurchaseClient())
        let running = Task { await entitlements.start(server: server, user: "u1") }
        defer { running.cancel() }
        try await until("confirmed by the backend") { entitlements.confirmed }

        let token = try #require(entitlements.appAccountToken)
        try await session.buyProduct(identifier: "pro.monthly", options: [.appAccountToken(token)])
        try await until("entitled") { entitlements.isEntitled }

        #expect(entitlements.products == ["pro.monthly"])
        #expect(entitlements.confirmed)
        #expect(server.reported.map(\.appAccountToken) == [token.uuidString.lowercased()])
    }

    /// The tests wait on the store, not on a clock: a report slower than the twenty seconds they
    /// once allowed still entitles.
    @Test func aPurchaseReportedSlowerThanTwentySecondsStillEntitles() async throws {
        let server = SlowServer(delay: .seconds(21))
        let entitlements = EntitlementStore(client: StoreKitPurchaseClient())
        let running = Task { await entitlements.start(server: server, user: "u1") }
        defer { running.cancel() }
        try await until("confirmed by the backend") { entitlements.confirmed }

        try await session.buyProduct(identifier: "pro.monthly", options: [])
        try await until("entitled") { entitlements.isEntitled }

        #expect(server.server.reported.count == 1)
    }

    @Test func restoringHandsABackendThatNeverSawThePurchaseWhatTheDeviceHolds() async throws {
        // Bought, reported and finished by the app on another device, whose backend this one's is not.
        let bought = EntitlementStore(client: StoreKitPurchaseClient())
        let buying = Task { await bought.start(server: SignedTransactionServer(), user: "u1") }
        try await until("confirmed by the backend") { bought.confirmed }
        try await session.buyProduct(identifier: "pro.monthly", options: [])
        try await until("entitled") { bought.isEntitled }
        buying.cancel()

        let server = SignedTransactionServer()
        let entitlements = EntitlementStore(client: StoreKitPurchaseClient())
        let running = Task { await entitlements.start(server: server, user: "u1") }
        defer { running.cancel() }
        try await until("confirmed by the backend") { entitlements.confirmed }

        await entitlements.restore()

        #expect(entitlements.products == ["pro.monthly"])
        #expect(server.reported.count == 1)
    }

    /// The app handles one transaction at a time, reporting then finishing it, so a refund made
    /// while the purchase is still being finished waits behind it: the test refunds only once the
    /// app finished the purchase, then waits on each step the refund takes, so a red run names
    /// the one StoreKit never took.
    @Test func aRefundTakesTheEntitlementAway() async throws {
        let seen = SeenTransactions()
        let entitlements = EntitlementStore(client: SeenPurchaseClient(seen: seen))
        let running = Task { await entitlements.start(server: SignedTransactionServer(), user: "u1") }
        defer { running.cancel() }
        try await until("confirmed by the backend") { entitlements.confirmed }
        let bought = try await session.buyProduct(identifier: "pro.monthly", options: [])
        try await until("entitled") { entitlements.isEntitled }
        try await until("the purchase finished by the app") { seen.finished.contains(false) }

        try session.refundTransaction(identifier: UInt(bought.id))
        try await until("the refund delivered through Transaction.updates") { seen.delivered.contains(true) }
        try await until("no longer entitled") { entitlements.isEntitled == false }
        try await until("the refund finished by the app") { seen.finished.contains(true) }
    }

    /// Waits until StoreKit delivers this process's purchases to the listeners it starts. The first
    /// listener of a test process misses a purchase made soon after it starts: the transaction stays
    /// unfinished, for the next launch, and no test's listener would get it. So, once per process,
    /// it buys until a listener gets a purchase, one every five seconds; each test clears them after.
    private static func untilDelivering(_ session: SKTestSession) async throws {
        guard !delivering else { return }
        let delivered = Delivered()
        let listening = Task {
            for await update in Transaction.updates {
                if case .verified(let transaction) = update { await transaction.finish() }
                delivered.mark()
            }
        }
        defer { listening.cancel() }
        for _ in 0..<12 where !delivered.yet {
            // A missed purchase stays unfinished, and StoreKit refuses another of its subscription.
            session.clearTransactions()
            try await session.buyProduct(identifier: "pro.monthly", options: [])
            for _ in 0..<100 where !delivered.yet { try await Task.sleep(for: .milliseconds(50)) }
        }
        delivering = delivered.yet
        #expect(delivering, "StoreKit delivered none of 12 purchases to a listener")
    }

    /// Waits until `condition` holds, waking each time the store it reads changes rather than on
    /// a clock: a loaded host makes StoreKit slow, not wrong. The bound is only a guard against a
    /// wait that never ends, past which the test fails saying what it waited for: 170 s, just
    /// inside the suite's three minutes, where each step it waits on takes milliseconds (a
    /// refund reached the app in 10 ms on the gate's host), so no load reaches it but a step
    /// StoreKit never takes. A 90 s bound was reached once, on a promotion of 2026-12-12.
    private func until(
        _ what: String, _ condition: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation
    ) async throws {
        let guardTime = ContinuousClock.now + .seconds(170)
        while !condition() {
            guard ContinuousClock.now < guardTime else {
                Issue.record("never \(what) within 170 s", sourceLocation: sourceLocation)
                return
            }
            // Mutations are on the main actor, as this suite is: none comes between the check
            // above and the tracking below, so no change is missed.
            let (changes, change) = AsyncStream.makeStream(of: Void.self, bufferingPolicy: .bufferingNewest(1))
            withObservationTracking { _ = condition() } onChange: { change.yield() }
            let guarding = Task { try? await Task.sleep(until: guardTime); change.finish() }
            for await _ in changes { break }
            guarding.cancel()
        }
    }
}
