# Compliance generated from the declarations

The owner decided it (2026-12-04, for iMealAgent's production release): China's edition shows in the app its SDK list, its personal-information collection list, its third-party sharing list, its filing number and the name and filing or registration number of each model it calls; content its AI generated is labelled as such (《人工智能生成合成内容标识办法》, in force from 2025-09-01). These are generated from declaration files, never written by hand in the page.

- **`compliance`, on `telemetry`**: what the app collects is telemetry's `data-inventory.yaml`; the SDKs are `sdk-inventory.yaml`'s, new beside it. Without `telemetry` it is refused `bad_compliance`.
- **One edition may take it alone, `compliance@cn`**: what it writes in the package and `Apps/Shared` is every edition's; each edition's `AppCompliance.swift` holds its page, or nil for an edition without one. China's edition must take it, which the help says; agent-xcode reads no edition's name as China's.
- **The page lists the generated declarations**: `agent-xcode telemetry`, which already generates from the data inventory, generates `Declared.swift` from both inventories, and doctor's `compliance_declarations` finds it drifted, so a page that no longer says what the files declare fails the app's gate. The third parties are the SDKs that collect.
- **The filing numbers and the models are the edition's configuration**, Swift beside its other configuration (`AppTerms`, `AppTelemetry`): each is a value one edition has, not a declaration the backend reads.
- **One label, explicit and implicit**: `AIContentLabel` where AI content is shown; an exported image carries it drawn in its corner and, in its metadata, IPTC's `trainedAlgorithmicMedia` and the `AIGC` field in TC260's namespace (measured: ImageIO writes both to a PNG's XMP and reads them back).

## Considered Options

- **A command of its own, `agent-xcode compliance`**: the data inventory feeds both the events and the page, so one command regenerating everything made from it keeps a change to it from leaving one of them behind.
- **The filing numbers in `sdk-inventory.yaml` or `agent-xcode.toml`**: they differ by edition, and the app already keeps each edition's values as Swift in its own directory.
- **Refusing an edition named `cn` without the page**: it would make one name special to the tool, which nowhere else reads an edition's name.

## Consequences

The skeleton is 21: `--with compliance` writes `sdk-inventory.yaml`, the package's `ComplianceInfo`, `AIContentMark` and the generated declarations with host tests, the app's compliance page reached from the privacy settings, `AIContentLabel`, each edition's `AppCompliance.swift`, render tests, and their words in ten languages. `add` now fills a capability's sections from the capabilities the app records too, as `new` does. The implicit label's namespace and `Label`'s value are as transcribed from TC260's practice guide, unconfirmed against GB 45438-2025's annex E. The slow gate's editions sample takes `compliance@cn`.
