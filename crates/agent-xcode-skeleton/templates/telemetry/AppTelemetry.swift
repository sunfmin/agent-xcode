import Foundation
import {{Name}}Kit

{{#editions}}
/// The backend this edition's events and diagnostics are sent to, and the edition each names.
let telemetryBackend = "https://{{edition}}.example.com"
let telemetryEdition: String? = "{{edition}}"
{{/editions}}
{{^editions}}
/// The backend the app's events and diagnostics are sent to; one edition, unnamed.
let telemetryBackend = "https://example.com"
let telemetryEdition: String? = nil
{{/editions}}

/// Where the reports are sent: the backend that checks them against tracking-plan.yaml
/// (`agent-xcode help telemetry`).
let appTelemetry = TelemetryEndpoint(url: URL(string: telemetryBackend + "/telemetry")!, edition: telemetryEdition)
