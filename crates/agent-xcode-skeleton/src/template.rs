//! The skeleton's files, each an embedded template under `templates/`: which
//! there are, and how one is written for an app's choices. A caller says
//! which it wants, what was chosen and each placeholder's value; what a file
//! needs, the templates' markers and the header are this module's.
//!
//! A template holds every choice's code in sections, each kept or dropped
//! whole: a line ending in `{{#ios}}` opens one kept when the app chose iOS,
//! and `{{/ios}}` closes it; `{{^ios}}` opens one kept when the app did not
//! choose it. The names are `ios`, `macos`, `swiftui`, `native`, `in_repo`,
//! `editions` (the app chose some) and each capability. Sections nest, and
//! the marker lines are never written. A block repeated per edition is
//! [`edition`]'s, and a file whose path names `{{edition}}` is written once
//! for each edition its needs hold in.

use agent_xcode_core::{MARK, OLD_MARK, SKELETON as VERSION, TELLS};

use crate::{File, edition};

/// How a file of the skeleton is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A seed: the app's own from the start, unheaded.
    Seed,
    /// Headed as the skeleton's.
    Skeleton,
    /// The same, executable.
    Executable,
}

/// A file of the skeleton.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Template {
    /// Where it goes in the app, placeholders in it.
    pub(crate) path: &'static str,
    /// The embedded template's text.
    text: &'static str,
    /// The choices it is written for: all of them; `^name`, one not chosen.
    pub(crate) needs: &'static [&'static str],
    pub(crate) mode: Mode,
}

/// Each file of the skeleton: its path, its template under `templates/`, its
/// needs and its mode, as [`Template`] holds them.
macro_rules! templates {
    ($(($path:literal, $template:literal, [$($needs:literal),*], $mode:ident)),* $(,)?) => {
        [$(Template {
            path: $path,
            text: include_str!(concat!("../templates/", $template)),
            needs: &[$($needs),*],
            mode: Mode::$mode,
        }),*]
    };
}

const TEMPLATES: [Template; 122] = templates![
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

/// Each file of the skeleton `keep` takes whose needs hold, `on` saying
/// whether the app chose a name, filled with `values`: once, or, when its
/// path names `{{edition}}`, once for each edition of `each` its needs hold
/// in, filled with that edition's values too.
pub(crate) fn written(
    values: &[(&str, &str)],
    on: &impl Fn(&str) -> bool,
    each: &[edition::Each],
    keep: impl Fn(&Template) -> bool,
) -> Vec<File> {
    let mut files = Vec::new();
    for template in TEMPLATES {
        if !keep(&template) {
            continue;
        }
        if !template.path.contains("{{edition}}") {
            if holds(template.needs, on) {
                files.push(rendered(&template, values, on, each));
            }
            continue;
        }
        for one in each {
            let on_one = |name: &str| one.on(name, on);
            if holds(template.needs, &on_one) {
                let mut filled = values.to_vec();
                filled.extend(one.filled());
                files.push(rendered(&template, &filled, &on_one, &[]));
            }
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

/// The file `template` writes, filled with `values`, each block of editions
/// repeated for each of `each`, its sections kept as `on` says, and headed
/// as its mode says.
fn rendered(
    template: &Template,
    values: &[(&str, &str)],
    on: &impl Fn(&str) -> bool,
    each: &[edition::Each],
) -> File {
    let path = fill(template.path, values);
    let filled = fill(template.text, values);
    let body = sections(&edition::repeated(&filled, each, on), on);
    let contents = match template.mode {
        Mode::Seed => body,
        Mode::Skeleton | Mode::Executable => headed(&path, &body),
    };
    File {
        path,
        contents,
        executable: template.mode == Mode::Executable,
    }
}

/// `template` with each placeholder replaced by its value.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::from(template);
    for (placeholder, value) in values {
        filled = filled.replace(placeholder, value);
    }
    filled
}

/// `template` with each section the app's choice drops left out, and every
/// marker line.
pub(crate) fn sections(template: &str, on: &impl Fn(&str) -> bool) -> String {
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
pub(crate) fn headed(path: &str, body: &str) -> String {
    let comment = if path.ends_with(".swift") { "//" } else { "#" };
    let header = format!("{comment} {MARK}{VERSION}, {:016x}: {TELLS}\n", hash(body));
    match body.split_once('\n') {
        Some((shebang, rest)) if shebang.starts_with("#!") => {
            format!("{shebang}\n{header}{rest}")
        }
        _ => format!("{header}{body}"),
    }
}

/// A file's header, in either words ([`MARK`]'s or [`OLD_MARK`]'s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// Its line, 1 or, after a script's `#!` line, 2.
    pub line: usize,
    /// The skeleton it names.
    pub skeleton: u32,
    /// Whether the rest of the file still hashes as it records: the file
    /// is the skeleton's, not edited under it.
    pub holds: bool,
}

/// The header of `text`, none when it has none.
#[must_use]
pub fn header_of(text: &str) -> Option<Header> {
    let (line, skeleton, recorded, body) = header(text)?;
    Some(Header {
        line,
        skeleton,
        holds: recorded == hash(&body),
    })
}

/// What a file's header records, and what it heads: none when it has no
/// header, its first line or, after a script's `#!` line, its second; its
/// line, the skeleton it names, the hash it records and the rest.
pub(crate) fn header(text: &str) -> Option<(usize, u32, u64, String)> {
    let (first, rest) = text.split_once('\n')?;
    let (number, line, body) = if first.starts_with("#!") {
        let (line, rest) = rest.split_once('\n')?;
        (2, line, format!("{first}\n{rest}"))
    } else {
        (1, first, String::from(rest))
    };
    let words = line.trim_start_matches(['/', '#']).trim_start();
    let recorded = match words.strip_prefix(MARK) {
        Some(recorded) => recorded.split_once(": ")?.0,
        None => words.strip_prefix(OLD_MARK)?,
    };
    let (skeleton, hex) = recorded.split_once(", ")?;
    let skeleton = skeleton.parse().ok()?;
    let recorded = u64::from_str_radix(hex.trim(), 16).ok()?;
    Some((number, skeleton, recorded, body))
}

/// FNV-1a, 64 bits, of `body`: stable across builds and platforms.
pub(crate) fn hash(body: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in body.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
