import Foundation
import Security
import Synchronization

/// Where the session is kept between launches: the Keychain on a device, memory in a test. Its
/// one home; nothing else keeps a token (`agent-xcode help accounts`).
public protocol TokenStore: Sendable {
    func load() throws -> AuthSession?
    func save(_ session: AuthSession) throws
    func clear() throws
}

/// The session in the Keychain, readable after the device's first unlock and never backed up to
/// another device.
public struct KeychainTokenStore: TokenStore {
    /// The Keychain item's service, the app's bundle identifier.
    public let service: String

    public init(service: String) {
        self.service = service
    }

    public func load() throws -> AuthSession? {
        var query = item
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = found as? Data else { throw KeychainFailure(status: status) }
        return try JSONDecoder().decode(AuthSession.self, from: data)
    }

    public func save(_ session: AuthSession) throws {
        let data = try JSONEncoder().encode(session)
        let updated = SecItemUpdate(item as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if updated == errSecSuccess { return }
        guard updated == errSecItemNotFound else { throw KeychainFailure(status: updated) }
        var added = item
        added[kSecValueData as String] = data
        added[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let status = SecItemAdd(added as CFDictionary, nil)
        guard status == errSecSuccess else { throw KeychainFailure(status: status) }
    }

    public func clear() throws {
        let status = SecItemDelete(item as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw KeychainFailure(status: status) }
    }

    private var item: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: "session",
        ]
    }
}

/// A Keychain call that failed, with its `OSStatus`.
public struct KeychainFailure: Error, Equatable, Sendable {
    public let status: OSStatus
}

/// The session in memory: a test's store, and a preview's.
public final class MemoryTokenStore: TokenStore {
    private let kept: Mutex<AuthSession?>

    public init(_ session: AuthSession? = nil) {
        kept = Mutex(session)
    }

    public func load() throws -> AuthSession? { kept.withLock { $0 } }
    public func save(_ session: AuthSession) throws { kept.withLock { $0 = session } }
    public func clear() throws { kept.withLock { $0 = nil } }
}
