use agent_xcode_core::{Fault, New, Refusal};

use crate::{Added, File, Target, add, plan};

/// The files `--with auth` writes whatever else the app chose, the
/// edition's settings, its Info.plist and the render tests apart.
const AUTH: [&str; 10] = [
    "Packages/TallyKit/Sources/TallyKit/Auth/AuthClient.swift",
    "Packages/TallyKit/Sources/TallyKit/Auth/TokenStore.swift",
    "Packages/TallyKit/Sources/TallyKit/Auth/Account.swift",
    "Packages/TallyKit/Sources/TallyKit/Auth/AppAttest.swift",
    "Packages/TallyKit/Tests/TallyKitTests/AuthTests.swift",
    "Apps/Shared/SignInScreen.swift",
    "Apps/Shared/AccountScreen.swift",
    "Apps/Shared/SignInWithAppleProvider.swift",
    "Apps/Shared/GoogleProvider.swift",
    "Apps/Shared/Tally.entitlements",
];

/// Each key of the catalog the sign-in and account screens name.
const KEYS: [&str; 16] = [
    "account",
    "cancel",
    "deleteAccount",
    "deleteConfirm",
    "deleteContinue",
    "deleteFailed",
    "deleteForever",
    "deleteSubscription",
    "deleted",
    "done",
    "signInAnonymous",
    "signInBody",
    "signInFailed",
    "signInGoogle",
    "signInTitle",
    "signOut",
];

/// What `new` makes of Tally on `platforms` with `ui`, `with` and
/// `editions`, in English and German.
fn made(platforms: &str, ui: &str, with: &str, editions: &str) -> Result<Vec<File>, Vec<Fault>> {
    let asked = New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from(ui),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::from(with),
        editions: String::from(editions),
        languages: if with.contains("l10n") {
            String::from("en,de")
        } else {
            String::new()
        },
        openapi: String::new(),
        in_repo: false,
        dry_run: false,
    };
    plan(&asked, "Tally", Target::Missing, "abc123", None, None)
}

fn file<'a>(files: &'a [File], path: &str) -> &'a str {
    &files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("no {path}"))
        .contents
}

fn paths(files: &[File]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

fn codes(faults: &[Fault]) -> Vec<Refusal> {
    faults.iter().map(|fault| fault.code).collect()
}

/// With auth, the package holds the client, the stores, the account and
/// App Attest with their host tests; every app target the sign-in and
/// account screens, the providers, Sign in with Apple's entitlement and
/// Google's URL scheme; each entry shows the sign-in screen while signed
/// out; each platform's render tests draw both screens; the catalog holds
/// their words. Without it, none of that.
#[test]
fn with_auth_the_entry_signs_in_and_the_package_keeps_the_session() {
    let with = made("ios,macos", "swiftui", "l10n,auth", "").unwrap();
    let written = paths(&with);
    for path in AUTH.iter().chain(&[
        "Apps/Shared/AppAuth.swift",
        "Apps/Shared/Info.plist",
        "Tests/Render/iOS/AuthRenderTests.swift",
        "Tests/Render/macOS/AuthRenderTests.swift",
    ]) {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let client = file(&with, AUTH[0]);
    assert!(
        client.contains("public actor AuthClient")
            && client.contains("private var refreshing: Task<AuthSession, any Error>?"),
        "{client}"
    );
    let tests = file(&with, AUTH[4]);
    assert!(
        tests.contains("@testable import TallyKit")
            && tests.contains("requestsThatGet401AtOnceRefreshOnceAndEachIsRetried")
            && tests.contains("signingInKeepsTheSessionAndSigningOutEmptiesTheStore"),
        "{tests}"
    );
    for entry in ["Apps/iOS/TallyApp.swift", "Apps/macOS/TallyMacApp.swift"] {
        let entry = file(&with, entry);
        assert!(
            entry.contains("@State private var account = Account(")
                && entry.contains("if account.state == .signedOut {\n")
                && entry.contains("SignInScreen(account: account)")
                && !entry.contains("consent"),
            "{entry}"
        );
    }
    assert!(
        file(&with, "Apps/macOS/TallyMacApp.swift")
            .contains("Settings {\n            AccountScreen(account: account)\n")
    );
    let screen = file(&with, "Apps/iOS/CounterScreen.swift");
    assert!(
        screen.contains("AccountScreen(account: account)")
            && screen.contains("\"counter.account\""),
        "{screen}"
    );
    let counter = file(&with, "Tests/Render/iOS/CounterScreenRenderTests.swift");
    assert!(
        counter.contains("import TallyKit\n")
            && counter
                .contains(".environment(Account(backend: appBackend, store: MemoryTokenStore()))")
            && counter.contains("\"counter.account\",\n"),
        "{counter}"
    );
    for platform in ["iOS", "macOS"] {
        let render = file(
            &with,
            &format!("Tests/Render/{platform}/AuthRenderTests.swift"),
        );
        assert!(
            render.contains("\"signin-\\(row.name)\"")
                && render.contains("\"delete-confirm-\\(row.name)\""),
            "{render}"
        );
    }
    let project = file(&with, "project.yml");
    assert_eq!(
        project.matches("      - package: GoogleSignIn\n").count(),
        2,
        "{project}"
    );
    assert_eq!(
        project
            .matches("CODE_SIGN_ENTITLEMENTS: Apps/Shared/Tally.entitlements\n")
            .count(),
        2
    );
    assert_eq!(
        project
            .matches("INFOPLIST_FILE: Apps/Shared/Info.plist\n")
            .count(),
        2
    );
    assert!(project.contains("ENABLE_OUTGOING_NETWORK_CONNECTIONS: YES"));
    assert!(
        file(&with, "Apps/Shared/Tally.entitlements").contains("com.apple.developer.applesignin")
    );
    assert!(file(&with, "Apps/Shared/Info.plist").contains("<string>com.googleusercontent.apps."));
    let catalog = file(&with, "Apps/Shared/Localizable.xcstrings");
    for key in KEYS {
        assert!(
            catalog.contains(&format!("\n    \"{key}\" : {{\n")),
            "{key}"
        );
    }
    assert!(catalog.contains("\"value\" : \"Konto löschen\""));
    let record = file(&with, "agent-xcode.toml");
    assert!(
        record.contains("\nwith = [\"l10n\", \"auth\"]\n"),
        "{record}"
    );
    assert!(
        record.contains("\n[[dependency]]\nname = \"GoogleSignIn\"\n"),
        "{record}"
    );

    let without = made("ios,macos", "swiftui", "l10n", "").unwrap();
    let written = paths(&without);
    assert!(
        !written.iter().any(|path| path.contains("Auth")
            || path.contains("SignIn")
            || path.ends_with(".entitlements")
            || path.ends_with("Info.plist")),
        "{written:?}"
    );
    assert!(!file(&without, "project.yml").contains("GoogleSignIn"));
    assert!(
        file(&without, "agent-xcode.toml").ends_with(&format!("skeleton = {}\n", crate::VERSION))
    );
    assert!(file(&without, "Apps/iOS/TallyApp.swift").contains("WindowGroup { CounterScreen() }"));
    assert!(!file(&without, "Apps/Shared/Localizable.xcstrings").contains("\"signOut\""));
}

/// With consent too, the consent comes first, then the sign-in, and the
/// Mac's settings hold both.
#[test]
fn with_consent_the_user_agrees_before_signing_in() {
    let both = made("ios,macos", "swiftui", "l10n,consent,auth", "").unwrap();
    let ios = file(&both, "Apps/iOS/TallyApp.swift");
    assert!(
        ios.contains("if consent.state == .undecided {\n                ConsentScreen(consent: consent)\n            } else if account.state == .signedOut {\n"),
        "{ios}"
    );
    let mac = file(&both, "Apps/macOS/TallyMacApp.swift");
    assert!(
        mac.contains("Tab { PrivacySettings(consent: consent) }")
            && mac.contains("Tab {\n                    AccountScreen(account: account)\n                } label:"),
        "{mac}"
    );
    let counter = file(&both, "Tests/Render/iOS/CounterScreenRenderTests.swift");
    assert_eq!(counter.matches("import TallyKit\n").count(), 1, "{counter}");
}

/// With editions, each edition links GoogleSignIn, says how its users sign
/// in and holds Google's URL scheme in its own Info.plist; none is shared.
#[test]
fn each_edition_has_its_own_ways_to_sign_in() {
    let with = made("ios", "swiftui", "l10n,auth", "global,cn").unwrap();
    let written = paths(&with);
    for edition in ["global", "cn"] {
        let path = format!("Apps/Editions/{edition}/AppAuth.swift");
        assert!(written.contains(&path.as_str()), "{written:?}");
        assert!(file(&with, &path).contains("let appSignIn: [SignInMethod] = ["));
        let plist = file(&with, &format!("Apps/Editions/{edition}/Info.plist"));
        assert!(
            plist.contains("<key>GIDClientID</key>")
                && plist.contains(&format!("edition {edition}'s")),
            "{plist}"
        );
    }
    assert!(
        !written.contains(&"Apps/Shared/AppAuth.swift"),
        "{written:?}"
    );
    assert!(!written.contains(&"Apps/Shared/Info.plist"), "{written:?}");
    let project = file(&with, "project.yml");
    assert!(!project.contains("INFOPLIST_FILE: Apps/Shared/Info.plist"));
    for name in ["TallyGlobal", "TallyCn"] {
        let block = target(project, name);
        assert!(block.contains("- package: GoogleSignIn\n"), "{block}");
    }
}

/// Auth's words are the catalog's and its screens SwiftUI: without `l10n`
/// or with the native UI it is refused, each named at once, and it is the
/// whole app's, never one edition's.
#[test]
fn auth_without_l10n_with_the_native_ui_or_of_one_edition_is_refused() {
    let faults = made("ios", "native", "auth", "").unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadAuth, Refusal::BadAuth]);
    assert!(faults[0].fix.contains("--with l10n,auth"), "{faults:?}");
    assert!(faults[1].message.contains("native"), "{faults:?}");
    assert_eq!(
        codes(&made("ios", "swiftui", "l10n,auth@cn", "global,cn").unwrap_err()),
        [Refusal::BadEdition]
    );
}

/// `add auth` writes into an app made with `l10n` what `new --with
/// l10n,auth` would have, names what is left by hand, and records it; an
/// app without `l10n`, or native, is refused.
#[test]
fn add_auth_writes_what_new_writes_and_names_the_project_and_the_entries() {
    let plain = made("ios,macos", "swiftui", "l10n", "").unwrap();
    let none = |_: &str| false;
    let record = file(&plain, "agent-xcode.toml");
    let Added {
        files,
        kept,
        by_hand,
    } = add("auth", "", None, "Tally", Some(record), None, &none).unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", "swiftui", "l10n,auth", "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = AUTH.to_vec();
    expected.extend([
        "Apps/Shared/AppAuth.swift",
        "Apps/Shared/Info.plist",
        "Apps/Shared/PrivacyInfo.xcprivacy",
        "Tests/Render/iOS/AuthRenderTests.swift",
        "Tests/Render/macOS/AuthRenderTests.swift",
        "agent-xcode.toml",
    ]);
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in &files {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 3, "{by_hand:?}");
    assert!(by_hand[0].fix.contains("`signOut`"), "{by_hand:?}");
    assert!(by_hand[1].fix.contains("GoogleSignIn"), "{by_hand:?}");

    let bare = made("ios", "swiftui", "", "").unwrap();
    let faults = add(
        "auth",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadAuth]);
    let native = made("ios", "native", "l10n", "").unwrap();
    let faults = add(
        "auth",
        "",
        None,
        "Tally",
        Some(file(&native, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadAuth]);
}

/// The files `auth-cn` writes in the package and `Apps/Shared`, whichever
/// editions take it: its own render tests and an edition's files apart.
const CHINA: [&str; 5] = [
    "Packages/TallyKit/Sources/TallyKit/Auth/PhoneOTPProvider.swift",
    "Packages/TallyKit/Sources/TallyKit/Auth/WeChatLogin.swift",
    "Packages/TallyKit/Tests/TallyKitTests/AuthCnTests.swift",
    "Apps/Shared/PhoneForm.swift",
    "Apps/Shared/BindPhoneScreen.swift",
];

/// The block of project.yml's target `target`: from its line to the next
/// target's.
fn target<'a>(project: &'a str, target: &str) -> &'a str {
    let start = project
        .find(&format!("\n  {target}:\n"))
        .unwrap_or_else(|| panic!("no target {target}: {project}"));
    let rest = &project[start + 1..];
    let end = rest[2..].find("\n  T").map_or(rest.len(), |end| end + 3);
    &rest[..end]
}

/// `auth-cn@cn`: the package and the shared screens sign in with a phone
/// number and bind one, in every edition; only the cn edition's iOS app
/// links WeChat's SDK, holds WeChatProvider, WeChat's Info.plist keys and its
/// Universal Link, and requires a phone number; the global edition's sign-in
/// is as `auth` alone has it, with no WeChat and no phone required.
#[test]
fn with_auth_cn_of_one_edition_only_it_links_wechat_and_requires_a_phone() {
    let made = made(
        "ios,macos",
        "swiftui",
        "l10n,consent,auth,auth-cn@cn",
        "global,cn",
    )
    .unwrap();
    let written = paths(&made);
    for path in CHINA.iter().chain(&[
        "Apps/Editions/cn/WeChatProvider.swift",
        "Apps/Editions/cn/Tally.entitlements",
        "Tests/Render/iOS/AuthCnRenderTests.swift",
        "Tests/Render/macOS/AuthCnRenderTests.swift",
    ]) {
        assert!(written.contains(path), "{path}: {written:?}");
    }
    for file in &made {
        assert!(
            !file.contents.contains("{{") && !file.contents.contains("@app"),
            "{}",
            file.path
        );
    }
    assert!(
        !written.contains(&"Apps/Editions/global/WeChatProvider.swift")
            && !written.contains(&"Apps/Editions/global/Tally.entitlements")
            && !written.contains(&"Apps/Shared/WeChatProvider.swift"),
        "{written:?}"
    );
    let project = file(&made, "project.yml");
    assert_eq!(project.matches("product: WechatOpenSDK\n").count(), 1);
    assert!(target(project, "TallyCn").contains("product: WechatOpenSDK\n"));
    for (name, cn) in [
        ("TallyCn", true),
        ("TallyCnMac", true),
        ("TallyGlobal", false),
        ("TallyGlobalMac", false),
    ] {
        let block = target(project, name);
        assert_eq!(block.contains("WECHAT_APP_ID: "), cn, "{block}");
        let entitlements = if cn {
            "CODE_SIGN_ENTITLEMENTS: Apps/Editions/cn/Tally.entitlements\n"
        } else {
            "CODE_SIGN_ENTITLEMENTS: Apps/Shared/Tally.entitlements\n"
        };
        assert!(block.contains(entitlements), "{block}");
    }
    let cn = file(&made, "Apps/Editions/cn/Info.plist");
    assert!(
        cn.contains("<key>WeChatAppID</key>")
            && cn.contains("<string>$(WECHAT_APP_ID)</string>")
            && cn.contains("<string>weixinULAPI</string>"),
        "{cn}"
    );
    assert!(!file(&made, "Apps/Editions/global/Info.plist").contains("WeChat"));
    assert!(
        file(&made, "Apps/Editions/cn/Tally.entitlements")
            .contains("<string>applinks:$(WECHAT_LINK_HOST)</string>")
    );
    assert!(!file(&made, "Apps/Shared/Tally.entitlements").contains("applinks"));
    let auth = file(&made, "Apps/Editions/cn/AppAuth.swift");
    assert!(
        auth.contains("let appSignIn: [SignInMethod] = [.phone, .wechat, .apple]\n")
            && auth.contains("let appRequiresPhone = true\n")
            && auth.contains("= WeChatProvider.configured\n"),
        "{auth}"
    );
    let global = file(&made, "Apps/Editions/global/AppAuth.swift");
    assert!(
        global.contains("let appSignIn: [SignInMethod] = [.apple, .google, .anonymous]\n")
            && global.contains("let appRequiresPhone = false\n")
            && global.contains("@MainActor let appWeChat: (any WeChatLogin)? = nil\n")
            && global.contains("import TallyKit\n"),
        "{global}"
    );
    let client = file(
        &made,
        "Packages/TallyKit/Sources/TallyKit/Auth/AuthClient.swift",
    );
    assert!(
        client.contains("public func sendCode(to phone: String)")
            && client.contains("throw AuthFailure.phoneRequired"),
        "{client}"
    );
    let ios = file(&made, "Apps/iOS/TallyApp.swift");
    assert!(
        ios.contains("requiresPhone: appRequiresPhone,\n    )")
            && ios.contains("} else if account.state.needsPhone {\n                BindPhoneScreen(account: account)\n"),
        "{ios}"
    );
    let record = file(&made, "agent-xcode.toml");
    assert!(
        record.contains("\nwith = [\"l10n\", \"consent\", \"auth\", \"auth-cn@cn\"]\n")
            && record.contains("\nname = \"WechatOpenSDK\"\n"),
        "{record}"
    );
    let catalog = file(&made, "Apps/Shared/Localizable.xcstrings");
    assert!(
        catalog.contains("\n    \"phoneSendCode\" : {\n")
            && catalog.contains("\"value\" : \"Code senden\""),
        "{catalog}"
    );

    // Without it, auth writes no phone number and no WeChat.
    let plain = self::made("ios", "swiftui", "l10n,auth", "global,cn").unwrap();
    for file in &plain {
        assert!(
            !file.contents.contains("WeChat") && !file.contents.contains("phone"),
            "{}",
            file.path
        );
    }
}

/// An app of one edition takes `auth-cn` whole: WeChatProvider and its
/// Universal Link in `Apps/Shared`, and its one iOS app links the SDK.
#[test]
fn an_app_of_one_edition_takes_auth_cn_whole() {
    let made = made("ios", "swiftui", "l10n,auth,auth-cn", "").unwrap();
    let written = paths(&made);
    assert!(
        written.contains(&"Apps/Shared/WeChatProvider.swift"),
        "{written:?}"
    );
    assert!(
        file(&made, "Apps/Shared/Tally.entitlements")
            .contains("<string>applinks:$(WECHAT_LINK_HOST)</string>")
    );
    assert!(file(&made, "Apps/Shared/Info.plist").contains("<key>WeChatUniversalLink</key>"));
    assert!(file(&made, "Apps/Shared/AppAuth.swift").contains("let appRequiresPhone = true\n"));
    let project = file(&made, "project.yml");
    assert!(
        target(project, "Tally").contains("product: WechatOpenSDK\n")
            && project.contains("CODE_SIGN_ENTITLEMENTS: Apps/Shared/Tally.entitlements\n"),
        "{project}"
    );
}

/// `auth-cn` builds on `auth`: without it, for the app or an edition, it is
/// refused.
#[test]
fn auth_cn_without_auth_is_refused() {
    for (with, editions) in [("l10n,auth-cn", ""), ("l10n,auth-cn@cn", "global,cn")] {
        let faults = made("ios", "swiftui", with, editions).unwrap_err();
        assert_eq!(codes(&faults), [Refusal::BadAuth], "{with}");
        assert!(faults[0].fix.contains("auth,auth-cn"), "{faults:?}");
    }
}

/// `add auth-cn` writes into an app made with `auth` what `new --with
/// l10n,auth,auth-cn` would have, keeps what `auth` wrote and names it.
#[test]
fn add_auth_cn_writes_what_new_writes_and_names_what_auth_wrote() {
    let before = made("ios,macos", "swiftui", "l10n,auth", "").unwrap();
    let has = |path: &str| before.iter().any(|file| file.path == path);
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "auth-cn",
        "",
        None,
        "Tally",
        Some(file(&before, "agent-xcode.toml")),
        None,
        &has,
    )
    .unwrap();
    let after = made("ios,macos", "swiftui", "l10n,auth,auth-cn", "").unwrap();
    for one in &files {
        assert_eq!(one.contents, file(&after, &one.path), "{}", one.path);
    }
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = CHINA.to_vec();
    expected.extend([
        "Apps/Shared/WeChatProvider.swift",
        "Tests/Render/iOS/AuthCnRenderTests.swift",
        "Tests/Render/macOS/AuthCnRenderTests.swift",
        "agent-xcode.toml",
    ]);
    expected.sort_unstable();
    assert_eq!(added, expected);
    assert!(kept.is_empty(), "{kept:?}");
    assert_eq!(by_hand.len(), 4, "{by_hand:?}");
    assert!(by_hand[0].fix.contains("`signInWeChat`"), "{by_hand:?}");
    assert!(by_hand[1].fix.contains("WechatOpenSDK"), "{by_hand:?}");

    let bare = made("ios", "swiftui", "l10n", "").unwrap();
    let none = |_: &str| false;
    let faults = add(
        "auth-cn",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadAuth]);
}
