//! Each rule against a repository that keeps it and one that drifts from it.
//! The repository that keeps every rule is the one `agent-xcode new` writes;
//! each drift is made by changing one file of it, or by a project made by
//! hand.

use agent_xcode_core::{Drift, New, Rule};
use agent_xcode_skeleton::{Target, plan};

use crate::{File, Judged, doctor, reads};

/// The repository `agent-xcode new Tally --platforms <platforms> --ui <ui>
/// --with <with>`
/// writes.
fn made(platforms: &str, ui: &str, with: &str) -> Vec<File> {
    made_in(platforms, ui, with, None)
}

/// The same, made `--in-repo` at `place` of a repository when one is given.
fn made_in(platforms: &str, ui: &str, with: &str, place: Option<&str>) -> Vec<File> {
    made_as(
        &New {
            in_repo: place.is_some(),
            ..choices(platforms, ui, with)
        },
        place,
    )
}

/// The app made `--with` `with` in the editions `global,cn`, `--languages
/// en,zh-Hans`.
fn made_editions(with: &str) -> Vec<File> {
    made_as(
        &New {
            editions: String::from("global,cn"),
            languages: String::from("en,zh-Hans"),
            ..choices("ios,macos", "swiftui", with)
        },
        None,
    )
}

/// What `agent-xcode new Tally --platforms <platforms> --ui <ui> --with
/// <with>` is given.
fn choices(platforms: &str, ui: &str, with: &str) -> New {
    New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from(ui),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::from(with),
        editions: String::new(),
        languages: String::new(),
        openapi: String::new(),
        in_repo: false,
        dry_run: true,
    }
}

/// The repository `new` writes given `new`, at `place` of a repository
/// when one is given.
fn made_as(new: &New, place: Option<&str>) -> Vec<File> {
    let place = place.map(|path| agent_xcode_skeleton::Place {
        path: String::from(path),
        adrs: Vec::new(),
    });
    plan(
        new,
        "Tally",
        Target::Missing,
        "0123456",
        None,
        place.as_ref(),
    )
    .unwrap()
    .into_iter()
    .map(|file| File {
        path: file.path,
        size: file.contents.len() as u64,
        text: Some(file.contents),
        executable: file.executable,
    })
    .collect()
}

/// The iOS app `new` writes by default.
fn app() -> Vec<File> {
    made("ios", "swiftui", "")
}

/// `files` with the file at `path` holding `text`, added or replaced;
/// executable when it is a shell script.
fn with(mut files: Vec<File>, path: &str, text: &str) -> Vec<File> {
    files.retain(|file| file.path != path);
    files.push(File {
        path: String::from(path),
        text: Some(String::from(text)),
        size: text.len() as u64,
        executable: path.ends_with(".sh"),
    });
    files
}

/// `files` without the file at `path`.
fn without(mut files: Vec<File>, path: &str) -> Vec<File> {
    files.retain(|file| file.path != path);
    files
}

/// `files` as the effect crate hands them in: the text of only the files
/// [`reads`] names.
fn as_read(files: Vec<File>) -> Vec<File> {
    files
        .into_iter()
        .map(|file| File {
            text: file.text.filter(|_| reads(&file.path)),
            ..file
        })
        .collect()
}

/// The text of the file at `path` in `files`.
fn text(files: &[File], path: &str) -> String {
    files
        .iter()
        .find(|file| file.path == path)
        .and_then(|file| file.text.clone())
        .unwrap()
}

/// Each drift of `files`: its rule, its file and its line.
fn drifts(files: &[File]) -> Vec<(Rule, String, Option<usize>)> {
    places(&doctor(files).findings)
}

/// Each of `drifts`: its rule, its file and its line.
fn places(drifts: &[Drift]) -> Vec<(Rule, String, Option<usize>)> {
    drifts
        .iter()
        .map(|drift| (drift.rule, drift.file.clone(), drift.line))
        .collect()
}

/// A drift of `rule` at `file`'s `line`.
fn drift(rule: Rule, file: &str, line: Option<usize>) -> (Rule, String, Option<usize>) {
    (rule, String::from(file), line)
}

#[test]
fn every_app_new_writes_keeps_every_rule() {
    for (platforms, ui, with) in [
        ("ios", "swiftui", ""),
        ("macos", "swiftui", ""),
        ("ios,macos", "swiftui", "store"),
        ("ios,macos", "native", "store"),
        ("ios,macos", "swiftui", "store,l10n"),
        ("ios,macos", "native", "l10n"),
        ("ios,macos", "swiftui", "l10n,consent,telemetry"),
    ] {
        let app = made(platforms, ui, with);
        assert_eq!(
            doctor(&app),
            Judged {
                findings: vec![],
                debt: vec![]
            },
            "{platforms} {ui} {with}"
        );
    }
    // Made `--in-repo`, read from its own directory.
    for platforms in ["ios", "ios,macos"] {
        let app = made_in(platforms, "swiftui", "", Some("apps"));
        assert_eq!(
            doctor(&app),
            Judged {
                findings: vec![],
                debt: vec![]
            },
            "{platforms} in a repository"
        );
    }
}

#[test]
fn a_repository_with_no_project_drifts_from_project() {
    let files = vec![File {
        path: String::from("README.md"),
        text: None,
        size: 0,
        executable: false,
    }];
    assert_eq!(
        drifts(&files),
        vec![
            drift(Rule::Project, ".", None),
            drift(Rule::RenderGate, "gate.sh", None),
        ]
    );
}

#[test]
fn a_pbxproj_beside_its_project_yml_drifts_and_one_alone_does_not() {
    let pbxproj = "Tally.xcodeproj/project.pbxproj";
    let generated = with(app(), pbxproj, "// !$*UTF8*$!\n");
    assert_eq!(
        drifts(&generated),
        vec![drift(Rule::Pbxproj, pbxproj, None)]
    );
    let alone = with(without(app(), "project.yml"), pbxproj, &by_hand(true));
    let alone = with(alone, SCHEME, &scheme(true));
    assert_eq!(drifts(&alone), vec![]);
}

#[test]
fn a_project_with_no_local_package_or_a_missing_one_drifts_from_logic_package() {
    let yml = text(&app(), "project.yml").replace("  TallyKit:\n    path: Packages/TallyKit\n", "");
    assert_eq!(
        drifts(&with(app(), "project.yml", &yml)),
        vec![drift(Rule::LogicPackage, "project.yml", None)]
    );
    let missing = without(app(), "Packages/TallyKit/Package.swift");
    let line = text(&app(), "project.yml")
        .lines()
        .position(|line| line == "  TallyKit:")
        .map(|index| index + 1);
    assert_eq!(
        drifts(&missing),
        vec![drift(Rule::LogicPackage, "project.yml", line)]
    );
}

#[test]
fn a_package_outside_the_repository_is_none_of_its_own_and_no_drift() {
    let yml = text(&app(), "project.yml");
    let url = yml
        .lines()
        .find(|line| line.starts_with("    url: "))
        .unwrap();
    for elsewhere in ["/elsewhere/agent-xcode", "../agent-xcode"] {
        let moved = yml.replace(url, &format!("    path: {elsewhere}"));
        assert_eq!(drifts(&with(app(), "project.yml", &moved)), vec![]);
    }
}

/// Swift that breaks a rule and Swift that keeps it, each in a file of its
/// own: every break is laid in one app and every keeping in another, so
/// each app is read once, and each file is held to its own lines.
#[test]
fn swift_that_breaks_a_rule_drifts_at_its_lines_and_swift_that_keeps_it_does_not() {
    let xctest = "import XCTest\n\nfinal class OldTests: XCTestCase {}\n";
    // Each file's path and text, and the rule and line of each drift in it.
    type Case<'a> = (&'a str, &'a str, &'a [(Rule, usize)]);
    let broken: [Case; 7] = [
        // A UI framework in the package, imported as `@preconcurrency`.
        (
            "Packages/TallyKit/Sources/TallyKit/Tint.swift",
            "import Foundation\n@preconcurrency import struct SwiftUI.Color\n",
            &[(Rule::UiImport, 2), (Rule::UnsafeConcurrency, 2)],
        ),
        (
            "Packages/TallyKit/Sources/TallyKit/Box.swift",
            "import Foundation\n\nfinal class Box: @unchecked Sendable {\n    nonisolated(unsafe) static var shared = 0 // read only on the main thread\n}\n",
            &[(Rule::UnsafeConcurrency, 3)],
        ),
        (
            "Apps/iOS/Work.swift",
            "func work() {\n    Task.detached { await crunch() }\n    MainActor.assumeIsolated { draw() }\n}\n",
            &[(Rule::UnsafeConcurrency, 2), (Rule::UnsafeConcurrency, 3)],
        ),
        (
            "Apps/iOS/Old.swift",
            "import SwiftUI\n\nstruct Old: View {\n    var body: some View {\n        NavigationView { Text(\"a\").foregroundColor(.red) }\n    }\n}\n",
            &[(Rule::CurrentSwiftui, 5)],
        ),
        (
            "Packages/TallyKit/Tests/TallyKitTests/OldTests.swift",
            xctest,
            &[(Rule::Xctest, 1)],
        ),
        (
            "Apps/iOS/Screen.swift",
            "import SwiftUI\n\nstruct Screen: View {\n    @State var count = 0\n    var body: some View {\n        ForEach(items.indices, id: \\.self) { Text(\"\\($0)\") }\n        ForEach(Array(items.enumerated()), id: \\.offset) { Text($0.element) }\n    }\n}\n\nextension EnvironmentValues {\n    @Entry var now = Date()\n    @Entry var id: UUID = UUID()\n    @Entry var model: Model = Model()\n}\n",
            &[
                (Rule::SwiftuiState, 4),
                (Rule::SwiftuiState, 6),
                (Rule::SwiftuiState, 7),
                (Rule::SwiftuiState, 12),
                (Rule::SwiftuiState, 13),
                (Rule::SwiftuiState, 14),
            ],
        ),
        (
            "Apps/iOS/UITests/Journey.swift",
            "import XCTest\n\nfinal class Journey: XCTestCase {\n    func testTabs() {\n        let app = XCUIApplication()\n        app.tabBars.buttons[\"Log\"].tap()\n        app.cells.element(boundBy: 0).tap()\n        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()\n    }\n}\n",
            &[
                (Rule::UiTestQuery, 6),
                (Rule::UiTestQuery, 7),
                (Rule::UiTestQuery, 8),
            ],
        ),
    ];
    let kept: [Case; 8] = [
        // A UI framework named in a comment of the package, or imported by
        // the app.
        (
            "Packages/TallyKit/Sources/TallyKit/Tint.swift",
            "import Foundation\n// import UIKit\n",
            &[],
        ),
        ("Apps/iOS/Tint.swift", "import UIKit\n", &[]),
        (
            "Packages/TallyKit/Sources/TallyKit/Box.swift",
            "import Foundation\n\n// Safe: every access holds `lock`.\nfinal class Box: @unchecked Sendable {\n    /* the lock */\n    nonisolated(unsafe) static var shared = 0\n}\n",
            &[],
        ),
        (
            "Apps/iOS/Work.swift",
            "func work() {\n    // Off the actor: the decode must not inherit its priority.\n    Task.detached { await crunch() }\n    MainActor.assumeIsolated { draw() } // the delegate is called on main\n    // Task.detached was here.\n}\n",
            &[],
        ),
        (
            "Apps/iOS/Old.swift",
            "import XCTest\n\n// NavigationView was here.\nlet shot = XCUIScreen.main.screenshot()\n",
            &[],
        ),
        ("Tests/UI/Journey.swift", xctest, &[]),
        // Its state is kept; its `@StateObject` is another rule's.
        (
            "Apps/iOS/Screen.swift",
            "import SwiftUI\n\nstruct Screen: View {\n    @State private var count = 0\n    @StateObject var legacy = 0 // another rule's\n    var body: some View {\n        ForEach(items) { Text($0.name) }\n        // ForEach(items.indices) is what not to write.\n        /* NavigationView { } is not either,\n         * nor NavigationView(content:). */\n    }\n}\n\nextension EnvironmentValues {\n    @Entry var spacing: CGFloat = 8\n    @Entry var tint = Color.blue\n    @Entry var model: Model? = nil\n}\n",
            &[(Rule::CurrentSwiftui, 5)],
        ),
        (
            "Apps/iOS/UITests/Journey.swift",
            "import XCTest\n\nfinal class Journey: XCTestCase {\n    func testTabs() {\n        let app = XCUIApplication()\n        // not app.tabBars: the iPad has none\n        app.buttons[\"tab.log\"].tap()\n    }\n}\n",
            &[],
        ),
    ];
    for (which, cases) in [("broken", &broken[..]), ("kept", &kept[..])] {
        let files = cases
            .iter()
            .fold(app(), |files, (path, text, _)| with(files, path, text));
        let mut found = drifts(&files);
        for (path, _, drifts) in cases {
            let here: Vec<_> = found.extract_if(.., |(_, file, _)| file == path).collect();
            let expected: Vec<_> = drifts
                .iter()
                .map(|(rule, line)| drift(*rule, path, Some(*line)))
                .collect();
            assert_eq!(here, expected, "{which}: {path}");
        }
        assert_eq!(found, [], "{which}: a drift in no case's file");
    }
}

#[test]
fn every_pattern_of_the_scan_compiles() {
    assert_eq!(crate::scan().len(), crate::SCAN.len());
}

#[test]
fn a_gate_that_runs_no_xcodebuild_test_drifts_and_one_through_a_script_does_not() {
    let plain = "#!/bin/sh\nset -eu\n# xcodebuild test, someday\nswift test\ntruefit check\n";
    assert_eq!(
        drifts(&with(app(), "gate.sh", plain)),
        vec![drift(Rule::RenderGate, "gate.sh", None)]
    );
    assert_eq!(
        drifts(&without(app(), "gate.sh")),
        vec![drift(Rule::RenderGate, "gate.sh", None)]
    );
    let gate = "#!/bin/sh\nset -eu\nscripts/screens.sh\ntruefit check\n";
    let script = "#!/bin/sh\ncd \"$(dirname \"$0\")/..\"\n\"$(dirname \"$0\")/run.sh\"\n";
    let run = "timeout 300 xcodebuild \\\n  -scheme Tally -derivedDataPath .build/d -clonedSourcePackagesDirPath .build/p \\\n  test\n";
    let through = with(with(app(), "gate.sh", gate), "scripts/screens.sh", script);
    assert_eq!(
        drifts(&with(through.clone(), "scripts/run.sh", run)),
        vec![]
    );
    assert_eq!(
        drifts(&with(through, "scripts/run.sh", "xcodebuild build\n")),
        vec![
            drift(Rule::RenderGate, "gate.sh", None),
            drift(Rule::GateIsolation, "scripts/run.sh", Some(1)),
        ]
    );
}

#[test]
fn a_test_target_in_no_scheme_drifts_from_scheme_tests() {
    let yml = text(&app(), "project.yml");
    let unschemed = yml.replacen(
        "\ntargets:\n",
        "\ntargets:\n  TallyUITests:\n    type: bundle.ui-testing\n    platform: iOS\n    sources: [Tests/UI]\n",
        1,
    );
    let line = unschemed
        .lines()
        .position(|line| line == "  TallyUITests:")
        .map(|index| index + 1);
    assert_eq!(
        drifts(&with(app(), "project.yml", &unschemed)),
        vec![drift(Rule::SchemeTests, "project.yml", line)]
    );
    let by_hand_app = with(without(app(), "project.yml"), PBXPROJ, &by_hand(true));
    assert_eq!(
        drifts(&with(by_hand_app.clone(), SCHEME, &scheme(false))),
        vec![drift(Rule::SchemeTests, PBXPROJ, Some(8))]
    );
    assert_eq!(drifts(&with(by_hand_app, SCHEME, &scheme(true))), vec![]);
}

#[test]
fn a_departure_with_its_adr_holds_and_one_without_drifts() {
    let pbxproj = "Tally.xcodeproj/project.pbxproj";
    let committed = with(app(), pbxproj, "// !$*UTF8*$!\n");
    let record = text(&app(), "agent-xcode.toml");
    let declared = format!(
        "{record}\n[[departure]]\nrule = \"pbxproj\"\nadr = \"docs/adr/0002-commit-the-project.md\"\n"
    );
    let departed = with(committed.clone(), "agent-xcode.toml", &declared);
    let line = declared
        .lines()
        .position(|line| line == "[[departure]]")
        .map(|index| index + 1);
    assert_eq!(
        drifts(&departed),
        vec![
            drift(Rule::Pbxproj, pbxproj, None),
            drift(Rule::Departure, "agent-xcode.toml", line),
        ]
    );
    let adr = with(departed, "docs/adr/0002-commit-the-project.md", "# Why\n");
    assert_eq!(drifts(&adr), vec![]);
    let unknown = declared.replace("\"pbxproj\"", "\"pbxprojs\"");
    let adr = with(committed, "docs/adr/0002-commit-the-project.md", "# Why\n");
    assert_eq!(
        drifts(&with(adr, "agent-xcode.toml", &unknown)),
        vec![
            drift(Rule::Pbxproj, pbxproj, None),
            drift(Rule::Departure, "agent-xcode.toml", line),
        ]
    );
}

#[test]
fn a_record_that_is_no_toml_drifts_from_departure_saying_why() {
    let files = with(app(), "agent-xcode.toml", "name = \n");
    let found = doctor(&files)
        .findings
        .into_iter()
        .find(|drift| drift.rule == Rule::Departure)
        .unwrap();
    assert!(
        found
            .finding
            .starts_with("agent-xcode.toml does not parse: "),
        "{found:?}"
    );
    assert!(found.fix.starts_with("make it TOML: "), "{found:?}");
}

/// The project file of a project made by hand, with no `project.yml`.
const PBXPROJ: &str = "Tally.xcodeproj/project.pbxproj";

/// Its shared scheme.
const SCHEME: &str = "Tally.xcodeproj/xcshareddata/xcschemes/Tally.xcscheme";

/// A `project.pbxproj` of an app target and its render tests, depending on
/// the local package `Packages/TallyKit` when `local`.
fn by_hand(local: bool) -> String {
    let package = if local {
        "/* Begin XCLocalSwiftPackageReference section */\n\t\tAB /* XCLocalSwiftPackageReference \"Packages/TallyKit\" */ = {\n\t\t\tisa = XCLocalSwiftPackageReference;\n\t\t\trelativePath = Packages/TallyKit;\n\t\t};\n/* End XCLocalSwiftPackageReference section */\n"
    } else {
        ""
    };
    format!(
        "// !$*UTF8*$!\n/* Begin PBXNativeTarget section */\n\t\tA1 /* TallyRenderTests */ = {{\n\t\t\tisa = PBXNativeTarget;\n\t\t\tname = TallyRenderTests;\n\t\t\tproductName = TallyRenderTests;\n\t\t\tproductReference = A2;\n\t\t\tproductType = \"com.apple.product-type.bundle.unit-test\";\n\t\t}};\n\t\tA3 /* Tally */ = {{\n\t\t\tisa = PBXNativeTarget;\n\t\t\tname = Tally;\n\t\t\tproductType = \"com.apple.product-type.application\";\n\t\t}};\n/* End PBXNativeTarget section */\n{package}"
    )
}

/// A shared scheme whose test action names the render tests when `tested`.
fn scheme(tested: bool) -> String {
    let testable = if tested {
        "      <TestableReference\n         skipped = \"NO\">\n         <BuildableReference\n            BuildableIdentifier = \"primary\"\n            BlueprintName = \"TallyRenderTests\"\n            ReferencedContainer = \"container:Tally.xcodeproj\">\n         </BuildableReference>\n      </TestableReference>\n"
    } else {
        ""
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Scheme>\n   <BuildAction>\n      <BuildableReference\n         BlueprintName = \"TallyRenderTests\">\n      </BuildableReference>\n   </BuildAction>\n   <TestAction\n      buildConfiguration = \"Debug\">\n      <Testables>\n{testable}      </Testables>\n   </TestAction>\n</Scheme>\n"
    )
}

/// The number of the first line of `text` that holds `part`.
fn line_with(text: &str, part: &str) -> Option<usize> {
    text.lines()
        .position(|line| line.contains(part))
        .map(|index| index + 1)
}

/// The logic package's manifest in the app `new` writes.
const MANIFEST: &str = "Packages/TallyKit/Package.swift";

#[test]
fn a_lowered_language_mode_drifts_and_swift_6_complete_does_not() {
    let yml = text(&app(), "project.yml");
    let five = yml.replace("SWIFT_VERSION: \"6.0\"", "SWIFT_VERSION: \"5.9\"");
    let line = line_with(&five, "SWIFT_VERSION");
    assert_eq!(
        drifts(&with(app(), "project.yml", &five)),
        vec![drift(Rule::LanguageMode, "project.yml", line)]
    );
    let minimal = yml.replace(
        "SWIFT_STRICT_CONCURRENCY: complete",
        "SWIFT_STRICT_CONCURRENCY: minimal",
    );
    let line = line_with(&minimal, "SWIFT_STRICT_CONCURRENCY");
    assert_eq!(
        drifts(&with(app(), "project.yml", &minimal)),
        vec![drift(Rule::LanguageMode, "project.yml", line)]
    );
    let manifest = text(&app(), MANIFEST);
    let old_tools = manifest.replace("swift-tools-version: 6.0", "swift-tools-version: 5.9");
    assert_eq!(
        drifts(&with(app(), MANIFEST, &old_tools)),
        vec![drift(Rule::LanguageMode, MANIFEST, Some(1))]
    );
    let lowered = manifest.replace(
        "            name: \"TallyKit\",\n",
        "            name: \"TallyKit\", swiftSettings: [.unsafeFlags([\"-strict-concurrency=minimal\"])],\n",
    );
    let modes = manifest.replace("    ]\n)", "    ],\n    swiftLanguageModes: [.v5, .v6]\n)");
    assert_eq!(
        drifts(&with(app(), MANIFEST, &lowered)),
        vec![drift(
            Rule::LanguageMode,
            MANIFEST,
            line_with(&lowered, "unsafeFlags")
        )]
    );
    assert_eq!(
        drifts(&with(app(), MANIFEST, &modes)),
        vec![drift(
            Rule::LanguageMode,
            MANIFEST,
            line_with(&modes, "swiftLanguageModes")
        )]
    );
    let kept = manifest.replace("    ]\n)", "    ],\n    swiftLanguageModes: [.v6]\n)");
    let said = format!("{yml}# SWIFT_VERSION: 5 was the old mode\n");
    assert_eq!(drifts(&with(app(), MANIFEST, &kept)), vec![]);
    assert_eq!(drifts(&with(app(), "project.yml", &said)), vec![]);
}

#[test]
fn a_package_platform_other_than_the_deployment_target_drifts() {
    let manifest = text(&app(), MANIFEST);
    let line = line_with(&manifest, "platforms:");
    let older = manifest.replace(".iOS(\"18.0\")", ".iOS(.v17)");
    assert_eq!(
        drifts(&with(app(), MANIFEST, &older)),
        vec![drift(Rule::DeploymentTarget, MANIFEST, line)]
    );
    let yml = text(&app(), "project.yml");
    let whole = yml.replace("    iOS: \"18.0\"\n", "    iOS: 19\n");
    assert_eq!(
        drifts(&with(app(), "project.yml", &whole)),
        vec![drift(Rule::DeploymentTarget, MANIFEST, line)]
    );
    let same = manifest.replace(".iOS(\"18.0\")", ".iOS(.v18)");
    assert_eq!(drifts(&with(app(), MANIFEST, &same)), vec![]);
    let yml = text(&app(), "project.yml").replace("    macOS: \"15.0\"\n", "");
    let other_mac = manifest.replace(".macOS(\"15.0\")", ".macOS(.v14)");
    let ios_only = with(app(), "project.yml", &yml);
    assert_eq!(drifts(&with(ios_only, MANIFEST, &other_mac)), vec![]);
}

#[test]
fn an_available_of_one_platform_drifts_only_in_an_app_for_both() {
    let path = "Apps/Shared/Glass.swift";
    let one = "import SwiftUI\n\nfunc glass() -> Bool {\n    if #available(iOS 26, *) { return true }\n    return false\n}\n";
    let both = made("ios,macos", "swiftui", "");
    assert_eq!(
        drifts(&with(both.clone(), path, one)),
        vec![drift(Rule::AvailablePlatforms, path, Some(4))]
    );
    let named = one.replace("iOS 26, *", "iOS 26, macOS 26, *");
    assert_eq!(drifts(&with(both, path, &named)), vec![]);
    assert_eq!(drifts(&with(app(), path, one)), vec![]);
}

/// `files` with a file at `path` of `size` bytes whose text is not read.
fn sized(mut files: Vec<File>, path: &str, size: u64) -> Vec<File> {
    files.push(File {
        path: String::from(path),
        text: None,
        size,
        executable: false,
    });
    files
}

#[test]
fn a_storyboard_or_a_xib_drifts_but_one_vendored() {
    let board = "Apps/iOS/LaunchScreen.storyboard";
    let xib = "Apps/iOS/Cell.xib";
    let files = sized(sized(app(), board, 900), xib, 400);
    assert_eq!(
        drifts(&files),
        vec![
            drift(Rule::Storyboard, xib, None),
            drift(Rule::Storyboard, board, None),
        ]
    );
    assert_eq!(drifts(&sized(app(), "Pods/Kit/Kit.xib", 400)), vec![]);
}

#[test]
fn a_committed_model_or_large_file_drifts_and_a_small_one_does_not() {
    let package = "Models/Net.mlpackage";
    let files = sized(app(), &format!("{package}/Manifest.json"), 600);
    let files = sized(files, &format!("{package}/Data/weights.bin"), 600);
    let files = sized(files, "Models/Old.mlmodel", 600);
    let files = sized(files, "Resources/net.bin", 6 * 1024 * 1024);
    assert_eq!(
        drifts(&files),
        vec![
            drift(Rule::CommittedData, "Models/Net.mlpackage", None),
            drift(Rule::CommittedData, "Models/Old.mlmodel", None),
            drift(Rule::CommittedData, "Resources/net.bin", None),
        ]
    );
    assert_eq!(
        drifts(&sized(app(), "Resources/icon.png", 5 * 1024 * 1024)),
        vec![]
    );
}

/// The app `new` writes, with its gate's last line `last`.
fn gated(last: &str) -> Vec<File> {
    let gate = format!("{}{last}\n", text(&app(), "gate.sh"));
    with(app(), "gate.sh", &gate)
}

#[test]
fn an_xcodebuild_run_sharing_its_build_or_simulator_drifts() {
    let gate = text(&app(), "gate.sh");
    let line = gate.lines().count() + 1;
    let bare = "xcodebuild build -scheme Tally -derivedDataPath .build/x";
    assert_eq!(
        drifts(&gated(bare)),
        vec![drift(Rule::GateIsolation, "gate.sh", Some(line))]
    );
    let named = "xcodebuild test -scheme Tally -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath .build/x -clonedSourcePackagesDirPath .build/p";
    assert_eq!(
        drifts(&gated(named)),
        vec![drift(Rule::GateIsolation, "gate.sh", Some(line))]
    );
    let asked = "xcodebuild -version\necho \"xcodebuild build failed\"\n# xcodebuild build";
    assert_eq!(drifts(&gated(asked)), vec![]);
}

#[test]
fn a_gate_on_the_booted_simulator_drifts_and_one_that_leases_does_not() {
    let gate = text(&app(), "gate.sh");
    assert!(gate.contains("simhangar lease --holder $$"), "{gate}");
    assert_eq!(drifts(&app()), vec![]);
    // Only `simhangar release` releases a lease: a trap that shuts the
    // device down, or no trap at all, leaves it leased, and the lease drifts.
    let trap = gate
        .lines()
        .find(|line| line.starts_with("trap ") && line.contains("simhangar release"))
        .unwrap();
    for (case, unreleased) in [
        (
            "shut down",
            gate.replace("simhangar release", "xcrun simctl shutdown"),
        ),
        ("no trap", gate.replace(&format!("{trap}\n"), "")),
    ] {
        let lease = unreleased
            .lines()
            .position(|line| line.starts_with("lease=$(simhangar lease"))
            .unwrap();
        assert_eq!(
            drifts(&with(app(), "gate.sh", &unreleased)),
            vec![drift(Rule::GateIsolation, "gate.sh", Some(lease + 1))],
            "{case}"
        );
    }
    let line = gate.lines().count() + 1;
    for booted in [
        "xcrun simctl install booted build/Tally.app",
        "xcodebuild test -scheme Tally -destination id=booted -derivedDataPath .build/x -clonedSourcePackagesDirPath .build/p",
    ] {
        assert_eq!(
            drifts(&gated(booted)),
            vec![drift(Rule::GateIsolation, "gate.sh", Some(line))],
            "{booted}"
        );
    }
    assert_eq!(
        drifts(&gated("echo \"no simctl install booted here\"")),
        vec![]
    );
}

#[test]
fn a_gate_that_signs_with_an_identity_drifts_and_ad_hoc_does_not() {
    let line = text(&app(), "gate.sh").lines().count() + 1;
    let signed = "xcodebuild build -derivedDataPath .build/x -clonedSourcePackagesDirPath .build/p CODE_SIGN_IDENTITY=\"Apple Development\"";
    assert_eq!(
        drifts(&gated(signed)),
        vec![drift(Rule::GateSigning, "gate.sh", Some(line))]
    );
    assert_eq!(
        drifts(&gated("security import identity.p12 -k gate.keychain")),
        vec![drift(Rule::GateSigning, "gate.sh", Some(line))]
    );
    let ad_hoc = signed.replace("\"Apple Development\"", "-");
    assert_eq!(drifts(&gated(&ad_hoc)), vec![]);
}

#[test]
fn a_gate_script_run_and_not_executable_drifts_and_one_sourced_does_not() {
    let mut files = gated("scripts/screens.sh\n. scripts/env.sh");
    files = with(files, "scripts/screens.sh", "#!/bin/sh\n");
    files = with(files, "scripts/env.sh", "export A=1\n");
    for file in &mut files {
        if file.path != "scripts/screens.sh" {
            file.executable = file.path.ends_with(".sh") && file.path != "scripts/env.sh";
        } else {
            file.executable = false;
        }
    }
    assert_eq!(
        drifts(&files),
        vec![drift(Rule::GateExecutable, "scripts/screens.sh", None)]
    );
    for file in &mut files {
        file.executable = file.path == "scripts/screens.sh" || file.path == "gate.sh";
    }
    assert_eq!(drifts(&files), vec![]);
    let plain = files
        .into_iter()
        .map(|file| File {
            executable: false,
            ..file
        })
        .collect::<Vec<_>>();
    assert_eq!(
        drifts(&plain),
        vec![
            drift(Rule::GateExecutable, "gate.sh", None),
            drift(Rule::GateExecutable, "scripts/screens.sh", None),
        ]
    );
}

/// The app `new` writes, depending on swift-snapshot-testing.
fn snapshotting() -> Vec<File> {
    let yml = text(&app(), "project.yml").replacen(
        "packages:\n",
        "packages:\n  SnapshotTesting:\n    url: https://github.com/pointfreeco/swift-snapshot-testing\n    from: 1.18.0\n",
        1,
    );
    with(app(), "project.yml", &yml)
}

/// `record` with a `[[dependency]]` named `name`, its `license` `license`.
fn declaring(files: Vec<File>, name: &str, license: &str) -> Vec<File> {
    let record = format!(
        "{}\n[[dependency]]\nname = \"{name}\"\nwhy = \"Apple's frameworks have no image diffing\"\nlicense = \"{license}\"\n",
        text(&app(), "agent-xcode.toml")
    );
    with(files, "agent-xcode.toml", &record)
}

#[test]
fn snapshot_testing_without_record_never_in_the_gate_drifts() {
    let declared = declaring(snapshotting(), "SnapshotTesting", "MIT");
    assert_eq!(
        drifts(&declared),
        vec![drift(Rule::SnapshotRecord, "gate.sh", None)]
    );
    let gate = text(&app(), "gate.sh").replacen(
        "set -euo pipefail\n",
        "set -euo pipefail\nexport SNAPSHOT_TESTING_RECORD=never\n",
        1,
    );
    assert_eq!(drifts(&with(declared, "gate.sh", &gate)), vec![]);
}

#[test]
fn a_third_party_package_undeclared_drifts_and_apples_or_one_declared_do_not() {
    let yml = text(&snapshotting(), "project.yml");
    let gate = text(&app(), "gate.sh").replacen(
        "set -euo pipefail\n",
        "set -euo pipefail\nexport SNAPSHOT_TESTING_RECORD=never\n",
        1,
    );
    let undeclared = with(snapshotting(), "gate.sh", &gate);
    assert_eq!(
        drifts(&undeclared),
        vec![drift(
            Rule::ThirdParty,
            "project.yml",
            line_with(&yml, "  SnapshotTesting:")
        )]
    );
    let manifest = text(&app(), MANIFEST).replace(
        "    products:",
        "    dependencies: [\n        .package(url: \"https://github.com/apple/swift-algorithms.git\", from: \"1.2.0\"),\n        .package(url: \"https://github.com/pointfreeco/swift-case-paths\", from: \"1.0.0\"),\n    ],\n    products:",
    );
    let both = with(
        declaring(undeclared, "SnapshotTesting", "MIT"),
        MANIFEST,
        &manifest,
    );
    assert_eq!(
        drifts(&both),
        vec![drift(
            Rule::ThirdParty,
            MANIFEST,
            line_with(&manifest, "swift-case-paths")
        )]
    );
    let unlicensed = declaring(with(app(), MANIFEST, &manifest), "swift-case-paths", " ");
    let record = text(&unlicensed, "agent-xcode.toml");
    assert_eq!(
        drifts(&unlicensed),
        vec![drift(
            Rule::ThirdParty,
            "agent-xcode.toml",
            line_with(&record, "[[dependency]]")
        )]
    );
    // One an Xcode project made by hand fetches is named by the last part of
    // its URL, at its line there.
    let fetching = format!(
        "{}/* Begin XCRemoteSwiftPackageReference section */\n\t\tAC /* XCRemoteSwiftPackageReference \"swift-case-paths\" */ = {{\n\t\t\tisa = XCRemoteSwiftPackageReference;\n\t\t\trepositoryURL = \"https://github.com/pointfreeco/swift-case-paths.git\";\n\t\t}};\n/* End XCRemoteSwiftPackageReference section */\n",
        by_hand(true)
    );
    let by_hand_app = with(without(app(), "project.yml"), PBXPROJ, &fetching);
    let by_hand_app = with(by_hand_app, SCHEME, &scheme(true));
    assert_eq!(
        drifts(&by_hand_app),
        vec![drift(
            Rule::ThirdParty,
            PBXPROJ,
            line_with(&fetching, "repositoryURL")
        )]
    );
    assert_eq!(
        drifts(&declaring(by_hand_app, "swift-case-paths", "MIT")),
        vec![]
    );
}

#[test]
fn gcd_drifts_unless_in_a_comment_or_departed_from() {
    let path = "Apps/iOS/Old.swift";
    let old = "import Foundation\n\nlet queue = DispatchQueue(label: \"q\")\nlet done = DispatchSemaphore(value: 0)\nlet group = DispatchGroup()\nfunc later() { DispatchQueue.main.async { } }\n";
    assert_eq!(
        drifts(&with(app(), path, old)),
        (3..=6)
            .map(|line| drift(Rule::Gcd, path, Some(line)))
            .collect::<Vec<_>>()
    );
    let commented =
        "import Foundation\n\n// DispatchQueue was here.\nlet x = 1 // not a DispatchGroup\n";
    assert_eq!(drifts(&with(app(), path, commented)), vec![]);
    let record = "[[departure]]\nrule = \"gcd\"\nadr = \"docs/adr/0002-gcd.md\"\n";
    let departed = with(
        with(with(app(), path, old), "agent-xcode.toml", record),
        "docs/adr/0002-gcd.md",
        "# The camera delegate keeps its queue\n",
    );
    assert_eq!(drifts(&departed), vec![]);
}

#[test]
fn swift_testing_breaks_drift_and_their_keeping_does_not() {
    let path = "Packages/TallyKit/Tests/TallyKitTests/CountTests.swift";
    let broken = "import Testing\n@testable import TallyKit\n\nstruct CountTests {\n    func setUp() {}\n\n    @Test func testAdds() {\n        #expect(!Count().isEmpty)\n    }\n\n    @Test(arguments: [1, 2])\n    func testEach(n: Int) {}\n}\n";
    assert_eq!(
        drifts(&with(app(), path, broken)),
        [5, 7, 8, 12]
            .into_iter()
            .map(|line| drift(Rule::SwiftTesting, path, Some(line)))
            .collect::<Vec<_>>()
    );
    let kept = "import Testing\n@testable import TallyKit\n\nstruct CountTests {\n    init() {}\n\n    func testHelper() {}\n\n    @Test func adds() {\n        #expect(Count().isEmpty == false)\n        #expect(1 != 2)\n        // #expect(!x) shows no value.\n    }\n}\n";
    assert_eq!(drifts(&with(app(), path, kept)), vec![]);
    let journey = "Apps/iOS/UITests/Journey.swift";
    let xctest =
        "import XCTest\n\nfinal class Journey: XCTestCase {\n    override func setUp() {}\n}\n";
    assert_eq!(drifts(&with(app(), journey, xctest)), vec![]);
}

/// The app `new --with store` writes, its store's sources in `STORE`.
fn stored() -> Vec<File> {
    made("ios,macos", "swiftui", "store")
}

/// Where `new --with store` writes the store's sources.
const STORE: &str = "Packages/TallyKit/Sources/TallyKit/Store";

#[test]
fn a_model_no_versioned_schema_lists_drifts_and_one_listed_does_not() {
    let path = "Packages/TallyKit/Sources/TallyKit/Note.swift";
    let loose = "import SwiftData\n\n// @Model class Old {}\n@Model\npublic final class Note {\n    public var text = \"\"\n}\n";
    assert_eq!(
        drifts(&with(stored(), path, loose)),
        vec![drift(Rule::SwiftdataVersion, path, Some(4))]
    );
    let schema = format!("{STORE}/StoreSchemaV1.swift");
    let listed = text(&stored(), &schema).replace(
        "{ [SavedCount.self] }",
        "{\n        [\n            SavedCount.self,\n            Note.self,\n        ]\n    }",
    );
    let both = with(with(stored(), path, loose), &schema, &listed);
    assert_eq!(drifts(&both), vec![]);
}

#[test]
fn models_with_no_migration_plan_drift_at_the_first_model() {
    let plan = format!("{STORE}/StoreMigrationPlan.swift");
    assert_eq!(
        drifts(&without(stored(), &plan)),
        vec![drift(
            Rule::SwiftdataVersion,
            &format!("{STORE}/StoreSchemaV1.swift"),
            Some(12)
        )]
    );
    let commented = "// enum Plan: SchemaMigrationPlan {}\n";
    let only_a_comment = with(without(stored(), &plan), &plan, commented);
    assert_eq!(drifts(&only_a_comment).len(), 1);
    assert_eq!(drifts(&without(app(), &plan)), vec![]);
}

#[test]
fn a_container_made_with_no_migration_plan_drifts_and_one_with_it_does_not() {
    let path = "Apps/iOS/TallyApp.swift";
    let bare = "import SwiftData\nimport SwiftUI\n\nlet container = try! ModelContainer(\n    for: Schema([SavedCount.self]),\n    configurations: []\n)\n\nstruct Root: View {\n    var body: some View { Text(\"\").modelContainer(for: SavedCount.self) }\n}\n";
    assert_eq!(
        drifts(&with(stored(), path, bare)),
        vec![
            drift(Rule::SwiftdataVersion, path, Some(4)),
            drift(Rule::SwiftdataVersion, path, Some(10)),
        ]
    );
    let planned = "import SwiftData\nimport SwiftUI\n\nlet container = try! ModelContainer(\n    for: Schema(versionedSchema: StoreSchemaV1.self),\n    migrationPlan: StoreMigrationPlan.self,\n    configurations: [ModelConfiguration(isStoredInMemoryOnly: f(x))]\n)\n\nstruct Root: View {\n    // .modelContainer(for: SavedCount.self) is what not to write.\n    var body: some View { Text(\"\").modelContainer(container) }\n}\n";
    assert_eq!(drifts(&with(stored(), path, planned)), vec![]);
    let mlx = "import MLXLMCommon\n\nlet model = ModelContainer(context: context)\n";
    assert_eq!(drifts(&with(stored(), "Apps/iOS/Model.swift", mlx)), vec![]);
}

#[test]
fn a_module_opening_sqlite_with_no_user_version_drifts_and_one_reading_it_does_not() {
    let path = "Packages/TallyKit/Sources/TallyKit/Index.swift";
    let open = "import SQLite3\n\nfunc open(_ path: String) -> OpaquePointer? {\n    var db: OpaquePointer?\n    sqlite3_open_v2(path, &db, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE, nil)\n    return db // user_version is not read here\n}\n";
    let other = "Packages/TallyKit/Sources/TallyIndex/Version.swift";
    let elsewhere = "let read = \"PRAGMA user_version\"\n";
    assert_eq!(
        drifts(&with(with(app(), path, open), other, elsewhere)),
        vec![drift(Rule::SqliteVersion, path, Some(5))]
    );
    let breaks = "Packages/TallyKit/Tests/TallyKitTests/Broken.swift";
    let broken =
        "import SQLite3\nfunc breakIt(_ db: inout OpaquePointer?) { sqlite3_open(\"x\", &db) }\n";
    assert_eq!(drifts(&with(app(), breaks, broken)), vec![]);
    let migrations = "Packages/TallyKit/Sources/TallyKit/Migrations.swift";
    let versioned =
        "let current = \"PRAGMA user_version\"\nlet set = \"PRAGMA USER_VERSION = 2\"\n";
    assert_eq!(
        drifts(&with(with(app(), path, open), migrations, versioned)),
        vec![]
    );
}

/// The app `new` writes, its gate.sh put back at skeleton `gate` and its
/// Layout.swift at `layout`; and that file's path.
fn at_skeletons(gate: u32, layout: u32) -> (Vec<File>, String) {
    use agent_xcode_core::{MARK, SKELETON};
    let files = app();
    let current = format!("{MARK}{SKELETON}, ");
    let text_of_gate = text(&files, "gate.sh");
    assert!(text_of_gate.contains(&current), "{text_of_gate}");
    let older = text_of_gate.replacen(&current, &format!("{MARK}{gate}, "), 1);
    let swift = files
        .iter()
        .find(|file| file.path.ends_with("Layout.swift"))
        .map(|file| file.path.clone())
        .unwrap();
    let layout = text(&files, &swift).replacen(&current, &format!("{MARK}{layout}, "), 1);
    (with(with(files, "gate.sh", &older), &swift, &layout), swift)
}

#[test]
fn an_app_behind_the_skeleton_is_debt_and_next_schedules_one_upgrade_beside_another_finding() {
    use agent_xcode_core::SKELETON;
    let (files, swift) = at_skeletons(SKELETON - 1, 6);
    let board = "Apps/iOS/LaunchScreen.storyboard";
    let judged = doctor(&sized(files, board, 900));
    assert_eq!(
        places(&judged.findings),
        [drift(Rule::Storyboard, board, None)],
        "behind is no finding"
    );
    assert_eq!(
        places(&judged.debt),
        [
            drift(Rule::SkeletonVersion, &swift, Some(1)),
            drift(Rule::SkeletonVersion, "gate.sh", Some(2)),
        ]
    );
    for version in [SKELETON - 1, SKELETON] {
        let said = format!("skeleton {version}");
        assert!(judged.debt[1].finding.contains(&said), "{judged:?}");
    }
    assert!(judged.debt[1].fix.contains("`agent-xcode upgrade`"));
    let tasks = crate::tasks(&judged);
    assert_eq!(
        tasks
            .iter()
            .map(|task| (task.kind.as_str(), task.files.clone()))
            .collect::<Vec<_>>(),
        [
            ("drift-storyboard", vec![String::from(board)]),
            (
                "drift-skeleton_version",
                vec![swift, String::from("gate.sh")]
            ),
        ],
        "one upgrade clears both files, and only them"
    );
    assert!(
        tasks[1].steps.contains("`agent-xcode upgrade`"),
        "{tasks:?}"
    );
}

/// A file headed the old way (`generated by agent-xcode, do not edit`), at
/// an older skeleton: as written it is the skeleton's, `upgrade`'s to
/// rewrite; edited under it, `upgrade` leaves it, and doctor's fix gives
/// the two ways out.
#[test]
fn a_file_edited_under_the_old_header_is_named_with_both_ways_out() {
    use agent_xcode_core::{MARK, OLD_MARK, SKELETON, TELLS};
    let files = app();
    let swift = files
        .iter()
        .find(|file| file.path.ends_with("Layout.swift"))
        .map(|file| file.path.clone())
        .unwrap();
    let written = text(&files, &swift);
    let (header, rest) = written.split_once('\n').unwrap();
    let hash = header
        .split_once(&format!("{MARK}{SKELETON}, "))
        .and_then(|(_, after)| after.strip_suffix(&format!(": {TELLS}")))
        .unwrap();
    let old = format!("// {OLD_MARK}{}, {hash}\n{rest}", SKELETON - 1);
    let judged = doctor(&with(files.clone(), &swift, &old));
    assert_eq!(
        places(&judged.debt),
        [drift(Rule::SkeletonVersion, &swift, Some(1))]
    );
    assert!(!judged.debt[0].finding.contains("edited"), "{judged:?}");
    assert!(judged.debt[0].fix.starts_with("run `agent-xcode upgrade`"));

    let edited = doctor(&with(files, &swift, &format!("{old}// mine\n")));
    assert_eq!(
        places(&edited.debt),
        [drift(Rule::SkeletonVersion, &swift, Some(1))]
    );
    let drift = &edited.debt[0];
    assert!(
        drift.finding.contains("edited under its header"),
        "{drift:?}"
    );
    for way in [
        "delete its header line",
        &format!("delete {swift} and run `agent-xcode upgrade`"),
    ] {
        assert!(drift.fix.contains(way), "{way}: {}", drift.fix);
    }
}

#[test]
fn a_rule_a_newer_skeleton_brought_is_debt_in_an_app_at_an_older_one_and_fails_once_it_takes_it() {
    use agent_xcode_core::SKELETON;
    let brought = Rule::RequiredReason.since();
    let uptime = "Apps/iOS/Uptime.swift";
    let app = with(
        made("ios", "swiftui", ""),
        uptime,
        "let up = ProcessInfo.processInfo.systemUptime\n",
    );
    let record = text(&app, "agent-xcode.toml");
    let made_at = format!("skeleton = {SKELETON}\n");
    assert!(record.contains(&made_at), "{record}");
    let at = |version: u32| {
        let recorded = record.replace(&made_at, &format!("skeleton = {version}\n"));
        doctor(&with(app.clone(), "agent-xcode.toml", &recorded))
    };

    let places = |drifts: &[agent_xcode_core::Drift]| {
        drifts
            .iter()
            .map(|drift| (drift.rule, drift.file.clone(), drift.line))
            .collect::<Vec<_>>()
    };
    let found = vec![drift(Rule::RequiredReason, uptime, Some(1))];

    let behind = at(brought - 1);
    assert_eq!(behind.findings, vec![], "not taken yet, it fails nothing");
    assert_eq!(places(&behind.debt), found);
    let debt = &behind.debt[0];
    for said in [
        format!("skeleton {brought} brought"),
        format!("skeleton {}", brought - 1),
    ] {
        assert!(debt.finding.contains(&said), "{said}: {debt:?}");
    }
    assert!(debt.fix.contains("PrivacyInfo.xcprivacy"), "{debt:?}");
    let tasks = crate::tasks(&behind);
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    assert_eq!(tasks[0].kind, "drift-required_reason");
    assert_eq!(tasks[0].files, [uptime]);

    let taken = at(brought);
    assert_eq!(taken.debt, vec![]);
    assert_eq!(places(&taken.findings), found, "taken, it fails the gate");

    // An app no record says the skeleton of is held to every rule.
    let unrecorded = doctor(&without(app.clone(), "agent-xcode.toml"));
    assert!(
        unrecorded
            .findings
            .iter()
            .any(|drift| drift.rule == Rule::RequiredReason),
        "{unrecorded:?}"
    );
}

#[test]
fn each_rule_is_brought_by_the_skeleton_its_help_says() {
    use agent_help::Table;
    use agent_xcode_core::{
        PRIVACY_SKELETON, REQUIRED_SKELETON, SUPPORT_SKELETON, TRUEFIT_SKELETON,
    };
    let mut brought = [0, 0, 0];
    for entry in Rule::ENTRIES {
        let rule: Rule = serde_json::from_value(serde_json::json!(entry.name)).unwrap();
        let held = if entry
            .markdown
            .contains("Brought by skeleton {const:PRIVACY_SKELETON}.")
        {
            brought[0] += 1;
            PRIVACY_SKELETON
        } else if entry
            .markdown
            .contains("Brought by skeleton {const:SUPPORT_SKELETON}.")
        {
            brought[1] += 1;
            SUPPORT_SKELETON
        } else if entry
            .markdown
            .contains("Brought by skeleton {const:TRUEFIT_SKELETON}.")
        {
            brought[2] += 1;
            TRUEFIT_SKELETON
        } else {
            REQUIRED_SKELETON
        };
        assert_eq!(rule.since(), held, "{}", entry.name);
    }
    assert_eq!(
        brought,
        [6, 1, 1],
        "the privacy rules, support_contract and truefit_check"
    );
}

#[test]
fn a_file_below_the_required_skeleton_is_a_finding_and_one_at_it_debt() {
    use agent_xcode_core::SKELETON;
    let (files, swift) = at_skeletons(SKELETON - 1, 6);
    let repo = crate::Repo { files: &files };
    // Skeleton SKELETON - 1 marked required: Layout.swift at 6 is below it,
    // gate.sh at it.
    let (below, debt) = crate::skeleton_version(&repo, SKELETON - 1);
    assert_eq!(
        below
            .iter()
            .map(|drift| (drift.rule, drift.file.clone(), drift.line))
            .collect::<Vec<_>>(),
        vec![drift(Rule::SkeletonVersion, &swift, Some(1))]
    );
    assert!(below[0].finding.contains("must take at once"), "{below:?}");
    assert_eq!(
        debt.iter()
            .map(|drift| drift.file.as_str())
            .collect::<Vec<_>>(),
        ["gate.sh"]
    );
    let judged = Judged {
        findings: below,
        debt,
    };
    let tasks = crate::tasks(&judged);
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    assert_eq!(tasks[0].files, [swift.as_str(), "gate.sh"]);
}

/// The events generated from the tracking plan.
const TRACKED: &str = "Packages/TallyKit/Sources/TallyKit/Telemetry/TrackedEvents.swift";

/// The tracking plan's drifts and the privacy manifest's, two rules of one
/// app: each app here breaks both, and is held to every drift it makes.
#[test]
fn events_the_plan_no_longer_generates_and_collected_data_other_than_the_inventory_drift() {
    let app = made("ios", "swiftui", "l10n,consent,telemetry");
    let plan = text(&app, "tracking-plan.yaml");
    let inventory = text(&app, "data-inventory.yaml");
    let manifest = text(&app, PRIVACY);
    let crash = line_with(&manifest, "NSPrivacyCollectedDataTypeCrashData");

    let grown = with(
        app.clone(),
        "tracking-plan.yaml",
        &format!("{plan}  app_closed:\n    description: The app went to the background.\n"),
    );
    let linked = with(
        grown,
        "data-inventory.yaml",
        &inventory.replacen(
            "linked_to_user: false\n    tracking: false\n    retention_days: 90",
            "linked_to_user: true\n    tracking: false\n    retention_days: 90",
            1,
        ),
    );
    assert_eq!(
        drifts(&linked),
        [
            drift(Rule::TelemetryPlan, TRACKED, None),
            drift(Rule::CollectedData, PRIVACY, crash),
        ],
        "an event more in the plan; data linked to the user in the inventory alone"
    );

    let edited = with(
        app.clone(),
        TRACKED,
        &format!(
            "{}\nextension TrackedEvent {{ public static let mine = 1 }}\n",
            text(&app, TRACKED)
        ),
    );
    let purposed = with(
        edited,
        "data-inventory.yaml",
        &inventory.replace(
            "purposes: [app_functionality]",
            "purposes: [app_functionality, analytics]",
        ),
    );
    assert_eq!(
        drifts(&purposed),
        [
            drift(Rule::TelemetryPlan, TRACKED, None),
            drift(Rule::CollectedData, PRIVACY, crash),
        ],
        "the events edited; a purpose more in the inventory alone"
    );

    let extra = with(
        without(app.clone(), TRACKED),
        PRIVACY,
        &manifest.replace(
            "NSPrivacyCollectedDataTypeCrashData",
            "NSPrivacyCollectedDataTypeDeviceID",
        ),
    );
    let device = line_with(&text(&extra, PRIVACY), "NSPrivacyCollectedDataTypeDeviceID");
    assert_eq!(
        drifts(&extra),
        [
            drift(Rule::TelemetryPlan, TRACKED, None),
            drift(Rule::CollectedData, PRIVACY, None),
            drift(Rule::CollectedData, PRIVACY, device),
        ],
        "the events missing; a type declared that the inventory lacks, for one it has"
    );

    let broken = with(
        without(app.clone(), PRIVACY),
        "tracking-plan.yaml",
        &plan.replace("type: string", "type: text"),
    );
    let judged = doctor(&broken);
    let consent = "Packages/TallyKit/Sources/TallyKit/Consent.swift";
    assert_eq!(
        places(&judged.findings),
        [
            drift(Rule::TelemetryPlan, "tracking-plan.yaml", None),
            drift(
                Rule::RequiredReason,
                consent,
                line_with(&text(&app, consent), "UserDefaults")
            ),
            drift(Rule::CollectedData, "data-inventory.yaml", None),
        ],
        "a plan that breaks its format; no privacy manifest"
    );
    assert!(
        judged.findings[0]
            .finding
            .contains("events.app_opened.properties.platform.type: `text`"),
        "{judged:?}"
    );
    assert_eq!(
        drifts(&without(app, "data-inventory.yaml")),
        [drift(Rule::TelemetryPlan, "data-inventory.yaml", None)]
    );

    // A plan in an app not made `--with telemetry` is the app's own.
    let plain = with(
        made("ios", "swiftui", ""),
        "tracking-plan.yaml",
        "events: 1\n",
    );
    assert_eq!(drifts(&plain), []);
}

/// The declarations generated from the SDK and data inventories.
const DECLARED: &str = "Packages/TallyKit/Sources/TallyKit/Compliance/Declared.swift";

/// The editions sample of the slow gate: consent, telemetry and compliance
/// in China's edition, with the accounts, purchases, support and push.
const EVERYTHING: &str =
    "l10n,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn";

#[test]
fn an_app_with_consent_telemetry_and_compliance_keeps_the_privacy_rules() {
    assert_eq!(
        doctor(&made_editions(EVERYTHING)),
        Judged {
            findings: vec![],
            debt: vec![]
        }
    );
    let one = made(
        "ios,macos",
        "swiftui",
        "l10n,consent,auth,push,telemetry,compliance",
    );
    assert_eq!(drifts(&one), []);
}

/// The privacy manifest `new` writes.
const PRIVACY: &str = "Apps/Shared/PrivacyInfo.xcprivacy";

/// Each drift of `files` of `rule`: its file and its line.
fn of(rule: Rule, files: &[File]) -> Vec<(String, Option<usize>)> {
    drifts(files)
        .into_iter()
        .filter(|(found, _, _)| *found == rule)
        .map(|(_, file, line)| (file, line))
        .collect()
}

/// `(file, line)`.
fn place(file: &str, line: Option<usize>) -> (String, Option<usize>) {
    (String::from(file), line)
}

#[test]
fn a_required_reason_api_undeclared_drifts_and_one_declared_or_in_a_test_does_not() {
    let app = made("ios", "swiftui", "l10n,consent");
    let manifest = text(&app, PRIVACY);
    let undeclared = with(
        app.clone(),
        PRIVACY,
        &manifest.replace(
            "NSPrivacyAccessedAPICategoryUserDefaults",
            "NSPrivacyAccessedAPICategoryDiskSpace",
        ),
    );
    let consent = "Packages/TallyKit/Sources/TallyKit/Consent.swift";
    let first = line_with(&text(&app, consent), "UserDefaults");
    assert_eq!(
        of(Rule::RequiredReason, &undeclared),
        [place(consent, first)]
    );
    let no_reason = with(
        app.clone(),
        PRIVACY,
        &manifest.replace("<string>CA92.1</string>", ""),
    );
    assert_eq!(
        of(Rule::RequiredReason, &no_reason),
        [place(consent, first)]
    );

    let uptime = "let up = ProcessInfo.processInfo.systemUptime\n";
    let shipped = with(app.clone(), "Apps/iOS/Uptime.swift", uptime);
    assert_eq!(
        of(Rule::RequiredReason, &shipped),
        [place("Apps/iOS/Uptime.swift", Some(1))]
    );
    let tested = with(
        app.clone(),
        "Packages/TallyKit/Tests/TallyKitTests/UptimeTests.swift",
        uptime,
    );
    assert_eq!(of(Rule::RequiredReason, &tested), []);
    let commented = with(
        app.clone(),
        "Apps/iOS/Uptime.swift",
        &format!("// {uptime}"),
    );
    assert_eq!(of(Rule::RequiredReason, &commented), []);

    // An app that calls none needs no manifest.
    assert_eq!(of(Rule::RequiredReason, &made("ios", "swiftui", "")), []);

    let embedded = with(
        app.clone(),
        "Frameworks/Maps.xcframework/Info.plist",
        "<plist/>",
    );
    assert_eq!(
        of(Rule::RequiredReason, &embedded),
        [place("Frameworks/Maps.xcframework", None)]
    );
    let carried = with(
        embedded,
        "Frameworks/Maps.xcframework/ios-arm64/Maps.framework/PrivacyInfo.xcprivacy",
        "<plist/>",
    );
    assert_eq!(of(Rule::RequiredReason, &carried), []);
}

/// A `Package.resolved` of format 2 pinning each of `identities`, the
/// runtime first.
fn resolved(identities: &[&str]) -> String {
    let mut pins = vec![String::from(
        r#"{ "identity" : "agent-xcode", "kind" : "remoteSourceControl", "location" : "https://github.com/sunfmin/agent-xcode", "state" : { "revision" : "0123456" } }"#,
    )];
    for identity in identities {
        pins.push(format!(
            r#"{{ "identity" : "{identity}", "kind" : "remoteSourceControl", "location" : "https://github.com/example/{identity}.git", "state" : {{ "version" : "1.0.0" }} }}"#
        ));
    }
    format!(
        "{{\n  \"pins\" : [\n    {}\n  ],\n  \"version\" : 2\n}}\n",
        pins.join(",\n    ")
    )
}

/// The SDK inventory against what is generated from it and against what
/// is pinned, two rules of one app, each app here held to every drift it
/// makes.
#[test]
fn declarations_not_generated_now_and_pins_other_than_the_sdk_inventory_drift() {
    let app = made("ios", "swiftui", "l10n,consent,auth,telemetry,compliance");
    let pinned = "Tally.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved";
    let sdks = text(&app, "sdk-inventory.yaml");
    let declarations = drift(Rule::ComplianceDeclarations, DECLARED, None);
    assert_eq!(
        drifts(&app),
        [],
        "with no Package.resolved nothing is held to the pins"
    );

    let kept = with(
        with(app.clone(), pinned, &resolved(&["googlesignin-ios"])),
        "data-inventory.yaml",
        &text(&app, "data-inventory.yaml").replace("retention_days: 90", "retention_days: 30"),
    );
    assert_eq!(
        drifts(&kept),
        std::slice::from_ref(&declarations),
        "the data inventory changed; each SDK pinned"
    );

    let more = with(
        app.clone(),
        pinned,
        &resolved(&["googlesignin-ios", "appauth-ios"]),
    );
    let line = line_with(&text(&more, pinned), "\"appauth-ios\"");
    assert_eq!(
        drifts(&without(more.clone(), DECLARED)),
        [
            declarations.clone(),
            drift(Rule::SdkInventory, pinned, line)
        ],
        "the declarations missing; a package pinned that is no SDK of the inventory"
    );
    // An SDK named as its package is pinned is that package.
    let named = with(
        more,
        "sdk-inventory.yaml",
        &format!(
            "{sdks}  - name: AppAuth-iOS\n    developer: OpenID Foundation\n    version: '1'\n    purpose: OAuth.\n    collects: []\n    privacy_policy: https://openid.net/privacy\n"
        ),
    );
    assert_eq!(
        drifts(&named),
        [declarations],
        "an SDK more in the inventory, named as its package"
    );

    // Format 1 writes no identity: it is the last part of the URL, without
    // `.git`, lowercased.
    let format_1 = |url: &str| {
        format!(
            r#"{{ "object" : {{ "pins" : [ {{ "package" : "GoogleSignIn", "repositoryURL" : "{url}", "state" : {{ "version" : "1.0.0" }} }} ] }}, "version" : 1 }}"#
        )
    };
    for url in [
        "https://github.com/google/GoogleSignIn-iOS.git",
        "https://github.com/google/GoogleSignIn-iOS/",
    ] {
        assert_eq!(
            drifts(&with(app.clone(), pinned, &format_1(url))),
            [],
            "the SDK pinned by {url} alone"
        );
    }

    let gone = with(app.clone(), pinned, &resolved(&[]));
    let line = line_with(&sdks, "package: googlesignin-ios");
    assert_eq!(
        drifts(&gone),
        [drift(Rule::SdkInventory, "sdk-inventory.yaml", line)],
        "an SDK whose package none pins"
    );

    let broken = with(
        app,
        "sdk-inventory.yaml",
        &sdks.replace("collects: [name,", "collects: [names,"),
    );
    let judged = doctor(&broken);
    assert_eq!(
        places(&judged.findings),
        [drift(
            Rule::ComplianceDeclarations,
            "sdk-inventory.yaml",
            None
        )]
    );
    assert!(
        judged.findings[0]
            .finding
            .contains("sdks[0].collects: `names`"),
        "{judged:?}"
    );

    // An inventory in an app not made `--with compliance` is the app's own,
    // and its pins are held to none.
    let plain = with(
        with(
            made("ios", "swiftui", "l10n,consent,auth"),
            pinned,
            &resolved(&["appauth-ios"]),
        ),
        "sdk-inventory.yaml",
        "sdks: 1\n",
    );
    assert_eq!(drifts(&plain), []);
}

/// The editions app's two rules: a purpose string is translated into each
/// language, and an edition kept in the country links no overseas SDK. That
/// the app as made keeps both is
/// [`an_app_with_consent_telemetry_and_compliance_keeps_the_privacy_rules`].
#[test]
fn an_untranslated_purpose_string_and_an_overseas_sdk_kept_in_the_country_drift() {
    let app = made_editions(EVERYTHING);
    let info = "Apps/Editions/cn/Info.plist";
    let camera = "<key>NSCameraUsageDescription</key>\n\t<string>Photograph a meal.</string>\n";
    let asked = with(
        app.clone(),
        info,
        &text(&app, info).replacen("<key>", &format!("{camera}\t<key>"), 1),
    );
    let record = text(&app, "agent-xcode.toml");
    // `asked`, its `[residency]` keeping `editions` in the country and
    // listing `overseas`.
    let residing = |editions: &str, overseas: &str| {
        let residency =
            format!("{record}\n[residency]\neditions = [{editions}]\noverseas = [{overseas}]\n");
        with(asked.clone(), "agent-xcode.toml", &residency)
    };
    let sdks = text(&app, "sdk-inventory.yaml");

    let project = text(&app, "project.yml").replacen("        ASSETCATALOG_COMPILER_APPICON_NAME", "        INFOPLIST_KEY_NSMicrophoneUsageDescription: Speak a meal.\n        ASSETCATALOG_COMPILER_APPICON_NAME", 1);
    let judged = doctor(&with(
        residing(r#""cn""#, r#""GoogleSignIn""#),
        "project.yml",
        &project,
    ));
    let camera_line = line_with(&text(&asked, info), "NSCameraUsageDescription");
    let microphone_line = line_with(&project, "NSMicrophoneUsageDescription");
    let google = line_with(&sdks, "name: GoogleSignIn");
    assert_eq!(
        places(&judged.findings),
        [
            drift(Rule::UsageDescription, info, camera_line),
            drift(Rule::UsageDescription, "project.yml", microphone_line),
            drift(Rule::OverseasSdk, "sdk-inventory.yaml", google),
        ]
    );
    assert!(
        judged.findings[0]
            .finding
            .contains("no translation in zh-Hans"),
        "{judged:?}"
    );

    // A language two String Catalogs share is named once.
    let second = r#"{ "sourceLanguage" : "en", "strings" : { "Eat" : { "localizations" : { "zh-Hans" : { "stringUnit" : { "state" : "translated", "value" : "吃" } } } } }, "version" : "1.0" }"#;
    let shared = doctor(&with(
        asked.clone(),
        "Apps/Editions/cn/Localizable.xcstrings",
        second,
    ));
    let found = shared
        .findings
        .iter()
        .find(|one| one.rule == Rule::UsageDescription)
        .unwrap();
    assert!(
        found.finding.contains("no translation in zh-Hans, which"),
        "{found:?}"
    );

    // Translated in a String Catalog; linked by the global edition alone,
    // the SDK stays out of China's.
    let catalog = r#"{ "sourceLanguage" : "en", "strings" : { "NSCameraUsageDescription" : { "localizations" : { "zh-Hans" : { "stringUnit" : { "state" : "translated", "value" : "拍一张餐食的照片。" } } } } }, "version" : "1.0" }"#;
    let global = with(
        residing(r#""cn""#, r#""GoogleSignIn""#),
        "sdk-inventory.yaml",
        &sdks.replace(
            "    package: googlesignin-ios\n",
            "    package: googlesignin-ios\n    editions: [global]\n",
        ),
    );
    let found = drifts(&with(global, "Apps/Shared/InfoPlist.xcstrings", catalog));
    for rule in [Rule::UsageDescription, Rule::OverseasSdk] {
        assert!(found.iter().all(|(one, _, _)| *one != rule), "{found:?}");
    }

    // Translated in a .strings file; an edition and an SDK that are none of
    // the app's.
    let wrong = with(
        residing(r#""hk""#, r#""Maps""#),
        "Apps/Shared/zh-Hans.lproj/InfoPlist.strings",
        "\"NSCameraUsageDescription\" = \"拍一张餐食的照片。\";\n",
    );
    let line = line_with(&text(&wrong, "agent-xcode.toml"), "[residency]");
    assert_eq!(
        drifts(&wrong),
        [
            drift(Rule::OverseasSdk, "agent-xcode.toml", line),
            drift(Rule::OverseasSdk, "agent-xcode.toml", line),
        ]
    );

    // A `[residency]` with no inventory to say which SDKs an edition links
    // drifts at `[residency]`, its fix to take `compliance`.
    let uninventoried = without(
        residing(r#""cn""#, r#""GoogleSignIn""#),
        "sdk-inventory.yaml",
    );
    let line = line_with(&text(&uninventoried, "agent-xcode.toml"), "[residency]");
    assert_eq!(
        of(Rule::OverseasSdk, &uninventoried),
        [place("agent-xcode.toml", line)]
    );
    let judged = doctor(&uninventoried);
    let found = judged
        .findings
        .iter()
        .find(|one| one.rule == Rule::OverseasSdk)
        .unwrap();
    assert!(found.finding.contains("no sdk-inventory.yaml"), "{found:?}");
    assert!(
        found.fix.contains("agent-xcode add compliance"),
        "{found:?}"
    );

    // An app of one language has nothing to translate it into.
    let one = made("ios", "swiftui", "l10n,consent,auth");
    let info = "Apps/Shared/Info.plist";
    let asked = with(
        one.clone(),
        info,
        &text(&one, info).replacen("<key>", &format!("{camera}\t<key>"), 1),
    );
    assert_eq!(of(Rule::UsageDescription, &asked), []);
}

#[test]
fn a_tracking_prompt_in_an_app_that_tracks_no_one_drifts() {
    let app = made("ios", "swiftui", "l10n,consent,auth,telemetry");
    let info = "Apps/Shared/Info.plist";
    let prompt = "<key>NSUserTrackingUsageDescription</key>\n\t<string>Ads.</string>\n";
    let asked = with(
        app.clone(),
        info,
        &text(&app, info).replacen("<key>", &format!("{prompt}\t<key>"), 1),
    );
    let line = line_with(&text(&asked, info), "NSUserTrackingUsageDescription");
    assert_eq!(of(Rule::TrackingDescription, &asked), [place(info, line)]);

    let tracking = with(
        asked.clone(),
        PRIVACY,
        &text(&app, PRIVACY).replacen(
            "<key>NSPrivacyTracking</key>\n\t<false/>",
            "<key>NSPrivacyTracking</key>\n\t<true/>",
            1,
        ),
    );
    assert_eq!(of(Rule::TrackingDescription, &tracking), []);
    let inventoried = with(
        asked,
        "data-inventory.yaml",
        &text(&app, "data-inventory.yaml").replacen("tracking: false", "tracking: true", 1),
    );
    assert_eq!(of(Rule::TrackingDescription, &inventoried), []);
}

#[test]
fn a_client_sending_support_feedback_as_json_is_the_older_contract_and_debt_before_skeleton_25() {
    let server = "Packages/TallyKit/Sources/TallyKit/Support/SupportServer.swift";
    let older = "extension AuthClient {\n    // Sends \"support/feedback\" as JSON.\n    func submit() async throws {\n        _ = try await answer(\"support/feedback\", fields)\n    }\n}\n";
    assert_eq!(
        drifts(&with(app(), server, older)),
        [drift(Rule::SupportContract, server, Some(4))]
    );
    let current = format!("{older}let form = \"multipart/form-data\"\n");
    assert_eq!(drifts(&with(app(), server, &current)), vec![]);
    let test = "Packages/TallyKit/Tests/TallyKitTests/SupportTests.swift";
    assert_eq!(drifts(&with(app(), test, older)), vec![]);

    let app = with(app(), server, older);
    let record = text(&app, "agent-xcode.toml");
    let made_at = format!("skeleton = {}\n", agent_xcode_core::SKELETON);
    let behind = record.replace(&made_at, "skeleton = 24\n");
    let judged = doctor(&with(app, "agent-xcode.toml", &behind));
    assert_eq!(
        judged.findings,
        vec![],
        "an app at skeleton 24 fails nothing"
    );
    assert_eq!(judged.debt.len(), 1, "{judged:?}");
    assert!(
        judged.debt[0].fix.contains("`agent-xcode upgrade`"),
        "{judged:?}"
    );
}

#[test]
fn a_gate_that_runs_no_truefit_check_drifts_and_one_that_says_it_in_a_comment_still_does() {
    let gate = text(&app(), "gate.sh");
    assert!(gate.contains("\ntruefit check\n"), "{gate}");
    for older in [
        gate.replace("\ntruefit check\n", "\ntruefit contract\n"),
        gate.replace("\ntruefit check\n", "\n# truefit check\n"),
        gate.replace("\ntruefit check\n", "\necho truefit check\n"),
    ] {
        assert_eq!(
            drifts(&with(app(), "gate.sh", &older)),
            vec![drift(Rule::TruefitCheck, "gate.sh", None)]
        );
    }
    let script = "#!/bin/sh\nset -eu\n./target/debug/truefit check\n";
    let delegated = gate.replace("\ntruefit check\n", "\n./scripts/fits.sh\n");
    let delegated = with(app(), "gate.sh", &delegated);
    assert_eq!(drifts(&with(delegated, "scripts/fits.sh", script)), vec![]);
}

#[test]
fn a_test_listing_piped_into_another_command_drifts_and_one_alone_does_not() {
    let toml = text(&app(), "truefit.toml");
    let written = toml
        .split_inclusive('\n')
        .find(|line| line.starts_with("tests = "));
    let alone = written.unwrap();
    let piped = toml.replace(
        alone,
        "tests = \"swift test list --package-path Packages/TallyKit 2>/dev/null | sed 's|/|::|'\"\n",
    );
    assert_eq!(
        drifts(&as_read(with(app(), "truefit.toml", &piped))),
        vec![drift(
            Rule::TruefitCheck,
            "truefit.toml",
            line_with(&piped, "tests = ")
        )]
    );
    let failing = toml.replace(
        alone,
        "tests = \"set -o pipefail; swift test list --package-path Packages/TallyKit | sort\"\n",
    );
    assert_eq!(drifts(&with(app(), "truefit.toml", &failing)), vec![]);
    let either = toml.replace(
        alone,
        "tests = \"swift test list --package-path Packages/TallyKit || exit 1\"\n",
    );
    assert_eq!(drifts(&with(app(), "truefit.toml", &either)), vec![]);

    let app = with(app(), "truefit.toml", &piped);
    let record = text(&app, "agent-xcode.toml");
    let made_at = format!("skeleton = {}\n", agent_xcode_core::SKELETON);
    let behind = record.replace(&made_at, "skeleton = 35\n");
    let judged = doctor(&with(app, "agent-xcode.toml", &behind));
    assert_eq!(
        judged.findings,
        vec![],
        "an app at skeleton 35 fails nothing"
    );
    assert_eq!(
        places(&judged.debt),
        [drift(
            Rule::TruefitCheck,
            "truefit.toml",
            line_with(&piped, "tests = ")
        )]
    );
}
