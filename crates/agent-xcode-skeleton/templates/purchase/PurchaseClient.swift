import Foundation
import StoreKit

/// A transaction the App Store signed, as the backend is handed it: its JWS, which the backend
/// verifies with Apple and judges alone, and what the device read of it, to show meanwhile
/// (`agent-xcode help purchases`).
public struct PurchasedTransaction: Sendable {
    public let id: UInt64
    public let productID: String
    /// The transaction as the App Store signed it: what the backend is sent.
    public let jws: String
    /// Whether StoreKit verified its signature on the device: only a verified one is shown before
    /// the backend answers.
    public let verified: Bool
    /// Refunded, or revoked by Apple: it entitles to nothing.
    public let revoked: Bool
    /// Tells the App Store the app is done with it, once the backend has it: until then StoreKit
    /// hands it again at each launch.
    public let finish: @Sendable () async -> Void

    public init(
        id: UInt64, productID: String, jws: String, verified: Bool, revoked: Bool,
        finish: @escaping @Sendable () async -> Void
    ) {
        self.id = id
        self.productID = productID
        self.jws = jws
        self.verified = verified
        self.revoked = revoked
        self.finish = finish
    }
}

/// What came of a purchase the user started.
public enum PurchaseOutcome: Sendable {
    case purchased(PurchasedTransaction)
    /// Waiting on someone else (Ask to Buy, a bank's check): it arrives later, through `updates`.
    case pending
    case cancelled
}

/// Why a purchase did not start.
public enum PurchaseFailure: Error, Equatable, Sendable {
    /// The App Store has no product of this ID for this app.
    case noProduct(String)
    /// No one is signed in, so there is no account to tie the purchase to.
    case signedOut
}

/// The App Store, as the package sees it: StoreKit 2 on a device, a fake in a test.
public protocol PurchaseClient: Sendable {
    /// Each transaction the app did not get from its own `purchase`: renewals, refunds, Ask to
    /// Buy, a purchase on another device, one left unfinished before launch.
    func updates() -> AsyncStream<PurchasedTransaction>
    /// Buys `productID`, tied to the user by `appAccountToken`, which the App Store keeps in the
    /// transaction for the backend.
    func purchase(_ productID: String, appAccountToken: UUID) async throws -> PurchaseOutcome
    /// Asks the App Store for the user's transactions again (`AppStore.sync`): restoring purchases.
    func restore() async throws
    /// The transactions entitling the user now, as StoreKit holds them on the device.
    func currentEntitlements() async -> [PurchasedTransaction]
}

/// The App Store through StoreKit 2.
public struct StoreKitPurchaseClient: PurchaseClient {
    public init() {}

    public func updates() -> AsyncStream<PurchasedTransaction> {
        AsyncStream { continuation in
            let task = Task {
                for await update in Transaction.updates { continuation.yield(Self.transaction(update)) }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    public func purchase(_ productID: String, appAccountToken: UUID) async throws -> PurchaseOutcome {
        guard let product = try await Product.products(for: [productID]).first else {
            throw PurchaseFailure.noProduct(productID)
        }
        return Self.outcome(of: try await product.purchase(options: [.appAccountToken(appAccountToken)]))
    }

    /// What a purchase came to, a store view's as well as `purchase`'s.
    public static func outcome(of result: Product.PurchaseResult) -> PurchaseOutcome {
        switch result {
        case .success(let verification): .purchased(transaction(verification))
        case .pending: .pending
        default: .cancelled
        }
    }

    public func restore() async throws {
        try await AppStore.sync()
    }

    public func currentEntitlements() async -> [PurchasedTransaction] {
        var current: [PurchasedTransaction] = []
        for await entitlement in Transaction.currentEntitlements { current.append(Self.transaction(entitlement)) }
        return current
    }

    /// The transaction `result` holds, verified on the device or not: the backend judges either.
    static func transaction(_ result: VerificationResult<Transaction>) -> PurchasedTransaction {
        let transaction = result.unsafePayloadValue
        let verified = if case .verified = result { true } else { false }
        return PurchasedTransaction(
            id: transaction.id, productID: transaction.productID, jws: result.jwsRepresentation,
            verified: verified, revoked: transaction.revocationDate != nil,
            finish: { await transaction.finish() })
    }
}
