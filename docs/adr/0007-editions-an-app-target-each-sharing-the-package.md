# Editions: an app target each, sharing the package

The owner decided it (2026-12-04, for iMealAgent's production release): one app ships as a global edition and a China edition, "同一个 package，两个 App 配置，各自 bundle ID、设置和 SDK". Only the China edition takes the WeChat SDK, real-name verification and its filing's text.

- **The shape**: `agent-xcode new --editions global,cn` (and `add edition <name>`) makes an app target per edition and platform, `<Name><Edition>` and `<Name><Edition>Mac`, each with its render tests and scheme, sharing `<Name>Kit`. All are named the module `<Name>` (`<Name>Mac`), so the shared sources and tests build in each.
- **A value, not `#if`**: the package's `Edition` enum has a case per edition; `Apps/Editions/<edition>/AppEdition.swift`, in that edition's targets alone, holds `let appEdition = Edition.<edition>`, which the entry passes to the model. What differs between editions is their configuration and `Apps/Editions/<edition>/`: its `Info.plist` fragment (`INFOPLIST_FILE`, merged into what Xcode generates) and the code that calls an SDK only it links.
- **Each fact's home**: agent-xcode.toml records the choices `upgrade` and `release` read, the editions (`editions = [...]`) and what one takes alone (`"appstore@cn"` in `with`, as `--with appstore@cn` names it). The bundle identifiers, display names and an edition's SDK packages live in project.yml, where Xcode reads them and where the bundle identifier already lived; `release` reads each target's from there. A second copy in the record would drift from the one Xcode builds.
- **Bundle identifiers**: the first edition keeps `<prefix>.<name>`, so an app that gains editions keeps its App Store record; each other is `<prefix>.<name>.<edition>`.
- **What one edition takes alone**: only a capability of an app target, `appstore` (its screenshot target and its listing, `store/<edition>/` with edition.toml). The package's capabilities (`store`, `l10n`, `api`) are the whole app's, since every edition shares the package; `--with store@cn` is refused (`bad_edition`).
- **The gate**: every edition's render tests, on every platform.

## Considered Options

- **Build configurations or `#if EDITION_CN` in one target**: a flag compiled away is a branch no test of the other edition builds, and the per-edition settings would hide in configuration-scoped build settings.
- **The shared sources as a framework**: a third module with no behaviour of its own.

## Consequences

The skeleton is 10; an app without editions is written as before but for the header. An app of one edition, unnamed, keeps its targets named for the app alone and its listing `store/main/`. `store shots` takes its screenshots in the first edition taking `appstore`; editions with screens of their own in the listing would need shots per edition. The slow gate's editions sample (`--platforms ios,macos --with l10n`, `global,cn`) runs both editions' render tests and archives all four apps.
