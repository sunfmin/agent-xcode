import Foundation
import OpenAPIRuntime

/// A command the backend refused, as agent-cli answers one: `{"error": "…", "faults": [{"code",
/// "message", "fix"}]}` with a status from 400 up. ``Transport`` throws it; the generated
/// client wraps it in its `ClientError`, and `Refused(error)` finds it there.
public struct Refused: Error, Equatable, Sendable {
    /// The HTTP status the backend derived from the first fault.
    public let status: Int
    /// What went wrong, in one line.
    public let error: String
    /// Every reason at once, each with its code from the backend's refusal table.
    public let faults: [Fault]
    /// The `X-Request-ID` the request was sent with.
    public let requestID: String

    public init(status: Int, error: String, faults: [Fault], requestID: String) {
        self.status = status
        self.error = error
        self.faults = faults
        self.requestID = requestID
    }

    /// The refusal `error` is, or holds as the generated client's `ClientError`; nil when it is
    /// none, such as a network's failure.
    public init?(_ error: any Error) {
        switch error {
        case let refused as Refused:
            self = refused
        case let wrapped as ClientError:
            guard let refused = Refused(wrapped.underlyingError) else { return nil }
            self = refused
        default:
            return nil
        }
    }

    /// The refusal `body` holds, answered with `status`; nil when it is not the refused shape.
    init?(status: Int, body: Data, requestID: String) {
        guard let shape = try? JSONDecoder().decode(Shape.self, from: body) else { return nil }
        self.init(status: status, error: shape.error, faults: shape.faults, requestID: requestID)
    }

    /// One reason a command was refused: its code, what happened, its fix.
    public struct Fault: Codable, Equatable, Sendable {
        public let code: String
        public let message: String
        public let fix: String

        public init(code: String, message: String, fix: String) {
            self.code = code
            self.message = message
            self.fix = fix
        }
    }

    struct Shape: Decodable {
        let error: String
        let faults: [Fault]
    }
}
