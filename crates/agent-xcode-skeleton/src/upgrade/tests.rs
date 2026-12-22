use std::collections::BTreeMap;

use agent_xcode_core::{New, OLD_MARK, Refusal};

use super::{Upgraded, upgrade};
use crate::template::{hash, header};
use crate::{Document, File, MARK, Target, VERSION, plan};

/// An app's files, by path.
type Tree = BTreeMap<String, String>;

/// What `new` writes for `platforms`, `ui`, `with` and, when `in_repo`, into
/// a subdirectory of a repository, its runtime at `abc123`; `with` may end
/// in `|<editions>`, its `--editions`.
fn made(platforms: &str, ui: &str, with: &str, in_repo: bool) -> Tree {
    let (with, editions) = with.split_once('|').unwrap_or((with, ""));
    let asked = New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from(ui),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::from(with),
        editions: String::from(editions),
        languages: String::new(),
        openapi: String::new(),
        in_repo,
        dry_run: false,
    };
    let document = with.contains("api").then(|| {
        Ok(Document {
            source: String::from("https://api.example/openapi.json"),
            version: String::from("0.1.0"),
            contents: String::from("{\"openapi\":\"3.1.0\",\"paths\":{}}"),
        })
    });
    let place = in_repo.then(|| crate::Place {
        path: String::from("apps"),
        adrs: Vec::new(),
    });
    plan(
        &asked,
        "Tally",
        Target::Missing,
        "abc123",
        document,
        place.as_ref(),
    )
    .unwrap()
    .into_iter()
    .map(|file| (file.path, file.contents))
    .collect()
}

/// `body`, the file at `path`, headed as skeleton 2 headed it: `body` is
/// what skeleton 2 wrote, so its hash is the header's.
fn headed_by_2(path: &str, body: &str) -> String {
    let comment = if path.ends_with(".swift") { "//" } else { "#" };
    let header = format!("{comment} {OLD_MARK}2, {:016x}\n", hash(body));
    match body.split_once('\n') {
        Some((shebang, rest)) if shebang.starts_with("#!") => format!("{shebang}\n{header}{rest}"),
        _ => format!("{header}{body}"),
    }
}

/// `tree` as an app made from skeleton 2 holds it: each headed file as
/// skeleton 2 wrote it, a line short of today's, `Layout.swift` missing (2
/// had none), the runtime pinned to an older commit, and the record at 2.
fn aged(tree: &Tree) -> Tree {
    let mut old = Tree::new();
    for (path, contents) in tree {
        let aged = if contents.contains(MARK) {
            if path.ends_with("Layout.swift") {
                continue;
            }
            let (_, _, _, body) = header(contents).unwrap();
            let lines: Vec<&str> = body.split_inclusive('\n').collect();
            let shorter: String = lines[..lines.len() - 1].concat();
            headed_by_2(path, &shorter)
        } else {
            contents
                .replace(&format!("skeleton = {VERSION}\n"), "skeleton = 2\n")
                .replace("revision: abc123", "revision: old000")
                .replace("revision: \"abc123\"", "revision: \"old000\"")
        };
        old.insert(path.clone(), aged);
    }
    old
}

/// Runs `upgrade` on `tree`, its runtime at `abc123`.
fn upgraded(tree: &Tree) -> Upgraded {
    let read = |path: &str| tree.get(path).cloned();
    upgrade(
        "Tally",
        tree.get("agent-xcode.toml").map(String::as_str),
        Some("abc123"),
        &read,
    )
    .unwrap()
}

/// `tree` with `files` written into it.
fn written(tree: &Tree, files: &[File]) -> Tree {
    let mut tree = tree.clone();
    for file in files {
        tree.insert(file.path.clone(), file.contents.clone());
    }
    tree
}

const CHOICES: [(&str, &str, &str, bool); 16] = [
    ("ios", "swiftui", "", false),
    ("macos", "swiftui", "", false),
    ("ios,macos", "native", "", false),
    ("ios,macos", "swiftui", "store,l10n", false),
    ("ios,macos", "native", "l10n", false),
    ("ios", "swiftui", "api", false),
    ("ios", "swiftui", "l10n", true),
    ("ios,macos", "swiftui", "appstore,l10n", false),
    ("ios,macos", "native", "l10n,appstore@cn|global,cn", false),
    (
        "ios,macos",
        "swiftui",
        "l10n,consent,auth,auth-cn@cn,support,push|global,cn",
        false,
    ),
    (
        "ios,macos",
        "swiftui",
        "l10n,consent,auth,auth-cn@cn,telemetry,compliance@cn|global,cn",
        false,
    ),
    ("ios,macos", "swiftui", "l10n,consent", false),
    ("ios", "swiftui", "api,l10n,consent|global,cn", false),
    ("ios,macos", "swiftui", "l10n,auth,purchase", false),
    (
        "ios,macos",
        "swiftui",
        "l10n,consent,telemetry|global,cn",
        false,
    ),
    ("ios,macos", "swiftui", "l10n,auth,support|global,cn", false),
];

/// The skeleton's version and the hash of what `new` writes for each of
/// [`CHOICES`] at it: `upgrade` reads a file as the skeleton's by the version
/// its record holds, so what `new` writes changes only with the version
/// (docs/adr/0006-upgrade-brings-an-app-to-the-current-skeleton.md).
const WRITTEN_AT: (u32, &str) = (42, "ee0e4fb90989eb68");

/// What `new` writes for each of [`CHOICES`] changes only with the
/// skeleton's version, [`WRITTEN_AT`]. An app skeleton 2 made, upgraded, is
/// file for file what `new` writes now, for each UI, platform and
/// capability, in a repository of its own and in a subdirectory of one; run
/// again, it writes nothing.
#[test]
fn an_old_app_upgraded_is_what_new_writes_now() {
    let made: Vec<_> = CHOICES
        .into_iter()
        .map(|(platforms, ui, with, in_repo)| {
            (
                (platforms, ui, with, in_repo),
                made(platforms, ui, with, in_repo),
            )
        })
        .collect();
    let mut all = String::new();
    for (path, contents) in made.iter().flat_map(|(_, now)| now) {
        all.push_str(&format!("{path}\0{contents}\0"));
    }
    let at = (VERSION, format!("{:016x}", hash(&all)));
    assert_eq!(
        (at.0, at.1.as_str()),
        WRITTEN_AT,
        "what `new` writes changed at skeleton {VERSION}: raise SKELETON in agent-xcode-core's lib.rs by one, then set WRITTEN_AT to the pair this test answers then"
    );
    for ((platforms, ui, with, in_repo), now) in made {
        let old = aged(&now);
        assert_ne!(old, now);
        let Upgraded { files, findings } = upgraded(&old);
        assert_eq!(findings, [], "{platforms} {ui} {with}");
        assert_eq!(
            files.last().unwrap().path,
            "agent-xcode.toml",
            "the record last"
        );
        let after = written(&old, &files);
        assert_eq!(after, now, "{platforms} {ui} {with} {in_repo}");
        assert_eq!(
            upgraded(&after),
            Upgraded::default(),
            "current: nothing to write"
        );
    }
}

/// Killed after any of its writes, `upgrade` run again ends where one
/// uninterrupted run does.
#[test]
fn a_run_killed_midway_is_finished_by_the_next() {
    let now = made("ios,macos", "swiftui", "api", false);
    let old = aged(&now);
    let files = upgraded(&old).files;
    for done in 0..files.len() {
        let killed = written(&old, &files[..done]);
        let after = written(&killed, &upgraded(&killed).files);
        assert_eq!(after, now, "killed after {done} of {}", files.len());
    }
}

/// A file edited under its header, and one the app made its own, are never
/// written: each is a finding. One its own but as the skeleton writes it is
/// neither.
#[test]
fn an_edited_file_and_the_app_s_own_are_left_and_named() {
    let now = made("ios", "swiftui", "l10n", false);
    let mut old = aged(&now);
    let gate = old["gate.sh"].clone();
    old.insert(String::from("gate.sh"), format!("{gate}echo mine\n"));
    let languages = "Tests/Render/Layout/Languages.swift";
    old.insert(String::from(languages), String::from("// mine\n"));
    let Upgraded { files, findings } = upgraded(&old);
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert!(
        !paths.contains(&"gate.sh") && !paths.contains(&languages),
        "{paths:?}"
    );
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(
        findings[0]
            .finding
            .contains("Tally/gate.sh was edited under its header")
    );
    for way in [
        "delete its header line",
        "delete Tally/gate.sh and run `agent-xcode upgrade`",
    ] {
        assert!(findings[0].fix.contains(way), "{way}: {}", findings[0].fix);
    }
    assert!(
        findings[1]
            .finding
            .contains("Languages.swift is the app's own")
    );

    let (_, _, _, body) = header(&now[languages]).unwrap();
    old.insert(String::from(languages), body);
    let findings = upgraded(&old).findings;
    assert_eq!(
        findings.len(),
        1,
        "an own file as the skeleton writes it: {findings:?}"
    );
}

/// A pin `upgrade` cannot find is a finding naming the line `new` writes;
/// built at no commit, it moves no pin and says so.
#[test]
fn a_pin_it_cannot_find_and_no_commit_are_findings() {
    let now = made("ios", "swiftui", "api", false);
    let mut old = aged(&now);
    old.insert(String::from("project.yml"), String::from("name: Tally\n"));
    let findings = upgraded(&old).findings;
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0]
            .finding
            .contains("Tally/project.yml pins the runtime by no")
    );
    assert!(
        findings[0].fix.contains("revision: abc123"),
        "{}",
        findings[0].fix
    );

    let read = |path: &str| old.get(path).cloned();
    let Upgraded { files, findings } =
        upgrade("Tally", Some(&old["agent-xcode.toml"]), None, &read).unwrap();
    assert!(
        findings[0].finding.contains("built outside git"),
        "{findings:?}"
    );
    assert!(
        !files
            .iter()
            .any(|file| file.path.ends_with("Package.swift"))
    );
}

/// No record, one recording no skeleton, a newer skeleton and no app's name
/// are refused.
#[test]
fn no_skeleton_a_newer_one_and_no_app_are_refused() {
    let none = |_: &str| None;
    let codes = |record: Option<&str>| -> Vec<Refusal> {
        upgrade("Tally", record, Some("abc123"), &none)
            .unwrap_err()
            .iter()
            .map(|fault| fault.code)
            .collect()
    };
    assert_eq!(codes(None), [Refusal::NoSkeleton]);
    assert_eq!(codes(Some("name = \"Tally\"\n")), [Refusal::NoSkeleton]);
    assert_eq!(
        codes(Some("platforms = [\"ios\"]\nskeleton = 999\n")),
        [Refusal::NewerSkeleton, Refusal::NotAnApp]
    );
    assert_eq!(
        codes(Some("name = \"Tally\"\nplatforms = []\nskeleton = 2\n")),
        [Refusal::NotAnApp]
    );
}

/// A seed skeleton 24 wrote that this skeleton supersedes (its inbox
/// screen, on the client of support no backend answered), left as written,
/// is rewritten whole; one the app changed is left as it is.
#[test]
fn a_superseded_seed_left_as_written_is_rewritten_and_one_changed_is_left() {
    let now = made("ios,macos", "swiftui", "l10n,auth,support", false);
    let path = "Apps/Shared/InboxScreen.swift";
    let at_24 = include_str!("skeleton-24/InboxScreen.swift").replace("{{Name}}", "Tally");
    let mut old = now.clone();
    old.insert(String::from(path), at_24.clone());
    let record =
        old["agent-xcode.toml"].replace(&format!("skeleton = {VERSION}\n"), "skeleton = 24\n");
    old.insert(String::from("agent-xcode.toml"), record);

    let taken = upgraded(&old);
    assert_eq!(taken.findings, vec![]);
    assert_eq!(written(&old, &taken.files), now);

    let changed = format!("{at_24}// The app's own.\n");
    old.insert(String::from(path), changed.clone());
    let left = upgraded(&old);
    assert_eq!(written(&old, &left.files)[path], changed);
}

/// Skeleton 25's render test of the counter, which named lightbox no
/// screen, left as written, is rewritten whole as this skeleton writes it.
#[test]
fn skeleton_25_s_counter_render_test_left_as_written_is_rewritten() {
    let now = made("ios,macos", "swiftui", "l10n,consent,auth|global,cn", false);
    let path = "Tests/Render/iOS/CounterScreenRenderTests.swift";
    let at_25 =
        include_str!("skeleton-25/CounterScreenRenderTests.swift").replace("{{Name}}", "Tally");
    let mut old = now.clone();
    old.insert(String::from(path), at_25);
    let record =
        old["agent-xcode.toml"].replace(&format!("skeleton = {VERSION}\n"), "skeleton = 25\n");
    old.insert(String::from("agent-xcode.toml"), record);

    let taken = upgraded(&old);
    assert_eq!(taken.findings, vec![]);
    assert_eq!(written(&old, &taken.files), now);
}

/// Skeleton 35's truefit.toml, which piped the test listing into `sed` so a
/// listing that failed read as tests missing, and skeleton 41's, whose
/// listing built the package without the coverage slimfit builds it with,
/// left as written, are rewritten whole as this skeleton writes it, in an app
/// of its own and in one made `--in-repo`; one the app changed is left, and
/// upgraded again nothing more is written.
#[test]
fn skeleton_35_s_truefit_toml_left_as_written_is_rewritten_and_one_changed_is_left() {
    let at_35 = (35, include_str!("skeleton-35/truefit.toml"));
    let at_41 = (41, include_str!("skeleton-41/truefit.toml"));
    for ((skeleton, seed), in_repo) in
        [(at_35, false), (at_35, true), (at_41, false), (at_41, true)]
    {
        let now = made("ios", "swiftui", "", in_repo);
        let seed = seed.replace("{{Name}}", "Tally");
        let mut old = now.clone();
        old.insert(String::from("truefit.toml"), seed.clone());
        let record = old["agent-xcode.toml"].replace(
            &format!("skeleton = {VERSION}\n"),
            &format!("skeleton = {skeleton}\n"),
        );
        old.insert(String::from("agent-xcode.toml"), record);

        let taken = upgraded(&old);
        assert_eq!(taken.findings, vec![]);
        let after = written(&old, &taken.files);
        assert_eq!(after, now, "skeleton {skeleton}, in_repo {in_repo}");
        assert_eq!(upgraded(&after), Upgraded::default());

        let changed = format!("{seed}\n[[promise]]\nname = \"the app's own\"\n");
        old.insert(String::from("truefit.toml"), changed.clone());
        let left = upgraded(&old);
        assert_eq!(written(&old, &left.files)["truefit.toml"], changed);
    }
}
