import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help telemetry` holds of the telemetry, on the host: nothing is collected or
// sent before the user agrees; what was made offline is kept, across launches, and sent in order
// once the network is back; withdrawn, what was not sent is dropped.

/// A network that is offline until it is put online, counting each request it was asked to send
/// and keeping each it sent.
final class FlakyNetwork: Uplink {
    private let state: Mutex<(online: Bool, tried: Int, sent: [URLRequest])>

    init(online: Bool) {
        state = Mutex((online: online, tried: 0, sent: []))
    }

    var tried: Int { state.withLock { $0.tried } }
    var sent: [URLRequest] { state.withLock { $0.sent } }

    func goOnline() { state.withLock { $0.online = true } }

    func send(_ request: URLRequest) async throws {
        try state.withLock { state in
            state.tried += 1
            guard state.online else { throw URLError(.notConnectedToInternet) }
            state.sent.append(request)
        }
    }
}

/// A consent of its own, on a first launch: undecided until the test answers.
@MainActor
func firstLaunchConsent() -> Consent {
    let name = "telemetry-tests-\(UUID().uuidString)"
    let defaults = UserDefaults(suiteName: name)!
    defaults.removePersistentDomain(forName: name)
    let terms = ConsentTerms(
        version: 1, terms: URL(string: "https://example.com/terms")!,
        privacyPolicy: URL(string: "https://example.com/privacy")!, aiProcessor: "Example AI")
    return Consent(terms: terms, defaults: defaults)
}

let telemetryURL = URL(string: "https://example.com/telemetry")!

@MainActor
func telemetry(
    _ consent: Consent, _ network: FlakyNetwork, store: MemoryReportStore, batchSize: Int = 50,
    edition: String? = nil
) -> Telemetry {
    Telemetry(
        consent: consent, endpoint: TelemetryEndpoint(url: telemetryURL, edition: edition),
        network: network, store: store, batchSize: batchSize, flushEvery: nil)
}

/// The JSON body of `request`.
func sentBody(_ request: URLRequest) -> [String: Any] {
    (try? JSONSerialization.jsonObject(with: request.httpBody ?? Data())) as? [String: Any] ?? [:]
}

/// What each request sent: the names of its events, or `diagnostic`.
func sentNames(_ network: FlakyNetwork) -> [[String]] {
    network.sent.map { request in
        let sent = sentBody(request)
        guard let events = sent["events"] as? [[String: Any]] else { return [sent["verb"] as? String ?? ""] }
        return events.map { $0["name"] as? String ?? "" }
    }
}

@MainActor
@Test func beforeTheUserAgreesNothingIsCollectedOrSent() async {
    let network = FlakyNetwork(online: true)
    let consent = firstLaunchConsent()
    let store = MemoryReportStore()
    let reporting = telemetry(consent, network, store: store)

    reporting.record("app_opened", ["platform": .string("ios")])
    reporting.report(diagnostic: Data("{}".utf8))
    await reporting.flush()
    consent.decline()
    reporting.record("app_opened", ["platform": .string("ios")])
    await reporting.flush()

    #expect(network.tried == 0)
    #expect(reporting.queued.isEmpty)
    #expect(store.reports.isEmpty)
}

@MainActor
@Test func whatWasMadeOfflineIsKeptAcrossLaunchesAndSentInOrderOnceTheNetworkIsBack() async {
    let network = FlakyNetwork(online: false)
    let consent = firstLaunchConsent()
    consent.agree(aiProcessing: false)
    let store = MemoryReportStore()
    let before = telemetry(consent, network, store: store)
    for name in ["first", "second", "third"] { before.record(name, [:]) }

    await before.flush()
    #expect(network.tried == 1)
    #expect(network.sent.isEmpty)
    #expect(store.reports.count == 3)

    let relaunched = telemetry(consent, network, store: store)
    #expect(relaunched.queued == before.queued)
    network.goOnline()
    await relaunched.flush()
    #expect(sentNames(network) == [["first", "second", "third"]])
    #expect(relaunched.queued.isEmpty)
    #expect(store.reports.isEmpty)
}

@MainActor
@Test func eventsGoInBatchesOfAtMostTheBatchSizeAndEachDiagnosticAlone() async {
    let network = FlakyNetwork(online: true)
    let consent = firstLaunchConsent()
    consent.agree(aiProcessing: false)
    let reporting = telemetry(consent, network, store: MemoryReportStore(), batchSize: 2)
    for name in ["a", "b", "c"] { reporting.record(name, [:]) }
    reporting.report(diagnostic: Data(#"{"crashDiagnostics":[]}"#.utf8))
    reporting.record("d", [:])

    await reporting.flush()

    #expect(sentNames(network) == [["a", "b"], ["c"], ["diagnostic"], ["d"]])
    // Each verb is posted to its own path, as an agent-cli backend serves each command.
    #expect(network.sent.map(\.url) == [
        telemetryURL.appending(path: "events"), telemetryURL.appending(path: "events"),
        telemetryURL.appending(path: "diagnostic"), telemetryURL.appending(path: "events"),
    ])
    let diagnostic = sentBody(network.sent[2])
    #expect(diagnostic["payload"] as? [String: [Int]] == ["crashDiagnostics": []])
}

@MainActor
@Test func eachRequestNamesTheEditionAndTheTypedProperties() async throws {
    let network = FlakyNetwork(online: true)
    let consent = firstLaunchConsent()
    consent.agree(aiProcessing: false)
    let reporting = telemetry(consent, network, store: MemoryReportStore(), edition: "cn")
    reporting.record(
        "counted", ["label": .string("x"), "count": .int(3), "ratio": .double(0.5), "first": .bool(true)])
    reporting.record("elsewhere", [:], editions: ["global"])
    reporting.record("here", [:], editions: ["cn"])

    await reporting.flush()

    let request = try #require(network.sent.first)
    #expect(request.url == telemetryURL.appending(path: "events") && request.httpMethod == "POST")
    let sent = sentBody(request)
    #expect(sent["command"] as? String == "telemetry" && sent["verb"] as? String == "events")
    #expect(sent["edition"] as? String == "cn")
    #expect(sentNames(network) == [["counted", "here"]])
    let events = try #require(sent["events"] as? [[String: Any]])
    let properties = try #require(events.first?["properties"] as? [String: Any])
    #expect(properties["label"] as? String == "x" && properties["count"] as? Int == 3)
    #expect(properties["ratio"] as? Double == 0.5 && properties["first"] as? Bool == true)
}

@MainActor
@Test func withdrawingDropsWhatWasNotSent() async {
    let network = FlakyNetwork(online: false)
    let consent = firstLaunchConsent()
    consent.agree(aiProcessing: false)
    let store = MemoryReportStore()
    let reporting = telemetry(consent, network, store: store)
    reporting.record("app_opened", [:])
    await reporting.flush()

    consent.withdraw()
    network.goOnline()
    await reporting.flush()

    #expect(network.sent.isEmpty)
    #expect(reporting.queued.isEmpty)
    #expect(store.reports.isEmpty)
}

@MainActor
@Test func theFileStoreKeepsEachReportAsItWas() throws {
    let url = FileManager.default.temporaryDirectory.appending(path: "telemetry-\(UUID().uuidString)/telemetry.json")
    defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
    let reports: [Report] = [
        .event(name: "counted", time: 1, properties: ["ratio": .double(1), "count": .int(1)]),
        .diagnostic(time: 2, payload: Data("{}".utf8)),
    ]

    FileReportStore(url: url).save(reports)

    #expect(FileReportStore(url: url).load() == reports)
}

@Test func theLogKeepsTheNewestLinesRedacted() {
    let log = LogBuffer(capacity: 2)

    log.log("signed in as ada@example.com")
    log.log("called +86 138 0013 8000 with Bearer abc.def-123")
    log.log("counted 3")

    #expect(log.lines == ["called <number> with Bearer <token>", "counted 3"])
    #expect(LogBuffer.redacted("mail ada@example.com") == "mail <email>")
}
