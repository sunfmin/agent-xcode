import Foundation
import {{Name}}Kit

{{#compliance}}
{{#editions}}
/// This edition's compliance page, reached from the privacy settings: its filing number (APP
/// 备案号), each model its AI features call with its filing or registration number, and what
/// sdk-inventory.yaml and data-inventory.yaml declare of it. China's edition must show one; nil,
/// the edition has none (`agent-xcode help compliance`).
let appCompliance: ComplianceInfo? = ComplianceInfo(
    edition: "{{edition}}",
{{/editions}}
{{^editions}}
/// The app's compliance page, reached from the privacy settings: its filing number (APP 备案号),
/// each model its AI features call with its filing or registration number, and what
/// sdk-inventory.yaml and data-inventory.yaml declare (`agent-xcode help compliance`).
let appCompliance: ComplianceInfo? = ComplianceInfo(
    edition: nil,
{{/editions}}
    appFiling: "京ICP备00000000号-1A",
    models: [FiledModel(name: "Example Model", filing: "Beijing-ExampleModel-20260101")])

/// Who the app's AI-generated images name as their producer, in their metadata.
let aiContentProducer = "{{Name}}"
{{/compliance}}
{{^compliance}}
/// This edition shows no compliance page: China's edition does (`agent-xcode help compliance`).
let appCompliance: ComplianceInfo? = nil

/// Who the app's AI-generated images name as their producer, in their metadata.
let aiContentProducer = "{{Name}}"
{{/compliance}}
