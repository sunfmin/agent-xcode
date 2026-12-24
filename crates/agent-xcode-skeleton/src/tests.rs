use agent_xcode_core::{Fault, New, Refusal, TELLS};

use super::{
    Added, Document, File, Header, MARK, Place, Pulled, Target, VERSION, add, header_of, plan,
    pull, recorded_source, root_needs, unparsable,
};
use crate::template::{hash, headed, sections};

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
        editions: String::new(),
        languages: String::new(),
        openapi: String::new(),
        in_repo: false,
        dry_run: false,
    }
}

fn made(platforms: &str, ui: &str) -> Vec<File> {
    plan(
        &new("Tally", platforms, ui),
        "Tally",
        Target::Missing,
        "abc123",
        None,
        None,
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
    let faults = plan(&asked, "here", Target::NotEmpty, "abc123", None, None).unwrap_err();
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
        let faults = plan(
            &new(name, "ios", "swiftui"),
            "x",
            Target::Missing,
            "c",
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(faults.len(), 1, "{name}");
        assert_eq!(faults[0].code, Refusal::BadName, "{name}");
    }
    for name in ["Tally", "notes2", &"A".repeat(40)] {
        assert!(
            plan(
                &new(name, "ios", "swiftui"),
                "x",
                Target::Empty,
                "c",
                None,
                None
            )
            .is_ok(),
            "{name}"
        );
    }
}

#[test]
fn no_platform_and_a_file_as_the_target_are_refused() {
    let faults = plan(
        &new("Tally", "", "native"),
        "x",
        Target::File,
        "c",
        None,
        None,
    )
    .unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::UnknownPlatform, Refusal::NotADirectory]);
}

#[test]
fn a_version_is_written_with_its_minor() {
    let mut asked = new("Tally", "ios,macos", "swiftui");
    asked.min_ios = String::from("26");
    asked.min_macos = String::from("15.4");
    let files = plan(&asked, "x", Target::Missing, "c", None, None).unwrap();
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

/// A new app pins the runtime to the commit, and its nightly tasks end with
/// lightbox's, the gaps in its pictures and flows (`lightbox next --help`).
#[test]
fn the_runtime_is_pinned_to_the_commit_and_the_nightly_tasks_end_with_lightbox_s() {
    let files = made("ios", "swiftui");
    let project = file(&files, "project.yml");
    assert!(
        project.contains("    url: https://github.com/sunfmin/agent-xcode\n    revision: abc123\n"),
        "{project}"
    );
    let declared = file(&files, "factorium.toml");
    let tasks = declared
        .lines()
        .find(|line| line.starts_with("tasks = "))
        .unwrap();
    assert!(tasks.contains(" && lightbox --version && "), "{tasks}");
    assert!(tasks.ends_with(" && lightbox next --all\""), "{tasks}");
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
    for (path, header) in [("gate.sh", 2), ("Tests/Render/Layout/Layout.swift", 1)] {
        let line = file(&files, path)
            .lines()
            .nth(header - 1)
            .unwrap()
            .to_owned();
        assert!(line.ends_with(&format!(": {TELLS}")), "{line}");
        assert_eq!(
            header_of(file(&files, path)),
            Some(Header {
                line: header,
                skeleton: VERSION,
                holds: true
            })
        );
    }
    for File { path, contents, .. } in made_with("l10n,consent,telemetry,compliance") {
        let generated = path.ends_with("TrackedEvents.swift") || path.ends_with("Declared.swift");
        assert_eq!(
            contents.contains("do not edit") || contents.contains("generated by agent-xcode"),
            generated,
            "{path}"
        );
    }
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
        format!("// {MARK}{VERSION}, {:016x}: {TELLS}\nx\n", hash("x\n"))
    );
    assert_eq!(
        headed("a.sh", "#!/bin/sh\nx\n"),
        format!(
            "#!/bin/sh\n# {MARK}{VERSION}, {:016x}: {TELLS}\nx\n",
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
        let faults = plan(&asked, "x", Target::Missing, "c", None, None).unwrap_err();
        let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
        assert_eq!(codes, [Refusal::BadBundleIdPrefix], "{prefix}");
    }
    let mut asked = new("Tally", "ios", "swiftui");
    asked.bundle_id_prefix = String::from("com.example-co.app9");
    assert!(plan(&asked, "x", Target::Missing, "c", None, None).is_ok());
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
    plan(&asked, "Tally", Target::Missing, "abc123", None, None).unwrap()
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
    let faults = plan(&asked, "x", Target::Missing, "c", None, None).unwrap_err();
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
    let Added { files, kept, .. } =
        add("store", "", None, "Tally", Some(record), None, &none).unwrap();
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
    let again = add("store", "", None, "Tally", Some(recorded), None, &all).unwrap();
    assert_eq!(again, Added::default());
}

/// A file the app already has is never written: when the record does not
/// list the capability yet, each is named, to be compared by hand.
#[test]
fn add_leaves_a_file_the_app_has_and_names_it() {
    let record = file(&made("ios", "swiftui"), "agent-xcode.toml").to_owned();
    let tests = |path: &str| path == STORE[3];
    let Added { files, kept, .. } =
        add("store", "", None, "Tally", Some(&record), None, &tests).unwrap();
    assert_eq!(kept, [STORE[3]]);
    assert!(files.iter().all(|file| file.path != STORE[3]));
}

#[test]
fn add_refuses_a_directory_with_no_app_and_an_unknown_capability() {
    let none = |_: &str| false;
    let faults = add("cloud", "", None, "here", None, None, &none).unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::UnknownCapability, Refusal::NotAnApp]);
    let faults = add(
        "store",
        "",
        None,
        "here",
        Some("ui = \"swiftui\"\n"),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(faults[0].code, Refusal::NotAnApp);
    let record = Some("name = \"Tally\"\n");
    let faults = add("", "", None, "here", record, None, &none).unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::UnknownCapability]);
}

/// An app made before `with` was recorded gets the line.
#[test]
fn add_records_the_capability_in_a_record_without_with() {
    let record = "name = \"Tally\"\nui = \"swiftui\"\nskeleton = 1\n";
    let none = |_: &str| false;
    let Added { files, .. } = add("store", "", None, "Tally", Some(record), None, &none).unwrap();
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
    plan(&asked, "Tally", Target::Missing, "abc123", None, None).unwrap()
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
    let faults = plan(&asked, "x", Target::Missing, "c", None, None).unwrap_err();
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
    let faults = plan(&asked, "x", Target::Missing, "c", None, None).unwrap_err();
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
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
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
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadLanguages);
}

/// A backend's document, as the effect crate reads one.
fn document(source: &str, contents: &str) -> Document {
    Document {
        source: String::from(source),
        version: String::from("0.1.0"),
        contents: String::from(contents),
    }
}

const API: [&str; 3] = [
    "Packages/TallyKit/Sources/TallyKit/openapi.json",
    "Packages/TallyKit/Sources/TallyKit/openapi-generator-config.yaml",
    "Packages/TallyKit/Sources/TallyKit/Backend.swift",
];

fn with_api(contents: &str) -> Vec<File> {
    let mut asked = new("Tally", "ios,macos", "swiftui");
    asked.with = String::from("api");
    let given = document("https://api.example/openapi.json", contents);
    plan(
        &asked,
        "Tally",
        Target::Missing,
        "abc123",
        Some(Ok(given)),
        None,
    )
    .unwrap()
}

/// `--with api` keeps the document as fetched where the generator's plugin
/// reads it, the package generating its client on the runtime's transport at
/// the pinned commit, and the record saying where the document came from.
#[test]
fn with_api_keeps_the_document_and_generates_the_client_from_it() {
    let contents = "{\"openapi\":\"3.1.0\",\"paths\":{}}\n{{#ios}}\n";
    let with = with_api(contents);
    assert_eq!(file(&with, API[0]), contents);
    assert!(file(&with, API[1]).contains("  - client\n"));
    assert!(
        file(&with, API[2])
            .contains("Client(serverURL: server, transport: Transport(token: token))")
    );
    let package = file(&with, "Packages/TallyKit/Package.swift");
    assert!(
        package.contains(
            ".package(url: \"https://github.com/sunfmin/agent-xcode\", revision: \"abc123\")"
        ) && package
            .contains(".plugin(name: \"OpenAPIGenerator\", package: \"swift-openapi-generator\")")
            && package.contains(".product(name: \"AgentXcodeHTTP\", package: \"agent-xcode\")"),
        "{package}"
    );
    let record = file(&with, "agent-xcode.toml");
    assert!(record.contains("\nwith = [\"api\"]\n"), "{record}");
    assert!(
        record.ends_with(&format!(
            "[api]\n# The backend's OpenAPI document the package's client is generated from at each\n# build: where `agent-xcode api` fetches it again, and what it fetched last.\nopenapi = \"https://api.example/openapi.json\"\nversion = \"0.1.0\"\nfnv = \"{:016x}\"\n",
            hash(contents)
        )),
        "{record}"
    );
    assert_eq!(
        recorded_source(record).as_deref(),
        Some("https://api.example/openapi.json")
    );
    assert_eq!(
        file(&with, "gate.sh")
            .matches("\t-skipPackagePluginValidation \\\n")
            .count(),
        2
    );
    let plain = made("ios,macos", "swiftui");
    for path in API {
        assert!(plain.iter().all(|written| written.path != path), "{path}");
    }
    let package = file(&plain, "Packages/TallyKit/Package.swift");
    assert!(
        !package.contains("openapi") && !package.contains(".package("),
        "{package}"
    );
    assert!(!file(&plain, "gate.sh").contains("Plugin"));
    assert_eq!(recorded_source(file(&plain, "agent-xcode.toml")), None);
}

/// swift-openapi-generator parses no boolean schema, which OpenAPI 3.1
/// allows: the place of the first is named; a document without one passes,
/// `additionalProperties: true`, a property called `schema` and an example
/// holding `"schema": true` among it.
#[test]
fn a_boolean_schema_the_generator_cannot_parse_is_named_by_its_place() {
    let read = |text: &str| unparsable(&serde_json::from_str(text).unwrap());
    assert_eq!(
        read(
            r#"{"openapi":"3.1.0","paths":{},"components":{"schemas":{"Answer":{"anyOf":[{"type":"null"},{"type":"object","properties":{"tables":true}}]}}}}"#
        )
        .as_deref(),
        Some("components.schemas.Answer.anyOf[1].properties.tables")
    );
    assert_eq!(
        read(
            r#"{"openapi":"3.1.0","paths":{"/a":{"post":{"requestBody":{"content":{"application/json":{"schema":{"type":"array","items":false}}}}}}}}"#
        )
        .as_deref(),
        Some("paths./a.post.requestBody.content.application/json.schema.items")
    );
    assert_eq!(
        read(
            r#"{"openapi":"3.1.0","paths":{"/a":{"get":{"parameters":[{"name":"q","in":"query","schema":true}]}}}}"#
        )
        .as_deref(),
        Some("paths./a.get.parameters[0].schema")
    );
    assert_eq!(
        read(
            r#"{"openapi":"3.1.0","paths":{},"components":{"schemas":{"Map":{"type":"object","additionalProperties":true,"properties":{"schema":{"type":"string"},"properties":{"type":"boolean","example":{"schema":true}}}}}}}"#
        ),
        None
    );
}

#[test]
fn api_without_a_document_a_document_without_api_and_an_unread_one_are_refused() {
    let mut asked = new("Tally", "ios", "swiftui");
    asked.with = String::from("api");
    let faults = plan(&asked, "x", Target::Missing, "c", None, None).unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadOpenapi);
    let unread = Fault {
        code: Refusal::BadOpenapi,
        message: String::from("--openapi `x.json` could not be read"),
        fix: String::from("give it a file"),
    };
    let faults = plan(
        &asked,
        "x",
        Target::Missing,
        "c",
        Some(Err(unread.clone())),
        None,
    )
    .unwrap_err();
    assert_eq!(faults, [unread]);
    asked.with = String::from("store");
    let given = Some(Ok(document("/x.json", "{}")));
    let faults = plan(&asked, "x", Target::Missing, "c", given, None).unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadOpenapi);
    assert!(faults[0].message.contains("without `api`"), "{faults:?}");
}

/// `add api` writes what `new --with api` would have, and names the changes
/// to the package's manifest and the gate it leaves to be done by hand.
#[test]
fn add_api_writes_what_new_with_api_writes_and_names_what_is_left() {
    let contents = "{\"openapi\":\"3.1.0\",\"paths\":{}}";
    let plain = made("ios,macos", "swiftui");
    let none = |_: &str| false;
    let given = Some(Ok(document("https://api.example/openapi.json", contents)));
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "api",
        "",
        given,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = with_api(contents);
    let mut paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    paths.sort_unstable();
    let mut expected: Vec<&str> = API.to_vec();
    expected.push("agent-xcode.toml");
    expected.sort_unstable();
    assert_eq!(paths, expected);
    for added in &files {
        assert_eq!(added.contents, file(&with, &added.path), "{}", added.path);
    }
    assert_eq!(by_hand.len(), 2, "{by_hand:?}");
    assert!(
        by_hand[0]
            .finding
            .contains("Packages/TallyKit/Package.swift"),
        "{by_hand:?}"
    );
    assert!(
        by_hand[1].fix.contains("-skipPackagePluginValidation"),
        "{by_hand:?}"
    );
    let faults = add(
        "api",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadOpenapi);
}

/// `agent-xcode api` rewrites the document and its record, the record's
/// other lines kept, and names the package to build.
#[test]
fn pull_rewrites_the_document_and_its_record() {
    let with = with_api("{\"openapi\":\"3.1.0\",\"paths\":{}}");
    let record = file(&with, "agent-xcode.toml");
    let changed = "{\"openapi\":\"3.1.0\",\"paths\":{\"/doctor\":{}}}";
    // Every character a TOML basic string escapes here.
    let source = "/srv/a\\b\n\"v2\".json";
    let fetched = Some(Ok(document(source, changed)));
    let Pulled { files, package } = pull("Tally", Some(record), fetched).unwrap();
    assert_eq!(package, "Packages/TallyKit");
    assert_eq!(files[0].path, API[0]);
    assert_eq!(files[0].contents, changed);
    let rerecorded = &files[1].contents;
    assert_eq!(files[1].path, "agent-xcode.toml");
    assert_eq!(rerecorded.matches("[api]").count(), 1, "{rerecorded}");
    assert!(
        rerecorded.starts_with(record.split("[api]").next().unwrap()),
        "{rerecorded}"
    );
    assert!(rerecorded.contains(&format!("fnv = \"{:016x}\"", hash(changed))));
    assert!(
        rerecorded.contains("\nopenapi = \"/srv/a\\\\b\\n\\\"v2\\\".json\"\n"),
        "{rerecorded}"
    );
    assert_eq!(recorded_source(rerecorded).as_deref(), Some(source));
}

/// A record whose last line has no newline keeps that line whole, the
/// `[api]` table on a line of its own after it.
#[test]
fn rerecording_a_record_without_a_last_newline_keeps_its_last_line() {
    let rerecorded =
        super::api::rerecorded("name = \"Tally\"", &document("/srv/openapi.json", "{}"));
    assert!(
        rerecorded.starts_with("name = \"Tally\"\n[api]\n"),
        "{rerecorded}"
    );
}

#[test]
fn pull_refuses_no_app_an_app_without_api_and_no_document() {
    let faults = pull("here", None, None).unwrap_err();
    assert_eq!(faults[0].code, Refusal::NotAnApp);
    let plain = made("ios", "swiftui");
    let given = Some(Ok(document("/x.json", "{}")));
    let faults = pull("here", Some(file(&plain, "agent-xcode.toml")), given).unwrap_err();
    assert_eq!(faults[0].code, Refusal::NoApi);
    let with = with_api("{}");
    let faults = pull("here", Some(file(&with, "agent-xcode.toml")), None).unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadOpenapi);
}

/// What `new` writes is what `release` reads: its record, its project's
/// settings and bundle identifier, each platform's scheme; and its
/// factorium.toml's cut runs `release` with the credentials' profile.
#[test]
fn a_new_app_is_released_by_its_cut() {
    let files = made("ios,macos", "swiftui");
    let planned = crate::release::plan(
        "v1.2.3",
        "9",
        "Tally",
        Some(file(&files, "agent-xcode.toml")),
        Some(file(&files, "project.yml")),
    )
    .unwrap();
    assert!(
        planned
            .archives
            .iter()
            .all(|a| a.bundle_id == "com.example.tally")
    );
    let schemes: Vec<&str> = planned.archives.iter().map(|a| a.scheme.as_str()).collect();
    assert_eq!(schemes, ["Tally", "TallyMac"]);
    for scheme in schemes {
        assert!(
            file(&files, "project.yml").contains(&format!("\n  {scheme}:\n    build:")),
            "project.yml has no scheme {scheme}"
        );
    }
    assert!(planned.project.contains("MARKETING_VERSION: \"1.2.3\""));
    assert!(planned.project.contains("CURRENT_PROJECT_VERSION: \"9\""));
    let declared = file(&files, "factorium.toml");
    assert!(
        declared.contains("[cut]\nsteps = ['(eval \"$(optokens env apple-dev-signing)\"; agent-xcode release $FACTORIUM_VERSION)']\n"),
        "{declared}"
    );
}

/// Each app target builds its icon, an Icon Composer file, and names it, so
/// the archive holds the icons and `CFBundleIconName` App Store Connect
/// refuses a build without (its 90022, 90023 and 90713).
#[test]
fn every_app_target_builds_its_icon() {
    for (platforms, targets) in [("ios", 1), ("macos", 1), ("ios,macos", 2)] {
        let files = made(platforms, "swiftui");
        let icon = file(&files, "Apps/Icon/AppIcon.icon/icon.json");
        assert!(icon.contains("\"image-name\" : \"count.svg\""), "{icon}");
        let glyph = file(&files, "Apps/Icon/AppIcon.icon/Assets/count.svg");
        assert!(glyph.starts_with("<svg "), "{glyph}");
        let project = file(&files, "project.yml");
        assert_eq!(
            project.matches("      - Apps/Icon\n").count(),
            targets,
            "{project}"
        );
        assert_eq!(
            project
                .matches("        ASSETCATALOG_COMPILER_APPICON_NAME: AppIcon\n")
                .count(),
            targets,
            "{project}"
        );
    }
}

/// What `--with appstore` writes: the listing, App Review's details and
/// the scenes `agent-xcode store` reads, the iOS screenshot test, and its
/// target and scheme, which the app's gate never runs.
const APPSTORE: [&str; 4] = [
    "store/screenshots.toml",
    "store/main/en-US.toml",
    "Tests/Screenshots/iOS/StoreScreenshots.swift",
    "store/main/review.toml",
];

#[test]
fn with_appstore_writes_the_listing_the_scenes_and_a_screenshot_scheme_of_its_own() {
    let with = made_with("appstore");
    for path in APPSTORE {
        assert!(with.iter().any(|f| f.path == path), "{path}");
    }
    let scenes = crate::store::scenes(file(&with, "store/screenshots.toml")).unwrap();
    assert_eq!(scenes, ["counter", "counted"]);
    let test = file(&with, APPSTORE[2]);
    for scene in &scenes {
        assert!(test.contains(&format!("case \"{scene}\"")), "{scene}");
    }
    let listing = [
        (
            String::from("en-US.toml"),
            String::from(file(&with, APPSTORE[1])),
        ),
        (
            String::from("review.toml"),
            String::from(file(&with, APPSTORE[3])),
        ),
    ];
    let edition = crate::store::edition("main", &listing).unwrap();
    let review = edition.review.unwrap();
    assert!(
        review
            .values
            .iter()
            .any(|(d, notes)| d.key == "notes" && notes.contains("Tally"))
    );
    assert_eq!(review.account, None);
    let project = file(&with, "project.yml");
    assert!(
        project.contains("  TallyScreenshots:\n    type: bundle.ui-testing\n"),
        "{project}"
    );
    assert!(
        project.contains("    test:\n      targets:\n        - TallyScreenshots\n"),
        "{project}"
    );
    let gate = file(&with, "gate.sh");
    assert!(
        !gate.contains("Screenshots"),
        "the gate runs the screenshots: {gate}"
    );
    let plain = made("ios,macos", "swiftui");
    assert!(!file(&plain, "project.yml").contains("Screenshots"));

    let mut mac = new("Tally", "macos", "swiftui");
    mac.with = String::from("appstore");
    let mac = plan(&mac, "Tally", Target::Missing, "abc123", None, None).unwrap();
    assert!(!mac.iter().any(|f| f.path == APPSTORE[2]));
    assert!(!file(&mac, "project.yml").contains("Screenshots"));
}

#[test]
fn add_appstore_writes_what_new_with_appstore_writes_and_names_the_project_by_hand() {
    let plain = made("ios,macos", "swiftui");
    let none = |_: &str| false;
    let Added { files, by_hand, .. } = add(
        "appstore",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap();
    let with = made_with("appstore");
    let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    let mut expected: Vec<&str> = APPSTORE.to_vec();
    expected.push("agent-xcode.toml");
    expected.sort_unstable();
    assert_eq!(paths, expected);
    for added in &files {
        assert_eq!(added.contents, file(&with, &added.path), "{}", added.path);
    }
    assert_eq!(by_hand.len(), 1);
    assert!(
        by_hand[0].fix.contains("TallyScreenshots") || by_hand[0].fix.contains("<Name>Screenshots")
    );

    let mac = file(&made("macos", "swiftui"), "agent-xcode.toml").to_owned();
    let Added { files, by_hand, .. } =
        add("appstore", "", None, "Tally", Some(&mac), None, &none).unwrap();
    assert!(!files.iter().any(|f| f.path == APPSTORE[2]));
    assert!(by_hand.is_empty());
}

fn in_repo(platforms: &str, place: Option<&str>) -> Result<Vec<File>, Vec<Fault>> {
    let mut asked = new("Tally", platforms, "swiftui");
    asked.in_repo = true;
    let place = place.map(|path| Place {
        path: String::from(path),
        adrs: Vec::new(),
    });
    plan(
        &asked,
        "apps",
        Target::Missing,
        "abc123",
        None,
        place.as_ref(),
    )
}

/// In a repository, the app's decision takes the next free number of the
/// repository's ADRs, and points at the app's files from the root, where the
/// root's docfit reads them.
#[test]
fn in_repo_the_decision_is_numbered_after_the_repository_s_and_points_from_its_root() {
    let mut asked = new("Tally", "ios", "swiftui");
    asked.in_repo = true;
    let place = Place {
        path: String::from("apps/tally"),
        adrs: vec![
            String::from("docs/adr/0001-one.md"),
            String::from("docs/adr/0007-seven.md"),
            String::from("server/docs/adr/0003-three.md"),
            String::from("docs/adr/README.md"),
        ],
    };
    let files = plan(
        &asked,
        "apps/tally",
        Target::Missing,
        "c",
        None,
        Some(&place),
    )
    .unwrap();
    let adr = file(&files, "docs/adr/0008-built-by-agent-xcode-rules.md");
    for pointer in [
        "`apps/tally/Packages/TallyKit`",
        "`apps/tally/project.yml`",
        "`apps/tally/agent-xcode.toml`",
        "`./apps/tally/gate.sh`",
    ] {
        assert!(adr.contains(pointer), "no {pointer}: {adr}");
    }
}

/// With editions, the README names each edition's schemes, never the app's
/// own name, which no scheme has.
#[test]
fn the_readme_names_each_edition_s_schemes() {
    let mut asked = new("Tally", "ios,macos", "swiftui");
    asked.editions = String::from("global,cn");
    let files = plan(&asked, "Tally", Target::Missing, "c", None, None).unwrap();
    let readme = file(&files, "README.md");
    for scheme in [
        "`TallyGlobal` scheme",
        "`TallyCn` scheme",
        "`TallyGlobalMac` scheme",
        "`TallyCnMac` scheme",
    ] {
        assert!(readme.contains(scheme), "no {scheme}: {readme}");
    }
    assert!(!readme.contains("`Tally` scheme"), "{readme}");
    let alone = made("ios,macos", "swiftui");
    let readme = file(&alone, "README.md");
    assert!(
        readme.contains("`Tally` scheme") && readme.contains("`TallyMac` scheme"),
        "{readme}"
    );
}

#[test]
fn in_repo_writes_none_of_what_the_root_keeps_and_its_gate_runs_alone() {
    let files = in_repo("ios", Some("apps")).unwrap();
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    for root in ["factorium.toml", "slimfit.toml", "rolesmith.toml"] {
        assert!(!paths.contains(&root), "{root} is the root's: {paths:?}");
    }
    for own in [
        "project.yml",
        "gate.sh",
        "truefit.toml",
        "README.md",
        "Packages/TallyKit/Package.swift",
        "Apps/iOS/CounterScreen.swift",
        "Tests/Render/iOS/CounterScreenRenderTests.swift",
    ] {
        assert!(paths.contains(&own), "no {own}: {paths:?}");
    }
    assert!(file(&files, "agent-xcode.toml").contains("\nin_repo = true\n"));
    let gate = file(&files, "gate.sh");
    assert!(
        gate.contains("\nswift test --quiet --package-path Packages/TallyKit\n"),
        "{gate}"
    );
    for root in ["\nslimfit check\n", "\ndocfit check\n"] {
        assert!(!gate.contains(root), "{root} is the root gate's: {gate}");
    }
    assert!(gate.contains("\ntruefit check\n") && gate.contains("-scheme Tally "));
    assert!(!gate.contains("truefit contract") && !gate.contains("truefit promise"));
    let listing = "tests = \"swift test list --package-path Packages/TallyKit\"\n";
    assert!(file(&files, "truefit.toml").contains(listing));
    assert!(!file(&files, "README.md").contains("[cut]"));
    let marked: Vec<&str> = files
        .iter()
        .filter(|file| file.contents.contains("in_repo}}"))
        .map(|file| file.path.as_str())
        .collect();
    assert!(marked.is_empty(), "markers left in {marked:?}");
    // A repository of no ADRs: the decision is its first, pointing from the
    // root.
    let adr = file(&files, "docs/adr/0001-built-by-agent-xcode-rules.md");
    assert!(adr.contains("`apps/project.yml`"), "{adr}");

    let alone = made("ios", "swiftui");
    assert!(!file(&alone, "agent-xcode.toml").contains("in_repo"));
    assert!(file(&alone, "gate.sh").contains("\nslimfit check\n"));
    // Built as slimfit builds them, so the gate compiles the package once.
    let listing = "tests = \"swift build --build-tests --enable-code-coverage --package-path Packages/TallyKit >&2 && swift test list --skip-build --package-path Packages/TallyKit\"\n";
    assert!(file(&alone, "truefit.toml").contains(listing));
    assert!(file(&alone, "factorium.toml").contains(
        " && swift build --build-tests --enable-code-coverage --package-path Packages/TallyKit >&2 && truefit next --all && "
    ));
    assert!(alone.iter().any(|file| file.path == "factorium.toml"));
    let adr = file(&alone, "docs/adr/0001-built-by-agent-xcode-rules.md");
    for pointer in ["`project.yml`", "`agent-xcode.toml`", "`./gate.sh`"] {
        assert!(adr.contains(pointer), "no {pointer}: {adr}");
    }
}

#[test]
fn in_repo_outside_a_git_repository_is_refused() {
    let faults = in_repo("ios", None).unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::NotInRepo]);
    assert!(
        faults[0].message.contains("no git repository"),
        "{}",
        faults[0].message
    );
}

#[test]
fn in_repo_names_what_the_root_needs() {
    let mut asked = new("Tally", "ios", "swiftui");
    asked.in_repo = true;
    let fixes: Vec<String> = root_needs(&asked, "apps")
        .into_iter()
        .map(|finding| finding.fix)
        .collect();
    let all = fixes.join("\n");
    for needed in [
        "`./apps/gate.sh`",
        "root = \"apps/Packages/TallyKit\"",
        "`docfit init`",
        "\".slimfit/baseline.json\"",
        "\"simhangar\"",
        "(cd apps && swift build --build-tests --package-path Packages/TallyKit >&2 && truefit next --all)",
        "agent-xcode next --all --dir apps && lightbox next --all`",
        "rolesmith use felix/ios-app-coder --into claude-code",
    ] {
        assert!(all.contains(needed), "no {needed} in {all}");
    }
    asked.platforms = String::from("macos");
    let mac: Vec<String> = root_needs(&asked, "apps")
        .into_iter()
        .map(|finding| finding.fix)
        .collect();
    assert!(!mac.join("\n").contains("simhangar"));
}

/// What `new` writes for Tally on iOS and macOS with `--editions editions`
/// and `--with with`.
fn editioned(editions: &str, with: &str) -> Result<Vec<File>, Vec<Fault>> {
    let mut asked = new("Tally", "ios,macos", "swiftui");
    asked.editions = String::from(editions);
    asked.with = String::from(with);
    plan(&asked, "Tally", Target::Missing, "abc123", None, None)
}

/// The block of `project.yml` that declares `key`, at two spaces, up to the
/// next such key.
fn block<'a>(project: &'a str, key: &str) -> &'a str {
    let (_, rest) = project
        .split_once(&format!("\n  {key}:\n"))
        .unwrap_or_else(|| panic!("project.yml declares no {key}"));
    let end = rest
        .match_indices("\n  ")
        .find(|(at, _)| !rest[at + 3..].starts_with(' ') && !rest[at + 3..].starts_with('#'))
        .map_or(rest.len(), |(at, _)| at);
    &rest[..end]
}

/// Each edition is an app target per platform, with its render tests and
/// scheme, its own bundle identifier, display name, Info.plist fragment and
/// directory, all sharing the package, whose `Edition` the entry passes in;
/// the gate runs every edition's render tests.
#[test]
fn editions_make_an_app_target_per_edition_and_platform_sharing_the_package() {
    let files = editioned("global,cn", "").unwrap();
    let project = file(&files, "project.yml");
    for (target, bundle_id, module) in [
        ("TallyGlobal", "com.example.tally", "Tally"),
        ("TallyCn", "com.example.tally.cn", "Tally"),
        ("TallyGlobalMac", "com.example.tally", "TallyMac"),
        ("TallyCnMac", "com.example.tally.cn", "TallyMac"),
    ] {
        let declared = block(project, target);
        let edition = if target.contains("Cn") {
            "cn"
        } else {
            "global"
        };
        for line in [
            format!("- Apps/Editions/{edition}\n"),
            String::from("- package: TallyKit\n"),
            format!("PRODUCT_BUNDLE_IDENTIFIER: {bundle_id}\n"),
            format!("PRODUCT_MODULE_NAME: {module}\n"),
            format!("INFOPLIST_FILE: Apps/Editions/{edition}/Info.plist\n"),
            String::from("INFOPLIST_KEY_CFBundleDisplayName: Tally"),
        ] {
            assert!(
                declared.contains(&line),
                "{target} lacks {line}: {declared}"
            );
        }
        let tests = block(project, &format!("{target}RenderTests"));
        assert!(tests.contains(&format!("- target: {target}\n")), "{tests}");
        let scheme = project.rsplit_once(&format!("\n  {target}:\n")).unwrap().1;
        assert!(
            scheme.starts_with(&format!(
                "    build:\n      targets:\n        {target}: all\n"
            )),
            "no scheme {target}"
        );
    }
    assert!(!project.contains("\n  Tally:\n"), "{project}");
    let gate = file(&files, "gate.sh");
    for (scheme, tests) in [
        ("TallyGlobal", "TallyGlobalRenderTests"),
        ("TallyCn", "TallyCnRenderTests"),
        ("TallyGlobalMac", "TallyGlobalMacRenderTests"),
        ("TallyCnMac", "TallyCnMacRenderTests"),
    ] {
        assert!(
            gate.contains(&format!("-scheme {scheme} \\\n"))
                && gate.contains(&format!("-only-testing:{tests} \\\n")),
            "gate.sh runs no {tests}: {gate}"
        );
    }
    assert_eq!(gate.matches("lease=$(simhangar lease").count(), 1, "{gate}");
    let kit = "Packages/TallyKit/Sources/TallyKit";
    assert!(file(&files, &format!("{kit}/Edition.swift")).contains(
        "public enum Edition: String, CaseIterable, Sendable {\n    case global\n    case cn\n}\n"
    ));
    let model = file(&files, &format!("{kit}/CounterModel.swift"));
    assert!(
        model.contains("public init(edition: Edition, count: Count = .zero)"),
        "{model}"
    );
    assert!(
        !model
            .lines()
            .any(|line| line.trim_start().starts_with("#if")),
        "{model}"
    );
    for edition in ["global", "cn"] {
        let own = file(&files, &format!("Apps/Editions/{edition}/AppEdition.swift"));
        assert!(
            own.contains(&format!("let appEdition = Edition.{edition}\n")),
            "{own}"
        );
        assert!(file(&files, &format!("Apps/Editions/{edition}/Info.plist")).contains("<dict/>"));
    }
    assert!(
        file(&files, "Apps/macOS/TallyMacApp.swift").contains("CounterModel(edition: appEdition)")
    );
    assert!(
        file(&files, "Apps/iOS/CounterScreen.swift").contains("CounterModel(edition: appEdition)")
    );
    assert!(
        file(
            &files,
            "Packages/TallyKit/Tests/TallyKitTests/CountTests.swift"
        )
        .contains("CounterModel(edition: .global)")
    );
    let record = file(&files, "agent-xcode.toml");
    assert!(
        record.contains("\neditions = [\"global\", \"cn\"]\n"),
        "{record}"
    );
    // Without editions, none of it: the app's targets are named for it alone.
    let plain = made("ios,macos", "swiftui");
    assert!(plain.iter().all(|file| !file.path.contains("Edition")));
    assert!(!file(&plain, "agent-xcode.toml").contains("editions"));
    assert!(file(&plain, "project.yml").contains("\n  Tally:\n    type: application\n"));
    assert!(!file(&plain, "Apps/iOS/CounterScreen.swift").contains("edition"));
}

/// The screens of `auth` and of `consent` are SwiftUI and their words the
/// catalog's: without `l10n` or with the native UI each is refused, every
/// fault named at once, and each is the whole app's, never one edition's.
#[test]
fn swiftui_screens_without_l10n_with_the_native_ui_or_of_one_edition_are_refused() {
    let refused = |asked: New| plan(&asked, "Tally", Target::Missing, "abc123", None, None);
    let codes = |faults: &[Fault]| faults.iter().map(|fault| fault.code).collect::<Vec<_>>();
    for (capability, refusal) in [("auth", Refusal::BadAuth), ("consent", Refusal::BadConsent)] {
        let mut native = new("Tally", "ios", "native");
        native.with = String::from(capability);
        let faults = refused(native).unwrap_err();
        assert_eq!(codes(&faults), [refusal, refusal], "{capability}");
        assert!(
            faults[0].fix.contains(&format!("--with l10n,{capability}")),
            "{faults:?}"
        );
        assert!(faults[1].message.contains("native"), "{faults:?}");

        let mut of_cn = new("Tally", "ios", "swiftui");
        of_cn.with = format!("l10n,{capability}@cn");
        of_cn.editions = String::from("global,cn");
        of_cn.languages = String::from("en,de");
        let faults = refused(of_cn).unwrap_err();
        assert_eq!(codes(&faults), [Refusal::BadEdition], "{capability}");
    }
}

/// A capability one edition takes alone is in that edition's targets and
/// listing only, never in another's.
#[test]
fn a_capability_only_cn_takes_is_in_no_target_of_global() {
    let files = editioned("global,cn", "l10n,appstore@cn").unwrap();
    let project = file(&files, "project.yml");
    assert!(block(project, "TallyCnScreenshots").contains("- target: TallyCn\n"));
    assert!(
        !project.contains("TallyGlobalScreenshots"),
        "global has cn's screenshot target: {project}"
    );
    for target in ["TallyGlobal", "TallyGlobalRenderTests", "TallyGlobalMac"] {
        assert!(!block(project, target).contains("Screenshots"), "{target}");
    }
    // The whole app's capability is every edition's.
    for target in ["TallyGlobal", "TallyCn"] {
        assert!(
            block(project, target).contains("- Apps/Shared\n"),
            "{target}"
        );
    }
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&"store/cn/en-US.toml"), "{paths:?}");
    assert!(
        paths.iter().all(|path| !path.starts_with("store/global")),
        "{paths:?}"
    );
    assert_eq!(
        file(&files, "store/cn/edition.toml").lines().last(),
        Some("bundle_id = \"com.example.tally.cn\"")
    );
    assert!(file(&files, "store/cn/en-US.toml").contains("edition cn:"));
    assert!(file(&files, "agent-xcode.toml").contains("\nwith = [\"l10n\", \"appstore@cn\"]\n"));
    // The store's screenshots are taken by cn's scheme; its release archives
    // each edition to its own app.
    let record = file(&files, "agent-xcode.toml");
    let app = crate::store::app("Tally", Some(record), Some(project)).unwrap();
    assert_eq!(app.screenshots, "TallyCnScreenshots");
    let planned = crate::release::plan("1.0", "1", "Tally", Some(record), Some(project)).unwrap();
    let archives: Vec<(&str, &str)> = planned
        .archives
        .iter()
        .map(|a| (a.scheme.as_str(), a.bundle_id.as_str()))
        .collect();
    assert_eq!(
        archives,
        [
            ("TallyGlobal", "com.example.tally"),
            ("TallyCn", "com.example.tally.cn"),
            ("TallyGlobalMac", "com.example.tally"),
            ("TallyCnMac", "com.example.tally.cn"),
        ]
    );
}

#[test]
fn a_bad_edition_twice_one_unnamed_and_the_package_s_capability_are_refused() {
    let faults = editioned("Global,cn,cn,default", "store@cn,appstore@jp,cloud@cn").unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(
        codes,
        [
            Refusal::UnknownCapability,
            Refusal::BadEdition,
            Refusal::BadEdition,
            Refusal::BadEdition,
            Refusal::BadEdition,
            Refusal::BadEdition,
        ],
        "{faults:?}"
    );
    assert!(faults[1].message.contains("`Global`"), "{faults:?}");
    assert!(faults[2].message.contains("`cn` twice"), "{faults:?}");
    assert!(faults[3].message.contains("`default`"), "{faults:?}");
    assert!(
        faults[4].message.contains("`store` is the package's"),
        "{faults:?}"
    );
    assert!(faults[5].message.contains("no `jp`"), "{faults:?}");
}

#[test]
fn a_block_repeats_once_per_edition_its_sections_as_each_chose() {
    let editions = [
        crate::edition::Edition {
            name: String::from("global"),
            with: Vec::new(),
        },
        crate::edition::Edition {
            name: String::from("cn"),
            with: vec!["appstore"],
        },
    ];
    let each = crate::edition::each("com.example.tally", &[], &editions);
    let template = "a\n{{*editions}}\nT{{Edition}} {{edition_bundle_id}}\n{{#appstore}}\nshots\n{{/appstore}}\n{{#ios}}\nios\n{{/ios}}\n{{/*editions}}\nz\n";
    let on = |name: &str| name == "ios";
    assert_eq!(
        crate::edition::repeated(template, &each, &on),
        "a\nTGlobal com.example.tally\nios\nTCn com.example.tally.cn\nshots\nios\nz\n"
    );
    let unnamed = crate::edition::each("com.example.tally", &["appstore"], &[]);
    assert_eq!(
        crate::edition::repeated(template, &unnamed, &on),
        "a\nT com.example.tally\nshots\nios\nz\n"
    );
}

/// `add edition` writes the edition's own files and records it, and leaves
/// what `new --editions` writes in the app's own files by hand.
#[test]
fn add_edition_writes_the_edition_s_files_and_records_it() {
    let files = editioned("global", "").unwrap();
    let record = file(&files, "agent-xcode.toml");
    let has = |path: &str| files.iter().any(|file| file.path == path);
    let Added {
        files: added,
        kept,
        by_hand,
    } = crate::add_edition("cn", "Tally", Some(record), &has).unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let both = editioned("global,cn", "").unwrap();
    let paths: Vec<&str> = added.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "Apps/Editions/cn/AppEdition.swift",
            "Apps/Editions/cn/Info.plist",
            "agent-xcode.toml"
        ]
    );
    for one in &added {
        assert_eq!(one.contents, file(&both, &one.path), "{}", one.path);
    }
    let fixes: Vec<&str> = by_hand.iter().map(|finding| finding.fix.as_str()).collect();
    assert!(fixes[0].contains("TallyCn, TallyCnMac"), "{fixes:?}");
    assert!(
        by_hand[0]
            .finding
            .ends_with("Apps/Editions/cn is in no target")
            && fixes[0].contains("INFOPLIST_FILE: Apps/Editions/cn/Info.plist"),
        "{by_hand:?}"
    );
    assert!(fixes[1].contains("`case cn`"), "{fixes:?}");
    assert!(fixes[2].contains("agent-xcode upgrade"), "{fixes:?}");
    // Upgraded, its gate runs the new edition's render tests too.
    let recorded = file(&both, "agent-xcode.toml");
    let read = |path: &str| (path == "gate.sh").then(|| file(&files, "gate.sh").to_owned());
    let upgraded = crate::upgrade("Tally", Some(recorded), Some("abc123"), &read).unwrap();
    let gate = upgraded
        .files
        .iter()
        .find(|file| file.path == "gate.sh")
        .unwrap();
    assert_eq!(gate.contents, file(&both, "gate.sh"));
    // An app with no editions gets the package's `Edition` too.
    let plain = made("ios", "swiftui");
    let none = |_: &str| false;
    let first =
        crate::add_edition("cn", "Tally", Some(file(&plain, "agent-xcode.toml")), &none).unwrap();
    assert!(first.files.iter().any(
        |f| f.path.ends_with("TallyKit/Edition.swift") && f.contents.contains("    case cn\n}")
    ));
    assert!(
        first.by_hand[1].fix.contains("appEdition"),
        "{:?}",
        first.by_hand
    );
    let faults = crate::add_edition("global", "Tally", Some(record), &none).unwrap_err();
    assert_eq!(faults[0].code, Refusal::BadEdition);
    let faults = crate::add_edition("CN", "here", None, &none).unwrap_err();
    let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
    assert_eq!(codes, [Refusal::BadEdition, Refusal::NotAnApp]);
}

/// `add appstore` to an app with editions writes each edition's listing,
/// with its bundle identifier from `project.yml`.
#[test]
fn add_appstore_to_editions_writes_each_edition_s_listing() {
    let files = editioned("global,cn", "").unwrap();
    let none = |_: &str| false;
    let Added { files: added, .. } = add(
        "appstore",
        "",
        None,
        "Tally",
        Some(file(&files, "agent-xcode.toml")),
        Some(file(&files, "project.yml")),
        &none,
    )
    .unwrap();
    let with = editioned("global,cn", "appstore").unwrap();
    for one in &added {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    let paths: Vec<&str> = added.iter().map(|file| file.path.as_str()).collect();
    for path in [
        "store/global/en-US.toml",
        "store/cn/en-US.toml",
        "store/cn/edition.toml",
    ] {
        assert!(paths.contains(&path), "{paths:?}");
    }
}
