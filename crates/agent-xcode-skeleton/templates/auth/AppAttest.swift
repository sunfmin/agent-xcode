import CryptoKit
import DeviceCheck
import Foundation

/// App Attest's proof that a request comes from this app on a real Apple device, sent with every
/// request `AuthClient` makes, so the backend can refuse a script making anonymous accounts: a key
/// made once in the Secure Enclave, attested by the backend's `attest key` with a challenge from
/// its `attest challenge`, then an assertion over each request's body. Where App Attest is not
/// supported (a simulator, a Mac without it) it adds nothing, and the backend decides
/// (`agent-xcode help accounts`).
public actor AppAttestor: Attestor {
    private let backend: URL
    private let network: Network
    private let defaults: UserDefaults

    public init(backend: URL, defaults: UserDefaults = .standard, network: @escaping Network = AuthClient.urlSession) {
        self.backend = backend
        self.defaults = defaults
        self.network = network
    }

    public func headers(for body: Data) async throws -> [String: String] {
        guard DCAppAttestService.shared.isSupported else { return [:] }
        let key = try await attestedKey()
        let hash = Data(SHA256.hash(data: body))
        let assertion = try await DCAppAttestService.shared.generateAssertion(key, clientDataHash: hash)
        return ["X-App-Attest-Key": key, "X-App-Attest-Assertion": assertion.base64EncodedString()]
    }

    /// The key the backend attested, made and attested on first use.
    private func attestedKey() async throws -> String {
        if let key = defaults.string(forKey: Self.keyName) { return key }
        let key = try await DCAppAttestService.shared.generateKey()
        let challenge = try await post(["command": "attest", "verb": "challenge"], path: "attest/challenge")
        guard let issued = try JSONDecoder().decode([String: String].self, from: challenge)["challenge"],
            let nonce = Data(base64Encoded: issued)
        else { throw URLError(.cannotParseResponse) }
        let attestation = try await DCAppAttestService.shared.attestKey(key, clientDataHash: Data(SHA256.hash(data: nonce)))
        _ = try await post(
            [
                "command": "attest", "verb": "key", "key_id": key, "challenge": issued,
                "attestation": attestation.base64EncodedString(),
            ], path: "attest/key")
        defaults.set(key, forKey: Self.keyName)
        return key
    }

    private func post(_ fields: [String: String], path: String) async throws -> Data {
        var request = URLRequest(url: backend.appending(path: path))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(fields)
        let (data, response) = try await network(request)
        guard let status = (response as? HTTPURLResponse)?.statusCode, (200..<300).contains(status) else {
            throw URLError(.badServerResponse)
        }
        return data
    }

    private static let keyName = "auth.appAttestKey"
}
