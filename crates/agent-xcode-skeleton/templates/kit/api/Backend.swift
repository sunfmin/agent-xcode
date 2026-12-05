import AgentXcodeHTTP
import Foundation

/// The backend, an agent-cli tool's `serve`: its `Client` is generated at each build from
/// `openapi.json`, the document its `help openapi` answered, and never written by hand
/// (`agent-xcode help backend`). `agent-xcode api` fetches the document again; a field the backend
/// changed then fails the build wherever the app reads it.
///
/// Each command is a method of the client named by its path, `_sol_doctor` for `POST /doctor`,
/// taking the backend's `Request` and answering its `Answer`. A refusal is thrown: catch it and
/// read `Refused(error)`, its `faults` each with the backend's code and fix.
public enum Backend {
    /// The client of the backend at `server`, each request carrying the bearer `token` answers.
    public static func client(
        server: URL, token: @escaping @Sendable () async throws -> String? = { nil }
    ) -> Client {
        Client(serverURL: server, transport: Transport(token: token))
    }
}
