import Foundation
import Observation

/// A value of an event's property, typed as the tracking plan types it.
public enum TelemetryValue: Equatable, Sendable, Codable {
    case string(String)
    case int(Int)
    case double(Double)
    case bool(Bool)

    /// The value as JSON writes it.
    var json: Any {
        switch self {
        case .string(let value): value
        case .int(let value): value
        case .double(let value): value
        case .bool(let value): value
        }
    }
}

/// A report kept until it is sent: an event of the tracking plan, or a diagnostic payload of
/// MetricKit's, each with when it was made, in milliseconds since 1970.
public enum Report: Equatable, Sendable, Codable {
    case event(name: String, time: Int64, properties: [String: TelemetryValue])
    case diagnostic(time: Int64, payload: Data)
}

/// Where reports wait until they are sent: kept across launches, so what was made offline is sent
/// once the network is back, in the order it was made.
@MainActor
public protocol ReportStore: AnyObject {
    func load() -> [Report]
    func save(_ reports: [Report])
}

/// Reports kept in a file, `telemetry.json` in the app's Application Support by default.
@MainActor
public final class FileReportStore: ReportStore {
    private let url: URL

    public init(url: URL = URL.applicationSupportDirectory.appending(path: "telemetry.json")) {
        self.url = url
    }

    public func load() -> [Report] {
        guard let data = try? Data(contentsOf: url) else { return [] }
        return (try? JSONDecoder().decode([Report].self, from: data)) ?? []
    }

    public func save(_ reports: [Report]) {
        try? FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        guard let data = try? JSONEncoder().encode(reports) else { return }
        try? data.write(to: url, options: .atomic)
    }
}

/// Reports kept in memory alone: a test's.
@MainActor
public final class MemoryReportStore: ReportStore {
    public private(set) var reports: [Report] = []

    public init() {}

    public func load() -> [Report] { reports }

    public func save(_ reports: [Report]) { self.reports = reports }
}

/// The network as `URLSession` reaches it: a request whose answer is not 2xx throws, so the
/// reports it carried are kept and sent again.
public struct URLSessionUplink: Uplink {
    private let session: URLSession

    public init(session: URLSession = .shared) {
        self.session = session
    }

    public func send(_ request: URLRequest) async throws {
        let (_, response) = try await session.data(for: request)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }
}

/// Where an edition's reports are sent, and the edition each one names (none for an app of one
/// edition). Each verb goes to its own path under `url`, `<url>/events` and `<url>/diagnostic`, as
/// an agent-cli backend serves the commands `telemetry events` and `telemetry diagnostic`.
public struct TelemetryEndpoint: Equatable, Sendable {
    public let url: URL
    public let edition: String?

    public init(url: URL, edition: String?) {
        self.url = url
        self.edition = edition
    }
}

/// What the app reports: the events of its tracking plan, `TrackedEvent`, and MetricKit's
/// diagnostics. Nothing is collected before the user agrees to reporting, and nothing is sent but
/// through the consent's uplink; withdrawn, what was not sent yet is dropped. Reports wait in
/// `store`, kept across launches, and are sent in the order they were made, the events in batches
/// of at most `batchSize`, each diagnostic alone; a batch the network refused stays first, sent
/// again at the next flush (`agent-xcode help telemetry`).
@MainActor
@Observable
public final class Telemetry {
    /// The reports not sent yet, oldest first.
    public private(set) var queued: [Report]

    @ObservationIgnored private let consent: Consent
    @ObservationIgnored private let endpoint: TelemetryEndpoint
    @ObservationIgnored private let uplink: any Uplink
    @ObservationIgnored private let store: any ReportStore
    @ObservationIgnored private let batchSize: Int
    @ObservationIgnored private let capacity: Int
    @ObservationIgnored private let now: () -> Date
    @ObservationIgnored private var flushing = false
    @ObservationIgnored private var flusher: Task<Void, Never>?

    /// The telemetry sent to `endpoint` through `network`, gated by `consent`. Once the user agrees
    /// it flushes every `flushEvery` (never, when nil), and keeps at most `capacity` reports, the
    /// oldest dropped first.
    public init(
        consent: Consent, endpoint: TelemetryEndpoint, network: some Uplink,
        store: any ReportStore = FileReportStore(), batchSize: Int = 50, capacity: Int = 1000,
        flushEvery: Duration? = .seconds(30), now: @escaping () -> Date = Date.init
    ) {
        self.consent = consent
        self.endpoint = endpoint
        self.uplink = consent.uplink(.reporting, through: network)
        self.store = store
        self.batchSize = max(1, batchSize)
        self.capacity = max(1, capacity)
        self.now = now
        queued = store.load()
        if let flushEvery {
            consent.whenAllowed(.reporting) { [weak self] in self?.startFlushing(every: flushEvery) }
        }
    }

    /// Keeps `event` to send, when the user agreed to reporting and the edition tracks it.
    public func track(_ event: TrackedEvent) {
        record(event.name, event.properties, editions: event.editions)
    }

    /// Keeps a MetricKit diagnostic payload, its `jsonRepresentation()`, to send, when the user
    /// agreed to reporting.
    public func report(diagnostic payload: Data) {
        guard consent.allows(.reporting) else { return }
        keep(.diagnostic(time: milliseconds(now()), payload: payload))
    }

    /// Keeps the event `name` to send: what `track` does with an event of the plan, which only
    /// the package (and its tests) can call with any other.
    func record(_ name: String, _ properties: [String: TelemetryValue], editions: [String] = []) {
        guard consent.allows(.reporting) else { return }
        if !editions.isEmpty {
            guard let edition = endpoint.edition, editions.contains(edition) else { return }
        }
        keep(.event(name: name, time: milliseconds(now()), properties: properties))
    }

    /// Sends what is queued, in order, until the network refuses a request; the user having
    /// withdrawn, drops it all.
    public func flush() async {
        guard !flushing else { return }
        flushing = true
        defer { flushing = false }
        while let (count, request) = nextRequest() {
            do {
                try await uplink.send(request)
            } catch is NotConsented {
                queued.removeAll()
                store.save(queued)
                return
            } catch {
                return
            }
            queued.removeFirst(min(count, queued.count))
            store.save(queued)
        }
    }

    private func keep(_ report: Report) {
        queued.append(report)
        if !flushing, queued.count > capacity {
            queued.removeFirst(queued.count - capacity)
        }
        store.save(queued)
    }

    private func startFlushing(every interval: Duration) {
        guard flusher == nil else { return }
        flusher = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: interval)
                guard let self else { return }
                await self.flush()
            }
        }
    }

    /// The first request of the queue, and how many reports it carries: the events at its head,
    /// at most `batchSize`, or the diagnostic there, posted to the path of its verb.
    private func nextRequest() -> (Int, URLRequest)? {
        guard let first = queued.first else { return nil }
        var body: [String: Any] = ["command": "telemetry"]
        if let edition = endpoint.edition { body["edition"] = edition }
        var count = 1
        let verb: String
        switch first {
        case .diagnostic(let time, let payload):
            verb = "diagnostic"
            body["time"] = time
            body["payload"] =
                (try? JSONSerialization.jsonObject(with: payload)) ?? String(decoding: payload, as: UTF8.self)
        case .event:
            var events: [[String: Any]] = []
            for report in queued.prefix(batchSize) {
                guard case .event(let name, let time, let properties) = report else { break }
                events.append(["name": name, "time": time, "properties": properties.mapValues(\.json)])
            }
            verb = "events"
            body["events"] = events
            count = events.count
        }
        body["verb"] = verb
        var request = URLRequest(url: endpoint.url.appending(path: verb))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try? JSONSerialization.data(withJSONObject: body, options: [.sortedKeys])
        return (count, request)
    }

    private func milliseconds(_ date: Date) -> Int64 {
        Int64((date.timeIntervalSince1970 * 1000).rounded())
    }
}
