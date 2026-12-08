Where logic, views, models and the store go: use it before a new screen, a new kind of data, a new model or pipeline stage, or a change to what the app stores.

## Logic apart from views

- The logic lives in the repo's local Swift package (`Packages/<Name>Kit` in an app this tool made), whose platforms include macOS, and which imports no SwiftUI, UIKit or AppKit. Foundation, Core ML, Vision, Accelerate, CoreImage, ImageIO and SQLite3 are fine there: they all run on the host. Each app target depends on the package and adds only views, the app's entry point and the edges one platform alone has (PhotoKit, `BGTaskScheduler`, Background Assets, `NSWorkspace`), each behind a protocol the package defines. A new repo starts this way. An existing repo moves logic out only as far as its issue needs.
- A module earns its place by depth: much deciding behind few public types. Ask: if it were gone, would every caller re-decide what it decides? If not, fold it in.
- Pass in what varies: the date as a clock, randomness as a generator, the store as a value its caller makes, model files as a directory URL. A function that reads `Date.now` itself cannot be tested at midnight.
- A screen with state worth testing gets one `@Observable` model, `@MainActor` (unless the target's default isolation already is). With SwiftUI it is owned with `@State` at the screen that creates it and passed down with `@Bindable` or `@Environment`; with UIKit or AppKit the view controller that creates it holds it ([uikit-appkit](help:uikit-appkit)). Its methods are the intents the view sends, each one line in the view's button, gesture or action. A screen that only shows a value needs no model. Why: the model is the seam a host test reaches, and a model with nothing to decide is ceremony.
- A rule the app keeps (a count never negative, a name never empty) is a type whose only initializer checks it, so nothing past the edge has to check it again.

## Data on the device

- Storing is one module's job. Pick the least that holds the issue's data, and record the choice in a decision when it is new:
  - SwiftData for records the app queries through views;
  - a `Codable` file in Application Support for a small document;
  - SQLite (the system `SQLite3` module) for large indexes, progress tables or anything the spec names it for;
  - a memory-mapped flat file for vectors;
  - `@AppStorage` (or `UserDefaults`) for a setting.
- A write is whole: a file is written with `.atomic` or written beside the old one and renamed, a SwiftData change is saved in one context save, an SQLite change is made in one transaction. A kill leaves the old data or the new.
- The store opens in memory, or in a temporary directory, for tests and previews, through the same code path the app uses. It is the real store, not a mock.
- Data a user kept survives every update. A store is versioned from its first release: a SwiftData `VersionedSchema` with a `SchemaMigrationPlan`, a `user_version` and migrations for SQLite, a format version field in a file. A changed type is a new version with a migration, and a test opens a store written by the version before. Never change a stored type in place. `agent-xcode doctor` finds a store not versioned so as its rules `swiftdata_version` and `sqlite_version`.
- What a user did by hand (named, merged, corrected) is kept apart from what the app computed, and no recomputation overwrites it.
- A macOS app is sandboxed too: it keeps its data in its own container, and reaches a file outside it only through what the user chose (an open panel, a drop) and a security-scoped bookmark it keeps.

## The project

- The project is generated: `project.yml` (XcodeGen) is the one file that says what the targets, settings, schemes and package dependencies are. The `.xcodeproj` is in `.gitignore` and made by `xcodegen generate`, which the gate runs before it builds. Never edit or commit a generated `project.pbxproj`. Why: workers land in parallel, and a hand-edited project file is the file that conflicts and breaks silently.
- Targets take their sources by directory, so a new Swift file needs no change to `project.yml`. `project.yml` changes only for a target, a setting, a scheme or a dependency, in the change that needs it, and `xcodegen generate` followed by the build proves it.
- A repo that already commits its `.xcodeproj` and has no `project.yml` keeps it: use folder-synchronized groups there, and do not move it to XcodeGen unless the issue says so.
- Use one main type per file, with files in folders by feature. The scheme the gate builds is declared in `project.yml` (or, in a repo without one, committed as a shared scheme), one per platform, and its test action lists every test target the gate must run, the package's too, since xcodebuild runs only the tests its scheme names.
- An app of several editions is one package and an app target per edition and platform; what differs between editions is configuration and each edition's own directory, `Apps/Editions/<edition>`, never an `#if` ([platforms](help:platforms)).
- A Swift package this repo's apps share with other apps (the render harness, the HTTP layer to a backend) is a dependency pinned to a commit in `project.yml`, never a copy of its files.
- agent-xcode's Swift runtime, `AgentXcodeRuntime`, is such a package, with three products: `AgentXcodeRenderTesting` ([render](help:render)), `AgentXcodeHTTP` ([backend](help:backend)) and `WechatOpenSDK` ([accounts](help:accounts)). This manual describes it at the commit this agent-xcode was built from, and an app pinned to an older one may lack what a topic names. `agent-xcode upgrade --dry-run` lists `project.yml` in `written` when the pin is another commit; `agent-xcode upgrade` moves it, there and in the package's `Package.swift`, with the skeleton's files. The package's next `swift build` then moves its `Package.resolved`: commit it too.
