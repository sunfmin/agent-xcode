import Foundation
import {{Name}}Kit

{{#editions}}
/// Where this edition's events and diagnostics are sent, and the edition each report names: the
/// backend that checks them against tracking-plan.yaml (`agent-xcode help telemetry`).
let appTelemetry = TelemetryEndpoint(url: URL(string: "https://{{edition}}.example.com/telemetry")!, edition: "{{edition}}")
{{/editions}}
{{^editions}}
/// Where the app's events and diagnostics are sent: the backend that checks them against
/// tracking-plan.yaml (`agent-xcode help telemetry`).
let appTelemetry = TelemetryEndpoint(url: URL(string: "https://example.com/telemetry")!, edition: nil)
{{/editions}}
