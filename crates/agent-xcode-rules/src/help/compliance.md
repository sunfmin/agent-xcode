How an app shows what China mainland asks an app to show: a compliance page generated from its declarations, the SDKs it links, the personal information it collects, the third parties that receive some, its filing number and the models its AI features call with theirs; and the one "AI-generated" label on content its AI made, drawn where it is shown and carried in an exported image. Use it before an app links a third-party SDK, ships an edition in China mainland, or shows or exports content an AI generated.

## The page

- China mainland asks an app to list in the app the SDKs it links, the personal information it collects and the third parties it shares some with (PIPL and the MIIT's rules), and to show its filing number (APP 备案号) and, for a generative AI feature, each model's name and its filing or registration number. The edition shipped there takes `compliance` (`agent-xcode new --with compliance@cn`, on `telemetry`); an app of one edition, or one whose every edition shows the page, takes it whole.
- `ComplianceScreen`, in `Apps/Shared`, is reached from the privacy settings through `ComplianceLink`, and lists only what `ComplianceInfo` holds: nothing on it is written by hand. Its words are keys of the catalog ([l10n](help:l10n)); the declarations' own words are shown as written.
- `appCompliance`, in `Apps/Shared/AppCompliance.swift` or each edition's `Apps/Editions/<edition>/AppCompliance.swift`, is the edition's configuration: `ComplianceInfo(edition:appFiling:models:)` with its filing number and each `FiledModel(name:filing:)`, or nil for an edition with no page. `aiContentProducer` there names who an exported image says made it.

## The declarations

- `sdk-inventory.yaml`, at the app's root, is the one home of the third-party SDKs the app links: a list `sdks`, each with `name`, `developer` (the company the data goes to), `version`, `purpose` (what the app uses it for), `collects` (the kinds of data it collects, as `data-inventory.yaml`'s `category` names them: `user_id`, `email_address`, `coarse_location`, …; `[]` for none), `privacy_policy` (an `https://` link) and, for one only some editions link, `editions`, each an edition of `agent-xcode.toml`. Adding an SDK starts here.
- What the app collects is `data-inventory.yaml`'s ([telemetry](help:telemetry)); the third parties that receive some are the SDKs whose `collects` is not empty.
- An SDK a package of its own brings names it as `package`, the identity `Package.resolved` pins it by (the last part of its URL, lowercased: `googlesignin-ios`); one named as its package is pinned needs none. Commit the `Package.resolved` Xcode writes (under `<Name>.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/`, un-ignored) and doctor's `sdk_inventory` holds the two together: each package it pins, Apple's and agent-xcode's runtime aside, is an SDK of the inventory, a package that one brings among them, and each SDK's `package` is pinned.

## Data kept in the country

- An edition whose users' data may not leave the country (China's) links no SDK that sends it abroad. `agent-xcode.toml` says which, in `[residency]`: `editions`, the editions kept in the country (an app of one edition leaves it out, and is kept whole), and `overseas`, each SDK, as `sdk-inventory.yaml` names it, that sends data abroad. Doctor's `overseas_sdk` names each overseas SDK such an edition links, as the inventory's `editions` say; agent-xcode reads no edition's name as China's.

```toml
[residency]
editions = ["cn"]
overseas = ["GoogleSignIn"]
```
- `agent-xcode telemetry` generates from the two `Packages/<Name>Kit/Sources/<Name>Kit/Compliance/Declared.swift`, `Declarations.app`, which `ComplianceInfo` lists, each edition the SDKs it links. The file is headed as generated and never edited: doctor's `compliance_declarations` finds it drifted until it is generated again, so a page that no longer says what the files declare fails the app's gate.

## The AI-generated label

- Every piece of content the app's AI generated or synthesized carries the label where it is shown, as China's measures for labelling AI-generated content ask (《人工智能生成合成内容标识办法》, in force from 2025-09-01): `AIContentLabel`, the one label, in `Apps/Shared/AIContentLabel.swift`; `.aiGenerated()` puts it in a view's corner, and `AIResultCard` shows a result with it above.
- An image the AI generated leaves the app, shared or saved, only through `AIContentLabel.exported(_:id:locale:)`: the label drawn in its bottom trailing corner and, in its metadata, the implicit label, IPTC's digital source type `trainedAlgorithmicMedia` and the `AIGC` field (`Label`, `ContentProducer`, `ProduceID`) in the TC260 namespace, written by the package's `AIContentMark`. Its namespace and `Label`'s value are as transcribed from TC260's practice guide: check them against GB 45438-2025's annex E before the edition ships.

## The checks

- The package's tests hold, on the host: an edition lists the SDKs it links, and the third parties are those that collect; the page lists what the generated declarations hold; an exported image has the badge in its corner and the label in its metadata, and an image without it has none.
- The render tests draw the page across the matrix, saying each model, SDK, item collected and third party the edition's page holds, and a result card with its label above it; and export an image through the app's label.
