use agent_xcode_core::{Fault, New, Refusal};

use crate::{Added, File, Target, add, plan};

/// The files `--with push` writes into an app of one edition.
const PUSH: [&str; 4] = [
    "Packages/TallyKit/Sources/TallyKit/Push/PushServer.swift",
    "Packages/TallyKit/Sources/TallyKit/Push/PushNotifications.swift",
    "Packages/TallyKit/Tests/TallyKitTests/PushTests.swift",
    "Apps/Shared/PushDelegate.swift",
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
        languages: String::from("en,de"),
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

/// The entitlement's key, by the platform's build setting, and its value,
/// by the configuration's.
const ENTITLEMENT: &str =
    "\t<key>$(APS_ENTITLEMENT)</key>\n\t<string>$(APS_ENVIRONMENT)</string>\n";

/// With push, the package holds the notifications and the backend's push
/// commands on `AuthClient`, with their host tests; the app's delegate hands
/// it the token; each entry registers the device while signed in; the
/// account signs out through it; the entitlement's key is each platform's and
/// its environment each configuration's. Without it, none of that.
#[test]
fn with_push_the_device_registers_once_agreed_and_signs_out_unregistered() {
    let with = made("ios,macos", "l10n,consent,auth,push", "").unwrap();
    let written = paths(&with);
    for path in &PUSH {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let server = file(&with, PUSH[0]);
    assert!(
        server.contains("extension AuthClient: PushServer")
            && server.contains("\"push/register\"")
            && server.contains("\"push/unregister\""),
        "{server}"
    );
    assert!(
        file(&with, PUSH[1]).contains("consent.whenAllowed(.reporting)"),
        "registration goes through the consent's gate"
    );
    assert!(file(&with, "Apps/Shared/Tally.entitlements").contains(ENTITLEMENT));
    let project = file(&with, "project.yml");
    for setting in [
        "APS_ENTITLEMENT: aps-environment\n",
        "APS_ENTITLEMENT: com.apple.developer.aps-environment\n",
        "    Debug:\n      APS_ENVIRONMENT: development\n    Release:\n      APS_ENVIRONMENT: production\n",
    ] {
        assert!(project.contains(setting), "{setting}: {project}");
    }
    let ios = file(&with, "Apps/iOS/TallyApp.swift");
    assert!(
        ios.contains("@UIApplicationDelegateAdaptor(PushDelegate.self) private var delegate")
            && ios.contains(".task { delegate.push.start(for: account, consent: consent) }")
            && ios.contains(".environment(delegate.push)"),
        "{ios}"
    );
    let macos = file(&with, "Apps/macOS/TallyMacApp.swift");
    assert!(
        macos.contains("@NSApplicationDelegateAdaptor(PushDelegate.self) private var delegate")
            && macos.contains(".task { delegate.push.start(for: account, consent: consent) }")
            && macos.contains(".environment(delegate.push)"),
        "{macos}"
    );
    assert!(file(&with, "Apps/Shared/AccountScreen.swift").contains("await push.signOut(account)"));
    assert!(
        file(&with, "agent-xcode.toml")
            .contains("\nwith = [\"l10n\", \"consent\", \"auth\", \"push\"]\n")
    );

    let without = made("ios,macos", "l10n,consent,auth", "").unwrap();
    let written = paths(&without);
    assert!(
        !written.iter().any(|path| path.contains("Push")),
        "{written:?}"
    );
    for path in [
        "Apps/Shared/Tally.entitlements",
        "project.yml",
        "Apps/iOS/TallyApp.swift",
        "Apps/macOS/TallyMacApp.swift",
        "Apps/Shared/AccountScreen.swift",
    ] {
        let contents = file(&without, path);
        assert!(
            !contents.contains("APS_") && !contents.contains("push"),
            "{path}"
        );
    }
}

/// With support, an opened notification whose route is the inbox opens it,
/// and the sent feedback asks for the notifications its answer comes by;
/// without support, no route leads anywhere.
#[test]
fn with_support_a_notification_opens_the_inbox_and_feedback_asks() {
    let with = made("ios,macos", "l10n,consent,auth,support,push", "").unwrap();
    assert!(file(&with, PUSH[1]).contains("case \"inbox\": self = .inbox"));
    for entry in ["Apps/iOS/TallyApp.swift", "Apps/macOS/TallyMacApp.swift"] {
        assert!(
            file(&with, entry).contains("case .inbox: InboxScreen(inbox: inbox)"),
            "{entry}"
        );
    }
    assert!(
        file(&with, "Apps/Shared/FeedbackScreen.swift").contains(".task { await push?.ask() }")
    );

    let alone = made("ios", "l10n,consent,auth,push", "").unwrap();
    assert!(!file(&alone, PUSH[1]).contains("inbox"));
    assert!(!file(&alone, "Apps/iOS/TallyApp.swift").contains("InboxScreen"));
    let support = made("ios", "l10n,consent,auth,support", "").unwrap();
    assert!(!file(&support, "Apps/Shared/FeedbackScreen.swift").contains("push"));
}

/// With editions, each edition's own entitlements, WeChat's, have the
/// push notifications' entitlement too.
#[test]
fn each_edition_s_entitlements_have_push() {
    let with = made("ios", "l10n,consent,auth,auth-cn,push", "global,cn").unwrap();
    for edition in ["global", "cn"] {
        let path = format!("Apps/Editions/{edition}/Tally.entitlements");
        assert!(file(&with, &path).contains(ENTITLEMENT), "{path}");
    }
}

/// Push needs the consent's gate and the signed-in user: without either it
/// is refused, naming what it lacks, and it is the whole app's.
#[test]
fn push_without_consent_or_auth_or_of_one_edition_is_refused() {
    for (with, lacks) in [
        ("l10n,auth,push", "no `consent`"),
        ("l10n,consent,push", "no `auth`"),
        ("l10n,push", "no `consent` or `auth`"),
    ] {
        let faults = made("ios", with, "").unwrap_err();
        assert_eq!(
            faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
            [Refusal::BadPush],
            "{with}"
        );
        assert!(
            faults[0].message.contains(lacks)
                && faults[0].fix.contains("--with l10n,consent,auth,push"),
            "{faults:?}"
        );
    }
    let faults = made("ios", "l10n,consent,auth,push@cn", "global,cn").unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadEdition]
    );
}

/// `add push` writes into an app made with `consent` and `auth` what `new
/// --with l10n,consent,auth,push` would have, names what is left by hand,
/// and records it; an app without `auth` is refused.
#[test]
fn add_push_writes_what_new_writes_and_names_the_entitlements_and_the_entries() {
    let plain = made("ios,macos", "l10n,consent,auth", "").unwrap();
    let none = |_: &str| false;
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "push",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", "l10n,consent,auth,push", "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = PUSH.to_vec();
    expected.push("agent-xcode.toml");
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in &files {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 2, "{by_hand:?}");
    assert!(
        by_hand[0].fix.contains("APS_ENTITLEMENT") && by_hand[1].fix.contains("push.signOut"),
        "{by_hand:?}"
    );

    let consent = made("ios", "l10n,consent", "").unwrap();
    let faults = add(
        "push",
        "",
        None,
        "Tally",
        Some(file(&consent, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadPush]
    );
}
