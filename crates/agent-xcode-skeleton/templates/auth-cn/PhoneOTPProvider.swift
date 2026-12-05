import Foundation
import Observation

/// Signing in with a phone number and the code texted to it, and binding one to an account: the
/// number and the code the user types, the code asked of the backend's `sms send` through the
/// `AuthClient`, and how long until another may be asked, counted down on the screen. Asked too
/// often, the backend refuses and says how long to wait, which the screen says too
/// (`agent-xcode help accounts`).
@MainActor
@Observable
public final class PhoneOTPProvider: AuthProvider {
    public nonisolated let name = "phone"
    /// The number the code is texted to, as the user typed it.
    public var phone = ""
    /// The code the user typed from the text.
    public var code = ""
    /// When another code may be asked; nil before the first.
    public private(set) var resendAt: Date?
    /// Whether the backend refused the last code for asking too often: the screen says so until
    /// `resendAt`.
    public private(set) var tooSoon = false
    /// Why the last code was not sent; nil after one that was.
    public private(set) var failure: (any Error)?

    @ObservationIgnored private let client: AuthClient
    @ObservationIgnored private let now: @Sendable () -> Date

    /// Codes asked through `client`, the time read from `now`.
    public init(client: AuthClient, now: @escaping @Sendable () -> Date = { Date() }) {
        self.client = client
        self.now = now
    }

    /// How many whole seconds, at `date`, until another code may be asked: none once it may.
    public func secondsLeft(at date: Date) -> Int {
        guard let resendAt else { return 0 }
        return max(0, Int(resendAt.timeIntervalSince(date).rounded(.up)))
    }

    /// Whether a code may be asked now: a number typed, and no wait left.
    public var canSend: Bool { !phone.isEmpty && secondsLeft(at: now()) == 0 }

    /// Asks the backend to text a code to `phone`, unless the wait is not over: then nothing is sent.
    public func sendCode() async {
        guard canSend else { return }
        do {
            let wait = try await client.sendCode(to: phone)
            resendAt = now().addingTimeInterval(TimeInterval(wait))
            tooSoon = false
            failure = nil
        } catch AuthFailure.tooSoon(let wait) {
            resendAt = now().addingTimeInterval(TimeInterval(wait))
            tooSoon = true
        } catch {
            failure = error
        }
    }

    /// The number and the code, handed to the backend's `auth phone`, which checks the code.
    public func credential() async throws -> AuthCredential {
        AuthCredential(provider: name, fields: ["phone": phone, "code": code])
    }
}
