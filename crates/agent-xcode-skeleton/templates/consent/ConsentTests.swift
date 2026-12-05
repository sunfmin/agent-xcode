import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help privacy` holds of consent, on the host: nothing reaches the network, and
// no module that reports starts, before the user agrees to the current terms, nor after they
// withdraw.

/// A network that sends nothing and counts what it was asked to send.
final class FakeNetwork: Uplink {
    private let sent = Mutex<[URLRequest]>([])

    var requests: [URLRequest] { sent.withLock { $0 } }

    func send(_ request: URLRequest) async throws {
        sent.withLock { $0.append(request) }
    }
}

let terms = ConsentTerms(
    version: 1, terms: URL(string: "https://example.com/terms")!,
    privacyPolicy: URL(string: "https://example.com/privacy")!, aiProcessor: "Example AI")

/// Defaults of their own, empty, as on a first launch.
func freshDefaults() -> UserDefaults {
    let name = "consent-tests-\(UUID().uuidString)"
    let defaults = UserDefaults(suiteName: name)!
    defaults.removePersistentDomain(forName: name)
    return defaults
}

let request = URLRequest(url: URL(string: "https://example.com/events")!)

@MainActor
@Test func beforeTheUserAgreesNothingIsSentAndNothingThatReportsStarts() async {
    let network = FakeNetwork()
    let consent = Consent(terms: terms, defaults: freshDefaults())
    var started = false
    consent.whenAllowed(.reporting) { started = true }

    #expect(consent.state == .undecided)
    for purpose in ConsentPurpose.allCases {
        await #expect(throws: NotConsented(purpose: purpose)) {
            try await consent.uplink(purpose, through: network).send(request)
        }
    }
    consent.decline()
    await #expect(throws: NotConsented(purpose: .reporting)) {
        try await consent.uplink(.reporting, through: network).send(request)
    }
    #expect(network.requests.isEmpty)
    #expect(started == false)
}

@MainActor
@Test func onceTheUserAgreesReportingStartsAndSends() async throws {
    let network = FakeNetwork()
    let consent = Consent(terms: terms, defaults: freshDefaults())
    var started = 0
    consent.whenAllowed(.reporting) { started += 1 }

    consent.agree(aiProcessing: false)

    #expect(started == 1)
    try await consent.uplink(.reporting, through: network).send(request)
    #expect(network.requests.count == 1)
}

@MainActor
@Test func personalDataGoesToTheAIProcessorOnlyWithItsOwnConsent() async throws {
    let network = FakeNetwork()
    let consent = Consent(terms: terms, defaults: freshDefaults())

    consent.agree(aiProcessing: false)
    await #expect(throws: NotConsented(purpose: .aiProcessing)) {
        try await consent.uplink(.aiProcessing, through: network).send(request)
    }
    #expect(network.requests.isEmpty)

    consent.agree(aiProcessing: true)
    try await consent.uplink(.aiProcessing, through: network).send(request)
    #expect(network.requests.count == 1)
}

@MainActor
@Test func afterTheUserWithdrawsNothingMoreIsSent() async throws {
    let network = FakeNetwork()
    let defaults = freshDefaults()
    let consent = Consent(terms: terms, defaults: defaults)
    let uplink = consent.uplink(.reporting, through: network)
    consent.agree(aiProcessing: true)
    try await uplink.send(request)

    consent.withdraw()

    await #expect(throws: NotConsented(purpose: .reporting)) { try await uplink.send(request) }
    #expect(network.requests.count == 1)
    #expect(Consent(terms: terms, defaults: defaults).state == .undecided)
}

@MainActor
@Test func anAnswerIsKeptUntilTheTermsChange() {
    let defaults = freshDefaults()
    Consent(terms: terms, defaults: defaults).agree(aiProcessing: true)

    #expect(Consent(terms: terms, defaults: defaults).state == .agreed(aiProcessing: true))
    let changed = ConsentTerms(
        version: 2, terms: terms.terms, privacyPolicy: terms.privacyPolicy, aiProcessor: terms.aiProcessor)
    let asked = Consent(terms: changed, defaults: defaults)
    #expect(asked.state == .undecided)
    #expect(asked.allows(.reporting) == false)
}

@MainActor
@Test func theConsentIsRecordedOnlyOnceTheUserAgrees() async {
    let recorded = Mutex<[ConsentRecord]>([])
    let consent = Consent(terms: terms, defaults: freshDefaults()) { record in
        recorded.withLock { $0.append(record) }
    }

    consent.decline()
    consent.withdraw()
    #expect(recorded.withLock { $0 }.isEmpty)

    consent.agree(aiProcessing: true)
    for _ in 0..<100 where recorded.withLock({ $0 }).isEmpty { await Task.yield() }
    #expect(recorded.withLock { $0 } == [ConsentRecord(version: 1, aiProcessing: true)])
}
