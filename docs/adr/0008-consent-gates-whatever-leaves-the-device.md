# Consent gates whatever leaves the device

The owner decided it (2026-12-04, for iMealAgent's production release): "用户同意隐私政策之前，不初始化任何会采集或上报的模块" (China's Personal Information Protection Law and the MIIT's rules), and personal data such as photos is disclosed and explicitly agreed to before it goes to a third party's AI (App Review Guideline 5.1.2(i)). The terms and the privacy policy have an entry in the app.

- **One gate, in the package**: `agent-xcode new --with consent` writes `Consent`, the user's answer (`undecided`, `declined`, `agreed(aiProcessing:)`) and its one home. A module that reports is started through `whenAllowed` and sends through `uplink`, which refuses each request before the user agrees and after they withdraw, so the rule is held where the request is made, and a host test with a fake network shows nothing sent before consent.
- **Versioned**: the answer is kept with the version of the terms it was given to; a raised version asks every user again.
- **The AI processing apart**: its own toggle, off until turned on, naming who receives the data; `.aiProcessing` is allowed only with it.
- **Each edition its terms**: `AppTerms.swift` in each edition's directory (`Apps/Shared` for an app of one edition): the global and China editions publish different documents. `consent` is the whole app's.
- **The record**: with a backend, `Consent(terms:record:)` takes the call of the backend's own consent command through the generated client, made only once agreed; agent-xcode writes no endpoint the backend lacks.
- **Its words and screens**: keys of the String Catalog, so `consent` needs `l10n`; the screens are SwiftUI, and `--ui native` is refused, a native app writing its own on the same `Consent`. Telemetry, push and every later module that reports take the gate rather than open a way of their own.

## Considered Options

- **A flag each module checks**: every module re-decides, and the one that forgets sends before consent; the gate at the request decides once.
- **Consent screens for UIKit and AppKit too**: four screens to keep in step for a choice no app here has made yet; a native app gets the same package type and a refusal naming it.

## Consequences

The skeleton is 11; an app without `consent` is written as before but for the header. The slow gate's editions sample is made `--with l10n,consent` and renders both screens in each edition on iOS and macOS; `gate.sh`'s samples are unchanged.
