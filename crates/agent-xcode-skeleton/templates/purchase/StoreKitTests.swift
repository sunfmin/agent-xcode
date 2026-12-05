import Foundation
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

/// StoreKit 2 against the StoreKit configuration Tests/StoreKit/{{Name}}.storekit, on a
/// simulator with no account and no dialog: a purchase reported, restored, and refunded
/// (`agent-xcode help purchases`). Each is bought by the session, as a store view, Ask to Buy or
/// another device buys, and reaches the app through `Transaction.updates`: StoreKit's in-app
/// purchase waits, the first time a test process calls it, on a sheet no test can answer. A test
/// that still waits fails within a minute rather than holding the simulator.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct PurchaseStoreKitTests {
    let session: SKTestSession

    init() throws {
        session = try SKTestSession(configurationFileNamed: "{{Name}}")
        session.resetToDefaultState()
        session.disableDialogs = true
        session.askToBuyEnabled = false
        session.clearTransactions()
    }

    @Test func aPurchaseTiedToTheUserIsReportedToTheBackend() async throws {
        let server = SignedTransactionServer()
        let entitlements = EntitlementStore(client: StoreKitPurchaseClient())
        let running = Task { await entitlements.start(server: server, user: "u1") }
        defer { running.cancel() }
        try await until { entitlements.confirmed }

        let token = try #require(entitlements.appAccountToken)
        try await session.buyProduct(identifier: "pro.monthly", options: [.appAccountToken(token)])
        try await until { entitlements.isEntitled }

        #expect(entitlements.products == ["pro.monthly"])
        #expect(entitlements.confirmed)
        #expect(server.reported.map(\.appAccountToken) == [token.uuidString.lowercased()])
    }

    @Test func restoringHandsABackendThatNeverSawThePurchaseWhatTheDeviceHolds() async throws {
        // Bought, reported and finished by the app on another device, whose backend this one's is not.
        let bought = EntitlementStore(client: StoreKitPurchaseClient())
        let buying = Task { await bought.start(server: SignedTransactionServer(), user: "u1") }
        try await until { bought.confirmed }
        try await session.buyProduct(identifier: "pro.monthly", options: [])
        try await until { bought.isEntitled }
        buying.cancel()

        let server = SignedTransactionServer()
        let entitlements = EntitlementStore(client: StoreKitPurchaseClient())
        let running = Task { await entitlements.start(server: server, user: "u1") }
        defer { running.cancel() }
        try await until { entitlements.confirmed }

        await entitlements.restore()

        #expect(entitlements.products == ["pro.monthly"])
        #expect(server.reported.count == 1)
    }

    @Test func aRefundTakesTheEntitlementAway() async throws {
        let entitlements = EntitlementStore(client: StoreKitPurchaseClient())
        let running = Task { await entitlements.start(server: SignedTransactionServer(), user: "u1") }
        defer { running.cancel() }
        try await until { entitlements.confirmed }
        let bought = try await session.buyProduct(identifier: "pro.monthly", options: [])
        try await until { entitlements.isEntitled }

        try session.refundTransaction(identifier: UInt(bought.id))
        try await until { entitlements.isEntitled == false }
    }

    /// Waits, up to twenty seconds, until `condition` holds; past them, fails.
    private func until(_ condition: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
        for _ in 0..<400 where !condition() { try await Task.sleep(for: .milliseconds(50)) }
        #expect(condition(), "not within 20 s", sourceLocation: sourceLocation)
    }
}
