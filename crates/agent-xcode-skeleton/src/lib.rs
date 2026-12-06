//! How a new app's files look: the skeleton `agent-xcode new` writes, each
//! file an embedded template under `templates/`, filled with what the app
//! chose. Pure: the effect crate reads the target directory and writes what
//! [`plan`] answers. What a release of such an app does is decided here too,
//! where the app's record and its schemes are known: [`release`] for the
//! project and its `xcodebuild` runs, [`connect`] for App Store Connect.
//!
//! A template holds every choice's code in sections, each kept or dropped
//! whole: a line ending in `{{#ios}}` opens one kept when the app chose iOS,
//! and `{{/ios}}` closes it; `{{^ios}}` opens one kept when the app did not
//! choose it. The names are `ios`, `macos`, `swiftui`, `native`, `in_repo`,
//! `editions` (the app chose some) and each capability. Sections nest, and
//! the marker lines are never written. A block repeated per edition is
//! [`edition`]'s, and a file whose path names `{{edition}}` is written once
//! for each edition its needs hold in.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use agent_xcode_core::{Deployment, Fault, Finding, MAX_NAME, New, Os, Refusal};

mod api;
mod auth;
mod compliance;
pub mod connect;
mod consent;
mod edition;
mod l10n;
mod purchase;
mod push;
pub mod release;
mod root;
pub mod store;
mod support;
mod telemetry;
mod upgrade;

pub use api::{Document, Pulled, pull, recorded_source, unparsable};
pub use compliance::{
    SDKS as SDK_INVENTORY, Sdk, declared, linked as linked_sdks, taken as takes_compliance,
};
pub use edition::{OF_AN_EDITION, WHOLE_APP, quoted};
pub use l10n::listed as listed_languages;
pub use root::{ROLE, needs as root_needs};
pub use telemetry::{
    Collected, HEADER as TELEMETRY_HEADER, INVENTORY as DATA_INVENTORY, PLAN as TRACKING_PLAN,
    collected, regenerate, tracked_events,
};
pub use upgrade::{Upgraded, upgrade};

/// The skeleton's version: its home is `agent_xcode_core::SKELETON`, which
/// doctor reads too.
pub use agent_xcode_core::{MARK, SKELETON as VERSION};

/// Each capability `new --with` and `add` take, as they name it.
pub const CAPABILITIES: [&str; 12] = [
    "store",
    "l10n",
    "api",
    "appstore",
    "consent",
    "auth",
    "auth-cn",
    "purchase",
    "telemetry",
    "support",
    "push",
    "compliance",
];

/// What `add l10n` leaves to be done by hand, since it writes only files the
/// app lacks: the finding, and its fix.
const L10N_BY_HAND: [(&str, &str); 2] = [
    (
        "project.yml builds no catalog yet: Apps/Shared/Localizable.xcstrings is in no app target, and Xcode generates no symbol from its keys",
        "in project.yml, add `Apps/Shared` to each app target's `sources`, `STRING_CATALOG_GENERATE_SYMBOLS: YES` under `settings: base:` and `developmentLanguage: <the catalog's sourceLanguage>` under `options:`, as `agent-xcode new --with l10n` writes them",
    ),
    (
        "the views still write their words as literals, and the render tests draw no language: both are the app's own, so `add l10n` left them as they are",
        "run the package's tests: LocalizationTests names each literal by file and line; give each a key in the catalog and write `Text(.key)` (`String(localized: .key)` in UIKit and AppKit), then compare the render tests with what `agent-xcode new --with l10n` writes",
    ),
];

/// What `add appstore` leaves to be done by hand: the finding, and its fix.
const APPSTORE_BY_HAND: (&str, &str) = (
    "project.yml has no screenshot test yet: Tests/Screenshots/iOS is in no target, and no scheme runs it",
    "in project.yml, add the target `<Name>Screenshots` (`type: bundle.ui-testing`, `platform: iOS`, `sources: [Tests/Screenshots/iOS]`, depending on the iOS app) and the scheme `<Name>Screenshots` testing it, as `agent-xcode new --with appstore` writes them",
);

/// The agent-xcode commit this binary was built from: a new app's Swift
/// runtime package is pinned to it.
pub const COMMIT: &str = env!("AGENT_XCODE_COMMIT");

/// Modules a new app imports: an app of one of these names would shadow it.
const IMPORTED: [&str; 21] = [
    "AgentXcodeHTTP",
    "AgentXcodeRenderTesting",
    "AppKit",
    "CoreGraphics",
    "CryptoKit",
    "Foundation",
    "HTTPTypes",
    "MetricKit",
    "Observation",
    "OpenAPIRuntime",
    "PhotosUI",
    "StoreKit",
    "StoreKitTest",
    "Swift",
    "SwiftData",
    "SwiftUI",
    "Synchronization",
    "Testing",
    "UIKit",
    "UserNotifications",
    "XCTest",
];

/// What the effect crate found where the app is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Nothing is there.
    Missing,
    /// An empty directory.
    Empty,
    /// A directory holding something.
    NotEmpty,
    /// A file.
    File,
}

/// A file to write: its path inside the app's directory, its contents, and
/// whether it is executable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub contents: String,
    pub executable: bool,
}

/// How a file of the skeleton is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// A seed: the app's own from the start, unheaded.
    Seed,
    /// Headed as the skeleton's.
    Skeleton,
    /// The same, executable.
    Executable,
}

/// Each file of the skeleton: where it goes, its template under
/// `templates/`, the choices it is written for (all of them; `^name`, one
/// not chosen), and how.
macro_rules! templates {
    ($(($path:literal, $template:literal, [$($needs:literal),*], $mode:ident)),* $(,)?) => {
        [$(($path, include_str!(concat!("../templates/", $template)), &[$($needs),*] as &[&str], Mode::$mode)),*]
    };
}

const TEMPLATES: [(&str, &str, &[&str], Mode); 122] = templates![
    (".gitignore", "gitignore", [], Seed),
    ("agent-xcode.toml", "agent-xcode.toml", [], Seed),
    ("factorium.toml", "factorium.toml", ["^in_repo"], Seed),
    ("slimfit.toml", "slimfit.toml", ["^in_repo"], Seed),
    ("truefit.toml", "truefit.toml", [], Seed),
    ("README.md", "docs/README.md", [], Seed),
    ("GLOSSARY.md", "docs/GLOSSARY.md", [], Seed),
    (
        "docs/adr/{{adr}}-built-by-agent-xcode-rules.md",
        "docs/adr-0001.md",
        [],
        Seed
    ),
    ("gate.sh", "gate.sh", [], Executable),
    ("project.yml", "project.yml", [], Seed),
    (
        "Apps/Icon/AppIcon.icon/icon.json",
        "icon/icon.json",
        [],
        Seed
    ),
    (
        "Apps/Icon/AppIcon.icon/Assets/count.svg",
        "icon/count.svg",
        [],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Package.swift",
        "kit/Package.swift",
        [],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Count.swift",
        "kit/Count.swift",
        [],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/CounterModel.swift",
        "kit/CounterModel.swift",
        [],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/CountTests.swift",
        "kit/CountTests.swift",
        [],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Edition.swift",
        "kit/Edition.swift",
        ["editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppEdition.swift",
        "editions/AppEdition.swift",
        ["editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/Info.plist",
        "editions/Info.plist",
        ["editions"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Store/Store.swift",
        "kit/store/Store.swift",
        ["store"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Store/StoreSchemaV1.swift",
        "kit/store/StoreSchemaV1.swift",
        ["store"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Store/StoreMigrationPlan.swift",
        "kit/store/StoreMigrationPlan.swift",
        ["store"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/StoreTests.swift",
        "kit/store/StoreTests.swift",
        ["store"],
        Seed
    ),
    (
        "Apps/Shared/Localizable.xcstrings",
        "l10n/Localizable.xcstrings",
        ["l10n"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/LocalizationTests.swift",
        "l10n/LocalizationTests.swift",
        ["l10n"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/openapi-generator-config.yaml",
        "kit/api/openapi-generator-config.yaml",
        ["api"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Backend.swift",
        "kit/api/Backend.swift",
        ["api"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Consent.swift",
        "consent/Consent.swift",
        ["consent"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/ConsentTests.swift",
        "consent/ConsentTests.swift",
        ["consent"],
        Seed
    ),
    (
        "Apps/Shared/AppTerms.swift",
        "consent/AppTerms.swift",
        ["consent", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppTerms.swift",
        "consent/AppTerms.swift",
        ["consent", "editions"],
        Seed
    ),
    (
        "Apps/Shared/ConsentScreen.swift",
        "consent/ConsentScreen.swift",
        ["consent"],
        Seed
    ),
    (
        "Apps/Shared/PrivacySettings.swift",
        "consent/PrivacySettings.swift",
        ["consent"],
        Seed
    ),
    // The privacy manifest: each capability that keeps something in
    // UserDefaults, consent and auth, writes it.
    (
        "Apps/Shared/PrivacyInfo.xcprivacy",
        "privacy/PrivacyInfo.xcprivacy",
        ["consent"],
        Seed
    ),
    (
        "Apps/Shared/PrivacyInfo.xcprivacy",
        "privacy/PrivacyInfo.xcprivacy",
        ["auth", "^consent"],
        Seed
    ),
    (
        "Tests/Render/iOS/ConsentScreenRenderTests.swift",
        "consent/iOSRenderTests.swift",
        ["consent", "ios"],
        Seed
    ),
    (
        "Tests/Render/macOS/ConsentScreenRenderTests.swift",
        "consent/macOSRenderTests.swift",
        ["consent", "macos"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Auth/AuthClient.swift",
        "auth/AuthClient.swift",
        ["auth"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Auth/TokenStore.swift",
        "auth/TokenStore.swift",
        ["auth"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Auth/Account.swift",
        "auth/Account.swift",
        ["auth"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Auth/AppAttest.swift",
        "auth/AppAttest.swift",
        ["auth"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/AuthTests.swift",
        "auth/AuthTests.swift",
        ["auth"],
        Seed
    ),
    (
        "Apps/Shared/AppAuth.swift",
        "auth/AppAuth.swift",
        ["auth", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppAuth.swift",
        "auth/AppAuth.swift",
        ["auth", "editions"],
        Seed
    ),
    (
        "Apps/Shared/Info.plist",
        "editions/Info.plist",
        ["auth", "^editions"],
        Seed
    ),
    (
        "Apps/Shared/{{Name}}.entitlements",
        "auth/App.entitlements",
        ["auth"],
        Seed
    ),
    (
        "Apps/Shared/SignInScreen.swift",
        "auth/SignInScreen.swift",
        ["auth"],
        Seed
    ),
    (
        "Apps/Shared/AccountScreen.swift",
        "auth/AccountScreen.swift",
        ["auth"],
        Seed
    ),
    (
        "Apps/Shared/SignInWithAppleProvider.swift",
        "auth/SignInWithAppleProvider.swift",
        ["auth"],
        Seed
    ),
    (
        "Apps/Shared/GoogleProvider.swift",
        "auth/GoogleProvider.swift",
        ["auth"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Auth/PhoneOTPProvider.swift",
        "auth-cn/PhoneOTPProvider.swift",
        ["auth-cn"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Auth/WeChatLogin.swift",
        "auth-cn/WeChatLogin.swift",
        ["auth-cn"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/AuthCnTests.swift",
        "auth-cn/AuthCnTests.swift",
        ["auth-cn"],
        Seed
    ),
    (
        "Apps/Shared/PhoneForm.swift",
        "auth-cn/PhoneForm.swift",
        ["auth-cn"],
        Seed
    ),
    (
        "Apps/Shared/BindPhoneScreen.swift",
        "auth-cn/BindPhoneScreen.swift",
        ["auth-cn"],
        Seed
    ),
    (
        "Apps/Shared/WeChatProvider.swift",
        "auth-cn/WeChatProvider.swift",
        ["auth-cn", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/WeChatProvider.swift",
        "auth-cn/WeChatProvider.swift",
        ["auth-cn", "editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/{{Name}}.entitlements",
        "auth-cn/App.entitlements",
        ["auth-cn", "editions"],
        Seed
    ),
    (
        "Tests/Render/iOS/AuthCnRenderTests.swift",
        "auth-cn/RenderTests.swift",
        ["auth-cn", "ios"],
        Seed
    ),
    (
        "Tests/Render/macOS/AuthCnRenderTests.swift",
        "auth-cn/RenderTests.swift",
        ["auth-cn", "macos"],
        Seed
    ),
    (
        "Tests/Render/iOS/AuthRenderTests.swift",
        "auth/RenderTests.swift",
        ["auth", "ios"],
        Seed
    ),
    (
        "Tests/Render/macOS/AuthRenderTests.swift",
        "auth/RenderTests.swift",
        ["auth", "macos"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Purchase/PurchaseClient.swift",
        "purchase/PurchaseClient.swift",
        ["purchase"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Purchase/EntitlementStore.swift",
        "purchase/EntitlementStore.swift",
        ["purchase"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/PurchaseTests.swift",
        "purchase/PurchaseTests.swift",
        ["purchase"],
        Seed
    ),
    (
        "Apps/Shared/AppPurchase.swift",
        "purchase/AppPurchase.swift",
        ["purchase", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppPurchase.swift",
        "purchase/AppPurchase.swift",
        ["purchase", "editions"],
        Seed
    ),
    (
        "Apps/Shared/Paywall.swift",
        "purchase/Paywall.swift",
        ["purchase"],
        Seed
    ),
    (
        "Tests/StoreKit/{{Name}}.storekit",
        "purchase/Products.storekit",
        ["purchase"],
        Seed
    ),
    (
        "Tests/StoreKit/PurchaseStoreKitTests.swift",
        "purchase/StoreKitTests.swift",
        ["purchase", "ios"],
        Seed
    ),
    (
        "Tests/Render/iOS/PaywallRenderTests.swift",
        "purchase/RenderTests.swift",
        ["purchase", "ios"],
        Seed
    ),
    (
        "Tests/Render/macOS/PaywallRenderTests.swift",
        "purchase/RenderTests.swift",
        ["purchase", "macos"],
        Seed
    ),
    (
        "tracking-plan.yaml",
        "telemetry/tracking-plan.yaml",
        ["telemetry"],
        Seed
    ),
    (
        "data-inventory.yaml",
        "telemetry/data-inventory.yaml",
        ["telemetry"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Telemetry/Telemetry.swift",
        "telemetry/Telemetry.swift",
        ["telemetry"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Telemetry/Diagnostics.swift",
        "telemetry/Diagnostics.swift",
        ["telemetry"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/TelemetryTests.swift",
        "telemetry/TelemetryTests.swift",
        ["telemetry"],
        Seed
    ),
    (
        "Apps/Shared/AppTelemetry.swift",
        "telemetry/AppTelemetry.swift",
        ["telemetry", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppTelemetry.swift",
        "telemetry/AppTelemetry.swift",
        ["telemetry", "editions"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Support/SupportServer.swift",
        "support/SupportServer.swift",
        ["support"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Support/FeedbackForm.swift",
        "support/FeedbackForm.swift",
        ["support"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Support/Inbox.swift",
        "support/Inbox.swift",
        ["support"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/SupportTests.swift",
        "support/SupportTests.swift",
        ["support"],
        Seed
    ),
    (
        "Apps/Shared/FeedbackScreen.swift",
        "support/FeedbackScreen.swift",
        ["support"],
        Seed
    ),
    (
        "Apps/Shared/InboxScreen.swift",
        "support/InboxScreen.swift",
        ["support"],
        Seed
    ),
    (
        "Apps/Shared/SupportSection.swift",
        "support/SupportSection.swift",
        ["support"],
        Seed
    ),
    (
        "Apps/Shared/AppSupport.swift",
        "support/AppSupport.swift",
        ["support", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppSupport.swift",
        "support/AppSupport.swift",
        ["support", "editions"],
        Seed
    ),
    (
        "Tests/Render/iOS/SupportRenderTests.swift",
        "support/RenderTests.swift",
        ["support", "ios"],
        Seed
    ),
    (
        "Tests/Render/macOS/SupportRenderTests.swift",
        "support/RenderTests.swift",
        ["support", "macos"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Push/PushServer.swift",
        "push/PushServer.swift",
        ["push"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Push/PushNotifications.swift",
        "push/PushNotifications.swift",
        ["push"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/PushTests.swift",
        "push/PushTests.swift",
        ["push"],
        Seed
    ),
    (
        "Apps/Shared/PushDelegate.swift",
        "push/PushDelegate.swift",
        ["push"],
        Seed
    ),
    (
        "sdk-inventory.yaml",
        "compliance/sdk-inventory.yaml",
        ["compliance"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Compliance/Compliance.swift",
        "compliance/Compliance.swift",
        ["compliance"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Sources/{{Name}}Kit/Compliance/AIContentMark.swift",
        "compliance/AIContentMark.swift",
        ["compliance"],
        Seed
    ),
    (
        "Packages/{{Name}}Kit/Tests/{{Name}}KitTests/ComplianceTests.swift",
        "compliance/ComplianceTests.swift",
        ["compliance"],
        Seed
    ),
    (
        "Apps/Shared/AppCompliance.swift",
        "compliance/AppCompliance.swift",
        ["compliance", "^editions"],
        Seed
    ),
    (
        "Apps/Editions/{{edition}}/AppCompliance.swift",
        "compliance/AppCompliance.swift",
        ["compliance@app", "editions"],
        Seed
    ),
    (
        "Apps/Shared/ComplianceScreen.swift",
        "compliance/ComplianceScreen.swift",
        ["compliance"],
        Seed
    ),
    (
        "Apps/Shared/AIContentLabel.swift",
        "compliance/AIContentLabel.swift",
        ["compliance"],
        Seed
    ),
    (
        "Tests/Render/iOS/ComplianceRenderTests.swift",
        "compliance/RenderTests.swift",
        ["compliance", "ios"],
        Seed
    ),
    (
        "Tests/Render/macOS/ComplianceRenderTests.swift",
        "compliance/RenderTests.swift",
        ["compliance", "macos"],
        Seed
    ),
    (
        "store/screenshots.toml",
        "appstore/screenshots.toml",
        ["appstore"],
        Seed
    ),
    (
        "store/{{edition}}/en-US.toml",
        "appstore/listing.toml",
        ["appstore"],
        Seed
    ),
    (
        "store/{{edition}}/review.toml",
        "appstore/review.toml",
        ["appstore"],
        Seed
    ),
    (
        "store/{{edition}}/edition.toml",
        "appstore/edition.toml",
        ["appstore", "editions"],
        Seed
    ),
    (
        "Tests/Screenshots/iOS/StoreScreenshots.swift",
        "appstore/StoreScreenshots.swift",
        ["appstore", "ios"],
        Seed
    ),
    (
        "Tests/Render/Layout/Layout.swift",
        "render/Layout.swift",
        [],
        Skeleton
    ),
    (
        "Tests/Render/Layout/Languages.swift",
        "l10n/Languages.swift",
        ["l10n"],
        Skeleton
    ),
    (
        "Apps/iOS/{{Name}}App.swift",
        "ios/swiftui/App.swift",
        ["ios", "swiftui"],
        Seed
    ),
    (
        "Apps/iOS/CounterScreen.swift",
        "ios/swiftui/CounterScreen.swift",
        ["ios", "swiftui"],
        Seed
    ),
    (
        "Tests/Render/iOS/CounterScreenRenderTests.swift",
        "ios/RenderTests.swift",
        ["ios"],
        Seed
    ),
    (
        "Apps/iOS/AppDelegate.swift",
        "ios/native/AppDelegate.swift",
        ["ios", "native"],
        Seed
    ),
    (
        "Apps/iOS/SceneDelegate.swift",
        "ios/native/SceneDelegate.swift",
        ["ios", "native"],
        Seed
    ),
    (
        "Apps/iOS/CounterViewController.swift",
        "ios/native/CounterViewController.swift",
        ["ios", "native"],
        Seed
    ),
    (
        "Apps/macOS/{{Name}}MacApp.swift",
        "macos/swiftui/App.swift",
        ["macos", "swiftui"],
        Seed
    ),
    (
        "Apps/macOS/CounterScreen.swift",
        "macos/swiftui/CounterScreen.swift",
        ["macos", "swiftui"],
        Seed
    ),
    (
        "Tests/Render/macOS/CounterScreenRenderTests.swift",
        "macos/RenderTests.swift",
        ["macos"],
        Seed
    ),
    (
        "Apps/macOS/AppDelegate.swift",
        "macos/native/AppDelegate.swift",
        ["macos", "native"],
        Seed
    ),
    (
        "Apps/macOS/CounterViewController.swift",
        "macos/native/CounterViewController.swift",
        ["macos", "native"],
        Seed
    ),
];

/// Where an app made `--in-repo` goes in the git repository it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its directory, `/`-separated from the root.
    pub path: String,
    /// The repository's ADRs, each a path git tracks under a `docs/adr`,
    /// from the root.
    pub adrs: Vec<String>,
}

/// One past the highest number any of `adrs` starts its file name with, so
/// a citation `ADR <n>` names one decision across the repository; 1 when
/// none does.
fn next_adr(adrs: &[String]) -> u32 {
    let mut highest: u32 = 0;
    for adr in adrs {
        let name = adr.rsplit('/').next().unwrap_or_default();
        let digits = name
            .split(|character: char| !character.is_ascii_digit())
            .next();
        if let Some(number) = digits.and_then(number) {
            highest = highest.max(number);
        }
    }
    highest.saturating_add(1)
}

/// What the app chose, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Choices {
    name: String,
    ios: bool,
    macos: bool,
    native: bool,
    min_ios: String,
    min_macos: String,
    bundle_id_prefix: String,
    /// Each capability chosen, in [`CAPABILITIES`]' order.
    with: Vec<&'static str>,
    /// The languages `l10n` seeds its catalog with, the development one
    /// first; none without `l10n`.
    languages: Vec<&'static str>,
    /// The backend's document `api` generates its client from; none
    /// without `api`.
    document: Option<Document>,
    /// Written into a subdirectory of an existing git repository.
    in_repo: bool,
    /// Where it is in that repository; none for an app that is a
    /// repository of its own.
    place: Option<Place>,
    /// Its editions, in the order chosen; none for an app that is one
    /// edition, unnamed.
    editions: Vec<edition::Edition>,
}

/// What `agent-xcode new` asked for writes into `dir`, found as `target`,
/// its runtime pinned to `runtime`, with the document `--openapi` named as
/// the effect crate read it (none when not given) and, with `--in-repo`,
/// `place`, where `dir` is in the git repository it is in (none when it is
/// in none): the files, or every fault at once.
pub fn plan(
    new: &New,
    dir: &str,
    target: Target,
    runtime: &str,
    openapi: Option<Result<Document, Fault>>,
    place: Option<&Place>,
) -> Result<Vec<File>, Vec<Fault>> {
    let place = place.filter(|_| new.in_repo);
    let mut faults = Vec::new();
    if !is_name(&new.name) {
        faults.push(fault(
            Refusal::BadName,
            format!("`{}` is not an app's name", new.name),
            "name it with an ASCII letter, then letters and digits, such as `Tally` or `Notes2`, and not after a module it imports (SwiftUI, UIKit, AppKit, Foundation, Testing)",
        ));
    }
    let (ios, macos) = platforms(&new.platforms, &mut faults);
    let native = match new.ui.as_str() {
        "swiftui" => false,
        "native" => true,
        ui => {
            faults.push(fault(
                Refusal::UnknownUi,
                format!("--ui names `{ui}`, which is no UI"),
                "choose `swiftui` or `native` (UIKit on iOS, AppKit on macOS)",
            ));
            false
        }
    };
    let min_ios = version("--min-ios", "iOS", &new.min_ios, Os::Ios, &mut faults);
    let min_macos = version(
        "--min-macos",
        "macOS",
        &new.min_macos,
        Os::Macos,
        &mut faults,
    );
    if !is_bundle_id_prefix(&new.bundle_id_prefix) {
        faults.push(fault(
            Refusal::BadBundleIdPrefix,
            format!("`{}` is not a bundle identifier's prefix", new.bundle_id_prefix),
            "give a reverse-DNS prefix such as `com.example`: two or more parts of letters, digits and `-`, each starting with a letter, joined by `.`",
        ));
    }
    let (whole, alone) = edition::split(&new.with, &mut faults);
    let with = capabilities(whole.into_iter(), &mut faults);
    let editions = edition::chosen(&new.editions, &alone, &mut faults);
    let languages = l10n::languages(&new.languages, with.contains(&"l10n"), &mut faults);
    let document = api::chosen(with.contains(&"api"), openapi, &mut faults);
    if with.contains(&"consent") {
        faults.extend(consent::SCREENS.needs(with.contains(&"l10n"), native, "--with"));
    }
    if with.contains(&"auth") {
        faults.extend(auth::SCREENS.needs(with.contains(&"l10n"), native, "--with"));
    }
    if with.contains(&"auth-cn") || alone.iter().any(|(capability, _)| *capability == "auth-cn") {
        faults.extend(auth::china_needs(with.contains(&"auth"), "--with"));
    }
    if with.contains(&"purchase") {
        faults.extend(purchase::needs(with.contains(&"auth"), "--with"));
    }
    if with.contains(&"telemetry") {
        faults.extend(telemetry::needs(with.contains(&"consent"), "--with"));
    }
    if with.contains(&"support") {
        faults.extend(support::needs(with.contains(&"auth"), "--with"));
    }
    if with.contains(&"push") {
        faults.extend(push::needs(
            with.contains(&"consent"),
            with.contains(&"auth"),
            "--with",
        ));
    }
    if with.contains(&"compliance")
        || alone
            .iter()
            .any(|(capability, _)| *capability == "compliance")
    {
        faults.extend(compliance::needs(with.contains(&"telemetry"), "--with"));
    }
    match target {
        Target::Missing | Target::Empty => {}
        Target::NotEmpty => faults.push(fault(
            Refusal::NotEmpty,
            format!("{dir} exists and is not empty"),
            "give --dir a directory that is missing or empty, or move what is in it away",
        )),
        Target::File => faults.push(fault(
            Refusal::NotADirectory,
            format!("{dir} is a file"),
            "give --dir a directory that is missing or empty",
        )),
    }
    if new.in_repo && place.is_none() {
        faults.push(fault(
            Refusal::NotInRepo,
            format!("{dir} is in no git repository, and --in-repo writes into a subdirectory of one"),
            "give --dir a subdirectory of an existing git repository, such as a product repository's `apps/`, or leave out --in-repo to make the app a repository of its own",
        ));
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let choices = Choices {
        name: new.name.clone(),
        ios,
        macos,
        native,
        min_ios,
        min_macos,
        bundle_id_prefix: new.bundle_id_prefix.clone(),
        with,
        languages,
        document,
        in_repo: new.in_repo,
        place: place.cloned(),
        editions,
    };
    Ok(files(&choices, runtime))
}

/// What `agent-xcode add` writes into an app: each file of the capability
/// the app lacks, and its record, `agent-xcode.toml`, listing it; each file
/// of the capability the app already has, which it leaves as it is; and
/// what is left to do by hand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub files: Vec<File>,
    /// Paths the app has but its record does not say came from the
    /// capability: the app's own, to be compared by hand.
    pub kept: Vec<String>,
    /// What the capability changes in files the app has, which `add` never
    /// writes: each with its fix.
    pub by_hand: Vec<Finding>,
}

/// What `agent-xcode add <capability>` writes into the app at `dir`, whose
/// `agent-xcode.toml` holds `record` and its `project.yml` `project` (none
/// when it has none), `exists` saying whether the app has a path,
/// `languages` as `new --languages` and `openapi` as `plan`'s: what `new
/// --with` it would have written, or every fault at once.
pub fn add(
    capability: &str,
    languages: &str,
    openapi: Option<Result<Document, Fault>>,
    dir: &str,
    record: Option<&str>,
    project: Option<&str>,
    exists: &impl Fn(&str) -> bool,
) -> Result<Added, Vec<Fault>> {
    let mut faults = Vec::new();
    let chosen = capabilities([capability].into_iter(), &mut faults);
    let languages = l10n::languages(languages, chosen == ["l10n"], &mut faults);
    let document = api::chosen(chosen == ["api"], openapi, &mut faults);
    let name = record.and_then(recorded_name).filter(|name| is_name(name));
    let (Some(name), Some(record), [capability], true) =
        (name, record, chosen.as_slice(), faults.is_empty())
    else {
        if name.is_none() {
            faults.push(fault(
                Refusal::NotAnApp,
                format!("{dir} holds no agent-xcode.toml naming an app"),
                "give --dir the repository of an app `agent-xcode new` made, where its agent-xcode.toml is",
            ));
        }
        return Err(faults);
    };
    let had = recorded_with(record);
    let native = record.lines().any(|line| line == "ui = \"native\"");
    if !had.contains(capability) {
        let given = "the app's agent-xcode.toml";
        let faults = match *capability {
            "consent" => consent::SCREENS.needs(had.contains(&"l10n"), native, given),
            "auth" => auth::SCREENS.needs(had.contains(&"l10n"), native, given),
            "auth-cn" => auth::china_needs(had.contains(&"auth"), given),
            "purchase" => purchase::needs(had.contains(&"auth"), given),
            "telemetry" => telemetry::needs(had.contains(&"consent"), given),
            "support" => support::needs(had.contains(&"auth"), given),
            "push" => push::needs(had.contains(&"consent"), had.contains(&"auth"), given),
            "compliance" => compliance::needs(had.contains(&"telemetry"), given),
            _ => Vec::new(),
        };
        if !faults.is_empty() {
            return Err(faults);
        }
    }
    let editions = edition::recorded(record);
    // A capability's files are filled from the app's name, its platforms,
    // UI and editions and the capabilities it has, as recorded (one an
    // edition takes alone among them): the test that `add` writes what `new
    // --with` writes fails when one takes more.
    let platforms = recorded_list(record, "platforms");
    let recorded = recorded_list(record, "with");
    let app = |choice: &str| match choice {
        "native" => native,
        "swiftui" => !native,
        "editions" => !editions.is_empty(),
        _ => {
            platforms.contains(&choice)
                || recorded
                    .iter()
                    .any(|item| item.split('@').next() == Some(choice))
        }
    };
    let catalog = l10n::catalog(name, &languages, &app);
    let values = [("{{Name}}", name), ("{{catalog}}", catalog.as_str())];
    // The capability's own sections, and a need of its file the app's;
    // `<capability>@app`, the app's too.
    let on = |chosen: &str| {
        let chosen = chosen.strip_suffix("@app").unwrap_or(chosen);
        chosen == *capability || app(chosen)
    };
    let each = edition::each(
        project.and_then(release::bundle_id).unwrap_or_default(),
        &[*capability],
        &editions,
    );
    let mut added = Added::default();
    // The capability's files, then the document it fetched: each written
    // when the app lacks it. A file of the capability for a platform the app
    // lacks is not its.
    let mut wanted = Vec::new();
    for (path, template, needs, mode) in TEMPLATES {
        if needs.contains(capability) {
            wanted.extend(written(path, template, needs, mode, &values, &on, &each));
        }
    }
    if let Some(document) = &document {
        wanted.push(api::file(name, document));
    }
    if *capability == "telemetry" {
        wanted.extend(telemetry::generated(&wanted, record));
    }
    for file in wanted {
        if !exists(&file.path) {
            added.files.push(file);
        } else if !had.contains(capability) {
            added.kept.push(file.path);
        }
    }
    if !had.contains(capability) {
        if *capability == "l10n" {
            added.by_hand.extend(by_hand_findings(&L10N_BY_HAND));
        }
        if *capability == "api" {
            added.by_hand.extend(api::by_hand(name));
        }
        if *capability == "consent" {
            added.by_hand.extend(consent::SCREENS.by_hand());
        }
        if *capability == "auth" {
            added.by_hand.extend(auth::SCREENS.by_hand());
        }
        if *capability == "auth-cn" {
            added.by_hand.extend(auth::CHINA_SCREENS.by_hand());
        }
        if *capability == "purchase" {
            added.by_hand.extend(purchase::SCREENS.by_hand());
        }
        if *capability == "telemetry" {
            added.by_hand.extend(by_hand_findings(&telemetry::BY_HAND));
        }
        if *capability == "support" {
            added.by_hand.extend(support::SCREENS.by_hand());
        }
        if *capability == "push" {
            added.by_hand.extend(by_hand_findings(&push::BY_HAND));
        }
        if *capability == "compliance" {
            added.by_hand.extend(compliance::SCREENS.by_hand());
        }
        if *capability == "appstore" && platforms.contains(&"ios") {
            added.by_hand.push(Finding {
                finding: String::from(APPSTORE_BY_HAND.0),
                fix: String::from(APPSTORE_BY_HAND.1),
            });
        }
        let mut with = had;
        with.push(capability);
        let mut contents = rerecorded(record, "with", &with_toml(&with, &editions));
        if let Some(document) = &document {
            contents = api::rerecorded(&contents, document);
        }
        if *capability == "auth" {
            contents.push_str(auth::DEPENDENCY);
        }
        if *capability == "auth-cn" {
            contents.push_str(auth::CHINA_DEPENDENCY);
        }
        added.files.push(File {
            path: String::from("agent-xcode.toml"),
            contents,
            executable: false,
        });
    }
    Ok(added)
}

/// What `agent-xcode add edition <name>` writes into the app at `dir`, its
/// record and paths as [`add`]'s: the edition's own files, the
/// package's `Edition` when the app had no editions, and the record listing
/// it; what `new --editions` writes in the app's own files is left by hand.
pub fn add_edition(
    name: &str,
    dir: &str,
    record: Option<&str>,
    exists: &impl Fn(&str) -> bool,
) -> Result<Added, Vec<Fault>> {
    let mut faults = Vec::new();
    let app = record.and_then(recorded_name).filter(|app| is_name(app));
    let mut editions = record.map(edition::recorded).unwrap_or_default();
    if !edition::is_edition(name) {
        faults.push(edition::bad_name(name));
    } else if editions.iter().any(|edition| edition.name == name) {
        faults.push(fault(
            Refusal::BadEdition,
            format!("{dir}/agent-xcode.toml lists the edition `{name}` already"),
            "name an edition the app lacks; its editions are on the line `editions = [...]` of agent-xcode.toml",
        ));
    }
    let (Some(app), Some(record), true) = (app, record, faults.is_empty()) else {
        if app.is_none() {
            faults.push(fault(
                Refusal::NotAnApp,
                format!("{dir} holds no agent-xcode.toml naming an app"),
                "give --dir the repository of an app `agent-xcode new` made, where its agent-xcode.toml is",
            ));
        }
        return Err(faults);
    };
    let first = editions.is_empty();
    editions.push(edition::Edition {
        name: String::from(name),
        with: Vec::new(),
    });
    // Its own files name no bundle identifier: project.yml's is by hand.
    let each = edition::each("", &[], &editions);
    let cases = edition::cases(&editions);
    let values = [("{{Name}}", app), ("{{edition_cases}}", cases.as_str())];
    let on = |chosen: &str| chosen == "editions";
    let mut added = Added::default();
    let mut wanted = Vec::new();
    for (path, template, needs, mode) in TEMPLATES {
        // The package's `Edition` is written only for the first edition: an
        // app that has it adds a case by hand.
        if needs == ["editions"] && (first || path.contains("{{edition}}")) {
            let only = each.last().map(std::slice::from_ref).unwrap_or_default();
            wanted.extend(written(path, template, needs, mode, &values, &on, only));
        }
    }
    for file in wanted {
        if exists(&file.path) {
            added.kept.push(file.path);
        } else {
            added.files.push(file);
        }
    }
    let target = |platform: &str| format!("{app}{}{platform}", edition::titled(name));
    let mut targets = vec![target("")];
    if recorded_list(record, "platforms").contains(&"macos") {
        targets.push(target("Mac"));
    }
    added.by_hand.push(Finding {
        finding: format!(
            "project.yml builds no app of the edition {name} yet: {} is in no target",
            edition::dir(name)
        ),
        fix: format!(
            "in project.yml, add for each platform the edition's app target, its render-test target and its scheme ({}), each app target with `{}` in its sources and the settings `PRODUCT_BUNDLE_IDENTIFIER`, `PRODUCT_MODULE_NAME`, `INFOPLIST_FILE: {}/Info.plist` and `INFOPLIST_KEY_CFBundleDisplayName`, as `agent-xcode new --editions` writes them",
            targets.join(", "),
            edition::dir(name),
            edition::dir(name)
        ),
    });
    if first {
        added.by_hand.push(Finding {
            finding: String::from("the app had no editions, so its model takes no edition and its targets are named for the app alone"),
            fix: format!("give `CounterModel` `edition: Edition`, passed `appEdition` wherever a screen, an entry or a render test makes it, and rename each app, render-test and scheme of project.yml to the edition's ({}), as `agent-xcode new --editions {name}` writes them", targets.join(", ")),
        });
    } else {
        added.by_hand.push(Finding {
            finding: format!("the package's `Edition` has no case `{name}` yet"),
            fix: format!(
                "add `case {name}` to `Edition` in Packages/{app}Kit/Sources/{app}Kit/Edition.swift"
            ),
        });
    }
    added.by_hand.push(Finding {
        finding: format!("gate.sh does not run the render tests of the edition {name} yet"),
        fix: String::from("run `agent-xcode upgrade`, which writes gate.sh whole for the editions agent-xcode.toml lists"),
    });
    added.files.push(File {
        path: String::from("agent-xcode.toml"),
        contents: rerecorded(record, "editions", &edition::editions_toml(&editions)),
        executable: false,
    });
    Ok(added)
}

/// Each capability of `names` in [`CAPABILITIES`]' order; a fault for each
/// that is none. An empty name is no choice.
fn capabilities<'a>(
    names: impl Iterator<Item = &'a str>,
    faults: &mut Vec<Fault>,
) -> Vec<&'static str> {
    let mut chosen: Vec<&'static str> = Vec::new();
    for name in names.filter(|name| !name.is_empty()) {
        match CAPABILITIES.iter().find(|capability| **capability == name) {
            Some(capability) => chosen.push(capability),
            None => faults.push(unknown_capability(name)),
        }
    }
    CAPABILITIES
        .into_iter()
        .filter(|capability| chosen.contains(capability))
        .collect()
}

/// The refusal of `name`, which is no capability.
pub(crate) fn unknown_capability(name: &str) -> Fault {
    fault(
        Refusal::UnknownCapability,
        format!("`{name}` is no capability"),
        &format!("choose from {}", listed()),
    )
}

/// [`CAPABILITIES`] as the manual and a fix write them: `` `store` ``,
/// comma-separated.
pub fn listed() -> String {
    quoted(&CAPABILITIES)
}

/// The text of the file at `path` among `files`, none when it is not there.
pub(crate) fn text_of<'a>(files: &'a [File], path: &str) -> Option<&'a str> {
    files
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.contents.as_str())
}

/// The name a record gives its app: its line `name = "<name>"`.
pub(crate) fn recorded_name(record: &str) -> Option<&str> {
    record
        .lines()
        .find_map(|line| line.strip_prefix("name = \""))
        .and_then(|rest| rest.strip_suffix('"'))
}

/// The capabilities a record lists on its line `with = [...]`, none when it
/// has none.
pub(crate) fn recorded_with(record: &str) -> Vec<&'static str> {
    let listed = recorded_list(record, "with");
    CAPABILITIES
        .into_iter()
        .filter(|capability| listed.contains(capability))
        .collect()
}

/// The strings a record lists on its line `<field> = [...]`, none when it
/// has none.
pub(crate) fn recorded_list<'a>(record: &'a str, field: &str) -> Vec<&'a str> {
    let opening = format!("{field} = [");
    record
        .lines()
        .find_map(|line| line.strip_prefix(opening.as_str()))
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_default()
        .split(',')
        .map(|item| item.trim().trim_matches('"'))
        .filter(|item| !item.is_empty())
        .collect()
}

/// `with` as the record's list: `"store"`, comma-separated, then each
/// capability an edition of `editions` takes alone, `"appstore@cn"`.
fn with_toml(with: &[&str], editions: &[edition::Edition]) -> String {
    let alone = edition::alone_toml(editions);
    toml_list(with.iter().copied().chain(alone.iter().map(String::as_str)))
}

/// `names` as a record's list: `"store", "l10n"`.
pub(crate) fn toml_list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let quoted: Vec<String> = names.map(|name| format!("\"{name}\"")).collect();
    quoted.join(", ")
}

/// `record` with its line `<field> = [...]` listing `listed`: where the
/// line was, else before the line `skeleton = `, else last.
fn rerecorded(record: &str, field: &str, listed: &str) -> String {
    let line = format!("{field} = [{listed}]\n");
    let opening = format!("{field} = ");
    let had = record.lines().any(|kept| kept.starts_with(&opening));
    let mut written = String::new();
    for kept in record.split_inclusive('\n') {
        if kept.starts_with(&opening) {
            written.push_str(&line);
        } else {
            if !had && kept.starts_with("skeleton = ") {
                written.push_str(&line);
            }
            written.push_str(kept);
        }
    }
    if !written.contains(&line) {
        written.push_str(&line);
    }
    written
}

/// A capability whose screens are SwiftUI and whose words are keys of the
/// String Catalog `l10n` seeds: what the check of what it needs names.
pub(crate) struct SwiftuiScreens {
    /// The capability, as `--with` names it.
    pub(crate) capability: &'static str,
    /// Its refusal when the app lacks what it needs.
    pub(crate) refusal: Refusal,
    /// Its screens, as a refusal names them.
    pub(crate) screens: &'static str,
    /// The package's type a native app writes its own screens on.
    pub(crate) model: &'static str,
    /// The help topic that says how.
    pub(crate) topic: &'static str,
    /// What `add` leaves to be done by hand in the app's own files beyond
    /// its keys in the catalog: each finding, and its fix.
    pub(crate) by_hand: &'static [(&'static str, &'static str)],
}

impl SwiftuiScreens {
    /// What the capability needs of an app with `l10n` or not and `native`
    /// or not, as `given` names where they came from: `l10n`, whose
    /// catalog holds its words, and SwiftUI, which its screens are written
    /// in; a fault for each it lacks.
    pub(crate) fn needs(&self, l10n: bool, native: bool, given: &str) -> Vec<Fault> {
        let Self {
            capability,
            refusal,
            screens,
            model,
            topic,
            ..
        } = self;
        let mut faults = Vec::new();
        if !l10n {
            faults.push(fault(
                *refusal,
                format!("{given} has `{capability}` but no `l10n`: the words of {screens} are keys of the String Catalog"),
                &format!("add `l10n` to --with (`--with l10n,{capability}`), or `agent-xcode add l10n` first"),
            ));
        }
        if native {
            faults.push(fault(
                *refusal,
                format!("{given} has `{capability}` with the native UI: {screens} are SwiftUI"),
                &format!("make the app `--ui swiftui` to take `{capability}`, or write {screens} in UIKit or AppKit by hand on the package's `{model}` (`agent-xcode help {topic}`)"),
            ));
        }
        faults
    }

    /// What `add` leaves to be done by hand, since it writes only files the
    /// app lacks: the capability's keys in the catalog, then its own.
    pub(crate) fn by_hand(&self) -> Vec<Finding> {
        let Self {
            capability,
            screens,
            by_hand,
            ..
        } = self;
        let keys: Vec<String> = l10n::keys_of(capability)
            .iter()
            .map(|key| format!("`{key}`"))
            .collect();
        let none = String::new();
        let (last, rest) = keys.split_last().unwrap_or((&none, &[]));
        let mut findings = vec![Finding {
            finding: format!(
                "Apps/Shared/Localizable.xcstrings has none of the keys of {screens} yet, so the app does not build"
            ),
            fix: format!(
                "add the keys {} and {last}, each translated into every language of the catalog, as `agent-xcode new --with l10n,{capability}` writes them",
                rest.join(", ")
            ),
        }];
        findings.extend(by_hand_findings(by_hand));
        findings
    }
}

/// Each finding of `by_hand` and its fix, as `add` answers them.
pub(crate) fn by_hand_findings(by_hand: &[(&str, &str)]) -> Vec<Finding> {
    by_hand
        .iter()
        .map(|(finding, fix)| Finding {
            finding: String::from(*finding),
            fix: String::from(*fix),
        })
        .collect()
}

/// A refusal's fault.
pub(crate) fn fault(code: Refusal, message: String, fix: &str) -> Fault {
    Fault {
        code,
        message,
        fix: String::from(fix),
    }
}

/// Whether an app can be called `name`: an ASCII letter, then letters and
/// digits, at most [`MAX_NAME`], and no module it imports.
pub(crate) fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && !IMPORTED.contains(&name)
}

/// Which of iOS and macOS `list` names, comma-separated; a fault for each
/// name that is no platform (an empty list names one, ``).
fn platforms(list: &str, faults: &mut Vec<Fault>) -> (bool, bool) {
    let (mut ios, mut macos) = (false, false);
    for name in list.split(',').map(str::trim) {
        match name {
            "ios" => ios = true,
            "macos" => macos = true,
            _ => {
                faults.push(fault(
                    Refusal::UnknownPlatform,
                    format!("--platforms names `{name}`, which is no platform"),
                    "choose from `ios` (iPhone and iPad) and `macos`, comma-separated",
                ));
            }
        }
    }
    (ios, macos)
}

/// `given` as a version `<major>.<minor>`, if it is one at or above `os`'s
/// lowest; else a fault naming `flag` and the platform by `name`.
fn version(flag: &str, name: &str, given: &str, os: Os, faults: &mut Vec<Fault>) -> String {
    let (major, minor) = given.split_once('.').unwrap_or((given, "0"));
    let lowest = os.lowest();
    let target = match (number(major), number(minor)) {
        (Some(major), Some(minor)) => Deployment::new(os, major, minor),
        _ => None,
    };
    match target {
        Some(target) => target.written(),
        None => {
            faults.push(Fault {
                code: Refusal::BadVersion,
                message: format!("{flag} is `{given}`, which is no {name} version at or above {lowest}.0"),
                fix: format!("give {flag} a version such as `{lowest}.0`, at or above the runtime's lowest, {name} {lowest}"),
            });
            String::new()
        }
    }
}

/// `digits` as a number, if they are only digits.
fn number(digits: &str) -> Option<u32> {
    if digits.bytes().all(|byte| byte.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// Whether `prefix` is reverse DNS: two or more parts of letters, digits and
/// `-`, each starting with a letter, joined by `.`.
fn is_bundle_id_prefix(prefix: &str) -> bool {
    let mut parts: usize = 0;
    for part in prefix.split('.') {
        let mut bytes = part.bytes();
        let starts = bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic());
        if !starts || !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-') {
            return false;
        }
        parts = parts.saturating_add(1);
    }
    parts >= 2
}

/// Every file of the skeleton the app chose, filled and headed.
fn files(choices: &Choices, runtime: &str) -> Vec<File> {
    let mut files = chosen(choices, runtime, |_| true);
    if let Some(document) = &choices.document {
        for file in &mut files {
            if file.path == "agent-xcode.toml" {
                file.contents = api::rerecorded(&file.contents, document);
            }
        }
        files.push(api::file(&choices.name, document));
    }
    if choices.with.contains(&"telemetry") {
        let record = files.iter().find(|file| file.path == "agent-xcode.toml");
        let record = record.map(|file| file.contents.clone()).unwrap_or_default();
        files.extend(telemetry::generated(&files, &record));
        if choices.with.contains(&"compliance")
            || choices
                .editions
                .iter()
                .any(|edition| edition.with.contains(&"compliance"))
        {
            files.extend(compliance::generated(&files, &record));
        }
    }
    files
}

/// Each template the app chose written as `keep` takes, filled and headed.
fn chosen(choices: &Choices, runtime: &str, keep: impl Fn(Mode) -> bool) -> Vec<File> {
    let each = edition::each(&bundle_id(choices), &choices.with, &choices.editions);
    // `<capability>@app` is the app's, as `edition::Each::on` says.
    let on = |name: &str| {
        let name = name.strip_suffix("@app").unwrap_or(name);
        match name {
            "ios" => choices.ios,
            "macos" => choices.macos,
            "native" => choices.native,
            "swiftui" => !choices.native,
            "in_repo" => choices.in_repo,
            "editions" => !choices.editions.is_empty(),
            _ => choices.with.contains(&name) || each.iter().any(|one| one.on(name, &|_| false)),
        }
    };
    let values = values(choices, runtime, &on);
    let values: Vec<(&str, &str)> = values
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let mut files = Vec::new();
    for (path, template, needs, mode) in TEMPLATES.into_iter().filter(|(.., mode)| keep(*mode)) {
        files.extend(written(path, template, needs, mode, &values, &on, &each));
    }
    files
}

/// The template at `path` written as `needs` hold, `on` saying whether the
/// app chose a name: once, or, when `path` names `{{edition}}`, once for
/// each edition of `each` its needs hold in, filled with that edition's
/// values too.
fn written(
    path: &str,
    template: &str,
    needs: &[&str],
    mode: Mode,
    values: &[(&str, &str)],
    on: &impl Fn(&str) -> bool,
    each: &[edition::Each],
) -> Vec<File> {
    if !path.contains("{{edition}}") {
        return if holds(needs, on) {
            vec![rendered(path, template, mode, values, on, each)]
        } else {
            Vec::new()
        };
    }
    let mut files = Vec::new();
    for one in each {
        let on_one = |name: &str| one.on(name, on);
        if holds(needs, &on_one) {
            let mut filled = values.to_vec();
            filled.extend(one.filled());
            files.push(rendered(path, template, mode, &filled, &on_one, &[]));
        }
    }
    files
}

/// Whether each of `needs` holds as `on` says: `name`, chosen; `^name`, not.
fn holds(needs: &[&str], on: &impl Fn(&str) -> bool) -> bool {
    needs.iter().all(|need| match need.strip_prefix('^') {
        Some(name) => !on(name),
        None => on(need),
    })
}

/// The bundle identifier of the app's first edition: `<prefix>.<name in
/// lowercase>`.
fn bundle_id(choices: &Choices) -> String {
    format!(
        "{}.{}",
        choices.bundle_id_prefix,
        choices.name.to_ascii_lowercase()
    )
}

/// The file at `path` from `template`, filled with `values`, each block of
/// editions repeated for each of `each`, its sections kept as `on` says,
/// and headed as `mode` says.
fn rendered(
    path: &str,
    template: &str,
    mode: Mode,
    values: &[(&str, &str)],
    on: &impl Fn(&str) -> bool,
    each: &[edition::Each],
) -> File {
    let path = fill(path, values);
    let body = sections(&edition::repeated(&fill(template, values), each, on), on);
    let contents = match mode {
        Mode::Seed => body,
        Mode::Skeleton | Mode::Executable => headed(&path, &body),
    };
    File {
        path,
        contents,
        executable: mode == Mode::Executable,
    }
}

/// Each placeholder of the templates and its value for `choices`, `on`
/// saying whether a choice was made.
fn values(
    choices: &Choices,
    runtime: &str,
    on: &impl Fn(&str) -> bool,
) -> [(&'static str, String); 23] {
    let both = choices.ios && choices.macos;
    // Each third-party package a capability chosen fetches, declared.
    let mut dependencies = String::new();
    if on("auth") {
        dependencies.push_str(auth::DEPENDENCY);
    }
    if on("auth-cn") {
        dependencies.push_str(auth::CHINA_DEPENDENCY);
    }
    let platforms_words = match (choices.ios, choices.macos) {
        (true, true) => "iOS, iPadOS and macOS",
        (true, false) => "iOS and iPadOS",
        _ => "macOS",
    };
    let ios_version = format!("iOS {} and later", choices.min_ios);
    let macos_version = format!("macOS {} and later", choices.min_macos);
    let platforms_versions = match (choices.ios, choices.macos) {
        (true, true) => format!("{ios_version}, and {macos_version}"),
        (true, false) => ios_version,
        _ => macos_version,
    };
    let ui_words = match (choices.native, both, choices.ios) {
        (false, _, _) => "SwiftUI",
        (true, true, _) => "native (UIKit and AppKit)",
        (true, false, true) => "native (UIKit)",
        (true, false, false) => "native (AppKit)",
    };
    let platforms_toml = match (choices.ios, choices.macos) {
        (true, true) => "\"ios\", \"macos\"",
        (true, false) => "\"ios\"",
        _ => "\"macos\"",
    };
    let (model_args, kit_model_args, model_parameters) = match choices.editions.first() {
        Some(first) => (
            String::from("edition: appEdition"),
            format!("edition: .{}", first.name),
            String::from("edition: Edition, "),
        ),
        None => (String::new(), String::new(), String::new()),
    };
    [
        ("{{Name}}", choices.name.clone()),
        (
            "{{in_repo_path}}",
            choices
                .place
                .as_ref()
                .map(|place| format!("{}/", place.path))
                .unwrap_or_default(),
        ),
        (
            "{{adr}}",
            format!(
                "{:04}",
                choices
                    .place
                    .as_ref()
                    .map_or(1, |place| next_adr(&place.adrs))
            ),
        ),
        ("{{bundle_id_prefix}}", choices.bundle_id_prefix.clone()),
        (
            "{{editions_toml}}",
            edition::editions_toml(&choices.editions),
        ),
        ("{{edition_cases}}", edition::cases(&choices.editions)),
        ("{{model_args}}", model_args),
        ("{{kit_model_args}}", kit_model_args),
        ("{{model_parameters}}", model_parameters),
        ("{{min_ios}}", choices.min_ios.clone()),
        ("{{min_macos}}", choices.min_macos.clone()),
        ("{{runtime}}", String::from(runtime)),
        (
            "{{runtime_url}}",
            String::from(agent_xcode_core::RUNTIME_URL),
        ),
        ("{{skeleton}}", VERSION.to_string()),
        ("{{platforms_toml}}", String::from(platforms_toml)),
        (
            "{{ui}}",
            String::from(if choices.native { "native" } else { "swiftui" }),
        ),
        ("{{platforms_words}}", String::from(platforms_words)),
        ("{{platforms_versions}}", platforms_versions),
        ("{{ui_words}}", String::from(ui_words)),
        ("{{with_toml}}", with_toml(&choices.with, &choices.editions)),
        (
            "{{development_language}}",
            String::from(choices.languages.first().copied().unwrap_or("en")),
        ),
        (
            "{{catalog}}",
            l10n::catalog(&choices.name, &choices.languages, on),
        ),
        ("{{dependencies}}", dependencies),
    ]
}

/// `template` with each placeholder replaced by its value.
fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::from(template);
    for (placeholder, value) in values {
        filled = filled.replace(placeholder, value);
    }
    filled
}

/// `template` with each section the app's choice drops left out, and every
/// marker line.
fn sections(template: &str, on: &impl Fn(&str) -> bool) -> String {
    let mut kept = String::new();
    // How many sections are open, and how many were when the outermost
    // dropped one opened: none, while every open section is kept.
    let mut depth: usize = 0;
    let mut dropped_at: Option<usize> = None;
    for line in template.split_inclusive('\n') {
        match marker(line, on) {
            Line::Open { kept: shown } => {
                depth = depth.saturating_add(1);
                if dropped_at.is_none() && !shown {
                    dropped_at = Some(depth);
                }
            }
            Line::Close => {
                if dropped_at == Some(depth) {
                    dropped_at = None;
                }
                depth = depth.saturating_sub(1);
            }
            Line::Text if dropped_at.is_none() => kept.push_str(line),
            Line::Text => {}
        }
    }
    kept
}

/// What a line of a template is to its sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// `{{#name}}`: opens a section, kept when `name` is chosen;
    /// `{{^name}}`, when it is not.
    Open { kept: bool },
    /// `{{/name}}`: closes the innermost section.
    Close,
    /// Any other line.
    Text,
}

/// What `line` is to its template's sections, `on` saying whether a name is
/// chosen: one ending in `{{#name}}` opens one, `{{/name}}` closes one.
fn marker(line: &str, on: &impl Fn(&str) -> bool) -> Line {
    let Some((_, inner)) = line.trim_end().rsplit_once("{{") else {
        return Line::Text;
    };
    let Some(inner) = inner.strip_suffix("}}") else {
        return Line::Text;
    };
    if let Some(name) = inner.strip_prefix('#') {
        Line::Open { kept: on(name) }
    } else if let Some(name) = inner.strip_prefix('^') {
        Line::Open { kept: !on(name) }
    } else if inner.starts_with('/') {
        Line::Close
    } else {
        Line::Text
    }
}

/// `body`, the file at `path`, headed by the line that marks it the
/// skeleton's, with the hash of `body`: after a script's `#!` line, else
/// first.
pub fn headed(path: &str, body: &str) -> String {
    let comment = if path.ends_with(".swift") { "//" } else { "#" };
    let header = format!("{comment} {MARK}{VERSION}, {:016x}\n", hash(body));
    match body.split_once('\n') {
        Some((shebang, rest)) if shebang.starts_with("#!") => {
            format!("{shebang}\n{header}{rest}")
        }
        _ => format!("{header}{body}"),
    }
}

/// FNV-1a, 64 bits, of `body`: stable across builds and platforms.
pub(crate) fn hash(body: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in body.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
