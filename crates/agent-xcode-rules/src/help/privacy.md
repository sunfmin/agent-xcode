How an app asks for consent before anything leaves the device: one gate in the package that every module that reports starts and sends through, a consent screen on first launch, the AI processing disclosed and asked apart, and the terms, the privacy policy and the withdrawal in the settings. Use it before an app sends anything off the device (telemetry, diagnostics, push registration, an upload) or sends personal data to a third party's AI.

## The gate

- Until the user agrees to the current terms, the app runs only what stays on the device: no module that collects or reports is initialized, and no request of one is sent. China's Personal Information Protection Law and the MIIT's rules ask this of an app before consent; App Review Guideline 5.1.2(i) asks that personal data sent to a third party's AI be disclosed, and agreed to, first.
- The package's `Consent` (`agent-xcode new --with consent` writes it) is the one gate, and its state the one home of the answer: `undecided` (never asked, or asked at an older version), `declined` (only local features, until the user agrees in the settings) or `agreed(aiProcessing:)`. It keeps the answer in `UserDefaults` with the version of the terms it was given to; raising `ConsentTerms.version` when the terms or the privacy policy change makes every user `undecided` again.
- A module that reports is started through the gate and sends through it, never on its own: `consent.whenAllowed(.reporting) { … }` starts it now or the moment the user agrees, and `consent.uplink(.reporting, through: network)` hands it an `Uplink` that throws `NotConsented` before the user agrees and after they withdraw, so nothing reaches `network`. A module that builds its own `URLSession` or starts an SDK from the app's entry escapes the gate.
- Telemetry and MetricKit's diagnostics are such modules, started and sent through the gate ([telemetry](help:telemetry)), and so is push registration ([push](help:push)).
- What a purpose allows: `.reporting` (telemetry, diagnostics, push registration, the consent's own record) once the user agreed; `.aiProcessing` (a photo or other personal data sent to the AI processor the terms name) only when they also turned it on.

## The screens

- On first launch, and whenever the state is `undecided`, the entry shows `ConsentScreen` and nothing else: what stays on the device, what is sent and why, the terms and the privacy policy as links, and two answers of the same weight, agree and not now. The AI processing is a toggle of its own, off until the user turns it on, naming who receives the data (`ConsentTerms.aiProcessor`).
- The privacy settings, `PrivacySettings`, are always reachable: from a screen on iOS, from the `Settings` scene on macOS. They link the terms and the privacy policy, turn the AI processing on or off, and withdraw the consent, or give it after it was declined.
- Their words are keys of the String Catalog, translated into each language the app ships, never literals ([l10n](help:l10n)); `--with consent` needs `l10n`. Its screens are SwiftUI: a native app writes its own on the same `Consent`. Each is drawn by render tests across the matrix, the answer given through accessibility, and the test holds the state it led to ([render](help:render)).

## The terms of each edition

- `appTerms` holds the version, the terms' and the privacy policy's URLs and the AI processor's name: in `Apps/Shared/AppTerms.swift`, or, with editions, in each edition's `Apps/Editions/<edition>/AppTerms.swift`, so each edition's users agree to their own documents ([platforms](help:platforms)). `consent` is the whole app's, never one edition's.

## The record of the consent

- With a backend ([backend](help:backend)), the consent is recorded there by a command of the backend's own, called through the client generated from its document: `Consent(terms:record:)` takes the call, and makes it only once the user agreed, with a `ConsentRecord`: `version` (an `Int`, the terms') and `aiProcessing` (a `Bool`). The app keeps no second client for it.
- The command's name and fields are the backend's to choose: the app's closure maps the record onto them, and nothing else fixes a path or a body. It is called at each agreement, a changed AI answer among them, so the last one recorded holds; declining and withdrawing call nothing, and a call that fails is not made again.

## The privacy manifest

- `Apps/Shared/PrivacyInfo.xcprivacy`, in every app target, is the app's privacy manifest, which App Store Connect reads at each upload. `--with consent` (and `auth`) writes it.
- Each required-reason API the code the app ships calls is declared in `NSPrivacyAccessedAPITypes` with the reason Apple's list gives for it: `UserDefaults` and `@AppStorage` (`NSPrivacyAccessedAPICategoryUserDefaults`, `CA92.1` for the app's own), a file's creation or modification date, `systemUptime` and `mach_absolute_time`, the disk's free space, the active keyboards. An upload calling one undeclared is refused. Doctor's `required_reason` names the first call of each category no manifest declares; a test's code is not shipped and not read.
- An embedded framework (`.framework`, `.xcframework`) carries its own `PrivacyInfo.xcprivacy`; a package from outside brings its own, which its release must carry.
- `NSPrivacyCollectedDataTypes` declares what `data-inventory.yaml` lists ([telemetry](help:telemetry)): a dictionary per kind of data, its items of that kind together, `NSPrivacyCollectedDataTypeLinked` and `NSPrivacyCollectedDataTypeTracking` true when any of them is, and the purposes of all of them. Change the inventory and the manifest together: doctor's `collected_data` names each kind declared otherwise.

## The permissions' purpose strings

- Each purpose string iOS shows when it asks a permission (`NSCameraUsageDescription`, any `NS…UsageDescription`, in an Info.plist or as project.yml's `INFOPLIST_KEY_…`) is translated into each language of the app's String Catalog, in `Apps/Shared/InfoPlist.xcstrings`, a String Catalog in every app target whose keys are the Info.plist's ([l10n](help:l10n)). Doctor's `usage_description` names each untranslated one.
- `NSUserTrackingUsageDescription` is asked only by an app that tracks, which `data-inventory.yaml`'s `tracking` and the manifest's `NSPrivacyTracking` say; doctor's `tracking_description` names it in an app that tracks no one, which App Review rejects.

## The checks

The package's tests hold the gate on the host, the network a fake that counts what it was asked to send: before the user agrees, after they decline and after they withdraw, every purpose is refused and the fake was sent nothing; the AI processing is refused without its own toggle; a raised version asks again; the record is sent only after the user agreed.
