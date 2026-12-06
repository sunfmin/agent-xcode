// The app side of the gate's `--with api` sample: agent-xcode's gate copies this into the
// sample's package tests, serves the sample backend, an agent-cli tool made `--with serve`, on
// loopback, and names it in SAMPLE_BACKEND. It reads the backend's `findings` as the generated
// client has them, so a backend that renames the field fails to build here. Its call sends
// `doctor`'s own body, the schema the backend's document gives that path.
import AgentXcodeHTTP
import Foundation
import SampleKit
import Testing

/// The sample backend the gate serves.
func server() throws -> URL {
    let named = ProcessInfo.processInfo.environment["SAMPLE_BACKEND"].flatMap { URL(string: $0) }
    return try #require(named, "SAMPLE_BACKEND names no server: agent-xcode's gate serves the sample backend and sets it")
}

let doctor = Components.Schemas.Doctor(command: .doctor)

@Test func callsTheBackendAndReadsItsAnswer() async throws {
    let answer = try await Backend.client(server: try server())._sol_doctor(body: .json(doctor)).ok.body.json
    let findings = try #require(answer.value1?.findings, "the backend answered no doctor's answer: \(answer)")
    #expect(findings.allSatisfy { !$0.fix.isEmpty })
}

@Test func aRefusalIsRefusedWithTheBackendsCode() async throws {
    // A path no command has: the backend refuses it, unknown_path, 404.
    let client = Backend.client(server: try server().appending(path: "nowhere"))
    let error = await #expect(throws: (any Error).self) { try await client._sol_doctor(body: .json(doctor)) }
    let refused = try #require(error.flatMap { Refused($0) }, "not a refusal: \(String(describing: error))")
    #expect(refused.status == 404)
    #expect(refused.faults.map(\.code) == ["unknown_path"])
    #expect(refused.requestID.isEmpty == false)
}
