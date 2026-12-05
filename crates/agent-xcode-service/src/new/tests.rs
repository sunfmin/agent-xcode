use std::path::PathBuf;

use agent_xcode_skeleton::Target;

use super::{on_path, place, promises, run, target};

/// A directory of its own for one test, empty.
fn scratch(test: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("agent-xcode-service-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn the_target_is_missing_a_file_empty_or_not() {
    let root = scratch("target");
    let empty = root.join("empty");
    std::fs::create_dir(&empty).unwrap();
    let full = root.join("full");
    std::fs::create_dir(&full).unwrap();
    std::fs::write(full.join("kept"), "mine\n").unwrap();
    let file = root.join("file");
    std::fs::write(&file, "mine\n").unwrap();
    let found = [
        target(&root.join("missing")),
        target(&file),
        target(&empty),
        target(&full),
    ];
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        found,
        [
            Target::Missing,
            Target::File,
            Target::Empty,
            Target::NotEmpty
        ]
    );
}

#[test]
fn a_program_is_on_the_path_only_when_a_directory_of_it_holds_it() {
    assert!(on_path("sh"));
    assert!(!on_path("agent-xcode-no-such-program"));
}

#[test]
fn a_failed_program_is_told_by_its_last_line_that_says_something() {
    let dir = scratch("run");
    let failed = run(
        &dir,
        "sh",
        &["-c", "echo early >&2; echo last >&2; echo >&2; exit 3"],
        "do it by hand",
    );
    std::fs::remove_dir_all(&dir).unwrap();
    let finding = failed.unwrap_err();
    assert!(finding.finding.ends_with(": last"), "{}", finding.finding);
    assert!(finding.fix.ends_with(", do it by hand"), "{}", finding.fix);
}

#[test]
fn truefit_that_cannot_run_is_a_finding() {
    let findings = promises(&std::env::temp_dir().join("agent-xcode-service-no-such-dir"));
    assert_eq!(findings.len(), 1);
    assert!(
        findings[0].finding.starts_with("`truefit promise` failed"),
        "{}",
        findings[0].finding
    );
}

/// A git repository of its own for one test, with one commit.
fn repository(test: &str) -> PathBuf {
    let root = scratch(test);
    for args in [
        &["init", "--quiet"][..],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "root",
        ][..],
    ] {
        run(&root, "git", args, "").unwrap();
    }
    root
}

#[test]
fn a_place_is_the_path_from_the_repository_s_root_even_before_it_exists() {
    let root = repository("place");
    std::fs::create_dir(root.join("apps")).unwrap();
    let outside = scratch("place-outside");
    let found = (
        place(&root.join("apps")),
        place(&root.join("apps/Tally/inner")),
        place(&outside.join("apps")),
    );
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::remove_dir_all(&outside).unwrap();
    assert_eq!(
        found,
        (
            Some(String::from("apps")),
            Some(String::from("apps/Tally/inner")),
            None
        )
    );
}
