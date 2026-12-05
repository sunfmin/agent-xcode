import Foundation
import {{Name}}Kit

{{#editions}}
/// The backend this edition's events and diagnostics are sent to.
let telemetryBackend = "https://{{edition}}.example.com"

/// Where this edition's events and diagnostics are sent, and the edition each report names: the
/// backend that checks them against tracking-plan.yaml (`agent-xcode help telemetry`).
let appTelemetry = TelemetryEndpoint(url: URL(string: telemetryBackend + "/telemetry")!, edition: "{{edition}}")
{{/editions}}
{{^editions}}
/// The backend the app's events and diagnostics are sent to.
let telemetryBackend = "https://example.com"

/// Where the app's events and diagnostics are sent: the backend that checks them against
/// tracking-plan.yaml (`agent-xcode help telemetry`).
let appTelemetry = TelemetryEndpoint(url: URL(string: telemetryBackend + "/telemetry")!, edition: nil)
{{/editions}}
