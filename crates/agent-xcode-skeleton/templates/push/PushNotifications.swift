import Foundation
import Observation

/// Whether the system lets the app's notifications through.
public enum PushAuthorization: Equatable, Sendable {
    /// Never asked.
    case notDetermined
    /// Delivered quietly, to the notification center alone, the user not asked yet.
    case provisional
    case authorized
    case denied
}

/// The system's notifications as `PushNotifications` asks them: `UNUserNotificationCenter` and the
/// application's registration with Apple's push service on a device (`Apps/Shared/PushDelegate.swift`),
/// a fake in a test.
@MainActor
public protocol Notifier {
    func authorization() async -> PushAuthorization
    /// Asks to send notifications: `provisional`, quietly and with no prompt; else with the system's
    /// prompt.
    func requestAuthorization(provisional: Bool) async throws
    /// Asks Apple's push service for this device's token, which the app's delegate hands to
    /// `PushNotifications.received(_:)`.
    func registerForRemoteNotifications()
}

/// Where a notification the user opened leads in the app: the page its payload's `route` names.
public enum PushRoute: Hashable, Identifiable, Sendable {
{{#support}}
    /// The inbox, where an operator's reply or the system's message is (`agent-xcode help support`).
    case inbox
{{/support}}

    public var id: Self { self }

    /// The page `payload`'s `route` names; nil for none, or for one the app has no page of.
    public init?(payload: [AnyHashable: Any]) {
        switch payload["route"] as? String {
{{#support}}
        case "inbox": self = .inbox
{{/support}}
        default: return nil
        }
    }
}

/// The app's notifications, as the screens see them: asked for quietly (provisional) once the user
/// agreed to reporting and never with a prompt at launch, the system's prompt only when a feature
/// that notifies asks; the device's token registered for the signed-in user at the backend, only
/// when it is not the one the backend holds, and unregistered when they sign out; and where a
/// notification they opened leads (`agent-xcode help push`).
@MainActor
@Observable
public final class PushNotifications {
    public private(set) var authorization: PushAuthorization = .notDetermined
    /// Where the notification the user last opened leads, until the screen showing it clears it.
    public var route: PushRoute?

    @ObservationIgnored private let notifier: any Notifier
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private var consent: Consent?
    @ObservationIgnored private var server: (any PushServer)?
    @ObservationIgnored private var user: String?
    /// The token Apple's push service last handed this device.
    @ObservationIgnored private var token: DeviceToken?
    /// The registration on its way to the backend, which another report of it waits out.
    @ObservationIgnored private var sending: Registration?

    /// Notifications asked of `notifier`, the token the backend holds kept in `defaults` across
    /// launches.
    public init(notifier: any Notifier, defaults: UserDefaults = .standard) {
        self.notifier = notifier
        self.defaults = defaults
    }

    /// Registers this device for `account`'s user, as `start(server:user:consent:)`.
    public func start(for account: Account, consent: Consent) {
        guard case .signedIn(let user, _) = account.state else { return }
        start(server: account.client, user: user, consent: consent)
    }

    /// Registers this device at `server` for `user` once `consent` allows reporting, now or when the
    /// user agrees: asks quietly to notify, then for the device's token. Nothing is asked or sent
    /// before.
    public func start(server: any PushServer, user: String, consent: Consent) {
        self.server = server
        self.user = user
        self.consent = consent
        consent.whenAllowed(.reporting) { [weak self] in
            Task { await self?.enable() }
        }
    }

    /// Asks the user, with the system's prompt, to let notifications through: what a feature that
    /// notifies calls when it is used (a feedback sent, a reminder set), never the launch. Only
    /// once the user agreed to reporting, and only when they were not asked before.
    public func ask() async {
        guard consent?.allows(.reporting) == true else { return }
        authorization = await notifier.authorization()
        guard authorization == .notDetermined || authorization == .provisional else { return }
        try? await notifier.requestAuthorization(provisional: false)
        authorization = await notifier.authorization()
    }

    /// The token Apple's push service handed this device (the app's delegate calls it): registered
    /// once the user agreed, and only when the backend does not hold it for this user already.
    public func received(_ token: DeviceToken) async {
        self.token = token
        await report()
    }

    /// Signs `account` out, the backend first forgetting this device's token while the session can
    /// still say whose it is, so none of their notifications reaches the device after.
    public func signOut(_ account: Account) async {
        if let server, let kept = registered { try? await server.unregister(kept.token) }
        registered = nil
        server = nil
        user = nil
        await account.signOut()
    }

    /// Asks quietly to notify, unless the user was asked before, then for the device's token.
    private func enable() async {
        authorization = await notifier.authorization()
        if authorization == .notDetermined {
            try? await notifier.requestAuthorization(provisional: true)
            authorization = await notifier.authorization()
        }
        notifier.registerForRemoteNotifications()
        await report()
    }

    /// Registers the device's token for the user, unless the backend holds it already or the user
    /// has not agreed; refused, it is sent again with the next token Apple hands the app.
    private func report() async {
        guard let token, let server, let user, consent?.allows(.reporting) == true else { return }
        let next = Registration(user: user, token: token)
        let kept = registered
        guard next != kept, next != sending else { return }
        sending = next
        defer { sending = nil }
        do {
            try await server.register(token, replacing: kept?.user == user ? kept?.token : nil)
            registered = next
        } catch {}
    }

    /// The token the backend holds for the user, kept across launches.
    private var registered: Registration? {
        get { defaults.data(forKey: Self.key).flatMap { try? JSONDecoder().decode(Registration.self, from: $0) } }
        set { defaults.set(newValue.flatMap { try? JSONEncoder().encode($0) }, forKey: Self.key) }
    }

    private static let key = "push.registered"

    private struct Registration: Codable, Equatable {
        let user: String
        let token: DeviceToken
    }
}
