import Foundation
import MetricKit
import Synchronization

/// MetricKit's diagnostics, its reports of crashes, hangs and exceeded resources: subscribed to
/// only once the user agrees to reporting, each payload handed to the telemetry, which sends it as
/// it sends an event (`agent-xcode help telemetry`).
@MainActor
public final class Diagnostics: NSObject, MXMetricManagerSubscriber {
    private let telemetry: Telemetry

    public init(telemetry: Telemetry, consent: Consent) {
        self.telemetry = telemetry
        super.init()
        consent.whenAllowed(.reporting) { [weak self] in
            guard let self else { return }
            MXMetricManager.shared.add(self)
        }
    }

    public nonisolated func didReceive(_ payloads: [MXDiagnosticPayload]) {
        let reports = payloads.map { $0.jsonRepresentation() }
        Task { @MainActor in
            for report in reports { self.telemetry.report(diagnostic: report) }
        }
    }
}

/// The app's newest log lines, kept on the device in a ring of `capacity` lines, each redacted as
/// it is written: what a report of the user's feedback attaches. Nothing in it leaves the device by
/// itself (`agent-xcode help telemetry`).
public final class LogBuffer: Sendable {
    /// The app's one log.
    public static let shared = LogBuffer()

    public let capacity: Int
    private let kept = Mutex<[String]>([])

    public init(capacity: Int = 500) {
        self.capacity = max(1, capacity)
    }

    /// Keeps `line`, redacted, dropping the oldest past the capacity.
    public func log(_ line: String) {
        let line = Self.redacted(line)
        kept.withLock { lines in
            lines.append(line)
            if lines.count > capacity { lines.removeFirst(lines.count - capacity) }
        }
    }

    /// The lines kept, oldest first.
    public var lines: [String] { kept.withLock { $0 } }

    /// `line` with what may identify a person replaced: an email address, a bearer token, and a
    /// number of six characters or more, digits with spaces or dashes between (a phone number, an
    /// account's number, a code).
    public static func redacted(_ line: String) -> String {
        line
            .replacing(/[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}/, with: "<email>")
            .replacing(/(?i)bearer\s+[A-Za-z0-9._~+\/=\-]+/, with: "Bearer <token>")
            .replacing(/\+?[0-9](?:[0-9 \-]{4,}[0-9])/, with: "<number>")
    }
}
