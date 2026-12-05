use agent_xcode_core::{Fault, New, Refusal};

use crate::{Added, File, Target, add, plan};

/// The files `--with support` writes whatever else the app chose, the
/// platforms' and the editions' apart.
const SUPPORT: [&str; 7] = [
    "Packages/TallyKit/Sources/TallyKit/Support/SupportServer.swift",
    "Packages/TallyKit/Sources/TallyKit/Support/FeedbackForm.swift",
    "Packages/TallyKit/Sources/TallyKit/Support/Inbox.swift",
    "Packages/TallyKit/Tests/TallyKitTests/SupportTests.swift",
    "Apps/Shared/FeedbackScreen.swift",
    "Apps/Shared/InboxScreen.swift",
    "Apps/Shared/SupportSection.swift",
];

/// Each key of the catalog the feedback form, the inbox and the account's
/// ways to them name.
const KEYS: [&str; 14] = [
    "feedbackAttachLog",
    "feedbackAttachScreenshot",
    "feedbackChooseScreenshot",
    "feedbackFailed",
    "feedbackMessage",
    "feedbackSend",
    "feedbackSent",
    "feedbackTitle",
    "inboxEmpty",
    "inboxTitle",
    "inboxUnread",
    "supportContact",
    "supportMessages",
    "supportWeChat",
];

/// What `new` makes of Tally on `platforms` with `with` and `editions`,
/// SwiftUI, in English and German.
fn made(platforms: &str, with: &str, editions: &str) -> Result<Vec<File>, Vec<Fault>> {
    let asked = New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from("swiftui"),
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

/// With support, the package holds the support's client on `AuthClient`,
/// the feedback form, the inbox and their host tests; every app target the
/// feedback and inbox screens, reached from the account; each entry keeps
/// the inbox while signed in; render tests draw both on each platform; and
/// the catalog holds their words. Without it, none of that.
#[test]
fn with_support_the_account_reaches_the_feedback_form_and_the_inbox() {
    let with = made("ios,macos", "l10n,auth,support", "").unwrap();
    let written = paths(&with);
    for path in SUPPORT.iter().chain(&[
        "Apps/Shared/AppSupport.swift",
        "Tests/Render/iOS/SupportRenderTests.swift",
        "Tests/Render/macOS/SupportRenderTests.swift",
    ]) {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let server = file(&with, SUPPORT[0]);
    assert!(
        server.contains("extension AuthClient: SupportServer")
            && ["support/feedback", "support/inbox", "support/read"]
                .iter()
                .all(|path| server.contains(&format!("\"{path}\""))),
        "{server}"
    );
    let account = file(&with, "Apps/Shared/AccountScreen.swift");
    assert!(
        account.contains("SupportSection(account: account, log: nil)"),
        "{account}"
    );
    for entry in ["Apps/iOS/TallyApp.swift", "Apps/macOS/TallyMacApp.swift"] {
        let entry = file(&with, entry);
        assert!(
            entry.contains("@State private var inbox = Inbox()")
                && entry.contains(".task { await inbox.start(for: account) }")
                && entry.contains(".environment(inbox)"),
            "{entry}"
        );
    }
    assert!(
        file(&with, "Apps/Shared/AppSupport.swift")
            .contains("let appWeChatService: URL? = nil")
    );
    let catalog = file(&with, "Apps/Shared/Localizable.xcstrings");
    for key in KEYS {
        assert!(
            catalog.contains(&format!("\n    \"{key}\" : {{\n")),
            "{key}"
        );
    }
    assert!(catalog.contains("\"value\" : \"Nachrichten\""));
    assert!(
        file(&with, "agent-xcode.toml").contains("\nwith = [\"l10n\", \"auth\", \"support\"]\n")
    );

    let without = made("ios,macos", "l10n,auth", "").unwrap();
    let written = paths(&without);
    assert!(
        !written.iter().any(|path| path.contains("Support")
            || path.contains("Feedback")
            || path.contains("Inbox")),
        "{written:?}"
    );
    assert!(!file(&without, "Apps/Shared/AccountScreen.swift").contains("SupportSection"));
    assert!(!file(&without, "Apps/iOS/TallyApp.swift").contains("Inbox"));
    let catalog = file(&without, "Apps/Shared/Localizable.xcstrings");
    assert!(!catalog.contains("\"inboxTitle\"") && !catalog.contains("\"feedbackSend\""));
}

/// With telemetry, the feedback form offers the redacted log the telemetry
/// keeps; without it, there is no log to attach.
#[test]
fn with_telemetry_the_feedback_form_offers_the_log() {
    let with = made("ios", "l10n,consent,auth,telemetry,support", "").unwrap();
    assert!(
        file(&with, "Apps/Shared/AccountScreen.swift")
            .contains("SupportSection(account: account, log: { LogBuffer.shared.lines })")
    );
}

/// With editions, each edition has its own way to reach support beside the
/// app's: its `AppSupport.swift`.
#[test]
fn each_edition_has_its_own_way_to_reach_support() {
    let with = made("ios", "l10n,auth,auth-cn@cn,support", "global,cn").unwrap();
    let written = paths(&with);
    for edition in ["global", "cn"] {
        let values = format!("Apps/Editions/{edition}/AppSupport.swift");
        assert!(written.contains(&values.as_str()), "{written:?}");
        assert!(
            file(&with, &values).contains("let appWeChatService: URL? = nil"),
            "{values}"
        );
    }
    assert!(!written.contains(&"Apps/Shared/AppSupport.swift"));
}

/// Support is the signed-in user's: without `auth` it is refused, and it
/// is the whole app's, never one edition's.
#[test]
fn support_without_auth_or_of_one_edition_is_refused() {
    let faults = made("ios", "l10n,support", "").unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadSupport]
    );
    assert!(
        faults[0].fix.contains("--with l10n,auth,support"),
        "{faults:?}"
    );
    let faults = made("ios", "l10n,auth,support@cn", "global,cn").unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadEdition]
    );
}

/// `add support` writes into an app made with `auth` what `new --with
/// l10n,auth,support` would have, names what is left by hand, and records
/// it; an app without `auth` is refused.
#[test]
fn add_support_writes_what_new_writes_and_names_the_account_and_the_entries() {
    let plain = made("ios,macos", "l10n,auth", "").unwrap();
    let none = |_: &str| false;
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "support",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", "l10n,auth,support", "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = SUPPORT.to_vec();
    expected.extend([
        "Apps/Shared/AppSupport.swift",
        "Tests/Render/iOS/SupportRenderTests.swift",
        "Tests/Render/macOS/SupportRenderTests.swift",
        "agent-xcode.toml",
    ]);
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in &files {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 2, "{by_hand:?}");
    assert!(
        by_hand[0].fix.contains("`inboxTitle`") && by_hand[1].fix.contains("SupportSection"),
        "{by_hand:?}"
    );

    let bare = made("ios", "l10n", "").unwrap();
    let faults = add(
        "support",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadSupport]
    );
}
