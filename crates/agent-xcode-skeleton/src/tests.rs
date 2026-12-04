use agent_xcode_core::{New, Refusal};

use super::{File, MARK, Target, hash, headed, plan, sections};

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
            .starts_with(&format!("#!/usr/bin/env bash\n# {MARK}1, ")),
        "{}",
        gate.contents
    );
    assert!(file(&files, "Tests/Render/Layout/Layout.swift").starts_with(&format!("// {MARK}1, ")));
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
        format!("// {MARK}1, {:016x}\nx\n", hash("x\n"))
    );
    assert_eq!(
        headed("a.sh", "#!/bin/sh\nx\n"),
        format!("#!/bin/sh\n# {MARK}1, {:016x}\nx\n", hash("#!/bin/sh\nx\n"))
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
