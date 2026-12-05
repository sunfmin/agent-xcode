Which platforms an app targets, how one codebase serves them and its editions, and the lowest OS versions it runs on.

## The platforms

- An app targets iOS, macOS, or both, chosen when it is made (`agent-xcode new --platforms ios,macos`). iPadOS is not a target of its own: the iPad is a device family of the iOS target (`TARGETED_DEVICE_FAMILY` `1,2`), so an iOS app runs on the iPad unless its `project.yml` says it does not.
- Each platform is one app target in `project.yml`, `<Name>` for iOS and `<Name>Mac` for macOS, both depending on the one package `<Name>Kit`. They share the package, and share views only where the same code reads right on both; what differs per platform is a file of that target, not an `#if` inside a shared view.
- Not Mac Catalyst, not "Designed for iPad" on the Mac: a macOS app is a macOS target, with macOS's windows, menus and keyboard.
- The UI is chosen when the app is made: SwiftUI (`agent-xcode new --ui swiftui`, the default) or native (`--ui native`), which is UIKit on iOS and AppKit on macOS ([uikit-appkit](help:uikit-appkit)). Every rule of this manual holds for both, but where a topic names a SwiftUI API.

## Editions

- An app shipped as more than one App Store app from one codebase (a global edition and a China edition, each with its own bundle identifier, settings and SDKs) has editions, chosen when it is made (`agent-xcode new --editions global,cn`) or added (`agent-xcode add edition <name>`); `agent-xcode.toml` lists them. One package `<Name>Kit` serves all of them.
- Each edition is one app target per platform, `<Name><Edition>` for iOS and `<Name><Edition>Mac` for macOS (`TallyGlobal`, `TallyCnMac`), each with its render-test target and its scheme, and every target named the module `<Name>` (`<Name>Mac` on the Mac), so the shared sources and render tests build in each. The first edition takes the bundle identifier `<prefix>.<name>`, each other `<prefix>.<name>.<edition>`; each sets its display name (`INFOPLIST_KEY_CFBundleDisplayName`) in `project.yml`.
- An edition is a value in code, never an `#if`: the package's `Edition` enum has a case per edition, each edition's target has `Apps/Editions/<edition>/AppEdition.swift` (`let appEdition = Edition.<edition>`), and the entry passes it to the model, which decides by it. What differs between editions is their configuration and the files of their own targets: `Apps/Editions/<edition>/`, in that edition's targets alone, holds its `Info.plist` fragment (merged into what Xcode generates: an SDK's URL schemes, a filing's text) and the code that calls an SDK only it links.
- An SDK one edition links is a package in `project.yml`'s `packages:` and a dependency of that edition's app targets alone; the package never depends on it, and what calls it sits in `Apps/Editions/<edition>/` behind a protocol the package defines ([shape](help:shape)).
- A capability one edition takes alone is written `<capability>@<edition>` (`--with appstore@cn`, `--with auth,auth-cn@cn`): it is in that edition's targets, settings and listing only, and what it writes in the package and `Apps/Shared` is every edition's. A capability of the package (`store`, `l10n`, `api`, `consent`, `auth`) is the whole app's.
- The gate runs every edition's render tests, on every platform, on each run: an edition no gate renders is an edition that breaks unseen. `agent-xcode release` archives each edition's app and uploads it to the app record its bundle identifier names; `store/<edition>/` is its listing.

## The lowest versions

- A new app's deployment target is iOS 18 and macOS 15 unless it is made with others (`--min-ios`, `--min-macos`). The target is set once, in `project.yml`'s `deploymentTarget`, and the package's `platforms` in `Package.swift` name the same versions.
- Keep the deployment target as the project has it. A newer API goes behind `if #available(iOS 26, macOS 26, *)` with a fallback that works, or waits for the issue that raises the target. Name both platforms in every `#available`, even in a file only one target compiles, so the file can move.
- Raising a deployment target is a change of its own, with its reason in a decision, never a side effect of using an API.

## Code for one platform

- Platform code is kept apart by file, in the target that needs it. Inside the package, `#if os(iOS)` / `#if os(macOS)` (or `#if canImport(UIKit)`) marks the rare code that differs; the package's tests run on the host, macOS, so a branch only iOS takes is tested through the protocol it sits behind.
- Test what the app keeps and decides on the host; test what a platform shows on that platform's destination ([build-and-test](help:build-and-test), [render](help:render)).
- The iPad is not a large iPhone: it has Split View, Slide Over, Stage Manager's free-sized windows, a pointer and a hardware keyboard. A screen the iPad shows holds at every width it can be given ([render](help:render)), and its common actions have keyboard shortcuts.
- A Mac app has a menu bar, windows the user resizes, and a keyboard first: each command is a menu item with a shortcut (`.commands`, or `NSMenu` with `--ui native`), windows restore their size and place, and nothing assumes a touch.
