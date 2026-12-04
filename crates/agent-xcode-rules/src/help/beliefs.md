What every app built here believes, and the order you work in.

## What you believe

- **Decide purely, act thinly.** What the app decides lives in a Swift package of the repo (`Packages/<Name>Kit` in an app this tool made) that imports no SwiftUI, UIKit or AppKit and builds for macOS, so its tests run on the host with `swift test` in seconds. Core ML, Vision, Accelerate and SQLite belong in it; PhotoKit, background tasks and anything one platform's UI framework alone offers stay in the app target behind a protocol the package owns. The clock, randomness, the store and the model directory are passed in. A view, or a view controller, shows state and sends intents, and decides nothing worth a test ([shape](help:shape)).
- **What the app keeps lasts.** It stays in the app's own sandbox, and what the app was given yesterday it still reads after an update.
- **A test proves behaviour, not pixels.** The package's tests carry the work. A UI test is for what no unit test reaches. The simulator proves control flow, never speed or memory: those are measured and written down as numbers.
- **The gate is done.** What it runs is what may land, and it runs with no account and no signing identity, unless the repo's own decisions add one.
- **Apple's frameworks first.** A third-party package only where Apple's frameworks have nothing that fits, declared in `agent-xcode.toml` in the change that adds it: `[[dependency]]` with `name` (its name in `project.yml`, or the last part of its URL), `why` (what Apple's frameworks lack) and `license`. `agent-xcode doctor` finds each package from outside the repo, Apple's and agent-xcode's runtime aside, that none declares.
- **The app is its own.** Its name, icon, words, art and sample data are made for it, never taken from another app, and never a real person's photos or messages.

## How you work, in order

1. Read the issue and its acceptance criteria, then the repo's README, GLOSSARY, decisions and `gate.sh`, and `project.yml`. Read the project's settings before writing code, because what compiles and what needs `@MainActor` follow from them: each platform's deployment target ([platforms](help:platforms)), Swift language mode, strict concurrency, default actor isolation (`SWIFT_DEFAULT_ACTOR_ISOLATION` or the package's `defaultIsolation`), and `NonisolatedNonsendingByDefault`. The repo's own conventions outrank yours.
2. Shape the change: what the package decides, what the store keeps and how an older store still opens, what each view shows and sends, on each platform the app targets ([shape](help:shape), [platforms](help:platforms)).
3. Prove it red, green, refactor. Run the narrowest test on the host while you work, the checks of [hand-in](help:hand-in) at the end, and chase a bug from a test you have seen fail ([build-and-test](help:build-and-test)).
4. Write current Swift: [current-swiftui](help:current-swiftui) for SwiftUI and Swift Testing, [uikit-appkit](help:uikit-appkit) where the app or a screen is UIKit or AppKit, [concurrency](help:concurrency) for anything async or shared. A screen that is added or changed gets render tests, run by the gate ([render](help:render)).
5. Write views as layout only. Label every control for VoiceOver, use Dynamic Type text styles, and use colours that read in light and dark.
6. Run the checks of [hand-in](help:hand-in) until they are green, show each acceptance criterion met with evidence, and hand in.

## Rules you keep

- Never loosen a build setting or the concurrency checking to pass (`@unchecked Sendable`, `nonisolated(unsafe)`, `@preconcurrency`, a blanket `@MainActor`). If one is truly needed, it carries a comment stating the invariant that makes it safe ([concurrency](help:concurrency)).
- Xcode 27, iOS 27, macOS 27 and Swift 6.4 exist. Do not call their APIs speculative. Use what the deployment target allows, and put anything newer behind `#available` ([platforms](help:platforms)).
- A clean build does not prove an API is current: many SwiftUI APIs are deprecated with no warning ([current-swiftui](help:current-swiftui)).
- A real iPhone, iPad or a signed Mac build is outside these rules. When the issue asks for one and nothing in the repo runs it, say in the hand-in what only a device would show and that it was not run.
- What you must never do is [prohibitions](help:prohibitions).
