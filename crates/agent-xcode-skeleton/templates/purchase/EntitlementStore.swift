import CryptoKit
import Foundation
import Observation

/// What the backend says the user may use: a product, until `expires` (milliseconds since the
/// epoch; nil, for good).
public struct Entitlement: Codable, Equatable, Sendable {
    public let product: String
    public let expires: Int64?

    public init(product: String, expires: Int64?) {
        self.product = product
        self.expires = expires
    }
}

/// The one judge of what the user is entitled to: the backend, which verifies each transaction's
/// JWS with Apple and answers every entitlement the user has (`agent-xcode help purchases`).
public protocol EntitlementServer: Sendable {
    /// Hands the backend a transaction; answers the user's entitlements once it has it.
    func report(_ jws: String) async throws -> [Entitlement]
    /// The user's entitlements, as the backend holds them.
    func entitlements() async throws -> [Entitlement]
}

extension AuthClient: EntitlementServer {
    /// The backend's `purchase report`, with the access token.
    public func report(_ jws: String) async throws -> [Entitlement] {
        try await entitled("purchase/report", ["command": "purchase", "verb": "report", "jws": jws])
    }

    /// The backend's `purchase entitlements`, with the access token.
    public func entitlements() async throws -> [Entitlement] {
        try await entitled("purchase/entitlements", ["command": "purchase", "verb": "entitlements"])
    }

    /// What `purchase report` and `purchase entitlements` answer: `{"entitlements": [...]}`.
    private func entitled(_ path: String, _ fields: [String: String]) async throws -> [Entitlement] {
        let (data, response) = try await send(commandRequest(backend, path, fields))
        try Self.expectOK(data, response)
        return try JSONDecoder().decode(Entitled.self, from: data).entitlements
    }

    private struct Entitled: Decodable { let entitlements: [Entitlement] }
}

/// What the signed-in user may use, as the screens see it: the backend's answer, and until it
/// answers, what StoreKit holds on the device, shown only meanwhile. Each transaction is handed to
/// the backend before it is finished (`agent-xcode help purchases`).
@MainActor
@Observable
public final class EntitlementStore {
    /// The products the user may use.
    public private(set) var products: Set<String> = []
    /// Whether `products` is the backend's answer, or the device's, shown until it answers.
    public private(set) var confirmed = false
    /// Why the last purchase, restore or report failed; nil after one that did not.
    public private(set) var failure: (any Error)?

    @ObservationIgnored private let client: any PurchaseClient
    @ObservationIgnored private var server: (any EntitlementServer)?
    @ObservationIgnored private var user: String?

    public init(client: any PurchaseClient) {
        self.client = client
    }

    /// Whether the user may use anything the app sells.
    public var isEntitled: Bool { !products.isEmpty }

    /// What the App Store ties each purchase to the user by: their id as a UUID, the same on every
    /// device; nil while no one is signed in.
    public var appAccountToken: UUID? { user.map(Self.token) }

    /// Keeps the entitlements of `account`'s user while the calling task runs, as `start(server:user:)`.
    public func start(for account: Account) async {
        guard case .signedIn(let user, _) = account.state else { return }
        await start(server: account.client, user: user)
    }

    /// Keeps `user`'s entitlements, as `server` judges them, until the calling task is cancelled
    /// (the user signed out): the device's at once, then the backend's, then each transaction as
    /// it comes, reported, then finished. Cancelled, it forgets them.
    public func start(server: any EntitlementServer, user: String) async {
        self.server = server
        self.user = user
        await refresh()
        for await transaction in client.updates() { await handle(transaction) }
        self.server = nil
        self.user = nil
        products = []
        confirmed = false
    }

    /// The device's entitlements, shown until the backend answers, then the backend's.
    public func refresh() async {
        if !confirmed { await guess() }
        guard let server else { return }
        do {
            take(try await server.entitlements())
        } catch {
            failure = error
        }
    }

    /// Buys `productID` for the signed-in user, and hands the transaction to the backend.
    public func purchase(_ productID: String) async {
        do {
            guard let token = appAccountToken else { throw PurchaseFailure.signedOut }
            await completed(try await client.purchase(productID, appAccountToken: token))
        } catch {
            failure = error
        }
    }

    /// Hands the backend what a purchase came to: `purchase`'s, or a store view's.
    public func completed(_ outcome: PurchaseOutcome) async {
        if case .purchased(let transaction) = outcome { await handle(transaction) }
    }

    /// Restores purchases: asks the App Store for the user's transactions again, hands the backend
    /// each that entitles them, and shows what it answers.
    public func restore() async {
        do {
            try await client.restore()
            for transaction in await client.currentEntitlements() { await handle(transaction) }
            await refresh()
        } catch {
            failure = error
        }
    }

    /// Hands `transaction` to the backend, shows what it answers, then finishes it. The backend
    /// unreachable, it stays unfinished, so StoreKit hands it again, and the device's guess is shown.
    func handle(_ transaction: PurchasedTransaction) async {
        guard let server else { return }
        do {
            take(try await server.report(transaction.jws))
            await transaction.finish()
        } catch {
            failure = error
            await guess()
        }
    }

    /// The backend's answer, each entitlement not yet expired.
    private func take(_ entitlements: [Entitlement]) {
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        products = Set(entitlements.filter { ($0.expires ?? .max) > now }.map(\.product))
        confirmed = true
        failure = nil
    }

    /// What StoreKit verified on the device, until the backend answers.
    private func guess() async {
        let current = await client.currentEntitlements()
        products = Set(current.filter { $0.verified && !$0.revoked }.map(\.productID))
        confirmed = false
    }

    /// `user` as a UUID: itself when it is one, else one made of its SHA-256.
    nonisolated static func token(_ user: String) -> UUID {
        if let uuid = UUID(uuidString: user) { return uuid }
        var bytes = Array(SHA256.hash(data: Data(user.utf8)).prefix(16))
        bytes[6] = (bytes[6] & 0x0f) | 0x80  // version 8: made by the app
        bytes[8] = (bytes[8] & 0x3f) | 0x80  // RFC 9562's variant
        return UUID(uuid: (
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]))
    }
}
