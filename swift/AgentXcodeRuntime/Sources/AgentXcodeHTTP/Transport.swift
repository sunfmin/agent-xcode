import Foundation
import HTTPTypes
import OpenAPIRuntime

/// How an app's generated client reaches its backend, an agent-cli tool's `serve`: the
/// `ClientTransport` swift-openapi-generator's `Client` is given.
///
/// - Each request carries `Authorization: Bearer <token>` when `token` answers one, read again
///   for every request so a renewed token is used at once.
/// - Each request is named by an `X-Request-ID` of its own, the same on each of its retries, so
///   the backend's log and the app's error name the same request.
/// - The session gives up on a request that waits past `timeout` for its server.
/// - Only an idempotent request (GET, HEAD, OPTIONS, PUT, DELETE, TRACE) is sent again, up to
///   `retries` more times, when the network failed or the server answered 502, 503 or 504. A
///   POST, which every agent-cli command is, is sent once: it may have been done.
/// - A status from 400 up whose body is agent-cli's refused shape, `{"error", "faults":
///   [{"code", "message", "fix"}]}`, is thrown as ``Refused``; any other answer goes to the
///   client as it came.
public struct Transport: ClientTransport {
    /// The header that names each request.
    public static let requestID = HTTPField.Name("X-Request-ID")!

    /// The largest request body sent, and the largest refusal read.
    static let limit = 16 << 20

    let token: @Sendable () async throws -> String?
    let timeout: Duration
    let retries: Int
    let backoff: Duration
    let session: URLSession

    /// - Parameters:
    ///   - token: The bearer token for each request; none when it answers `nil`.
    ///   - timeout: How long a request may wait for its server.
    ///   - retries: How many more times an idempotent request is sent.
    ///   - backoff: The wait before the first retry, doubled before each next one.
    ///   - session: The session that sends; `.shared` unless a test stands one in.
    public init(
        token: @escaping @Sendable () async throws -> String? = { nil },
        timeout: Duration = .seconds(30),
        retries: Int = 2,
        backoff: Duration = .milliseconds(200),
        session: URLSession = .shared
    ) {
        self.token = token
        self.timeout = timeout
        self.retries = max(0, retries)
        self.backoff = backoff
        self.session = session
    }

    public func send(
        _ request: HTTPRequest, body: HTTPBody?, baseURL: URL, operationID: String
    ) async throws -> (HTTPResponse, HTTPBody?) {
        let id = request.headerFields[Self.requestID] ?? UUID().uuidString
        var sent = try urlRequest(request, baseURL: baseURL)
        sent.setValue(id, forHTTPHeaderField: Self.requestID.rawName)
        if let token = try await token() {
            sent.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        if let body {
            sent.httpBody = try await Data(collecting: body, upTo: Self.limit)
        }
        let tries = Self.idempotent.contains(request.method) ? retries + 1 : 1
        var wait = backoff
        for attempt in 1...tries {
            let last = attempt == tries
            do {
                let (data, response) = try await session.data(for: sent)
                guard let response = response as? HTTPURLResponse else {
                    throw URLError(.badServerResponse)
                }
                if !last, Self.unavailable.contains(response.statusCode) {
                    try await Task.sleep(for: wait)
                    wait *= 2
                    continue
                }
                if response.statusCode >= 400, let refused = Refused(status: response.statusCode, body: data, requestID: id) {
                    throw refused
                }
                return (Self.httpResponse(response), HTTPBody(data))
            } catch let error as URLError where !last {
                _ = error
                try await Task.sleep(for: wait)
                wait *= 2
            }
        }
        // Each try either returned, threw, or went on to the next; the last never goes on.
        throw URLError(.unknown)
    }

    /// The methods a server must treat alike however often it is sent one.
    static let idempotent: Set<HTTPRequest.Method> = [.get, .head, .options, .put, .delete, .trace]

    /// The statuses that say the server could not answer this time.
    static let unavailable: Set<Int> = [502, 503, 504]

    func urlRequest(_ request: HTTPRequest, baseURL: URL) throws -> URLRequest {
        let base = baseURL.absoluteString.hasSuffix("/") ? String(baseURL.absoluteString.dropLast()) : baseURL.absoluteString
        guard let url = URL(string: base + (request.path ?? "")) else {
            throw URLError(.badURL)
        }
        var sent = URLRequest(url: url, timeoutInterval: TimeInterval(timeout.components.seconds) + Double(timeout.components.attoseconds) / 1e18)
        sent.httpMethod = request.method.rawValue
        for field in request.headerFields {
            sent.addValue(field.value, forHTTPHeaderField: field.name.rawName)
        }
        return sent
    }

    static func httpResponse(_ response: HTTPURLResponse) -> HTTPResponse {
        var fields = HTTPFields()
        for (name, value) in response.allHeaderFields {
            if let name = (name as? String).flatMap({ HTTPField.Name($0) }), let value = value as? String {
                fields[name] = value
            }
        }
        return HTTPResponse(status: .init(code: response.statusCode), headerFields: fields)
    }
}
