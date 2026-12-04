use agent_xcode_core::{New, Refusal};

use super::{Added, File, MARK, Target, VERSION, add, hash, headed, plan, sections};

/// A request for `name` on `platforms` with `ui`, the rest as `new`'s defaults.
fn new(name: &str, platforms: &str, ui: &str) -> New {
    New {
        name: String::from(name),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from(ui),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::new(),
        languages: String::new(),
        dry_run: false,
    }
}

fn made(platforms: &str, ui: &str) -> Vec<File> {
    plan(
        &new("Tally", platforms, ui),
        "Tally",
        Target::Missing,
        "abc123",
    )
    .unwrap()
}

fn file<'a>(files: &'a [File], path: &str) -> &'a str {
    &files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("no {path}"))
        .contents
}

#[test]
fn every_fault_is_named_at_once() {
    let mut asked = new("9lives", "ios,android", "flutter");
    asked.min_ios = String::from("17.0");
    asked.min_macos = String::from("fifteen");
    asked.bundle_id_prefix = String::from("example");
    let faults = plan(&asked, "here", Target::NotEmpty, "abc123").unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(
        codes,
        [
            Refusal::BadName,
            Refusal::UnknownPlatform,
            Refusal::UnknownUi,
            Refusal::BadVersion,
            Refusal::BadVersion,
            Refusal::BadBundleIdPrefix,
            Refusal::NotEmpty
        ]
    );
    assert!(faults.iter().all(|fault| !fault.fix.is_empty()));
}

#[test]
fn a_name_is_refused_when_it_is_no_swift_type_or_shadows_an_import() {
    for name in [
        "",
        "tally-app",
        "Tally App",
        "1Tally",
        "SwiftUI",
        &"A".repeat(41),
    ] {
        let faults = plan(&new(name, "ios", "swiftui"), "x", Target::Missing, "c").unwrap_err();
        assert_eq!(faults.len(), 1, "{name}");
        assert_eq!(faults[0].code, Refusal::BadName, "{name}");
    }
    for name in ["Tally", "notes2", &"A".repeat(40)] {
        assert!(
            plan(&new(name, "ios", "swiftui"), "x", Target::Empty, "c").is_ok(),
            "{name}"
        );
    }
}

#[test]
fn no_platform_and_a_file_as_the_target_are_refused() {
    let faults = plan(&new("Tally", "", "native"), "x", Target::File, "c").unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::UnknownPlatform, Refusal::NotADirectory]);
}

#[test]
fn a_version_is_written_with_its_minor() {
    let mut asked = new("Tally", "ios,macos", "swiftui");
    asked.min_ios = String::from("26");
    asked.min_macos = String::from("15.4");
    let files = plan(&asked, "x", Target::Missing, "c").unwrap();
    let project = file(&files, "project.yml");
    assert!(
        project.contains("    iOS: \"26.0\"\n    macOS: \"15.4\"\n"),
        "{project}"
    );
    let package = file(&files, "Packages/TallyKit/Package.swift");
    assert!(
        package.contains("[.iOS(\"26.0\"), .macOS(\"15.4\")]"),
        "{package}"
    );
}

/// ADR 0001: the iPad is a device family of the iOS target, never a target of
/// its own; each platform is one app target and its render tests.
#[test]
fn ios_and_macos_make_one_app_target_each_and_the_ipad_none() {
    let files = made("ios,macos", "swiftui");
    let project = file(&files, "project.yml");
    let targets: Vec<&str> = project
        .split("\ntargets:\n")
        .nth(1)
        .unwrap()
        .split("\nschemes:\n")
        .next()
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("  ")?.strip_suffix(':'))
        .filter(|name| !name.starts_with(' '))
        .collect();
    assert_eq!(
        targets,
        [
            "Tally",
            "TallyRenderTests",
            "TallyMac",
            "TallyMacRenderTests"
        ]
    );
    assert!(
        project.contains("TARGETED_DEVICE_FAMILY: \"1,2\""),
        "{project}"
    );
}

#[test]
fn each_choice_writes_its_own_files_and_every_placeholder_is_filled() {
    for (platforms, ui, app, not) in [
        (
            "ios",
            "swiftui",
            "Apps/iOS/CounterScreen.swift",
            "Apps/macOS/CounterScreen.swift",
        ),
        (
            "ios",
            "native",
            "Apps/iOS/CounterViewController.swift",
            "Apps/iOS/CounterScreen.swift",
        ),
        (
            "macos",
            "swiftui",
            "Apps/macOS/TallyMacApp.swift",
            "Apps/iOS/TallyApp.swift",
        ),
        (
            "macos",
            "native",
            "Apps/macOS/AppDelegate.swift",
            "Apps/iOS/AppDelegate.swift",
        ),
        (
            "ios,macos",
            "native",
            "Apps/macOS/CounterViewController.swift",
            "Apps/iOS/CounterScreen.swift",
        ),
    ] {
        let files = made(platforms, ui);
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert!(
            paths.contains(&app) && !paths.contains(&not),
            "{platforms} {ui}: {paths:?}"
        );
        for file in &files {
            assert!(
                !file.contents.contains("{{"),
                "{platforms} {ui}: {} keeps a placeholder",
                file.path
            );
            assert!(!file.path.contains("{{"), "{}", file.path);
        }
        let mut sorted = paths.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), paths.len(), "a path written twice: {paths:?}");
    }
}

#[test]
fn the_runtime_is_pinned_to_the_commit() {
    let project = file(&made("ios", "swiftui"), "project.yml").to_owned();
    assert!(
        project.contains("    url: https://github.com/sunfmin/agent-xcode\n    revision: abc123\n"),
        "{project}"
    );
}

#[test]
fn the_skeleton_s_own_files_are_headed_and_the_gate_runs() {
    let files = made("ios,macos", "swiftui");
    let gate = files.iter().find(|file| file.path == "gate.sh").unwrap();
    assert!(gate.executable);
    assert!(
        gate.contents
            .starts_with(&format!("#!/usr/bin/env bash\n# {MARK}{VERSION}, ")),
        "{}",
        gate.contents
    );
    assert!(
        file(&files, "Tests/Render/Layout/Layout.swift")
            .starts_with(&format!("// {MARK}{VERSION}, "))
    );
    assert!(
        !file(&files, "project.yml").contains(MARK),
        "a seed is the app's own"
    );
    for scheme in ["-scheme TallyMac ", "-scheme Tally "] {
        assert!(gate.contents.contains(scheme), "{scheme}");
    }
    let ios = made("ios", "native");
    assert!(!file(&ios, "gate.sh").contains("-scheme TallyMac"));
}

#[test]
fn a_header_records_the_hash_of_the_rest() {
    assert_eq!(hash(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(hash("foobar"), 0x8594_4171_f739_67e8);
    assert_eq!(
        headed("a.swift", "x\n"),
        format!("// {MARK}{VERSION}, {:016x}\nx\n", hash("x\n"))
    );
    assert_eq!(
        headed("a.sh", "#!/bin/sh\nx\n"),
        format!(
            "#!/bin/sh\n# {MARK}{VERSION}, {:016x}\nx\n",
            hash("#!/bin/sh\nx\n")
        )
    );
}

#[test]
fn a_section_is_kept_while_its_choice_and_every_enclosing_one_are() {
    let template = "a\n{{#ios}}\nios\n{{#native}}\nios native\n{{/native}}\n{{/ios}}\n{{#macos}}\nmacos\n{{/macos}}\nz\n";
    assert_eq!(sections(template, &|name| name == "ios"), "a\nios\nz\n");
    assert_eq!(sections(template, &|name| name != "ios"), "a\nmacos\nz\n");
    assert_eq!(
        sections(template, &|_| true),
        "a\nios\nios native\nmacos\nz\n"
    );
}

#[test]
fn a_bundle_id_prefix_is_refused_when_any_part_is_not_a_name() {
    for prefix in [
        "com.9example",
        "com.ex_ample",
        "com.",
        ".com",
        "com..example",
    ] {
        let mut asked = new("Tally", "ios", "swiftui");
        asked.bundle_id_prefix = String::from(prefix);
        let faults = plan(&asked, "x", Target::Missing, "c").unwrap_err();
        let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
        assert_eq!(codes, [Refusal::BadBundleIdPrefix], "{prefix}");
    }
    let mut asked = new("Tally", "ios", "swiftui");
    asked.bundle_id_prefix = String::from("com.example-co.app9");
    assert!(plan(&asked, "x", Target::Missing, "c").is_ok());
}

#[test]
fn the_decision_names_the_native_framework_of_each_platform_chosen() {
    for (platforms, words) in [
        ("ios", "the native (UIKit) UI"),
        ("macos", "the native (AppKit) UI"),
        ("ios,macos", "the native (UIKit and AppKit) UI"),
    ] {
        let files = made(platforms, "native");
        let adr = file(&files, "docs/adr/0001-built-by-agent-xcode-rules.md");
        assert!(adr.contains(words), "{platforms}: {adr}");
    }
}

/// The files `--with store` writes and nothing else does: the store module and
/// its tests, in the package.
const STORE: [&str; 4] = [
    "Packages/TallyKit/Sources/TallyKit/Store/Store.swift",
    "Packages/TallyKit/Sources/TallyKit/Store/StoreSchemaV1.swift",
    "Packages/TallyKit/Sources/TallyKit/Store/StoreMigrationPlan.swift",
    "Packages/TallyKit/Tests/TallyKitTests/StoreTests.swift",
];

fn made_with(with: &str) -> Vec<File> {
    let mut asked = new("Tally", "ios,macos", "swiftui");
    asked.with = String::from(with);
    plan(&asked, "Tally", Target::Missing, "abc123").unwrap()
}

/// The store is SwiftData, versioned from its first release: a
/// `VersionedSchema` v1 and a migration plan with no stage, opened in memory
/// and from a file by the same function, and tested both ways.
#[test]
fn with_store_writes_a_versioned_store_and_its_tests() {
    let without: Vec<String> = made("ios,macos", "swiftui")
        .into_iter()
        .map(|file| file.path)
        .collect();
    let with = made_with("store");
    for path in STORE {
        assert!(!without.iter().any(|written| written == path), "{path}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let schema = file(&with, STORE[1]);
    assert!(
        schema.contains("enum StoreSchemaV1: VersionedSchema")
            && schema.contains("Schema.Version(1, 0, 0)"),
        "{schema}"
    );
    let migration = file(&with, STORE[2]);
    assert!(
        migration.contains("[StoreSchemaV1.self]") && migration.contains("[MigrationStage] { [] }"),
        "{migration}"
    );
    let store = file(&with, STORE[0]);
    assert!(store.contains("case .memory:") && store.contains("case .file(let url):"));
    let tests = file(&with, STORE[3]);
    assert!(tests.contains("@testable import TallyKit"), "{tests}");
    assert!(tests.contains("Store.open(.memory)") && tests.contains("Store.open(.file(url))"));
    let record = file(&with, "agent-xcode.toml");
    assert!(record.contains("\nwith = [\"store\"]\n"), "{record}");
    let plain = made("ios", "swiftui");
    assert!(file(&plain, "agent-xcode.toml").contains("\nwith = []\n"));
}

#[test]
fn an_unknown_capability_is_refused_with_the_others() {
    let mut asked = new("Tally", "ios", "swiftui");
    asked.with = String::from("store,cloud");
    let faults = plan(&asked, "x", Target::Missing, "c").unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::UnknownCapability]);
    assert!(
        faults[0].message.contains("`cloud`"),
        "{}",
        faults[0].message
    );
}

/// `add store` writes into an app `new` made what `new --with store` would
/// have, and records it; run again, it writes nothing more.
#[test]
fn add_store_writes_what_new_with_store_writes() {
    let plain = made("ios,macos", "swiftui");
    let record = file(&plain, "agent-xcode.toml");
    let none = |_: &str| false;
    let Added { files, kept, .. } = add("store", "", "Tally", Some(record), &none).unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made_with("store");
    let mut paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    paths.sort_unstable();
    let mut expected: Vec<&str> = STORE.to_vec();
    expected.push("agent-xcode.toml");
    expected.sort_unstable();
    assert_eq!(paths, expected);
    for added in &files {
        assert_eq!(added.contents, file(&with, &added.path), "{}", added.path);
    }
    let recorded = file(&with, "agent-xcode.toml");
    let all = |path: &str| STORE.contains(&path);
    let again = add("store", "", "Tally", Some(recorded), &all).unwrap();
    assert_eq!(again, Added::default());
}

/// A file the app already has is never written: when the record does not
/// list the capability yet, each is named, to be compared by hand.
#[test]
fn add_leaves_a_file_the_app_has_and_names_it() {
    let record = file(&made("ios", "swiftui"), "agent-xcode.toml").to_owned();
    let tests = |path: &str| path == STORE[3];
    let Added { files, kept, .. } = add("store", "", "Tally", Some(&record), &tests).unwrap();
    assert_eq!(kept, [STORE[3]]);
    assert!(files.iter().all(|file| file.path != STORE[3]));
}

#[test]
fn add_refuses_a_directory_with_no_app_and_an_unknown_capability() {
    let none = |_: &str| false;
    let faults = add("cloud", "", "here", None, &none).unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::UnknownCapability, Refusal::NotAnApp]);
    let faults = add("store", "", "here", Some("ui = \"swiftui\"\n"), &none).unwrap_err();
    assert_eq!(faults[0].code, Refusal::NotAnApp);
}

/// An app made before `with` was recorded gets the line.
#[test]
fn add_records_the_capability_in_a_record_without_with() {
    let record = "name = \"Tally\"\nui = \"swiftui\"\nskeleton = 1\n";
    let none = |_: &str| false;
    let Added { files, .. } = add("store", "", "Tally", Some(record), &none).unwrap();
    let written = file(&files, "agent-xcode.toml");
    assert_eq!(
        written,
        "name = \"Tally\"\nui = \"swiftui\"\nwith = [\"store\"]\nskeleton = 1\n"
    );
}

#[test]
fn an_inverted_section_is_kept_while_its_choice_is_not() {
    let template = "a\n{{#l10n}}\nkey\n{{/l10n}}\n{{^l10n}}\nliteral\n{{/l10n}}\nz\n";
    assert_eq!(sections(template, &|name| name == "l10n"), "a\nkey\nz\n");
    assert_eq!(sections(template, &|_| false), "a\nliteral\nz\n");
}

/// The files `--with l10n` writes and nothing else does.
const L10N: [&str; 3] = [
    "Apps/Shared/Localizable.xcstrings",
    "Packages/TallyKit/Tests/TallyKitTests/LocalizationTests.swift",
    "Tests/Render/Layout/Languages.swift",
];

fn localized(platforms: &str, ui: &str, languages: &str) -> Vec<File> {
    let mut asked = new("Tally", platforms, ui);
    asked.with = String::from("l10n");
    asked.languages = String::from(languages);
    plan(&asked, "Tally", Target::Missing, "abc123").unwrap()
}

/// The catalog's keys, and for each the languages it is translated into.
fn catalog(files: &[File]) -> (String, Vec<(String, Vec<String>)>) {
    let catalog: serde_json::Value = serde_json::from_str(file(files, L10N[0])).unwrap();
    let keys = catalog["strings"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(key, entry)| {
            assert_eq!(entry["extractionState"], "manual", "{key}");
            let languages = entry["localizations"]
                .as_object()
                .unwrap()
                .iter()
                .filter(|(_, unit)| {
                    unit["stringUnit"]["state"] == "translated"
                        && unit["stringUnit"]["value"]
                            .as_str()
                            .is_some_and(|value| !value.is_empty())
                })
                .map(|(language, _)| language.clone())
                .collect();
            (key.clone(), languages)
        })
        .collect();
    (catalog["sourceLanguage"].as_str().unwrap().to_owned(), keys)
}

/// Every key of the seeded catalog is translated into every language chosen,
/// and holds the words of the screens chosen, no more.
#[test]
fn with_l10n_seeds_a_catalog_translated_into_each_language() {
    let (source, keys) = catalog(&localized("ios", "swiftui", "de,en,zh-Hans"));
    assert_eq!(source, "de");
    let names: Vec<&str> = keys.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(names, ["addOne", "count", "removeOne"]);
    for (key, languages) in &keys {
        assert_eq!(languages, &["de", "en", "zh-Hans"], "{key}");
    }
    let mac = localized("macos", "native", "");
    let (source, keys) = catalog(&mac);
    assert_eq!(source, "en");
    assert_eq!(keys.len(), 6, "{keys:?}");
    assert!(file(&mac, L10N[0]).contains("\"value\" : \"Tally\""));
    for (code, words) in super::l10n::LANGUAGES {
        for word in words {
            assert!(
                !word.contains(['"', '\\']) && !word.is_empty(),
                "{code}: {word}"
            );
        }
    }
}

/// With l10n, each app target builds the shared catalog and Xcode generates a
/// symbol for each key; the views name their words by those symbols, never a
/// literal. Without it, none of that.
#[test]
fn with_l10n_the_targets_build_the_catalog_and_the_views_name_its_keys() {
    let plain: Vec<String> = made("ios,macos", "swiftui")
        .into_iter()
        .map(|file| file.path)
        .collect();
    for path in L10N {
        assert!(!plain.iter().any(|written| written == path), "{path}");
    }
    for ui in ["swiftui", "native"] {
        let files = localized("ios,macos", ui, "en,de");
        for path in L10N {
            file(&files, path);
        }
        let project = file(&files, "project.yml");
        assert_eq!(
            project.matches("      - Apps/Shared\n").count(),
            2,
            "{project}"
        );
        assert!(
            project.contains("STRING_CATALOG_GENERATE_SYMBOLS: YES")
                && project.contains("developmentLanguage: en")
        );
        for app in files
            .iter()
            .filter(|file| file.path.starts_with("Apps/") && file.path.ends_with(".swift"))
        {
            for literal in [
                "\"Add one\"",
                "\"Add One\"",
                "\"Remove one\"",
                "\"Count\"",
                "\"Count: ",
            ] {
                assert!(
                    !app.contents.contains(literal),
                    "{ui}: {} writes {literal}",
                    app.path
                );
            }
        }
        let screens: String = files
            .iter()
            .filter(|file| file.path.starts_with("Apps/"))
            .map(|file| file.contents.as_str())
            .collect();
        assert!(
            screens.contains(".addOne") && screens.contains(".count("),
            "{ui}"
        );
    }
    let project = file(&made("ios,macos", "swiftui"), "project.yml").to_owned();
    assert!(
        !project.contains("Apps/Shared") && !project.contains("STRING_CATALOG"),
        "{project}"
    );
}

#[test]
fn a_language_there_is_no_words_for_twice_or_without_l10n_is_refused() {
    let mut asked = new("Tally", "ios", "swiftui");
    asked.with = String::from("l10n");
    asked.languages = String::from("en,xx,en");
    let faults = plan(&asked, "x", Target::Missing, "c").unwrap_err();
    let messages: Vec<&str> = faults.iter().map(|fault| fault.message.as_str()).collect();
    assert!(
        faults
            .iter()
            .all(|fault| fault.code == Refusal::BadLanguages),
        "{messages:?}"
    );
    assert!(
        messages[0].contains("`xx`") && messages[1].contains("twice"),
        "{messages:?}"
    );
    assert!(faults[0].fix.contains("`en`, `de`, "), "{}", faults[0].fix);
    asked.with = String::new();
    asked.languages = String::from("en");
    let faults = plan(&asked, "x", Target::Missing, "c").unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadLanguages);
}

/// `add l10n` writes what `new --with l10n` would have, the catalog's keys
/// from the platforms and UI the app recorded, and names what it leaves to be
/// done by hand.
#[test]
fn add_l10n_writes_what_new_with_l10n_writes_and_names_what_is_left() {
    let plain = made("ios,macos", "native");
    let none = |_: &str| false;
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "l10n",
        "en,ja",
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        &none,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = localized("ios,macos", "native", "en,ja");
    let mut paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    paths.sort_unstable();
    let mut expected: Vec<&str> = L10N.to_vec();
    expected.push("agent-xcode.toml");
    expected.sort_unstable();
    assert_eq!(paths, expected);
    for added in &files {
        assert_eq!(added.contents, file(&with, &added.path), "{}", added.path);
    }
    assert_eq!(by_hand.len(), 2, "{by_hand:?}");
    assert!(by_hand[0].fix.contains("Apps/Shared"), "{by_hand:?}");
    let faults = add(
        "store",
        "en",
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        &none,
    )
    .unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadLanguages);
}
