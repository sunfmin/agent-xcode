import Foundation
import HTTPTypes
import OpenAPIRuntime
import Synchronization
import Testing

@testable import AgentXcodeHTTP

/// What a stand-in server answers each request a test sends to its host: the
/// status and body, or a failure of the network.
enum Reply: Sendable {
    case answer(Int, String)
    case failure(URLError.Code)
}

/// A server that is no server: each test talks to a host of its own, so tests
/// run side by side, and the stand-in keeps every request it was sent.
final class StandIn: URLProtocol {
    struct Host: Sendable {
        var replies: [Reply]
        var seen: [URLRequest] = []
    }

    static let hosts = Mutex<[String: Host]>([:])

    /// A session whose requests to `host` are answered by `replies`, in order,
    /// the last again once they run out.
    static func session(_ host: String, _ replies: [Reply]) -> URLSession {
        hosts.withLock { $0[host] = Host(replies: replies) }
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [StandIn.self]
        return URLSession(configuration: configuration)
    }

    static func seen(_ host: String) -> [URLRequest] {
        hosts.withLock { $0[host]?.seen ?? [] }
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        let host = request.url?.host() ?? ""
        let reply = Self.hosts.withLock { hosts -> Reply in
            var seen = request
            // URLSession moves a body into a stream before a protocol sees it.
            if seen.httpBody == nil, let stream = seen.httpBodyStream {
                seen.httpBody = Data(reading: stream)
            }
            hosts[host]?.seen.append(seen)
            let replies = hosts[host]?.replies ?? []
            let index = min((hosts[host]?.seen.count ?? 1) - 1, replies.count - 1)
            return replies.isEmpty ? .failure(.cannotFindHost) : replies[index]
        }
        switch reply {
        case .answer(let status, let body):
            let response = HTTPURLResponse(
                url: request.url!, statusCode: status, httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": "application/json"])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: Data(body.utf8))
            client?.urlProtocolDidFinishLoading(self)
        case .failure(let code):
            client?.urlProtocol(self, didFailWithError: URLError(code))
        }
    }

    override func stopLoading() {}
}

extension Data {
    init(reading stream: InputStream) {
        self.init()
        stream.open()
        defer { stream.close() }
        var buffer = [UInt8](repeating: 0, count: 4096)
        while stream.hasBytesAvailable {
            let read = stream.read(&buffer, maxLength: buffer.count)
            if read <= 0 { break }
            append(buffer, count: read)
        }
    }
}

/// Sends `method` to `/doctor` on `host`, as a generated client would.
func send(
    _ transport: Transport, _ host: String, _ method: HTTPRequest.Method = .post, body: String = #"{"command":"doctor"}"#
) async throws -> (HTTPResponse, String) {
    let request = HTTPRequest(method: method, scheme: nil, authority: nil, path: "/doctor")
    let (response, answer) = try await transport.send(
        request, body: HTTPBody(body), baseURL: URL(string: "http://\(host)")!, operationID: "/doctor")
    let text = try await String(collecting: answer ?? HTTPBody(), upTo: 1 << 20)
    return (response, text)
}

@Test func sendsTheBodyToThePathAndAnswersTheServersAnswer() async throws {
    let session = StandIn.session("answer.test", [.answer(200, #"{"findings":[]}"#)])
    let (response, answer) = try await send(Transport(session: session), "answer.test")
    #expect(response.status == .ok)
    #expect(answer == #"{"findings":[]}"#)
    let seen = try #require(StandIn.seen("answer.test").first)
    #expect(seen.url?.absoluteString == "http://answer.test/doctor")
    #expect(seen.httpMethod == "POST")
    #expect(seen.httpBody.map { String(decoding: $0, as: UTF8.self) } == #"{"command":"doctor"}"#)
}

@Test func carriesTheTokenAsABearer() async throws {
    let session = StandIn.session("bearer.test", [.answer(200, "{}")])
    _ = try await send(Transport(token: { "s3cret" }, session: session), "bearer.test")
    #expect(StandIn.seen("bearer.test").first?.value(forHTTPHeaderField: "Authorization") == "Bearer s3cret")
}

@Test func sendsNoAuthorizationWithoutAToken() async throws {
    let session = StandIn.session("anonymous.test", [.answer(200, "{}")])
    _ = try await send(Transport(session: session), "anonymous.test")
    #expect(StandIn.seen("anonymous.test").first?.value(forHTTPHeaderField: "Authorization") == nil)
}

@Test func namesEachRequestByAnIDOfItsOwn() async throws {
    let session = StandIn.session("ids.test", [.answer(200, "{}")])
    let transport = Transport(session: session)
    _ = try await send(transport, "ids.test")
    _ = try await send(transport, "ids.test")
    let ids = StandIn.seen("ids.test").compactMap { $0.value(forHTTPHeaderField: Transport.requestID.rawName) }
    #expect(ids.count == 2)
    #expect(Set(ids).count == 2)
}

@Test func decodesARefusalIntoRefusedWithEveryFault() async throws {
    let refusal = """
        {"error":"the command was refused: see each fault","faults":[\
        {"code":"not_found","message":"no note 7","fix":"list the notes"},\
        {"code":"usage","message":"no --title","fix":"give --title"}]}
        """
    let session = StandIn.session("refused.test", [.answer(404, refusal)])
    let error = await #expect(throws: Refused.self) { try await send(Transport(session: session), "refused.test") }
    #expect(error?.status == 404)
    #expect(error?.error == "the command was refused: see each fault")
    #expect(error?.faults.map(\.code) == ["not_found", "usage"])
    #expect(error?.faults.first?.fix == "list the notes")
    #expect(error?.requestID == StandIn.seen("refused.test").first?.value(forHTTPHeaderField: "X-Request-ID"))
}

@Test func leavesAnErrorStatusThatIsNoRefusalToTheClient() async throws {
    let session = StandIn.session("plain.test", [.answer(500, "<html>down</html>")])
    let (response, answer) = try await send(Transport(session: session), "plain.test")
    #expect(response.status.code == 500)
    #expect(answer == "<html>down</html>")
}

@Test func findsTheRefusalInsideTheGeneratedClientsError() {
    let refused = Refused(status: 404, error: "gone", faults: [], requestID: "r")
    let wrapped = ClientError(
        operationID: "/doctor", operationInput: (), causeDescription: "transport", underlyingError: refused)
    #expect(Refused(wrapped) == refused)
    #expect(Refused(URLError(.timedOut)) == nil)
}

@Test func retriesAnIdempotentRequestTheServerCouldNotAnswer() async throws {
    let session = StandIn.session("retry.test", [.answer(503, "{}"), .failure(.networkConnectionLost), .answer(200, "{}")])
    let (response, _) = try await send(Transport(retries: 2, backoff: .zero, session: session), "retry.test", .get)
    #expect(response.status == .ok)
    let seen = StandIn.seen("retry.test")
    #expect(seen.count == 3)
    // One request, sent three times: the same ID each time.
    #expect(Set(seen.compactMap { $0.value(forHTTPHeaderField: "X-Request-ID") }).count == 1)
}

@Test func givesUpAfterItsRetries() async throws {
    let session = StandIn.session("down.test", [.answer(503, "{}")])
    let (response, _) = try await send(Transport(retries: 2, backoff: .zero, session: session), "down.test", .put)
    #expect(response.status.code == 503)
    #expect(StandIn.seen("down.test").count == 3)
}

@Test func neverRetriesAPost() async throws {
    let session = StandIn.session("post.test", [.failure(.networkConnectionLost), .answer(200, "{}")])
    await #expect(throws: URLError.self) {
        try await send(Transport(retries: 2, backoff: .zero, session: session), "post.test")
    }
    #expect(StandIn.seen("post.test").count == 1)
}

@Test func asksTheSessionToGiveUpAfterTheTimeout() async throws {
    let session = StandIn.session("timeout.test", [.answer(200, "{}")])
    _ = try await send(Transport(timeout: .seconds(7), session: session), "timeout.test")
    #expect(StandIn.seen("timeout.test").first?.timeoutInterval == 7)
}
