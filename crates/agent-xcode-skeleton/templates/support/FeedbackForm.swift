import Foundation
import Observation

/// The feedback form as the screen sees it: the user's words, the screenshots they picked and the
/// log the app offers, each attached only while its box is ticked, and what came of sending it
/// (`agent-xcode help support`).
@MainActor
@Observable
public final class FeedbackForm: Identifiable {
    /// Where the form is: being written, on its way, sent as a ticket, or refused.
    public enum Phase: Equatable, Sendable {
        case editing
        case sending
        case sent(ticket: Int64)
        case failed
    }

    /// The most screenshots one feedback takes: agent-cli's `help support`, "Limits".
    public static let screenshotsAtMost = 5

    public var text = ""
    /// The screenshots the user picked, each its file's bytes, at most `screenshotsAtMost`;
    /// picking some ticks their box.
    public var screenshots: [Data] = [] {
        didSet { attachesScreenshots = !screenshots.isEmpty }
    }
    /// Whether the screenshots go with the feedback: the user's to untick.
    public var attachesScreenshots = false
    /// Whether the log goes with the feedback: never unless the user ticks it.
    public var attachesLog = false
    public private(set) var phase = Phase.editing

    /// The app's log, redacted as it was written, read when the form shows it and when it is sent;
    /// nil when the app keeps none, and the form offers none.
    @ObservationIgnored public let log: (@Sendable () -> [String])?

    public init(log: (@Sendable () -> [String])? = nil) {
        self.log = log
    }

    /// Whether there is something to send, and nothing on its way.
    public var canSend: Bool {
        !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && phase != .sending
    }

    /// What would be sent now: the words, and each attachment whose box is ticked.
    public var feedback: Feedback {
        Feedback(
            text: text.trimmingCharacters(in: .whitespacesAndNewlines),
            screenshots: attachesScreenshots ? Array(screenshots.prefix(Self.screenshotsAtMost)) : [],
            log: attachesLog ? log?() : nil)
    }

    /// Sends `feedback` to `server`; sent, the form holds its ticket, refused, it stays as it was
    /// so the user can send it again.
    public func send(to server: any SupportServer) async {
        guard canSend else { return }
        phase = .sending
        do {
            phase = .sent(ticket: try await server.submit(feedback))
        } catch {
            phase = .failed
        }
    }
}
