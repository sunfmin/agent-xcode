//! The `agent-xcode` binary: it parses a command into a `Request`, carries it
//! to `handle` (in-process, the feature `local`), and prints its `Answer`
//! with the exit code the answer derives.

use std::{
    ffi::OsString,
    io::{self, Write},
    process::ExitCode,
};

use agent_help::{All, DryRun, Help};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, error::ErrorKind};

// Apart from the imports above, so its place does not hang on the name.
use agent_xcode_core::{
    Add, Answer, Api, Doctor, Inventory, New, Next, Refusal, Release, Request, Rule, Simulator,
    Store, StoreAction, Telemetry, Upgrade,
    pool::{BOOT_WITHIN, IDLE_SECONDS},
};
#[cfg(feature = "local")]
use agent_xcode_service as service;

#[cfg(not(feature = "local"))]
compile_error!("no transport: build with the feature `local`");

/// How an app for Apple's platforms is built here: iOS, iPadOS and macOS, in Swift, with SwiftUI or with UIKit and AppKit, its logic in a package tested on the host, its project generated, its gate the definition of done.
///
/// This manual is the rules, and their only copy: each topic below is one part of them. Run `agent-xcode help <topic>` for one, or `agent-xcode help all` for every one in the order to read them, before you shape or change an app. They hold for every platform and for both UIs (`--ui swiftui` and `--ui native`) but where a topic says otherwise.
///
/// `help` answers Markdown on stdout, the one departure from one JSON object per command. Every other command prints one JSON object on stdout. A refused command prints `{"error": "…", "faults": [{"code", "message", "fix"}]}` and exits non-zero; its codes:
///
/// {table:refusal}
///
/// Run `agent-xcode <command> --help` before a command's first run; start with `agent-xcode doctor`.
#[derive(Parser)]
#[command(name = "agent-xcode", version = agent_xcode_core::VERSION)]
#[command(verbatim_doc_comment, disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Writes a new app's repository: an Xcode project generated from `project.yml`, its logic in a package, its screen held by render tests, and a `./gate.sh` that is green as written.
    ///
    /// Run it once per app, before any of its code. It reads whether `--dir` exists and what it holds, and writes there, from skeleton {const:SKELETON}:
    ///
    /// - `project.yml`, for XcodeGen: one app target per platform, `<Name>` for iOS (iPhone and iPad, `TARGETED_DEVICE_FAMILY` `1,2`) and `<Name>Mac` for macOS, each with a render-test target, `<Name>RenderTests` and `<Name>MacRenderTests`, hosted by its app; one scheme per platform, whose test action lists every test target, the package's too; Swift 6 with complete concurrency checking; the deployment targets of `--min-ios` and `--min-macos`; and agent-xcode's Swift runtime, pinned to the commit this binary was built from. The `.xcodeproj` it generates is in `.gitignore` ([shape](help:shape), [platforms](help:platforms)).
    /// - `Apps/Icon/AppIcon.icon`, the app's icon, an Icon Composer file (`icon.json` and an SVG glyph, a seed to redraw as the app's own) that every app target builds as `AppIcon`: App Store Connect refuses a build without its icons and `CFBundleIconName` ([beliefs](help:beliefs)).
    /// - `Packages/<Name>Kit`, the app's logic: a Swift package for iOS and macOS that imports no SwiftUI, UIKit or AppKit, holding an example rule, `Count`, never below zero, and the screen's `@Observable` model, with Swift Testing tests run on the host ([beliefs](help:beliefs), [shape](help:shape)).
    /// - `Apps/iOS` and `Apps/macOS`, for each platform chosen: the app's entry and one screen, the counter, laid out only, its controls labelled for VoiceOver, its count and controls given accessibility identifiers (`counter.count`, `counter.remove`, `counter.add`) and its text in Dynamic Type styles; with `--ui swiftui` a SwiftUI `App` and view, with `--ui native` UIKit's app and scene delegates and a view controller on iOS, AppKit's app delegate, menu and a view controller on macOS ([current-swiftui](help:current-swiftui), [uikit-appkit](help:uikit-appkit)).
    /// - `Tests/Render`: the screen rendered by the runtime's harness across [render](help:render)'s matrix, light and dark, the default and the AX3 text size (on iOS), the smallest and the largest width, each asserting what it says, its identifiers, that each word is inside the window, that no two overlap and, on iOS, that each control is 44×44 pt or more.
    /// - `gate.sh`: `xcodegen generate`, `docfit check`, `truefit check` (each stand-in held to its contract and each promise of `docs/adr` to its test; on a truefit too old to have it, the gate stops naming the upgrade), `slimfit check` (the package's `swift test`, on the host), then each platform's render tests through `xcodebuild test` with `CODE_SIGNING_ALLOWED=NO` and a DerivedData of its own, the iOS ones on a simulator it leases from `agent-xcode simulator`'s pool and releases when it ends, and, when `lightbox` is on the PATH, their pictures added to it, failing on a changed screen no commit describes ([render](help:render), [build-and-test](help:build-and-test), [hand-in](help:hand-in)).
    /// - With `--with store`, the store, in `Packages/<Name>Kit/Sources/<Name>Kit/Store`: SwiftData, versioned from its first release, `StoreSchemaV1` (a `VersionedSchema` holding an example model, `SavedCount`) and `StoreMigrationPlan` (a `SchemaMigrationPlan` with that one version and no stage); `Store.open(.memory)` and `Store.open(.file(url))`, one path for tests, previews and the app; and `StoreTests`, a count saved in memory and read back, and a store written to a file and read back when opened again. `Store`'s comment says how a changed model becomes a new version with its migration and its test ([shape](help:shape)).
    /// - With `--with l10n`, the app's words in a String Catalog, `Apps/Shared/Localizable.xcstrings`, which every app target builds, seeded with a key for each word the skeleton's screens show, translated into each of `--languages` (the first the catalog's sourceLanguage and `project.yml`'s `developmentLanguage`); `STRING_CATALOG_GENERATE_SYMBOLS` in `project.yml`, so the views name their words by the symbols Xcode generates, `Text(.addOne)`, never a literal; `LocalizationTests` in the package, holding every key translated into every language the catalog has, and no Swift file under `Apps/` writing words as a literal, each fault named by its key, or its file and line; and `Tests/Render/Layout/Languages.swift`, which adds to each platform's render matrix a row for each language the app ships and one for the longest ([l10n](help:l10n)).
    /// - With `--with api`, the backend's client: the OpenAPI document `--openapi` names, a path or an `http(s)` URL, as a backend agent-cli tool's `help openapi` answers it, in `Packages/<Name>Kit/Sources/<Name>Kit/openapi.json` beside `openapi-generator-config.yaml`, from which swift-openapi-generator's plugin generates the client at each build; the package depending on it and on agent-xcode's runtime at the same commit as `project.yml`, whose `AgentXcodeHTTP` is the transport; `Backend.swift`, which builds the `Client` on it; `agent-xcode.toml`'s `[api]`, recording where the document came from, its version and its hash, for `agent-xcode api`; and `-skipPackagePluginValidation` on each `xcodebuild` of `gate.sh` ([backend](help:backend)).
    /// - With `--with appstore`, the App Store listing `agent-xcode store` keeps: `store/main/en-US.toml`, the edition `main` in English, `store/main/review.toml`, App Review's details, its notes given and its contact and review account left for a person to fill, and `store/screenshots.toml`, the scenes `counter` and `counted`; and, with iOS, `Tests/Screenshots/iOS/StoreScreenshots.swift`, the screenshot test `store shots` runs, which launches the app in each locale it is given and brings each scene on screen, in the UI-test target `<Name>Screenshots` and a scheme of that name, which the gate never runs (`agent-xcode store --help`).
    /// - With `--with consent` (and `l10n`, whose catalog holds its words; SwiftUI only), the gate between the app and whatever leaves the device ([privacy](help:privacy)): in the package, `Consent.swift`, the user's answer (`undecided`, `declined` or `agreed(aiProcessing:)`) kept with the version of the terms it was given to, every module that reports started through `whenAllowed` and sending through `uplink`, which refuses each request until the user agrees and after they withdraw, and, with a backend, the consent recorded through its client only once agreed; `ConsentTests`, a fake network asserting it was sent nothing before consent; `Apps/Shared/ConsentScreen.swift`, the first launch's screen, the AI processing asked apart; `Apps/Shared/PrivacySettings.swift`, the terms, the privacy policy, the AI toggle and the withdrawal, reached from the counter on iOS and the `Settings` scene on macOS; `AppTerms.swift`, the terms' version, URLs and AI processor, in `Apps/Shared` or, with editions, in each edition's `Apps/Editions/<edition>`; `Apps/Shared/PrivacyInfo.xcprivacy`, the privacy manifest, declaring `UserDefaults` with its reason and, with `telemetry`, what `data-inventory.yaml` lists (with `auth` alone too); each entry showing the consent screen until the user answers; the screens' keys in the catalog; and, on each platform, `Tests/Render/<platform>/ConsentScreenRenderTests.swift`, both screens drawn across the matrix and answered through accessibility.
    /// - With `--with auth` (and `l10n`, whose catalog holds its words; SwiftUI only), the user's account and its session at a backend agent-cli made `--with session` ([accounts](help:accounts)): in the package, `Auth/AuthClient.swift`, the actor that signs in with a provider's credential at `/auth/<provider>`, sends each request with the access token, refreshes once on 401 however many requests got it and retries each once, signs out and deletes the account; `Auth/TokenStore.swift`, the session's one home, `KeychainTokenStore` and `MemoryTokenStore`; `Auth/Account.swift`, the state the screens see, the deletion's steps and `AnonymousProvider`; `Auth/AppAttest.swift`, App Attest's assertion with each request; `AuthTests`, a fake backend holding the refresh sent once, the retry and the store emptied on sign-out; `Apps/Shared/SignInScreen.swift`, a button for each way to sign in, Sign in with Apple as Apple draws it; `Apps/Shared/AccountScreen.swift`, signing out and the deletion, the subscription notice first, reached from the counter on iOS and the `Settings` scene on macOS; `SignInWithAppleProvider.swift` and `GoogleProvider.swift`, GoogleSignIn-iOS a package of `project.yml` every app target links; `AppAuth.swift`, the backend and the ways to sign in, in `Apps/Shared` or, with editions, in each edition's `Apps/Editions/<edition>`; `Apps/Shared/<Name>.entitlements`, Sign in with Apple's; Google's client ID and URL scheme in the app's Info.plist (`Apps/Shared/Info.plist`, or each edition's); each entry showing the sign-in screen while signed out, after the consent screen with `consent`; the screens' keys in the catalog; and, on each platform, `Tests/Render/<platform>/AuthRenderTests.swift`, both screens drawn across the matrix and answered through accessibility.
    /// - With `--with auth-cn` (on `auth`), or `auth-cn@<edition>` for one edition, how users in China sign in ([accounts](help:accounts)): in the package, `Auth/PhoneOTPProvider.swift`, a phone number and the code `AuthClient.sendCode` asks the backend's `/sms/send` for, counted down until another may be asked and saying when the backend refused one, its credential sent to `/auth/phone`; `Auth/WeChatLogin.swift`, what the screens see of WeChat; `AuthSession.phone`, and `AuthClient` refusing every request but `/account/phone`'s binding while an account that must have a phone has none (`Account`'s `mustBindPhone`); with host tests of each; in `Apps/Shared`, the phone number's form and `BindPhoneScreen`, the entry showing it while `account.state.needsPhone`, and the sign-in screen offering `.phone` and `.wechat`; for the edition taking it, `WeChatProvider.swift` (WeChat's OpenSDK, the runtime's product `WechatOpenSDK`, which only its iOS app target links), its AppAuth.swift's ways `[.phone, .wechat, .apple]` and `appRequiresPhone = true`, project.yml's `WECHAT_APP_ID` and `WECHAT_LINK_HOST`, its Info.plist's WeChat keys and `LSApplicationQueriesSchemes`, and its entitlements' `applinks:`; every other edition `appRequiresPhone = false` and `appWeChat = nil`; render tests of the phone number's sign-in, the binding and the sign-in screen without WeChat on each platform; their words in the catalog; and `WechatOpenSDK` declared in `agent-xcode.toml`.
    /// - With `--with purchase` (on `auth`), subscriptions, the backend the one judge of what the user may use ([purchases](help:purchases)): in the package, `Purchase/PurchaseClient.swift`, the App Store as a protocol and `StoreKitPurchaseClient`, StoreKit 2's (`Transaction.updates`, a purchase carrying the user's id as its `appAccountToken`, `AppStore.sync` restoring, `Transaction.currentEntitlements`), and `Purchase/EntitlementStore.swift`, the `@Observable` entitlements the screens read, the device's guess until the backend answers, each transaction reported to `/purchase/report` through `AuthClient` before it is finished; with host tests of it on a fake App Store and a fake backend; `Apps/Shared/Paywall.swift`, the App Store's `SubscriptionStoreView` of `appSubscriptionGroup` with restoring purchases, managing the subscription, the terms and the privacy policy always on it, reached from the account screen; `AppPurchase.swift`, the group and `appPolicies`, in `Apps/Shared` or each edition's `Apps/Editions/<edition>`; each entry keeping the entitlements while the user is signed in; `Tests/StoreKit/<Name>.storekit`, the StoreKit configuration each scheme runs the app with; with iOS, `Tests/StoreKit/PurchaseStoreKitTests.swift` in the render-test target, StoreKitTest buying, restoring and refunding on the simulator with no account; render tests of the paywall on each platform; and its words in the catalog.
    /// - With `--with telemetry` (on `consent`), what the app reports, collected and sent only once the user agreed ([telemetry](help:telemetry)): `tracking-plan.yaml`, every event the app may send with its properties, their types, whether each holds personal information and the editions that track it, and `data-inventory.yaml`, what the app collects, why and for how long, the two files the backend reads too; in the package, `Telemetry/TrackedEvents.swift`, generated from the plan (`agent-xcode telemetry`), `Telemetry/Telemetry.swift`, which keeps each report in a store across launches and sends it through the consent's uplink in order, the events in batches, a refused batch first again, and drops what was not sent when the user withdraws, and `Telemetry/Diagnostics.swift`, MetricKit's diagnostics subscribed to once the user agreed and the redacted ring of log lines feedback attaches; `TelemetryTests`, a flaky network holding that nothing is collected or sent before consent and that what was made offline is sent in order once it is back; `AppTelemetry.swift`, the endpoint, in `Apps/Shared` or each edition's `Apps/Editions/<edition>`; and each entry making the telemetry and the diagnostics from its consent and tracking the plan's event.
    /// - With `--with support` (on `auth`), the user's way to support ([support](help:support)): in the package, `Support/SupportServer.swift`, the backend's `support feedback`, `support inbox` and `support read` as a protocol, sent by `AuthClient` with the access token, `Support/FeedbackForm.swift`, the `@Observable` form whose screenshot and log are sent only while their boxes are ticked, and `Support/Inbox.swift`, the `@Observable` messages of the signed-in user and their unread count, read as the backend records it; `SupportTests`, a fake backend holding that an attachment goes only when ticked and the inbox's read and unread; in `Apps/Shared`, `FeedbackScreen.swift` (a screenshot picked with `PhotosPicker`, with `telemetry` the redacted log offered), `InboxScreen.swift` and `SupportSection.swift`, reached from the account screen; `AppSupport.swift`, `appWeChatService`, an edition's WeChat customer service link, in `Apps/Shared` or each edition's `Apps/Editions/<edition>`; each entry keeping the inbox while the user is signed in; render tests of the feedback form and of the inbox, empty and holding messages, on each platform; and their words in the catalog.
    /// - With `--with push` (on `consent` and `auth`), push notifications ([push](help:push)): in the package, `Push/PushServer.swift`, the backend's `push register` and `push unregister` as a protocol, sent by `AuthClient` with the access token, and `Push/PushNotifications.swift`, the `@Observable` notifications, asked for provisionally once the user agreed and with the system's prompt only when a feature asks (with `support`, a sent feedback), the device's token registered once per change for the signed-in user and unregistered before they sign out, and `PushRoute`, where an opened notification leads (with `support`, the inbox); `PushTests`, a fake system and a fake backend holding that nothing is asked or registered before consent, a token is reported once, and signing out unregisters it; `Apps/Shared/PushDelegate.swift`, the application's delegate handing over the token and the opened notification; each entry registering the device while the user is signed in; each `.entitlements` holding `$(APS_ENTITLEMENT)` with `$(APS_ENVIRONMENT)`, which project.yml sets by platform (`aps-environment`, `com.apple.developer.aps-environment`) and by configuration (`development` in Debug, `production` in Release).
    /// - With `--with compliance` (on `telemetry`), or `compliance@<edition>` for one edition, as China mainland's must, what China mainland asks an app to show ([compliance](help:compliance)): `sdk-inventory.yaml`, each third-party SDK the app links, its developer, version, purpose, the kinds of data it collects, its privacy policy and the editions that link it, seeded with the SDKs its capabilities link; in the package, `Compliance/Compliance.swift`, `ComplianceInfo`, an edition's page, listing what `Declarations.app` holds, which `Compliance/Declared.swift` is, generated from `sdk-inventory.yaml` and `data-inventory.yaml` as `agent-xcode telemetry` generates it, and `Compliance/AIContentMark.swift`, an exported image's badge in its corner and its implicit label in its metadata; `ComplianceTests`, holding an edition's lists and an exported image's labels; in `Apps/Shared`, `ComplianceScreen.swift`, the filing number, the models and their filing numbers, the SDKs, the personal information collected and the third parties sharing it, reached from the privacy settings, and `AIContentLabel.swift`, the one "AI-generated" label, `.aiGenerated()` and `AIResultCard`; `AppCompliance.swift`, `appCompliance`, the edition's filing number and models, or nil for an edition without the page, in `Apps/Shared` or each edition's `Apps/Editions/<edition>`; render tests of the page and of a labelled result on each platform; and their words in the catalog.
    /// - With `--editions`, an app target per edition and platform, all sharing the package ([platforms](help:platforms)): in `project.yml`, `<Name><Edition>` for iOS and `<Name><Edition>Mac` for macOS (`TallyGlobal`, `TallyCnMac`), each with its render-test target and scheme, every one named the module `<Name>` (`<Name>Mac`), the first edition's bundle identifier `<prefix>.<name>` and each other's `<prefix>.<name>.<edition>`, its display name, and its `INFOPLIST_FILE`, `Apps/Editions/<edition>/Info.plist`, a fragment merged into what Xcode generates; `Apps/Editions/<edition>/AppEdition.swift`, `let appEdition = Edition.<edition>`, in that edition's targets alone; in the package, `Edition.swift`, an enum with a case per edition, which `CounterModel` takes as `edition:` and every entry, screen and render test passes `appEdition` to, never an `#if`; `agent-xcode.toml`'s `editions`; and `gate.sh` running every edition's render tests on every platform. A capability written `<capability>@<edition>` is that edition's alone: with `appstore@cn`, only the edition `cn` has the screenshot target, `<Name>CnScreenshots`, and the listing, `store/cn/`, with `edition.toml` naming its bundle identifier; without `@`, each edition has `store/<edition>/`.
    /// - Seeds, the app's own from the start: `agent-xcode.toml`, recording the name, the platforms, the UI, the capabilities and the skeleton's version; `factorium.toml`, whose `[gate]` runs `./gate.sh` (holding the host's `ios-simulator` for an iOS app) and whose `[idle]` runs the fits', agent-xcode's and lightbox's tasks; `slimfit.toml`, with the package as its suite; `truefit.toml`; `README.md`; `GLOSSARY.md`; and `docs/adr/0001-built-by-agent-xcode-rules.md`, the decision to build by these rules.
    ///
    /// `gate.sh`, `Tests/Render/Layout/Layout.swift` and, with `l10n`, `Tests/Render/Layout/Languages.swift` are the skeleton's: each is headed `agent-xcode skeleton <n>, <hash>: agent-xcode upgrade rewrites this file while the hash matches the rest of it; delete this line to keep your edits.`, `<n>` the skeleton's version and `<hash>` that of the rest of the file. Edit one by deleting that line first: the file is the app's own from then on. A header in an older skeleton's words, `generated by agent-xcode, do not edit: skeleton <n>, <hash>`, is read the same, and `upgrade` rewrites the file with the new one while its hash holds. Every other file is the app's own from the start.
    ///
    /// Then, in `--dir`, it runs `git init` (branch `main`); `rolesmith use felix/ios-app-coder --into claude-code`; `docfit init`; `slimfit init`, which builds and measures the package's tests; and `truefit promise`; staging every file, committing none. It takes no step outside the machine: no push, no repository, no factorium checkout. Run the app's `./gate.sh` next.
    ///
    /// It answers `{"written": ["<dir>/project.yml", …], "findings": [{"finding": "…", "fix": "…"}]}`: every file it wrote, and what the new app still lacks, each with its fix: each program its setup or gate runs that is not on the PATH, each resource its `factorium.toml`'s `[gate] resources` holds that this host's factorium declares none of (asked by `factorium settings --resource <name>`, which changes nothing; none where there is no factorium or it does not answer, as it answers none of its own workers), with the line that declares it, each program that failed, and each promise truefit finds to mark. With `--dry-run` it writes nothing and runs nothing but that question of factorium, and answers the same: what it would write, and what this machine lacks. Files are written beside `--dir`, then moved there whole, so a kill midway leaves it as it was.
    ///
    /// With `--in-repo`, `--dir` is a subdirectory, missing or empty, of an existing git repository, such as a product repository's `apps/` beside a backend agent-cli made `--in-repo` in its `server/`. What a repository has one of stays the root's: it writes no `factorium.toml` and no `slimfit.toml`, and runs no `git init`, `rolesmith use`, `docfit init` or `slimfit init`, since factorium reads one record per repository and slimfit and docfit keep their configuration and baselines only at the root. It writes the rest as above, but for the decision, numbered one past the highest of the ADRs git tracks under any `docs/adr` of the repository, so a citation names one decision, and pointing at the app's files from the root, where the root's `docfit check` reads them (`apps/project.yml`); `agent-xcode.toml` records `in_repo = true`; its `gate.sh` runs alone in `--dir`, with `swift test --package-path Packages/<Name>Kit` in place of `slimfit check` and without `docfit check`, which the root's gate runs once for the whole repository. It runs `truefit promise` in `--dir`, stages only `--dir`'s files, writes nothing outside `--dir`, and answers as findings what the root needs: the line its `gate.sh` runs, the suite of its `slimfit.toml`, `docfit init`, what its `factorium.toml` gates with (the baselines it regenerates, `ios-simulator` for an iOS app, what its `[idle]` runs) and the role in its `rolesmith.toml`. No release is set up: a `[cut]` is the root's to add when the app ships.
    ///
    /// It refuses, naming every fault at once, writing nothing and exiting 1: a bad name (`bad_name`), a platform (`unknown_platform`), a UI (`unknown_ui`) or a capability (`unknown_capability`) there is not, a language agent-xcode has no words for or `--languages` without `l10n` (`bad_languages`), `consent` without `l10n` or with `--ui native` (`bad_consent`), `auth` without `l10n` or with `--ui native` (`bad_auth`), `purchase` without `auth` (`bad_purchase`), `telemetry` without `consent` (`bad_telemetry`), `support` without `auth` (`bad_support`), `push` without `consent` or `auth` (`bad_push`), `compliance` without `telemetry` (`bad_compliance`), `api` without `--openapi`, `--openapi` without `api`, naming no OpenAPI 3 document it could read, or one holding a boolean schema (`true` or `false`, which OpenAPI 3.1 allows) where swift-openapi-generator cannot parse one, naming its place (`bad_openapi`), a version below the runtime's lowest (`bad_version`), a bundle identifier's prefix that is not reverse DNS (`bad_bundle_id_prefix`), an edition's name that is no lowercase name or is named twice, or a `<capability>@<edition>` naming an edition `--editions` lacks or a capability of the package (`bad_edition`), a `--dir` that holds something (`not_empty`) or is a file (`not_a_directory`), and, with `--in-repo`, a `--dir` in no git repository (`not_in_repo`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    New {
        /// The app's name, such as `Tally`: its targets', its package's (`<Name>Kit`) and its types' prefix.
        #[arg(verbatim_doc_comment)]
        name: String,
        /// Where to write it, a directory that is missing or empty; `./<name>` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
        /// The platforms, comma-separated: `ios` (iPhone and iPad) and `macos`.
        #[arg(
            long,
            value_name = "PLATFORM,…",
            default_value = "ios",
            verbatim_doc_comment
        )]
        platforms: String,
        /// The UI: `swiftui`, or `native`, which is UIKit on iOS and AppKit on macOS.
        #[arg(
            long,
            value_name = "UI",
            default_value = "swiftui",
            verbatim_doc_comment
        )]
        ui: String,
        /// The lowest iOS it runs on; iOS 18 or newer.
        #[arg(
            long,
            value_name = "VERSION",
            default_value = "18.0",
            help_heading = agent_help::FIELDS,
            verbatim_doc_comment
        )]
        min_ios: String,
        /// The lowest macOS it runs on; macOS 15 or newer.
        #[arg(
            long,
            value_name = "VERSION",
            default_value = "15.0",
            help_heading = agent_help::FIELDS,
            verbatim_doc_comment
        )]
        min_macos: String,
        /// What its bundle identifier starts with, reverse DNS: the app's is `<prefix>.<name in lowercase>`.
        #[arg(
            long,
            value_name = "PREFIX",
            default_value = "com.example",
            help_heading = agent_help::FIELDS,
            verbatim_doc_comment
        )]
        bundle_id_prefix: String,
        /// The capabilities, comma-separated: {const:CAPABILITIES}; none when not given. Each is the whole app's, or, written `<capability>@<edition>`, only that edition's: one of {const:OF_AN_EDITION}, never one of the package's, {const:WHOLE_APP}.
        #[arg(
            long,
            value_name = "CAPABILITY,…",
            default_value = "",
            verbatim_doc_comment
        )]
        with: String,
        /// The editions, comma-separated, such as `global,cn`: an app target per platform for each, sharing the package; none when not given, the app then one edition, unnamed.
        #[arg(
            long,
            value_name = "EDITION,…",
            default_value = "",
            verbatim_doc_comment
        )]
        editions: String,
        /// With `l10n`, the languages its catalog is seeded in, comma-separated, the development language first: {const:LANGUAGES}; `en` when not given.
        #[arg(
            long,
            value_name = "LANGUAGE,…",
            default_value = "",
            verbatim_doc_comment
        )]
        languages: String,
        /// With `api`, the backend's OpenAPI document, a path or an `http(s)` URL, such as the file `<tool> help openapi > openapi.json` writes. A relative path is read from the current directory and recorded from `--dir`'s, so the record holds in every checkout: `server/target/openapi.json` given in a repository's root, for an app in its `apps/`, is recorded `../server/target/openapi.json`.
        #[arg(
            long,
            value_name = "PATH-OR-URL",
            default_value = "",
            verbatim_doc_comment
        )]
        openapi: String,
        /// `--dir` is a subdirectory of an existing git repository, such as a product repository's `apps/`: it writes the app there and answers what the repository's root needs as findings, writing nothing outside `--dir`.
        #[arg(long, verbatim_doc_comment)]
        in_repo: bool,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Adds one capability to an app `agent-xcode new` made: the files `new --with` it writes; or, `add edition <name>`, one edition.
    ///
    /// It reads the app's `agent-xcode.toml` at `--dir`, `.` when not given, for its name and its capabilities, and whether each of the capability's files is there. It writes each one the app lacks as `new --with` the capability writes it, beside its place then moved there, adds the capability to `with` in `agent-xcode.toml`, and stages what it wrote with `git add`. A file the app has is never written: when `agent-xcode.toml` does not list the capability yet, each is a finding naming it, to compare by hand. Run again, it writes nothing more. A capability's files are new files, so no file the app has changes: `store`'s are in the package, and `xcodegen generate` and the package's tests take them as they are. What a capability needs changed in the app's own files is a finding with its fix: for `l10n`, `project.yml` building the catalog, and the views' literals and the render tests, which its `LocalizationTests` name; for `api`, `Package.swift` depending on the generator, its runtime and the transport, and `gate.sh`'s `xcodebuild` runs taking `-skipPackagePluginValidation`; for `appstore`, `project.yml` building and scheming the screenshot test; for `consent`, the catalog's keys of its screens, and each entry showing the consent screen and reaching the privacy settings; for `auth`, the catalog's keys of its screens, `project.yml` building GoogleSignIn, the entitlement and Google's URL scheme, and each entry signing the user in and reaching the account; for `purchase`, the catalog's keys of the paywall, `AuthClient`'s `expectOK` made internal, `project.yml` building the StoreKit tests and running each scheme with the StoreKit configuration, and each entry keeping the entitlements; for `telemetry`, each entry making the telemetry and the diagnostics from its consent and tracking an event; for `support`, the catalog's keys of its screens, and each entry keeping the inbox and the account reaching support; for `push`, the entitlement in each `.entitlements` and its settings in `project.yml`, and each entry registering the device and the account signing out through it; for `compliance`, the catalog's keys of its screens, the declarations generated by `agent-xcode telemetry`, and the privacy settings reaching the page.
    ///
    /// For an app with editions, a file of the capability for each edition (`appstore`'s `store/<edition>/`, with `edition.toml` naming the bundle identifier `project.yml` gives that edition) is written for every edition.
    ///
    /// `add edition <name>` writes the edition's own files as `new --editions` writes them, `Apps/Editions/<name>/AppEdition.swift` and `Info.plist` (and, for an app that had no editions, the package's `Edition.swift`), and adds it to `editions` in `agent-xcode.toml`. What it changes in the app's own files is a finding with its fix: `project.yml`'s app, render-test target and scheme for each platform; the case of `Edition`, or, for an app that had none, `CounterModel` taking `edition:` and its targets renamed; and `gate.sh`, which `agent-xcode upgrade` then writes whole, running the new edition's render tests.
    ///
    /// It answers as `new` does, `{"written": […], "findings": […]}`; with `--dry-run` it writes nothing and answers what it would write. It refuses, naming every fault at once and writing nothing: an edition's name that is no lowercase name or one the app has (`bad_edition`), a capability there is not (`unknown_capability`), a language agent-xcode has no words for or `--languages` without `l10n` (`bad_languages`), `consent` to an app without `l10n` or native (`bad_consent`), `auth` to an app without `l10n` or native (`bad_auth`), `purchase` to an app without `auth` (`bad_purchase`), `telemetry` to an app without `consent` (`bad_telemetry`), `support` to an app without `auth` (`bad_support`), `push` to an app without `consent` or `auth` (`bad_push`), `compliance` to an app without `telemetry` (`bad_compliance`), `api` without an `--openapi` it could read or `--openapi` with another capability (`bad_openapi`), and a `--dir` holding no app `new` made (`not_an_app`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Add {
        /// The capability: {const:CAPABILITIES}; or `edition`, followed by the edition's name.
        #[arg(verbatim_doc_comment)]
        capability: String,
        /// With `edition`, the edition's name, as `new --editions` names one.
        #[arg(verbatim_doc_comment)]
        name: Option<String>,
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
        /// For `l10n`, the languages its catalog is seeded in, as `new --languages`; `en` when not given.
        #[arg(
            long,
            value_name = "LANGUAGE,…",
            default_value = "",
            verbatim_doc_comment
        )]
        languages: String,
        /// For `api`, the backend's OpenAPI document, as `new --openapi`.
        #[arg(
            long,
            value_name = "PATH-OR-URL",
            default_value = "",
            verbatim_doc_comment
        )]
        openapi: String,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Brings an app `agent-xcode new` made to this agent-xcode's skeleton, {const:SKELETON}, and its runtime's pin.
    ///
    /// It reads the app's `agent-xcode.toml` at `--dir`, `.` when not given (for an app made `--in-repo`, the subdirectory `new` wrote it in), for its name, platforms, UI, capabilities, editions, `in_repo` and the `skeleton` it was made from or last upgraded to. Each file of the skeleton's own (`gate.sh`, `Tests/Render/Layout/`) still headed `generated by agent-xcode, do not edit: skeleton <n>, <hash>` with the hash of what it holds, or missing, it rewrites whole as `new` writes it now for those choices. A file the app made its own (no header) and one edited under its header are never written: each is a finding, with its fix. The seeds `new` wrote are the app's own and never written, but for one line each: the runtime's pin, `revision:` under `AgentXcodeRuntime` in `project.yml` and, with `api`, `Packages/<Name>Kit/Package.swift`'s `.package(url: "https://github.com/sunfmin/agent-xcode", revision: …)`, set to the commit this binary was built from; a file holding no such line is a finding. Each file is written beside itself, then moved over it, and `agent-xcode.toml`, recording this skeleton, last, so a run killed midway leaves an app the next run finishes; then it stages what it wrote with `git add`.
    ///
    /// It answers as `new` does, `{"written": […], "findings": [{"finding", "fix"}]}`, and writes nothing when the app is current. With `--dry-run` it writes nothing and answers the same. It refuses, naming every fault at once and writing nothing: a `--dir` with no `agent-xcode.toml` recording a `skeleton` (`no_skeleton`; for an app made by hand, run `doctor`), one recording a skeleton newer than this agent-xcode's (`newer_skeleton`), and one naming no app or no platform (`not_an_app`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Upgrade {
        /// The app's repository, or its subdirectory for an app made `--in-repo`; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Fetches the backend's OpenAPI document again into an app made `--with api`, and builds its package, which generates the client from it.
    ///
    /// It reads the app's `agent-xcode.toml` at `--dir`, `.` when not given, for its name, its capabilities and its `[api]` table; fetches the document from `--openapi` when given, else from the `openapi` that table records, a path or an `http(s)` URL (through `curl`, at most 30 s); and checks it is an OpenAPI 3 document swift-openapi-generator can parse; a relative `openapi` in the record is read from `--dir`, and a relative `--openapi` from the current directory, recorded from `--dir`. It writes it to `Packages/<Name>Kit/Sources/<Name>Kit/openapi.json` and records in `[api]` where it came from, its `info.version` and its hash, each written beside its place then moved there, and stages both with `git add`. Then it runs `swift build --build-tests --package-path Packages/<Name>Kit`, in which swift-openapi-generator's plugin generates the client from the document again: a field the backend renamed or removed fails that build wherever the app reads it ([backend](help:backend)).
    ///
    /// It answers as `new` does, `{"written": […], "findings": […]}`: the two files, and the finding that the package no longer builds, naming the compiler's first error, with its fix: change the app's code, never the document. It refuses, naming every fault at once and writing nothing: a `--dir` holding no app `new` made (`not_an_app`), an app whose `with` lists no `api` (`no_api`), and a document it could not fetch, that is no OpenAPI 3 document or holds a boolean schema the generator cannot parse, or none named (`bad_openapi`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Api {
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
        /// Where to fetch the document from, which it then records; the `openapi` of `agent-xcode.toml`'s `[api]` when not given.
        #[arg(
            long,
            value_name = "PATH-OR-URL",
            default_value = "",
            verbatim_doc_comment
        )]
        openapi: String,
    },
    /// Generates an app's events again from its tracking plan, `tracking-plan.yaml`, into an app made `--with telemetry`, and, with `compliance`, its declarations from `sdk-inventory.yaml` and `data-inventory.yaml`.
    ///
    /// It reads the app's `agent-xcode.toml` at `--dir`, `.` when not given, for its name, its capabilities and its editions, and its `tracking-plan.yaml` and `data-inventory.yaml` there; checks both keep their formats and agree, each property that holds personal information listed in an item's `fields` and each field a property of the plan ([telemetry](help:telemetry)); and writes the Swift the plan generates, `Packages/<Name>Kit/Sources/<Name>Kit/Telemetry/TrackedEvents.swift`, `TrackedEvent` with a function for each event taking its properties typed, so an event the plan lacks does not compile. In an app that takes `compliance`, it reads `sdk-inventory.yaml` too, checks it keeps its format ([compliance](help:compliance)), and writes the declarations it and `data-inventory.yaml` generate, `Packages/<Name>Kit/Sources/<Name>Kit/Compliance/Declared.swift`, `Declarations.app`, which the compliance page lists. Each file is written beside its place then moved there, and staged with `git add`; `agent-xcode doctor` finds it drifted (`telemetry_plan`, `compliance_declarations`) whenever a file it is generated from changes until this runs again.
    ///
    /// It answers as `new` does, `{"written": […], "findings": […]}`. It refuses, naming every fault at once and writing nothing: a `--dir` holding no app `new` made (`not_an_app`), an app whose `with` lists no `telemetry` (`bad_telemetry`), and a plan or an inventory, the SDK inventory among them, missing or breaking its format, each fault naming the file and the place in it (`bad_tracking_plan`).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Telemetry {
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
    },
    /// Answers how an app's repository has drifted from these rules, each finding with its rule, where it is and its fix.
    ///
    /// It reads the repository at `--dir` and writes nothing, files no issue and runs nothing but `git ls-files`, and, where its `factorium.toml`'s `[gate] resources` holds a resource, `factorium settings --resource <name>`, which changes nothing: the files git tracks there, or, outside git, every file under it, each file's size and whether it is executable (git's mode where git tracks it), and the text of its Swift sources (`Package.swift` among them), shell scripts, `project.yml`, `project.pbxproj`, shared schemes, `agent-xcode.toml`, `factorium.toml`, `tracking-plan.yaml`, `data-inventory.yaml` and `sdk-inventory.yaml`. An app in a subdirectory of a larger repository, as `new --in-repo` makes one, is read by giving `--dir` that subdirectory: git lists only the files under it, each by its path from it, and its `gate.sh` and `agent-xcode.toml` are the ones there. A repository `agent-xcode new` made is read as one made by hand: its project from each `project.yml`, and from each `.xcodeproj` with none beside it; its logic packages, the local Swift packages inside the repository that project depends on. A rule the repository keeps otherwise is no finding once its `agent-xcode.toml` declares it, `[[departure]]` with `rule = "<rule>"` and `adr = "<the decision record's path>"`, a file of the repository.
    ///
    /// It answers `{"findings": [{"rule": "…", "file": "…", "line": n, "finding": "…", "fix": "…"}]}`, `file` the path in the repository and `line` only where one line is the finding, an empty list when it finds nothing, and exits 0 whatever it finds. A finding fails the app's gate; debt fails none, and is written on stderr, one `{"debt": {…}}` line each, shaped as a finding. Debt is a file of an older skeleton, as `skeleton_version` says, and what a rule whose entry says `Brought by skeleton <n>` finds in an app whose `agent-xcode.toml` records a skeleton below `<n>`: a release that adds a rule turns no app's gate red, and once the app's record takes skeleton `<n>` (`agent-xcode upgrade`) the rule fails its gate. An app whose record records no skeleton is held to every rule. The rules:
    ///
    /// {table:rule}
    ///
    /// It refuses a `--dir` that is no directory (`no_repository`), exiting 1.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Doctor {
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
    },
    /// Answers what `agent-xcode doctor` judges as tasks, in the form factorium's idle work files: its findings, and its debt, the files of an older skeleton and the drifts of a rule a newer skeleton brought.
    ///
    /// It reads what `doctor` reads and writes nothing; agent-xcode never files an issue itself. A task is one change that lands alone: one per finding, but the files of an older skeleton, findings or debt, which one `agent-xcode upgrade` rewrites, so they are one task, `drift-skeleton_version`. An app's `factorium.toml` runs `agent-xcode next --all` in its `[idle]`, so each skeleton agent-xcode raises reaches the app as an upgrade task rather than a red gate.
    ///
    /// It answers `{"by": "agent-xcode <version>", "task": {…} or null, "counts": {"<kind>": n}, "next": "…"}`, with `--all` `"tasks": […]` in place of `task`. A task has `kind`, `drift-<rule>`, `summary`, `files`, `evidence` (its findings), `steps` and `accept`. It refuses a `--dir` that is no directory (`no_repository`), exiting 1.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Next {
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
        #[command(flatten)]
        all: All,
    },
    /// Answers each screen the app's render tests drew and the accessibility identifiers on it: the contract a script that finds elements by identifier, or a table of an app's screens, reads.
    ///
    /// It reads the output of the render tests, never the Swift sources: each `render(name, …)` of the runtime's harness writes `<name>.json` beside `<name>.png`, the name, the file of the test that rendered it, and each accessibility element's identifier and label. It walks `--dir` for each such pair, entering no `.git`, `.build`, `DerivedData`, `node_modules` or `.swiftpm`, and writes nothing and runs nothing. A render test writes into the repository only on the iOS simulator (`Tests/Render/out/iOS` in an app `agent-xcode new` made); on the Mac and on a device both files go to the test's temporary directory and its result bundle, so they are listed only once exported into `--dir` ([render](help:render)). A file left by a render since removed is listed until it is deleted.
    ///
    /// It answers `{"screens": [{"name": "…", "file": "…", "png": "…", "identifiers": ["…"]}]}`, sorted by name: `name` as `render` was given it (one per row of a test's matrix), `file` the test's file and `png` the picture's, each a path in the repository when it is in it, and `identifiers` each identifier on screen once, in the order the harness walked them, empty when the screen sets none.
    ///
    /// On disk, `<name>.json` is `{"screen": "…", "file": "…", "elements": [{"identifier": "…", "label": "…"}]}`, `identifier` and `label` each absent when the element has none. Every runtime from commit `75b3c93` (first released in v0.1.5) writes it whole, `file` included; one pinned before it writes only the PNG. An app's pin is the `revision:` under `AgentXcodeRuntime` in its `project.yml` (and, made `--with api`, in `Packages/<Name>Kit/Package.swift`); `git -C <agent-xcode's clone> merge-base --is-ancestor 75b3c93 <revision>` exits 0 for a pin that writes it, and `agent-xcode upgrade` moves one that does not.
    ///
    /// It refuses, exiting 1: a `--dir` that is no directory (`no_repository`), and one holding no `<name>.json` beside a `<name>.png` (`not_rendered`), whose fix says what to run first.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Inventory {
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
    },
    /// Uploads a version of an app `agent-xcode new` made to TestFlight: runs its gate drawing every language, stamps the version into `project.yml`, archives and exports each platform for App Store Connect, uploads each through App Store Connect's API and waits until TestFlight has processed it. Submitting for review and releasing on the App Store stay a person's, in App Store Connect.
    ///
    /// factorium's cut runs it, in a clone of the base's tip, as the `[cut]` of the `factorium.toml` `new` writes says:
    ///
    /// ```toml
    /// [cut]
    /// steps = ['(eval "$(optokens env apple-dev-signing)"; agent-xcode release $FACTORIUM_VERSION)']
    /// limit = 3600
    /// ```
    ///
    /// An app has no `formula`, which is a Homebrew tool's. For an app made `--in-repo`, whose root `new` writes no `[cut]` in, add this one to the root's `factorium.toml` with `--dir <the app's directory>` after the version. The table's keys are `factorium help factorium-toml`'s. An agent working on an app never runs it but with `--dry-run`: an upload happens only in a cut.
    ///
    /// It reads `agent-xcode.toml` at `--dir`, `.` when not given, for the app's name, platforms and editions, and `project.yml` for each app target's bundle identifier, the first `PRODUCT_BUNDLE_IDENTIFIER` under the target. Then, in order:
    ///
    /// 0. It runs the app's `gate.sh` with `RENDER_LANGUAGES=all`, so the render tests draw every language the app ships and the longest at the hardest row, where each gate draws only English and Simplified Chinese ([l10n](help:l10n)), with this `agent-xcode` first on the `PATH`. Its whole output is in `.build/release/render-all.log`. A red gate refuses the release (`build_failed`) before anything is stamped or built.
    /// 1. It writes the version into `project.yml`'s `MARKETING_VERSION`, the leading `v` dropped, and the build number, the Unix time in seconds, into its `CURRENT_PROJECT_VERSION`, so each run's build is later than the last; and runs `xcodegen generate`.
    /// 2. It writes the App Store Connect API key's `.p8` and the team's development identity into a directory only this user reads, and imports the identity into a keychain of its own, added to the user's search list while it runs; on its end, refused or not, the search list is as it was and both are deleted.
    /// 3. For each platform, the scheme `<Name>` for iOS and `<Name>Mac` for macOS (for an app with editions, each edition's, `<Name><Edition>` and `<Name><Edition>Mac`): `xcodebuild archive` to `.build/release/<scheme>.xcarchive`, signed automatically (`CODE_SIGN_STYLE=Automatic`, `DEVELOPMENT_TEAM`, `-allowProvisioningUpdates` with `-authenticationKeyPath`, `-authenticationKeyID` and `-authenticationKeyIssuerID`), which registers the bundle identifier on its first run; then `xcodebuild -exportArchive` for App Store Connect (`method` `app-store-connect`, `destination` `export`, signed automatically, Xcode's cloud-managed distribution certificate) to `.build/release/<scheme>/`, an `.ipa` for iOS and a `.pkg` for macOS. Each run's whole output is in `.build/release/<step>.log`.
    /// 4. For each archive, it looks the app up by its target's bundle identifier, `GET /v1/apps`, so each edition goes to its own app record; starts a build upload, `POST /v1/buildUploads`, with the version, the build and the platform; reserves its file, `POST /v1/buildUploadFiles`; sends each part as the answer's `uploadOperations` say; commits it with its MD5, `PATCH /v1/buildUploadFiles/<id>`; then asks every 20 s, at most 45 minutes, until the upload is `COMPLETE`, then until its build, looked up by the app, its number and its platform (`GET /v1/builds`, since an upload names no build), is listed with `processingState` `VALID`, ready for TestFlight. (Xcode's export reserves an upload of its own that stays `AWAITING_UPLOAD` and becomes no build.) Each request carries a fresh token, ES256, signed by `openssl`. No fastlane, no altool.
    ///
    /// It reads from the environment, as the optokens profile `apple-dev-signing` holds them: `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_PRIVATE_KEY_B64` (the key's `.p8`, base64), `APPLE_DEV_TEAM`, `APPLE_DEV_P12_B64` (the development identity's `.p12`, base64) and `APPLE_DEV_P12_PASSWORD`.
    ///
    /// With `--dry-run` it does steps 0 to 3 and uploads nothing, and when it ends, refused or not, it puts `project.yml` and each `Package.resolved` under `--dir` back as they were, removing those its build made: `git status` shows nothing it did, and what it built is under `.build/release` and the generated project, which `.gitignore` leaves out. Without the credentials, a dry run goes as far as an archive goes without an account: each platform archived with `CODE_SIGNING_ALLOWED=NO`, no export, and a finding naming what the environment lacks. That is what a gate can run.
    ///
    /// It answers `{"version": "1.2.3", "build": "…", "exported": ["<dir>/.build/release/<scheme>/<scheme>.ipa", …], "uploaded": [{"platform": "IOS", "build": "<its id in App Store Connect>", "processing": "VALID"}], "findings": [{"finding": "…", "fix": "…"}], "ran": ["render-all", "generate", "archive-<scheme>", "export-<scheme>", …]}`, `ran` naming each step it ran, in order, by its log under `.build/release`.
    ///
    /// It refuses, exiting 1: a version that is not one to three integers (`bad_release`); a `--dir` holding no app `new` made, or a `project.yml` without the settings it stamps (`not_an_app`); a credential the environment lacks without `--dry-run`, or one it could not use (`no_credentials`); the gate drawing every language, or a step of the build, that failed, naming its last error and its log (`build_failed`); no app record in App Store Connect for the bundle identifier, which a person makes once in App Store Connect, since its API makes none (`no_app_record`); and App Store Connect refusing the upload, failing to process the build or taking longer than it waits, quoting what it answered (`upload_failed`). A refused release but for a dry run leaves `project.yml` stamped and `.build/release` as it was; run it again with the same version, and it stamps a later build.
    #[command(next_help_heading = "Run by factorium", verbatim_doc_comment)]
    Release {
        /// The version, `v1.2.3` or `1.2.3`, as factorium's cut gives `$FACTORIUM_VERSION`.
        #[arg(verbatim_doc_comment)]
        version: String,
        /// The app's repository; `.` when not given.
        #[arg(long, value_name = "PATH", verbatim_doc_comment)]
        dir: Option<String>,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Leases and releases the booted iOS simulators a gate runs its tests on, from a pool this user's gates share: a boot is paid once, not once per run.
    ///
    /// A gate leases a device, runs on it by `-destination id=<udid>`, and releases it in its `trap … EXIT`; the release resets the device to what a fresh one has, so no run sees another's apps, keychain or grants ([build-and-test](help:build-and-test)):
    ///
    /// ```sh
    /// udid=
    /// trap '[ -z "$udid" ] || agent-xcode simulator release "$udid" >/dev/null' EXIT
    /// lease=$(agent-xcode simulator lease --holder $$) || true
    /// udid=$(printf '%s' "$lease" | sed -n 's/^{"udid":"\([^"]*\)"}$/\1/p')
    /// if [ -z "$udid" ]; then
    ///     echo "gate: agent-xcode simulator lease leased no simulator: $lease" >&2
    ///     exit 1
    /// fi
    /// ```
    ///
    /// A refused lease exits 1 with its error on stdout, which `$lease` captures: without `|| true`, `set -e` ends the gate before it prints it.
    ///
    /// The pool is one file, `agent-xcode/simulators.json` under the user's cache directory (`XDG_CACHE_HOME`, else `~/Library/Caches`), each change made under the lock of `simulators.lock` beside it, so leases at once each get a device of their own. Every agent-xcode of the user shares it, whatever its version: a device in a state only a newer one knows is left as it is, never leased or deleted, until that one takes it. It runs no daemon: each `lease` and `release` first shuts down and deletes every device idle past its time, and each `release` starts a detached `simulator reap` that does so when the device's idle time has passed. A device leased to a process that no longer runs (a gate killed before its trap) is reset and leased again as an idle one. Besides the devices leased, the pool keeps at most one booted, since each takes about 14 GB of memory: of those free, one of the kind a lease given no `--runtime` and no `--device-type` takes, else the last one freed; each `lease` and `release` shuts down and deletes the others. Devices released `--off` are kept shut down, using no memory, until their time passes. A leased device is never taken from its holder. Every device it creates is named `agent-xcode pool <holder>`, and only those it deletes: each `lease`, `release` and `reap` also shuts down and deletes a device so named that the file does not hold, once the process in its name no longer runs. So give no device of your own such a name, and use one `XDG_CACHE_HOME` for every lease of the user: a pool under another takes this one's devices for lost.
    ///
    /// The pool, not factorium, keeps two runs off one device: each lease gets a device of its own however many gates lease at once, and a gate that holds no resource is isolated all the same. What factorium's host resource `ios-simulator` bounds is the load: how many gates lease at once, which a repository's gate holds by `resources = ["ios-simulator"]` under `[gate]` in its `factorium.toml` (`agent-xcode new` writes it; `doctor` names the declaration a host lacks, `factorium settings --resource ios-simulator --slots 1`). Each slot past the first is one more device booted at once, about 14 GB more memory beside the one idle device, and a lease that must boot waits for any other's boot; so the host declares one slot, and more only where it has the memory for them. A repository whose gate runs no iOS simulator (a macOS-only app) holds no `ios-simulator`.
    ///
    /// What the pool promises, and why, for whoever files an issue against it (the owner decided it on 2026-12-05: "the boot is the cost; the run's isolation is kept by resetting the device between leases"):
    ///
    /// - **Isolation**: a run holds its device alone until its release and never sees what an earlier run left, since every release, and every lease of a dead holder's device, resets it first (`simulator release --help` lists what the reset puts back, and the one thing it does not).
    /// - **One boot at a time**: two first boots close together took this host past load 200 (2026-12-07); gates that made and deleted a device per run had had 232 simulator processes on 14 of 18 cores, load 86 to 106.
    /// - **At most one idle device booted**: three left idle held 14, 15 and 14 GB of a 64 GB host, and other compiles were killed (2026-12-07).
    /// - **Every version reads the one file**: an unreleased agent-xcode a repository's gate runs shares the installed one's pool; the file only grows, a new state a new word, a new field with a default.
    ///
    /// Not promised: a warm device for every gate. Of gates that ran at once, one leaves its device and the others boot again, and a lease that must boot waits for another's boot; a boot costs about 22 s (`cargo test -p agent-xcode --test simulator_device`: 26.7 s on an empty pool, 4.9 s on the device it left idle). Weighed and not taken: a fresh device per run (a cold boot every run), and `simctl erase` at release (it needs the device shut down, so the next lease boots again).
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Simulator {
        #[command(subcommand)]
        action: SimulatorCommand,
    },
    /// Keeps an app's App Store listing in its repository and App Store Connect holding it, through App Store Connect's API (no fastlane): the name, subtitle, description, keywords, support and privacy policy URLs of each edition in each language, the screenshots of each language on each display, App Review's details, and the storefronts each edition is offered in; and answers whether App Store Connect holds each material App Review needs.
    ///
    /// It reads the app's `agent-xcode.toml` at `--dir`, `.` when not given, for its name and platforms, `project.yml` for its bundle identifier, and `store/`:
    ///
    /// - `store/<edition>/<locale>.toml`, one per language, the locale as App Store Connect names it (`en-US`, `zh-Hans`, `de-DE`): each of `name` and `subtitle` (at most 30 characters), `privacy_policy_url`, `description` (4000), `keywords` (100, comma-separated) and `support_url` it gives. A field a file does not give is App Store Connect's, never changed. An edition is one app record, such as a store region's: `store/<edition>/edition.toml` gives its `bundle_id` when it is not `project.yml`'s, and its storefronts.
    /// - In `store/<edition>/edition.toml`, the storefronts the edition is offered in, in one of two forms, by App Store Connect's territory ids (three capital letters; China mainland is `CHN`): `storefronts = ["CHN"]`, these alone, or `storefronts_except = ["CHN"]`, every one but these, those Apple adds later included (`availableInNewTerritories`); `storefronts_except = []` is every one. With neither, availability is App Store Connect's, never read or changed.
    /// - `store/<edition>/review.toml`, App Review's details of the edition: `contact_first_name`, `contact_last_name`, `contact_phone` and `contact_email`, whom App Review calls; `notes` (4000), what a reviewer reads first; and the account a reviewer signs in with as the names of two environment variables, `demo_account_name_env` and `demo_account_password_env`, never their values: the account lives in optokens, and `push` reads it from the environment. With no account given, no sign-in is required (`demoAccountRequired` false). A detail the file does not give is App Store Connect's, never changed; with no `review.toml`, App Review's details are not compared.
    /// - `store/screenshots.toml`: `scenes = ["…"]`, the scenes the screenshots show, in the order the store shows them.
    ///
    /// The API key is read from the environment, as the optokens profile `apple-dev-signing` holds it: `ASC_KEY_ID`, `ASC_ISSUER_ID` and `ASC_PRIVATE_KEY_B64` (the key's `.p8`, base64); run it as `(eval "$(optokens env apple-dev-signing)"; agent-xcode store <action>)`. Each request carries a fresh ES256 token signed by `openssl` and is sent by `curl`. `--edition` limits any action to one edition. The age rating, the privacy labels, China's compliance filings and the app record itself stay a person's, in App Store Connect.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Store {
        #[command(subcommand)]
        action: StoreCommand,
    },
    /// Shows one topic of this manual, or all of it.
    ///
    /// `agent-xcode help all` shows the whole manual. With no topic it answers what `agent-xcode --help` does.
    #[command(next_help_heading = "Run by the agent", verbatim_doc_comment)]
    Help {
        /// The topic, or `all`.
        #[arg(verbatim_doc_comment)]
        topic: Option<String>,
    },
}

#[derive(Subcommand)]
enum SimulatorCommand {
    /// Leases a booted simulator: answers `{"udid": "…"}`, a device of the runtime and the device type asked for, booted, answering, and leased to `--holder` until it is released.
    ///
    /// It takes an idle device of the pool, else one whose holder no longer runs (reset first, as a release resets), else one kept shut down (`release --off`), booting it again as below, else shuts down and deletes the idle ones, all of other kinds, creates one (`xcrun simctl create`), boots it and waits until it has booted (`simctl bootstatus <udid> -b`), at most `--boot-within`, so a gate's `xcodebuild` never launches its app on a device still booting. The pool boots one device at a time, since boots at once are what load the host most: a lease that has to create or boot one while another lease of the pool is booting waits until that boot ends (its own `--boot-within`, or its process's end, bounds it), saying so on stderr, `{"waiting": "…"}`, then looks at the pool again and takes a device released meanwhile rather than create one; the wait is not part of its `--boot-within`. A lease of an idle or a stale device, a release, `status` and `reap` never wait for a boot. Before it answers it checks the device is booted and answers (`simctl getenv <udid> HOME`); a device that fails is deleted and replaced, once. It records the apps the device lists, so its release uninstalls each other one. It refuses: no iOS runtime or iPhone device type in this Xcode, or a `--runtime` or `--device-type` `simctl` does not list (`no_simulator`); and `simctl` failing twice to create, boot or check a device, naming what it said, or a device twice not booted within `--boot-within`, or a pool's file it cannot read, lock or write (`simulator_failed`).
    #[command(verbatim_doc_comment)]
    Lease {
        /// The runtime's identifier, as `xcrun simctl list runtimes available` lists it; the newest iOS runtime when not given.
        #[arg(long, value_name = "ID", verbatim_doc_comment)]
        runtime: Option<String>,
        /// The device type's identifier, as `xcrun simctl list devicetypes` lists it; the first iPhone when not given.
        #[arg(long, value_name = "ID", verbatim_doc_comment)]
        device_type: Option<String>,
        /// The process the device is leased to, a gate's `$$`; the process that ran this when not given, which in a pipeline or a `$( … | … )` is a subshell that ends at once, so a gate gives its own.
        #[arg(long, value_name = "PID", verbatim_doc_comment)]
        holder: Option<u32>,
        /// How long a device it creates may take to finish booting, in seconds; past it the boot is stopped and the device deleted, as one that failed.
        #[arg(long, value_name = "SECONDS", default_value_t = BOOT_WITHIN, verbatim_doc_comment)]
        boot_within: u64,
    },
    /// Releases a leased simulator: resets it to what a fresh device has, then keeps it booted and idle for the next lease, or deletes it when another idle one is likelier to be leased.
    ///
    /// The reset uninstalls each app the device lists that it did not list at its lease, revokes every privacy grant (`simctl privacy <udid> reset all`), empties its keychain (`simctl keychain <udid> reset`), and sets the light appearance, the default text size and no increased contrast, clears any status bar override and simulated location, empties the pasteboard, and restarts the device's `testmanagerd`, the process that answers its UI tests and their accessibility audits, so none serves two leases (launchd may hold a restart about 10 s when that process has only just started). It leaves the photos a run added (`simctl addmedia`), which no `simctl` command removes; no grant to read them survives it. Of the pool's idle devices one then stays booted (`agent-xcode simulator --help`), and it shuts down and deletes the others, this one among them when another stays. Then it starts a detached `agent-xcode simulator reap --after <idle>`, which shuts the device down and deletes it if it is still idle then. With `--off` it instead shuts the device down once reset and keeps it, for `--idle` seconds, for the next lease of its kind, which boots it again, cheaper than a new device's first boot, for the disk it keeps (`agent-xcode store shots` keeps its displays' devices so); a lease's or a release's settling deletes it once that time has passed. It answers `{"released": "<udid>", "uninstalled": ["<bundle id>", …]}`. It refuses a udid the pool holds no lease of (`not_leased`), and a reset `simctl` fails, deleting the device (`simulator_failed`).
    #[command(verbatim_doc_comment)]
    Release {
        /// The udid `simulator lease` answered.
        #[arg(verbatim_doc_comment)]
        udid: String,
        /// How long the device stays booted and idle before it is shut down and deleted, in seconds; with 0 the release deletes it.
        #[arg(long, value_name = "SECONDS", default_value_t = IDLE_SECONDS, verbatim_doc_comment)]
        idle: u64,
        /// Shut the device down and keep it for `--idle` seconds, for the next lease of its kind, instead of keeping it booted: for a device type no gate leases.
        #[arg(long, verbatim_doc_comment)]
        off: bool,
    },
    /// Lists the pool: `{"devices": [{"udid", "runtime", "device_type", "state", "leased_by", "idle_since", "idle_for", "apps"}]}`, `state` one of `booting`, `leased`, `idle`, `stale` (its holder died before releasing it) and `off` (shut down and kept, `release --off`), or a newer agent-xcode's own word, `leased_by` the process it is leased to while booting or leased (the holder's, or the `lease` or `release` still at work on it), `idle_since` when it became idle, stale or off, in seconds since the epoch. It reads the pool and changes nothing.
    #[command(verbatim_doc_comment)]
    Status,
    /// Waits `--after` seconds, then shuts down and deletes each device of the pool idle or off past its time, each idle one but the one that stays booted, each booting for a `lease` that no longer runs, and each the pool named but its file does not hold, its holder gone: answers `{"reaped": ["<udid>", …]}`. `release` starts one, detached; run by hand it reaps at once.
    #[command(verbatim_doc_comment)]
    Reap {
        /// How long to wait first, in seconds.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = 0,
            verbatim_doc_comment
        )]
        after: u64,
    },
}

/// What every action of `agent-xcode store` takes.
#[derive(clap::Args)]
struct StoreArgs {
    /// The app's repository; `.` when not given.
    #[arg(long, value_name = "PATH", verbatim_doc_comment)]
    dir: Option<String>,
    /// The edition, a directory of `store/`; every one when not given.
    #[arg(long, value_name = "NAME", verbatim_doc_comment)]
    edition: Option<String>,
}

#[derive(Subcommand)]
enum StoreCommand {
    /// Compares each edition's listing, screenshots, App Review's details and storefronts with what App Store Connect holds, and makes App Store Connect hold them; with `--dry-run`, only answers how they differ.
    ///
    /// For each edition it looks the app up by its bundle identifier (`GET /v1/apps`). The name, the subtitle and the privacy policy URL go to the app info App Store Connect takes changes of (`appInfoLocalizations`); the description, the keywords and the support URL, and the screenshots, to each platform's version in `PREPARE_FOR_SUBMISSION` or rejected (`appStoreVersionLocalizations`). A language App Store Connect lacks is created; a field that differs is patched. The screenshots of a language on a display are those `store shots` left under `.build/store/shots/<locale>/<display>/`, in their files' order, each checked to be a PNG of a size the display takes, without alpha: when their MD5s, in order, are not those App Store Connect holds, its set's screenshots are deleted and these uploaded in order, each reserved, sent as its `uploadOperations` say and committed with its MD5. A display with no directory there is not compared. App Review's details of `review.toml` go to the same version's review detail (`GET /v1/appStoreVersions/<id>/appStoreReviewDetail`, created by `POST /v1/appStoreReviewDetails` when it has none, else patched), the review account's name and password read from the variables it names.
    ///
    /// The storefronts `edition.toml` says go to the app's availability (`GET /v1/apps/<id>/appAvailabilityV2`), whatever state its versions are in, so on a live app a push puts it on sale or takes it off at once: see `--dry-run` first. An availability not set yet is set whole by one request (`POST /v2/appAvailabilities`); of one set, each storefront that differs is patched (`PATCH /v1/territoryAvailabilities/<id>`), a request each. App Store Connect's API cannot change whether a set availability takes in the storefronts Apple adds later: where that differs, a finding says so, and its fix is a person's step.
    ///
    /// It answers `{"changes": [{"edition", "platform", "locale", "field", "was", "now"}], "pushed": bool, "findings": [{"finding", "fix"}]}`: `platform` absent for the info's fields and the storefronts, `locale` absent for App Review's details and the storefronts, `field` a listing's key, `screenshots <display>`, `storefronts` (`was` and `now` as `CHN` or `every storefront but CHN`) or a key of `review.toml` (`demo_account_required`, `demo_account_name` and `demo_account_password` for the account), `was` null where App Store Connect held nothing; the password's `was` and `now` are never its values, only `(not shown)`; `pushed` false with `--dry-run`. Run again, it answers no change. What it could not compare is a finding: no app info or no version App Store Connect takes changes of (a person prepares one), or no screenshots taken yet.
    ///
    /// It refuses, exiting 1: a `--dir` holding no app (`no_repository`, `not_an_app`); a `store/` malformed, or an `edition.toml` naming a storefront App Store Connect does not list, each file named (`bad_store`); a screenshot that is no PNG, a size its display does not take or with alpha (`bad_screenshot`); the key missing or unusable, or a review account variable `review.toml` names unset, each named, before any request (`no_credentials`); no app record for the bundle identifier (`no_app_record`); and App Store Connect refusing, quoted (`store_failed`). A refused push leaves what it already wrote; run it again and it writes what still differs.
    #[command(verbatim_doc_comment)]
    Push {
        #[command(flatten)]
        store: StoreArgs,
        #[command(flatten)]
        dry_run: DryRun,
    },
    /// Takes the screenshots: the app's screenshot test run on the 6.9" iPhone and the 13" iPad, each language and scene, each checked and its alpha removed.
    ///
    /// It runs `xcodegen generate`, then, for each display, leases a simulator of its newest device type from `agent-xcode simulator`'s pool (the newest `Pro Max` iPhone, the newest `iPad Pro 13-inch`) and runs `xcodebuild test -scheme <Name>Screenshots -destination id=<udid>` (for an app with editions, the first edition's taking `appstore`, `<Name><Edition>Screenshots`), building into `.build/store/`; each simulator is shut down at its release, before the next display's is booted, and kept a week for the next `store shots` (`simulator release --off`), which boots it again rather than make one. The test is the app's own, a UI test target in that scheme's test action: it reads `AGENT_XCODE_LOCALES` and `AGENT_XCODE_SCENES` (comma-separated: every locale of `store/`'s editions, and `store/screenshots.toml`'s scenes) and `AGENT_XCODE_SHOTS`, a directory, from its environment (`xcodebuild` passes them as `TEST_RUNNER_AGENT_XCODE_*`), launches the app in each locale (`-AppleLanguages (<locale>)`, `-AppleLocale <locale>`), brings each scene on screen, and writes `XCUIScreen.main.screenshot()`'s PNG to `<AGENT_XCODE_SHOTS>/<locale>/<scene>.png`. Each run's output is in `.build/store/raw/test-<display>.log`. It then writes each as 8-bit RGB laid over white to `.build/store/shots/<locale>/<display>/<nn>-<scene>.png`, `nn` its scene's place, and checks its size is one App Store Connect takes for the display (`APP_IPHONE_67`: 1320x2868 or 1290x2796; `APP_IPAD_PRO_3GEN_129`: 2064x2752 or 2048x2732; either way up).
    ///
    /// It answers `{"shots": [{"locale", "display", "scene", "png"}], "findings": [{"finding", "fix"}]}`, `png` a path in the repository. The Mac's screenshots (`APP_DESKTOP`, 2880x1800, 2560x1600, 1440x900 or 1280x800) it does not take: a finding says to put them under `.build/store/shots/<locale>/APP_DESKTOP/`, which `push` uploads.
    ///
    /// It refuses, exiting 1: a malformed `store/` or no `store/screenshots.toml` (`bad_store`); no simulator of a display's kind (`no_simulator`, `simulator_failed`); `xcodegen` or the test failing, naming its last error and its log (`build_failed`); and a screenshot the test did not write, or of a size its display does not take (`bad_screenshot`).
    #[command(verbatim_doc_comment)]
    Shots {
        #[command(flatten)]
        store: StoreArgs,
    },
    /// Answers each edition's newest version on each platform and where it is in review, and whether App Store Connect holds each material App Review needs, with a fix for each one it lacks. It changes nothing.
    ///
    /// It answers `{"versions": [{"edition", "platform", "version", "state"}], "materials": [{"edition", "platform", "locale", "material", "ready"}], "findings": [{"finding", "fix"}]}`. `state` is App Store Connect's `appVersionState` (`PREPARE_FOR_SUBMISSION`, `WAITING_FOR_REVIEW`, `IN_REVIEW`, `PENDING_DEVELOPER_RELEASE`, `READY_FOR_DISTRIBUTION`, `REJECTED`, …). The materials, for each edition: of the app info App Review reads (the one App Store Connect takes changes of, else the live one; `platform` absent), the name, the subtitle and the privacy policy URL of each language of `store/<edition>/`, and the `age rating`; the `storefronts`, when `edition.toml` says them (`platform` absent); and on each platform, the `version` App Store Connect takes changes of, then of it the description, the keywords and the support URL of each language, the `screenshots <display>` of each language on each display of the platform, and the `review details` (`locale` absent). A field is ready when App Store Connect holds it as the file gives it, or holds it at all where the file gives none; the subtitle is optional. The screenshots are ready when App Store Connect holds one or more. The review details are ready when they hold the whole contact, each detail `review.toml` gives, the sign-in it says, and with a sign-in, the account's name and password (the password never read from the environment here). The age rating is read only: declared when its questionnaire (`GET /v1/appInfos/<id>/ageRatingDeclaration`) has every question answered. The storefronts are ready when App Store Connect offers the app in exactly those `edition.toml` says, and in those Apple adds later only as it says. A platform with no version App Store Connect takes changes of has only its `version`, not ready. Each material not ready is a finding: its fix is `store push`, a file to fill first, `store shots`, or a person's step in App Store Connect, named as such (the age rating's questionnaire, a new version, the storefronts Apple adds later).
    ///
    /// It refuses as `push` does.
    #[command(verbatim_doc_comment)]
    Status {
        #[command(flatten)]
        store: StoreArgs,
    },
    /// Submits each edition's version in `PREPARE_FOR_SUBMISSION` or rejected on each platform for review: the owner's to run, never an agent's.
    ///
    /// It refuses without `--owner`, and under a factorium worker (`FACTORIUM_WORKER` set) even with it (`not_the_owner`): a worker says in its report which version waits, as `store status` answers it. It starts a review submission (`POST /v1/reviewSubmissions`), adds the version to it (`POST /v1/reviewSubmissionItems`) and submits it (`PATCH /v1/reviewSubmissions/<id>`, `submitted`), and answers `{"submitted": [{"edition", "platform", "version", "state"}]}`, each version as App Store Connect then holds it. It refuses when no version is ready to submit, and when App Store Connect refuses, quoting it (`store_failed`).
    #[command(verbatim_doc_comment)]
    Submit {
        #[command(flatten)]
        store: StoreArgs,
        /// Says the owner runs it: without it, nothing is submitted.
        #[arg(long, verbatim_doc_comment)]
        owner: bool,
    },
    /// Releases on the App Store each edition's version that passed review and waits for its developer (`PENDING_DEVELOPER_RELEASE`): the owner's to run, never an agent's.
    ///
    /// It refuses as `submit` does without `--owner` or under a factorium worker (`not_the_owner`). It asks for the release (`POST /v1/appStoreVersionReleaseRequests`) and answers `{"published": [{"edition", "platform", "version", "state"}]}`. It refuses when no version waits for its release, and when App Store Connect refuses (`store_failed`).
    #[command(verbatim_doc_comment)]
    Publish {
        #[command(flatten)]
        store: StoreArgs,
        /// Says the owner runs it: without it, nothing is released.
        #[arg(long, verbatim_doc_comment)]
        owner: bool,
    },
}

/// The manual: every command, every rule as a topic, and the refusal codes.
fn help() -> Help {
    agent_xcode_rules::manual(Cli::command())
        .table::<Refusal>("refusal")
        .table::<Rule>("rule")
        .constant("SKELETON", agent_xcode_skeleton::VERSION)
        .constant("REQUIRED_SKELETON", agent_xcode_core::REQUIRED_SKELETON)
        .constant("PRIVACY_SKELETON", agent_xcode_core::PRIVACY_SKELETON)
        .constant("SUPPORT_SKELETON", agent_xcode_core::SUPPORT_SKELETON)
        .constant("TRUEFIT_SKELETON", agent_xcode_core::TRUEFIT_SKELETON)
        .constant("MAX_NAME", agent_xcode_core::MAX_NAME)
        .constant("CAPABILITIES", agent_xcode_skeleton::listed())
        .constant(
            "OF_AN_EDITION",
            agent_xcode_skeleton::quoted(&agent_xcode_skeleton::OF_AN_EDITION),
        )
        .constant(
            "WHOLE_APP",
            agent_xcode_skeleton::quoted(&agent_xcode_skeleton::whole_app()),
        )
        .constant("LANGUAGES", agent_xcode_skeleton::listed_languages())
}

/// What the binary prints: Markdown help, or one JSON answer.
enum Printed {
    Help(String),
    Answer(Answer),
}

/// Runs `agent-xcode` with `args`, its own name first: prints its one answer on
/// stdout and returns its exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let (text, code) = match run(args) {
        Printed::Help(markdown) => (markdown, 0),
        Printed::Answer(answer) => (json(&answer), answer.exit_code().get()),
    };
    // A reader that closed early (a broken pipe) is a quiet end.
    let _ = write!(io::stdout().lock(), "{text}");
    ExitCode::from(code)
}

/// Parses `args` and answers them.
fn run(args: impl IntoIterator<Item = OsString>) -> Printed {
    let help = help();
    let command = match help.clap() {
        Ok(command) => command,
        Err(error) => return Printed::Answer(Answer::usage(error.to_string())),
    };
    let matches = match command.try_get_matches_from(args) {
        Ok(matches) => matches,
        // `--help` and `-h`, at any depth: clap answers from the manual.
        // `--version` and `-V`: `agent-xcode <version>`.
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            return Printed::Help(error.to_string());
        }
        Err(error) => return usage(error),
    };
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => return usage(error),
    };
    // Carries a request to `handle` in this process.
    #[cfg(feature = "local")]
    let local = service::handle;
    let transport = local;
    let request = match cli.command {
        Command::Help { topic } => {
            let markdown = match topic {
                None => help.index(),
                Some(topic) => help.topic_help(&topic),
            };
            return match markdown {
                Ok(markdown) => Printed::Help(markdown),
                Err(error) => Printed::Answer(Answer::usage(error.to_string())),
            };
        }
        Command::New {
            name,
            dir,
            platforms,
            ui,
            min_ios,
            min_macos,
            bundle_id_prefix,
            with,
            editions,
            languages,
            openapi,
            in_repo,
            dry_run: DryRun { dry_run },
        } => Request::New(New {
            name,
            dir,
            platforms,
            ui,
            min_ios,
            min_macos,
            bundle_id_prefix,
            with,
            editions,
            languages,
            openapi,
            in_repo,
            dry_run,
        }),
        Command::Add {
            capability,
            name,
            dir,
            languages,
            openapi,
            dry_run: DryRun { dry_run },
        } => Request::Add(Add {
            capability,
            name: name.unwrap_or_default(),
            languages,
            openapi,
            dir,
            dry_run,
        }),
        Command::Upgrade {
            dir,
            dry_run: DryRun { dry_run },
        } => Request::Upgrade(Upgrade { dir, dry_run }),
        Command::Api { dir, openapi } => Request::Api(Api { dir, openapi }),
        Command::Telemetry { dir } => Request::Telemetry(Telemetry { dir }),
        Command::Doctor { dir } => Request::Doctor(Doctor { dir }),
        Command::Next {
            dir,
            all: All { all },
        } => Request::Next(Next { dir, all }),
        Command::Inventory { dir } => Request::Inventory(Inventory { dir }),
        Command::Release {
            version,
            dir,
            dry_run: DryRun { dry_run },
        } => Request::Release(Release {
            version,
            dir,
            dry_run,
        }),
        Command::Simulator { action } => Request::Simulator(match action {
            SimulatorCommand::Lease {
                runtime,
                device_type,
                holder,
                boot_within,
            } => Simulator::Lease {
                runtime,
                device_type,
                holder,
                boot_within,
            },
            SimulatorCommand::Release { udid, idle, off } => Simulator::Release { udid, idle, off },
            SimulatorCommand::Status => Simulator::Status,
            SimulatorCommand::Reap { after } => Simulator::Reap { after },
        }),
        Command::Store { action } => {
            let (action, StoreArgs { dir, edition }) = match action {
                StoreCommand::Push {
                    store,
                    dry_run: DryRun { dry_run },
                } => (StoreAction::Push { dry_run }, store),
                StoreCommand::Shots { store } => (StoreAction::Shots, store),
                StoreCommand::Status { store } => (StoreAction::Status, store),
                StoreCommand::Submit { store, owner } => (StoreAction::Submit { owner }, store),
                StoreCommand::Publish { store, owner } => (StoreAction::Publish { owner }, store),
            };
            Request::Store(Store {
                action,
                dir,
                edition,
            })
        }
    };
    Printed::Answer(transport(request))
}

/// The answer to arguments clap refused.
fn usage(error: clap::Error) -> Printed {
    Printed::Answer(Answer::usage(error.to_string().trim_end().to_owned()))
}

/// `answer` as one line of JSON.
fn json(answer: &Answer) -> String {
    match serde_json::to_string(answer) {
        Ok(line) => format!("{line}\n"),
        Err(error) => format!("{{\"error\": \"{error}\"}}\n"),
    }
}

#[cfg(test)]
mod tests {
    /// The one test a tool needs for its manual.
    #[test]
    fn the_manual_is_whole() {
        agent_help::check(&super::help()).unwrap();
    }

    /// clap refuses a malformed command tree here, not when a run reaches it.
    #[test]
    fn the_command_tree_is_well_formed() {
        <super::Cli as clap::CommandFactory>::command().debug_assert();
    }
}
