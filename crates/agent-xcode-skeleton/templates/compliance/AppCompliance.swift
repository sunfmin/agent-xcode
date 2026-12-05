import Foundation
import {{Name}}Kit

/// The compliance page, reached from the privacy settings: the filing number (APP 备案号), each
/// model the AI features call with its filing or registration number, and what sdk-inventory.yaml
/// and data-inventory.yaml declare. China's edition must show one; nil, the edition has none
/// (`agent-xcode help compliance`).
{{^compliance}}
let appCompliance: ComplianceInfo? = nil
{{/compliance}}
{{#compliance}}
let appCompliance: ComplianceInfo? = ComplianceInfo(
{{#editions}}
    edition: "{{edition}}",
{{/editions}}
{{^editions}}
    edition: nil,
{{/editions}}
    appFiling: "京ICP备00000000号-1A",
    models: [FiledModel(name: "Example Model", filing: "Beijing-ExampleModel-20260101")])
{{/compliance}}

/// Who the app's AI-generated images name as their producer, in their metadata.
let aiContentProducer = "{{Name}}"
