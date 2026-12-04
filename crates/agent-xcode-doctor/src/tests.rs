//! Each rule against a repository that keeps it and one that drifts from it.
//! The repository that keeps every rule is the one `agent-xcode new` writes;
//! each drift is made by changing one file of it, or by a project made by
//! hand.

use agent_xcode_core::{New, Rule};
use agent_xcode_skeleton::{Target, plan};

use crate::{File, doctor};

/// The repository `agent-xcode new Tally --platforms <platforms> --ui <ui>
/// --with <with>`
/// writes.
fn made(platforms: &str, ui: &str, with: &str) -> Vec<File> {
    let new = New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from(ui),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::from(with),
        languages: String::new(),
        dry_run: true,
    };
    plan(&new, "Tally", Target::Missing, "0123456")
        .unwrap()
        .into_iter()
        .map(|file| File {
            path: file.path,
            text: Some(file.contents),
        })
        .collect()
}

/// The iOS app `new` writes by default.
fn app() -> Vec<File> {
    made("ios", "swiftui", "")
}

/// `files` with the file at `path` holding `text`, added or replaced.
fn with(mut files: Vec<File>, path: &str, text: &str) -> Vec<File> {
    files.retain(|file| file.path != path);
    files.push(File {
        path: String::from(path),
        text: Some(String::from(text)),
    });
    files
}

/// `files` without the file at `path`.
fn without(mut files: Vec<File>, path: &str) -> Vec<File> {
    files.retain(|file| file.path != path);
    files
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
    doctor(files)
        .into_iter()
        .map(|drift| (drift.rule, drift.file, drift.line))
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
    ] {
        let app = made(platforms, ui, with);
        assert_eq!(doctor(&app), vec![], "{platforms} {ui} {with}");
    }
}

#[test]
fn a_repository_with_no_project_drifts_from_project() {
    let files = vec![File {
        path: String::from("README.md"),
        text: None,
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

#[test]
fn a_ui_framework_imported_in_the_package_drifts_and_in_the_app_does_not() {
    let source = "import Foundation\n@preconcurrency import struct SwiftUI.Color\n";
    let kit = "Packages/TallyKit/Sources/TallyKit/Tint.swift";
    assert_eq!(
        drifts(&with(app(), kit, source)),
        vec![drift(Rule::UiImport, kit, Some(2))]
            .into_iter()
            .chain([drift(Rule::UnsafeConcurrency, kit, Some(2))])
            .collect::<Vec<_>>()
    );
    assert_eq!(
        drifts(&with(app(), kit, "import Foundation\n// import UIKit\n")),
        vec![]
    );
    assert_eq!(
        drifts(&with(app(), "Apps/iOS/Tint.swift", "import UIKit\n")),
        vec![]
    );
}

#[test]
fn an_escape_from_the_checker_with_no_comment_drifts_and_one_commented_does_not() {
    let path = "Packages/TallyKit/Sources/TallyKit/Box.swift";
    let bare = "import Foundation\n\nfinal class Box: @unchecked Sendable {\n    nonisolated(unsafe) static var shared = 0 // read only on the main thread\n}\n";
    assert_eq!(
        drifts(&with(app(), path, bare)),
        vec![drift(Rule::UnsafeConcurrency, path, Some(3))]
    );
    let said = "import Foundation\n\n// Safe: every access holds `lock`.\nfinal class Box: @unchecked Sendable {\n    /* the lock */\n    nonisolated(unsafe) static var shared = 0\n}\n";
    assert_eq!(drifts(&with(app(), path, said)), vec![]);
}

#[test]
fn an_api_the_scan_finds_drifts_but_in_a_comment_or_another_name() {
    let path = "Apps/iOS/Old.swift";
    let old = "import SwiftUI\n\nstruct Old: View {\n    var body: some View {\n        NavigationView { Text(\"a\").foregroundColor(.red) }\n    }\n}\n";
    assert_eq!(
        drifts(&with(app(), path, old)),
        vec![drift(Rule::CurrentSwiftui, path, Some(5))]
    );
    let fine =
        "import XCTest\n\n// NavigationView was here.\nlet shot = XCUIScreen.main.screenshot()\n";
    assert_eq!(drifts(&with(app(), path, fine)), vec![]);
}

#[test]
fn every_pattern_of_the_scan_compiles() {
    assert_eq!(crate::scan().len(), crate::SCAN.len());
}

#[test]
fn a_gate_that_runs_no_xcodebuild_test_drifts_and_one_through_a_script_does_not() {
    let plain = "#!/bin/sh\nset -eu\n# xcodebuild test, someday\nswift test\n";
    assert_eq!(
        drifts(&with(app(), "gate.sh", plain)),
        vec![drift(Rule::RenderGate, "gate.sh", None)]
    );
    assert_eq!(
        drifts(&without(app(), "gate.sh")),
        vec![drift(Rule::RenderGate, "gate.sh", None)]
    );
    let gate = "#!/bin/sh\nset -eu\nscripts/screens.sh\n";
    let script = "#!/bin/sh\ncd \"$(dirname \"$0\")/..\"\n\"$(dirname \"$0\")/run.sh\"\n";
    let run = "timeout 300 xcodebuild \\\n  -scheme Tally \\\n  test\n";
    let through = with(with(app(), "gate.sh", gate), "scripts/screens.sh", script);
    assert_eq!(
        drifts(&with(through.clone(), "scripts/run.sh", run)),
        vec![]
    );
    assert_eq!(
        drifts(&with(through, "scripts/run.sh", "xcodebuild build\n")),
        vec![drift(Rule::RenderGate, "gate.sh", None)]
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
fn a_package_test_with_xctest_drifts_and_a_ui_test_does_not() {
    let path = "Packages/TallyKit/Tests/TallyKitTests/OldTests.swift";
    let old = "import XCTest\n\nfinal class OldTests: XCTestCase {}\n";
    assert_eq!(
        drifts(&with(app(), path, old)),
        vec![drift(Rule::Xctest, path, Some(1))]
    );
    assert_eq!(drifts(&with(app(), "Tests/UI/Journey.swift", old)), vec![]);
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
