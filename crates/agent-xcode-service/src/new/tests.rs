use std::path::PathBuf;

use agent_xcode_core::{Answer, New};
use agent_xcode_skeleton::{File, Place, Target};

use super::{new, on_path, place, promises, run, target, to_mark, unpinned, write};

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
fn only_a_build_outside_git_is_a_finding_that_the_runtime_is_unpinned() {
    let finding = unpinned("unpinned-not-a-release-build-outside-git").unwrap();
    assert!(
        finding.fix.starts_with("set `revision:`"),
        "{}",
        finding.fix
    );
    assert_eq!(unpinned("0123456789abcdef0123456789abcdef01234567"), None);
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
    // The repository's ADRs, wherever a `docs/adr` holds them, from its root.
    for adr in ["docs/adr/0004-four.md", "server/docs/adr/0002-two.md"] {
        let path = root.join(adr);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "# A decision\n").unwrap();
    }
    std::fs::write(root.join("docs/notes.md"), "# Notes\n").unwrap();
    run(&root, "git", &["add", "--all"], "").unwrap();
    let outside = scratch("place-outside");
    let found = (
        place(&root.join("apps")),
        place(&root.join("apps/Tally/inner")),
        place(&outside.join("apps")),
    );
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::remove_dir_all(&outside).unwrap();
    let adrs = vec![
        String::from("docs/adr/0004-four.md"),
        String::from("server/docs/adr/0002-two.md"),
    ];
    let at = |path: &str| Place {
        path: String::from(path),
        adrs: adrs.clone(),
    };
    assert_eq!(
        found,
        (Some(at("apps")), Some(at("apps/Tally/inner")), None)
    );
}

#[test]
fn an_app_that_cannot_be_written_writes_nothing_and_says_where_first() {
    let root = scratch("unwritable");
    let file = root.join("file");
    std::fs::write(&file, "mine\n").unwrap();
    let dir = file.join("Tally");
    let answer = new(&New {
        name: String::from("Tally"),
        dir: Some(dir.display().to_string()),
        platforms: String::from("ios"),
        ui: String::from("swiftui"),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::new(),
        editions: String::new(),
        languages: String::new(),
        openapi: String::new(),
        in_repo: false,
        dry_run: false,
    });
    std::fs::remove_dir_all(&root).unwrap();
    let Answer::New { written, findings } = answer else {
        panic!("not a new app's answer: {answer:?}");
    };
    assert!(written.is_empty(), "{written:?}");
    assert!(
        findings[0]
            .finding
            .starts_with(&format!("{} could not be written: ", dir.display())),
        "{}",
        findings[0].finding
    );
    assert!(findings[0].fix.contains("writable"), "{}", findings[0].fix);
}

/// A file that cannot be written after others were (its parent is one of
/// them) fails the write, and nothing of the app is left, there or beside.
#[test]
fn a_write_that_fails_midway_leaves_nothing_behind() {
    let root = scratch("midway");
    let files = ["held", "held/under"].map(|path| File {
        path: String::from(path),
        contents: String::from("written\n"),
        executable: false,
    });
    let written = write(&root.join("Tally"), &files);
    let left = std::fs::read_dir(&root).unwrap().count();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(written.is_err());
    assert_eq!(left, 0);
}

#[test]
fn each_unmarked_promise_is_a_finding_that_marks_it_by_its_hash() {
    let dir = std::path::Path::new("Tally");
    let findings = to_mark(
        dir,
        r#"{"candidates":{"unmarked":[{"hash":"ab12","source":"docs/adr/0001-sync.md:7","sentence":"Sync never loses an edit."}]}}"#,
        "mark it",
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0].finding,
        "truefit finds a promise to mark at docs/adr/0001-sync.md:7: Sync never loses an edit."
    );
    assert!(
        findings[0]
            .fix
            .starts_with("`truefit promise --mark ab12 promise` and register it"),
        "{}",
        findings[0].fix
    );
    assert!(
        findings[0]
            .fix
            .ends_with("or `truefit promise --mark ab12 not`"),
        "{}",
        findings[0].fix
    );
    let none = to_mark(dir, "{}", "mark it");
    assert_eq!(none.len(), 1);
    assert_eq!(none[0].fix, "in Tally, mark it");
    assert!(
        none[0]
            .finding
            .starts_with("`truefit promise` in Tally answered no candidates"),
        "{}",
        none[0].finding
    );
}
