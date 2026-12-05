import Foundation
import Observation

/// The terms and privacy policy a user agrees to, at a version: raising `version` asks every user
/// again, as a changed policy must (`agent-xcode help privacy`).
public struct ConsentTerms: Equatable, Sendable {
    /// Raised whenever the terms or the privacy policy change.
    public let version: Int
    public let terms: URL
    public let privacyPolicy: URL
    /// Who the user's photos and other personal data go to for AI processing, named as the
    /// disclosure shows it: a third party's own name, the same in every language.
    public let aiProcessor: String

    public init(version: Int, terms: URL, privacyPolicy: URL, aiProcessor: String) {
        self.version = version
        self.terms = terms
        self.privacyPolicy = privacyPolicy
        self.aiProcessor = aiProcessor
    }
}

/// What a user answered to the terms at their current version.
public enum ConsentState: Equatable, Sendable {
    /// Not asked yet, or asked at an older version: only what stays on the device runs.
    case undecided
    /// Said no: only what stays on the device runs, until the user agrees in the settings.
    case declined
    /// Agreed, and said whether their personal data may go to the AI processor.
    case agreed(aiProcessing: Bool)
}

/// What a module that sends something off the device does it for.
public enum ConsentPurpose: Sendable, CaseIterable {
    /// Telemetry, diagnostics, push registration and the record of the consent itself.
    case reporting
    /// Personal data, such as a photo, sent to the AI processor the terms name.
    case aiProcessing
}

/// Sends a request off the device: the one edge a module that reports goes through, so it is
/// handed one gated by `Consent` and never builds its own (`agent-xcode help privacy`).
public protocol Uplink: Sendable {
    func send(_ request: URLRequest) async throws
}

/// A request refused because the user has not agreed to what it is for: nothing was sent.
public struct NotConsented: Error, Equatable, Sendable {
    public let purpose: ConsentPurpose
}

/// What the user agreed to: the version of the terms, and whether personal data may go to the AI
/// processor. The backend keeps it as the record of the consent.
public struct ConsentRecord: Equatable, Sendable {
    public let version: Int
    public let aiProcessing: Bool
}

/// The user's consent, the one gate between the app and everything that leaves the device: until
/// the user agrees to the current terms, only local features run. Every module that reports
/// (telemetry, diagnostics, push registration) is started through `whenAllowed(_:start:)` and
/// sends through `uplink(_:through:)`, so nothing reaches the network before the user agrees, and
/// nothing after they withdraw (`agent-xcode help privacy`).
@MainActor
@Observable
public final class Consent {
    public let terms: ConsentTerms
    public private(set) var state: ConsentState

    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let record: (@Sendable (ConsentRecord) async throws -> Void)?
    @ObservationIgnored private var waiting: [(ConsentPurpose, () -> Void)] = []

    /// The consent kept in `defaults`, asked again when it was given to an older version of
    /// `terms`. `record`, when given, sends the backend the record of each agreement, and only
    /// once the user agreed: the backend's own consent command, through the client `--with api`
    /// generates.
    public init(
        terms: ConsentTerms, defaults: UserDefaults = .standard,
        record: (@Sendable (ConsentRecord) async throws -> Void)? = nil
    ) {
        self.terms = terms
        self.defaults = defaults
        self.record = record
        let kept = defaults.integer(forKey: Key.version)
        switch (kept == terms.version, defaults.string(forKey: Key.answer)) {
        case (true, Key.declined): state = .declined
        case (true, Key.agreed): state = .agreed(aiProcessing: defaults.bool(forKey: Key.aiProcessing))
        default: state = .undecided
        }
    }

    /// Whether what `purpose` sends may leave the device now.
    public func allows(_ purpose: ConsentPurpose) -> Bool {
        switch (state, purpose) {
        case (.agreed, .reporting): true
        case (.agreed(let ai), .aiProcessing): ai
        case (.undecided, _), (.declined, _): false
        }
    }

    /// The user agreed to the current terms, and to the AI processing or not.
    public func agree(aiProcessing: Bool) {
        answer(.agreed(aiProcessing: aiProcessing))
    }

    /// The user said no: the app keeps to what stays on the device.
    public func decline() {
        answer(.declined)
    }

    /// The user took their consent back: nothing more leaves the device, and the next launch asks
    /// again.
    public func withdraw() {
        answer(.undecided)
    }

    /// Runs `start` once `purpose` is allowed: now, or when the user agrees. The one way a module
    /// that reports is started, so none is initialized before the user agrees.
    public func whenAllowed(_ purpose: ConsentPurpose, start: @escaping () -> Void) {
        if allows(purpose) {
            start()
        } else {
            waiting.append((purpose, start))
        }
    }

    /// `uplink`, refusing each request with `NotConsented` while `purpose` is not allowed, so
    /// nothing reaches it: what a module that reports sends through.
    public func uplink(_ purpose: ConsentPurpose, through uplink: some Uplink) -> some Uplink {
        Gated(consent: self, purpose: purpose, inner: uplink)
    }

    private func answer(_ answered: ConsentState) {
        state = answered
        switch answered {
        case .undecided:
            defaults.removeObject(forKey: Key.version)
            defaults.removeObject(forKey: Key.answer)
            defaults.removeObject(forKey: Key.aiProcessing)
        case .declined:
            defaults.set(terms.version, forKey: Key.version)
            defaults.set(Key.declined, forKey: Key.answer)
            defaults.removeObject(forKey: Key.aiProcessing)
        case .agreed(let ai):
            defaults.set(terms.version, forKey: Key.version)
            defaults.set(Key.agreed, forKey: Key.answer)
            defaults.set(ai, forKey: Key.aiProcessing)
            if let record {
                let agreed = ConsentRecord(version: terms.version, aiProcessing: ai)
                Task { try? await record(agreed) }
            }
        }
        let ready = waiting.filter { allows($0.0) }
        waiting.removeAll { allows($0.0) }
        for (_, start) in ready { start() }
    }

    private enum Key {
        static let version = "consent.version"
        static let answer = "consent.answer"
        static let aiProcessing = "consent.aiProcessing"
        static let agreed = "agreed"
        static let declined = "declined"
    }
}

/// An uplink that asks the consent before each request.
private struct Gated<Inner: Uplink>: Uplink {
    let consent: Consent
    let purpose: ConsentPurpose
    let inner: Inner

    func send(_ request: URLRequest) async throws {
        let purpose = purpose
        guard await consent.allows(purpose) else { throw NotConsented(purpose: purpose) }
        try await inner.send(request)
    }
}
