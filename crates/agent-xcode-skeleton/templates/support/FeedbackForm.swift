import Foundation
import Observation

/// The feedback form as the screen sees it: the user's words, the screenshot they picked and the
/// log the app offers, each attached only while its box is ticked, and what came of sending it
/// (`agent-xcode help support`).
@MainActor
@Observable
public final class FeedbackForm: Identifiable {
    /// Where the form is: being written, on its way, sent as a ticket, or refused.
    public enum Phase: Equatable, Sendable {
        case editing
        case sending
        case sent(ticket: String)
        case failed
    }

    public var text = ""
    /// The screenshot the user picked, as its file's bytes; picking one ticks its box.
    public var screenshot: Data? {
        didSet { attachesScreenshot = screenshot != nil }
    }
    /// Whether the screenshot goes with the feedback: the user's to untick.
    public var attachesScreenshot = false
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
            screenshot: attachesScreenshot ? screenshot : nil,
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
