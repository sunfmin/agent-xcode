use agent_xcode_core::{Fault, New, Refusal};

use super::{HEADER, SDKS, declared};
use crate::{Added, File, Target, add, plan, regenerate};

/// The files `--with compliance` writes into an app of one edition on iOS
/// and macOS.
const COMPLIANCE: [&str; 10] = [
    "sdk-inventory.yaml",
    "Packages/TallyKit/Sources/TallyKit/Compliance/Compliance.swift",
    "Packages/TallyKit/Sources/TallyKit/Compliance/AIContentMark.swift",
    "Packages/TallyKit/Tests/TallyKitTests/ComplianceTests.swift",
    "Apps/Shared/AppCompliance.swift",
    "Apps/Shared/ComplianceScreen.swift",
    "Apps/Shared/AIContentLabel.swift",
    "Tests/Render/iOS/ComplianceRenderTests.swift",
    "Tests/Render/macOS/ComplianceRenderTests.swift",
    "Packages/TallyKit/Sources/TallyKit/Compliance/Declared.swift",
];

const DECLARED: &str = "Packages/TallyKit/Sources/TallyKit/Compliance/Declared.swift";

const WITH: &str = "l10n,consent,auth,telemetry,compliance";

/// What `new` makes of Tally on `platforms` with `with` and `editions`,
/// SwiftUI, in English and Simplified Chinese.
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
        languages: String::from("en,zh-Hans"),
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

/// With compliance, the app declares its SDKs, the package holds the
/// page's model, the image's labels and the declarations generated from
/// the two inventories, the privacy settings reach the page, render tests
/// draw it and a labelled result, and the catalog holds their words.
/// Without it, none of that.
#[test]
fn with_compliance_the_privacy_settings_reach_a_page_made_from_the_declarations() {
    let with = made("ios,macos", WITH, "").unwrap();
    let written = paths(&with);
    for path in &COMPLIANCE {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let declared = file(&with, DECLARED);
    assert!(declared.starts_with(HEADER), "{declared}");
    assert!(
        declared.contains("name: \"GoogleSignIn\", developer: \"Google LLC\", version: \"9.2.0\"")
            && declared.contains(
                "collects: [\"name\", \"email_address\", \"user_id\"], privacyPolicy: \"https://policies.google.com/privacy\", editions: []"
            )
            && declared.contains("name: \"usage\"")
            && declared.contains("purposes: [\"analytics\"], retentionDays: 365")
            && declared.contains("name: \"diagnostics\""),
        "{declared}"
    );
    assert!(!declared.contains("WechatOpenSDK"), "{declared}");
    let values = file(&with, "Apps/Shared/AppCompliance.swift");
    assert!(
        values.contains("let appCompliance: ComplianceInfo? = ComplianceInfo(\n    edition: nil,"),
        "{values}"
    );
    assert!(
        file(&with, "Apps/Shared/PrivacySettings.swift")
            .contains("ComplianceLink(compliance: appCompliance)")
    );
    assert!(
        file(&with, "Tests/Render/iOS/ConsentScreenRenderTests.swift")
            .contains("[\"privacy.compliance\"]")
    );
    let catalog = file(&with, "Apps/Shared/Localizable.xcstrings");
    for (key, word) in [
        ("aiGenerated", "AI 生成"),
        ("compliance", "合规信息"),
        ("complianceFiling", "APP 备案号：%@"),
        ("complianceSDKs", "第三方 SDK 清单"),
        ("complianceShared", "第三方共享清单"),
        ("done", "完成"),
    ] {
        assert!(
            catalog.contains(&format!("\n    \"{key}\" : {{\n")),
            "{key}"
        );
        assert!(
            catalog.contains(&format!("\"value\" : \"{word}\"")),
            "{word}"
        );
    }
    assert!(file(&with, "agent-xcode.toml").contains("\"compliance\"]\n"));

    let without = made("ios,macos", "l10n,consent,auth,telemetry", "").unwrap();
    let written = paths(&without);
    assert!(
        !written
            .iter()
            .any(|path| path.contains("Compliance") || path.contains("sdk-inventory")),
        "{written:?}"
    );
    assert!(!file(&without, "Apps/Shared/PrivacySettings.swift").contains("Compliance"));
    assert!(
        !file(&without, "Tests/Render/iOS/ConsentScreenRenderTests.swift").contains("compliance")
    );
    let catalog = file(&without, "Apps/Shared/Localizable.xcstrings");
    assert!(!catalog.contains("\"aiGenerated\"") && !catalog.contains("\"complianceSDKs\""));
}

/// One edition takes it alone, as China's must: that edition's
/// `AppCompliance.swift` shows the page, the other's shows none, and the
/// package and `Apps/Shared` are every edition's. WeChat's SDK, which only
/// an edition signing in with it links, is declared too.
#[test]
fn one_edition_takes_the_page_alone() {
    let with = made(
        "ios",
        "l10n,consent,auth,auth-cn@cn,telemetry,compliance@cn",
        "global,cn",
    )
    .unwrap();
    let written = paths(&with);
    assert!(!written.contains(&"Apps/Shared/AppCompliance.swift"));
    for path in COMPLIANCE
        .iter()
        .filter(|path| !path.contains("macOS") && **path != "Apps/Shared/AppCompliance.swift")
    {
        assert!(written.contains(path), "{path}: {written:?}");
    }
    let cn = file(&with, "Apps/Editions/cn/AppCompliance.swift");
    assert!(
        cn.contains("let appCompliance: ComplianceInfo? = ComplianceInfo(\n    edition: \"cn\",")
            && cn.contains("FiledModel(name:"),
        "{cn}"
    );
    let global = file(&with, "Apps/Editions/global/AppCompliance.swift");
    assert!(
        global.contains("let appCompliance: ComplianceInfo? = nil") && !global.contains("{{"),
        "{global}"
    );
    assert!(file(&with, DECLARED).contains("name: \"WechatOpenSDK\""));
    assert!(
        file(&with, "agent-xcode.toml").contains("\"auth-cn@cn\", \"compliance@cn\"]\n"),
        "{}",
        file(&with, "agent-xcode.toml")
    );
}

/// The page lists what the app collects from telemetry's data inventory:
/// without `telemetry` it is refused, by `new` and by `add`.
#[test]
fn compliance_without_telemetry_is_refused() {
    let faults = made("ios", "l10n,consent,compliance", "").unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadCompliance]);
    assert!(faults[0].fix.contains("telemetry"), "{faults:?}");
    let faults = made("ios", "l10n,consent,compliance@cn", "global,cn").unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadCompliance]);

    let bare = made("ios", "l10n,consent", "").unwrap();
    let faults = add(
        "compliance",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &|_: &str| false,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadCompliance]);
}

/// `add compliance` writes what `new` would have, but the declarations,
/// which `agent-xcode telemetry` then generates from the app's own data
/// inventory; and names the catalog's keys and the privacy settings.
#[test]
fn add_compliance_writes_what_new_writes_and_names_what_is_left() {
    let plain = made("ios,macos", "l10n,consent,auth,telemetry", "").unwrap();
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "compliance",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &|_: &str| false,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", WITH, "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = COMPLIANCE
        .iter()
        .copied()
        .filter(|path| *path != DECLARED)
        .collect();
    expected.push("agent-xcode.toml");
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in files.iter().filter(|one| one.path != "agent-xcode.toml") {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 3, "{by_hand:?}");
    assert!(
        by_hand[0].fix.contains("`complianceSDKs`")
            && by_hand[1].fix.contains("agent-xcode telemetry")
            && by_hand[2].fix.contains("ComplianceLink"),
        "{by_hand:?}"
    );

    // Its record then generates the declarations, as `new` did.
    let record = file(&files, "agent-xcode.toml");
    let generated = regenerate(
        "Tally",
        Some(record),
        Some(file(&plain, "tracking-plan.yaml")),
        Some(file(&plain, "data-inventory.yaml")),
        Some(file(&with, SDKS)),
    )
    .unwrap();
    assert_eq!(
        paths(&generated),
        [
            "Packages/TallyKit/Sources/TallyKit/Telemetry/TrackedEvents.swift",
            DECLARED
        ]
    );
    assert_eq!(generated[1].contents, file(&with, DECLARED));
}

/// The page is what the declarations hold: a changed SDK inventory or data
/// inventory generates changed declarations, and nothing else does.
#[test]
fn the_declarations_follow_the_two_inventories() {
    let with = made("ios", WITH, "").unwrap();
    let record = file(&with, "agent-xcode.toml");
    let (sdks, data) = (file(&with, SDKS), file(&with, "data-inventory.yaml"));
    let before = declared(record, Some(sdks), Some(data)).unwrap();
    assert_eq!(before.contents, file(&with, DECLARED));

    let grown = format!(
        "{sdks}  - name: Maps \"Pro\"\n    developer: Maps Inc.\n    version: 1.0\n    purpose: \"Where\\ta\\\\b\\r\\nmeal was.\"\n    collects: [coarse_location]\n    privacy_policy: https://maps.example/privacy\n"
    );
    let after = declared(record, Some(&grown), Some(data)).unwrap();
    assert!(
        after
            .contents
            .contains("name: \"Maps \\\"Pro\\\"\", developer: \"Maps Inc.\", version: \"1.0\"")
            && after
                .contents
                .contains(r#"purpose: "Where\ta\\b\r\nmeal was.""#)
            && after.contents.contains("collects: [\"coarse_location\"]"),
        "{}",
        after.contents
    );
    let kept = data.replace("retention_days: 90", "retention_days: 30");
    let after = declared(record, Some(sdks), Some(&kept)).unwrap();
    assert!(
        after.contents.contains("retentionDays: 30"),
        "{}",
        after.contents
    );
    assert!(!before.contents.contains("retentionDays: 30"));

    let none = declared(record, Some("sdks:\n"), Some(data)).unwrap();
    assert!(none.contents.contains("sdks: [],"), "{}", none.contents);
}

/// Each fault of the SDK inventory is named at once, by its place.
#[test]
fn a_broken_sdk_inventory_names_each_fault() {
    let with = made("ios", "l10n,consent,auth,telemetry,compliance", "").unwrap();
    let record = file(&with, "agent-xcode.toml");
    let broken = "sdks:\n  - name: Maps\n    developer: Maps Inc.\n    purpose: Shows maps.\n    collects: [location]\n    privacy_policy: http://maps.example\n    editions: [cn]\n    vendor: x\n  - name: Maps\n    developer: A\n    version: '1'\n    purpose: B\n    collects: []\n    privacy_policy: https://a.example\n    package: 3\n";
    let faults = declared(record, Some(broken), None).unwrap_err();
    assert_eq!(
        faults,
        [
            "sdk-inventory.yaml: sdks[0]: `vendor` is none of its keys, `name`, `developer`, `version`, `purpose`, `collects`, `privacy_policy`, `editions`, `package`",
            "sdk-inventory.yaml: sdks[0].privacy_policy: `http://maps.example` is no `https://` link",
            "sdk-inventory.yaml: sdks[0].version: the version the app links",
            &format!(
                "sdk-inventory.yaml: sdks[0].collects: `location` is none of App Store Connect's kinds of data: {}",
                crate::telemetry::keys_of(&crate::telemetry::CATEGORIES)
            ),
            "sdk-inventory.yaml: sdks[0].editions: `cn` is no edition of the app's agent-xcode.toml, which has none: leave out `editions`",
            "sdk-inventory.yaml: sdks[1].name: `Maps` names another SDK too",
            "sdk-inventory.yaml: sdks[1].package: the identity Package.resolved pins it by, the last part of its URL lowercased, such as `googlesignin-ios`",
        ]
    );
    let missing = declared(record, None, None).unwrap_err();
    assert!(
        missing[0].starts_with("sdk-inventory.yaml is missing"),
        "{missing:?}"
    );
    let faults = regenerate(
        "Tally",
        Some(record),
        Some(file(&with, "tracking-plan.yaml")),
        Some(file(&with, "data-inventory.yaml")),
        None,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadTrackingPlan]);
}

/// A value of blanks is no value: its fault names what the key holds. An
/// SDK only some editions link names them, each one of the app's, and the
/// declarations carry them.
#[test]
fn blanks_are_missing_and_named_editions_are_declared() {
    let with = made("ios", WITH, "global,cn").unwrap();
    let record = file(&with, "agent-xcode.toml");
    let sdk = |developer: &str| {
        format!(
            "sdks:\n  - name: Maps\n    developer: '{developer}'\n    version: '1'\n    purpose: Shows maps.\n    collects: []\n    privacy_policy: https://maps.example\n    editions: [cn]\n"
        )
    };
    let faults = declared(record, Some(&sdk("  ")), None).unwrap_err();
    assert_eq!(
        faults,
        [
            "sdk-inventory.yaml: sdks[0].developer: who makes it: the company the user's data goes to"
        ]
    );
    let made = declared(record, Some(&sdk("Maps Inc.")), None).unwrap();
    assert!(
        made.contents.contains("developer: \"Maps Inc.\"")
            && made.contents.contains("editions: [\"cn\"]"),
        "{}",
        made.contents
    );
}

/// An inventory of another shape is refused at its place, each key naming
/// what it holds.
#[test]
fn an_sdk_inventory_of_another_shape_is_refused_at_its_place() {
    let with = made("ios", WITH, "global,cn").unwrap();
    let record = file(&with, "agent-xcode.toml");
    let refused = |sdks: &str| declared(record, Some(sdks), None).unwrap_err();
    assert_eq!(
        refused("- Maps\n"),
        ["sdk-inventory.yaml: no mapping of `sdks`"]
    );
    assert_eq!(
        refused("sdks: none\n"),
        ["sdk-inventory.yaml: `sdks` is missing or no list of the third-party SDKs the app links"]
    );
    assert_eq!(
        refused(
            "sdks:\n  - Maps\n  - version: '1'\n    developer: Maps Inc.\n    collects: name\n    editions: cn\n"
        ),
        [
            "sdk-inventory.yaml: sdks[0]: no mapping of `name`, `developer`, `version`, `purpose`, `collects`, `privacy_policy`, `editions`, `package`",
            "sdk-inventory.yaml: sdks[1].name: the SDK's name, as its developer calls it",
            "sdk-inventory.yaml: sdks[1].privacy_policy: its privacy policy's `https://` link",
            "sdk-inventory.yaml: sdks[1].purpose: what the app uses it for, in a sentence",
            "sdk-inventory.yaml: sdks[1].collects: a list of the kinds of data it collects, `[]` for none, each as data-inventory.yaml's `category` names it",
            "sdk-inventory.yaml: sdks[1].editions: a list of the editions that link it, such as `[cn]`",
        ]
    );
}
