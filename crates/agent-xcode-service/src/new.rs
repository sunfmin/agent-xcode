//! `agent-xcode new`: reads where the app is to go, asks the skeleton what
//! to write, writes it beside its place then moves it there whole, and runs
//! the programs that set the app up. A program that fails is a finding with
//! the line that does by hand what its run did not. With `--in-repo` it
//! writes into a subdirectory of a git repository, runs only what keeps to
//! that subdirectory, and answers what the root needs as findings.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

use agent_xcode_core::{Answer, Finding, New};
use agent_xcode_skeleton::{COMMIT, File, Place, ROLE, Target, plan, root_needs};

use crate::resources;

/// What a run of a program does to set the app up: the program, its
/// arguments, and how to do it by hand.
type Step = (&'static str, &'static [&'static str], &'static str);

/// Stages every file of the app's directory, committing none: in a
/// repository it holds a subdirectory of, that subdirectory's alone.
const STAGE: Step = (
    "git",
    &["add", "--all", "--", "."],
    "run `git add --all -- .`",
);

/// Each program `new` runs in the app's directory, in order, each followed
/// by [`STAGE`]: docfit reads only what git tracks. `--in-repo` runs none:
/// each sets up what a repository has one of, the root's.
const STEPS: [Step; 4] = [
    (
        "git",
        &["init", "--quiet", "--initial-branch", "main"],
        "run `git init --initial-branch main`",
    ),
    (
        "rolesmith",
        &["use", ROLE, "--into", "claude-code"],
        "install rolesmith (`brew install sunfmin/tap/rolesmith`) and its source (`rolesmith source add felix https://github.com/sunfmin/lore`), then run `rolesmith use felix/ios-app-coder --into claude-code`",
    ),
    (
        "docfit",
        &["init"],
        "install docfit (`brew install sunfmin/tap/docfit`), then run `docfit init`",
    ),
    (
        "slimfit",
        &["init"],
        "install slimfit (`brew install sunfmin/tap/slimfit`) and do what `slimfit doctor` says, then run `slimfit init`",
    ),
];

/// What the app's gate and its setup run, besides the steps' programs, each
/// with the line that installs it.
const NEEDED: [(&str, &str); 3] = [
    ("xcodegen", "install XcodeGen: `brew install xcodegen`"),
    (
        "xcodebuild",
        "install Xcode 27 or newer, then `xcode-select --switch /Applications/Xcode.app`",
    ),
    (
        "truefit",
        "install truefit: `brew install sunfmin/tap/truefit`",
    ),
];

/// Answers `agent-xcode new`.
pub fn new(new: &New) -> Answer {
    let dir = PathBuf::from(new.dir.clone().unwrap_or_else(|| format!("./{}", new.name)));
    let place = new.in_repo.then(|| place(&dir)).flatten();
    let files = match plan(
        new,
        &dir.display().to_string(),
        target(&dir),
        COMMIT,
        crate::api::given(&new.openapi, &dir),
        place.as_ref(),
    ) {
        Ok(files) => files,
        Err(faults) => return Answer::refused(faults),
    };
    let written = files
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    let steps: &[Step] = if new.in_repo { &[] } else { &STEPS };
    let mut findings = missing(steps);
    findings.extend(undeclared(&files));
    findings.extend(unpinned(COMMIT));
    if let Some(place) = &place {
        findings.extend(root_needs(new, &place.path));
    }
    if new.dry_run {
        return Answer::New { written, findings };
    }
    if let Err(error) = write(&dir, &files) {
        findings.insert(
            0,
            Finding {
                finding: format!("{} could not be written: {error}", dir.display()),
                fix: String::from(
                    "make the directory's parent writable, then run `agent-xcode new` again",
                ),
            },
        );
        return Answer::New {
            written: Vec::new(),
            findings,
        };
    }
    let staged_alone = steps.is_empty().then_some(STAGE);
    for (program, args, fix) in steps
        .iter()
        .flat_map(|step| [*step, STAGE])
        .chain(staged_alone)
    {
        if let Err(finding) = run(&dir, program, args, fix) {
            findings.push(finding);
        }
    }
    findings.extend(promises(&dir));
    Answer::New { written, findings }
}

/// The finding that an app whose runtime is pinned to `commit`, the one this
/// binary was built from, is pinned to none: built outside git, it has none.
fn unpinned(commit: &str) -> Option<Finding> {
    commit.starts_with("unpinned").then(|| Finding {
        finding: String::from(
            "this agent-xcode was built outside git, so project.yml pins the runtime to no commit",
        ),
        fix: String::from(
            "set `revision:` under `AgentXcodeRuntime` in project.yml to an agent-xcode commit",
        ),
    })
}

/// Where `dir` is in the git repository it is in, `/`-separated from the
/// root, and the repository's ADRs, each `docs/adr/*.md` git tracks: read
/// from its nearest directory that exists, since `new` may be about to make
/// it. None when it is in none.
fn place(dir: &Path) -> Option<Place> {
    let absolute = std::env::current_dir().ok()?.join(dir);
    let existing = absolute.ancestors().find(|ancestor| ancestor.is_dir())?;
    let missing = absolute.strip_prefix(existing).ok()?;
    let prefix = run(existing, "git", &["rev-parse", "--show-prefix"], "").ok()?;
    let place = Path::new(prefix.trim()).join(missing);
    let adrs = run(
        existing,
        "git",
        &[
            "ls-files",
            "--full-name",
            "--",
            ":(top,glob)**/docs/adr/*.md",
        ],
        "",
    )
    .ok()?;
    Some(Place {
        path: place.to_string_lossy().trim_end_matches('/').to_owned(),
        adrs: adrs.lines().map(String::from).collect(),
    })
}

/// What is at `dir`.
fn target(dir: &Path) -> Target {
    match fs::metadata(dir) {
        Err(_) => Target::Missing,
        Ok(meta) if !meta.is_dir() => Target::File,
        Ok(_) => match fs::read_dir(dir).map(|mut entries| entries.next().is_none()) {
            Ok(true) => Target::Empty,
            _ => Target::NotEmpty,
        },
    }
}

/// Each program of `steps`, and each the app needs, that is on no
/// directory of the `PATH`.
fn missing(steps: &[Step]) -> Vec<Finding> {
    let mut programs: Vec<(&str, &str)> = steps
        .iter()
        .map(|(program, _, fix)| (*program, *fix))
        .collect();
    programs.extend(NEEDED);
    let mut findings: Vec<Finding> = Vec::new();
    for (program, fix) in programs {
        let seen = findings
            .iter()
            .any(|finding| finding.finding.starts_with(&format!("`{program}`")));
        if !seen && !on_path(program) {
            findings.push(Finding {
                finding: format!(
                    "`{program}` is not on the PATH: the app's setup or its gate runs it"
                ),
                fix: String::from(fix),
            });
        }
    }
    findings
}

/// Each resource the gate of the `factorium.toml` among `files` holds that
/// this host's factorium declares none of.
fn undeclared(files: &[File]) -> Vec<Finding> {
    let Some(file) = files.iter().find(|file| file.path == resources::FILE) else {
        return Vec::new();
    };
    resources::undeclared(&file.contents)
        .into_iter()
        .map(|undeclared| Finding {
            finding: undeclared.finding,
            fix: undeclared.fix,
        })
        .collect()
}

/// Whether `program` is a file in a directory of the `PATH`.
fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// Writes `files` into a directory beside `dir`, then moves it to `dir`
/// whole: a kill midway leaves `dir` as it was.
fn write(dir: &Path, files: &[File]) -> io::Result<()> {
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parent = dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let beside = parent.join(format!(".{name}.agent-xcode-new-{}", std::process::id()));
    let written = files.iter().try_for_each(|file| put(&beside, file));
    if let Err(error) = written {
        let _ = fs::remove_dir_all(&beside);
        return Err(error);
    }
    // An empty directory is `new`'s to replace: `target` found nothing in it.
    if dir.is_dir() {
        fs::remove_dir(dir)?;
    }
    fs::rename(&beside, dir)
}

/// Writes `file` under `root`.
pub(crate) fn put(root: &Path, file: &File) -> io::Result<()> {
    let path = root.join(&file.path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::File::create(&path)?.write_all(file.contents.as_bytes())?;
    #[cfg(unix)]
    if file.executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Runs `program args` in `dir`; the finding that it failed, with `fix`.
pub(crate) fn run(dir: &Path, program: &str, args: &[&str], fix: &str) -> Result<String, Finding> {
    let failed = |why: String| Finding {
        finding: format!(
            "`{program} {}` failed in {}: {why}",
            args.join(" "),
            dir.display()
        ),
        fix: format!("in {}, {fix}", dir.display()),
    };
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|error| failed(error.to_string()))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let said = [stderr.as_ref(), stdout.as_str()]
        .into_iter()
        .find_map(|text| text.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("it said nothing");
    Err(failed(String::from(said.trim())))
}

/// Each promise `truefit promise` finds in the app's decisions to mark, or
/// the finding that it did not run.
fn promises(dir: &Path) -> Vec<Finding> {
    let fix = "install truefit (`brew install sunfmin/tap/truefit`), then run `truefit promise` and mark each candidate it lists";
    match run(dir, "truefit", &["promise"], fix) {
        Ok(stdout) => to_mark(dir, &stdout, fix),
        Err(finding) => vec![finding],
    }
}

/// Each candidate `stdout`, the answer of `truefit promise` in `dir`, lists
/// unmarked, or the finding that it lists none.
fn to_mark(dir: &Path, stdout: &str, fix: &str) -> Vec<Finding> {
    let answer: serde_json::Value = serde_json::from_str(stdout).unwrap_or_default();
    let Some(unmarked) = answer["candidates"]["unmarked"].as_array() else {
        return vec![Finding {
            finding: format!(
                "`truefit promise` in {} answered no candidates: {stdout}",
                dir.display()
            ),
            fix: format!("in {}, {fix}", dir.display()),
        }];
    };
    unmarked
        .iter()
        .map(|candidate| {
            let text = |key: &str| candidate[key].as_str().unwrap_or_default().to_owned();
            let hash = text("hash");
            Finding {
                finding: format!("truefit finds a promise to mark at {}: {}", text("source"), text("sentence")),
                fix: format!(
                    "`truefit promise --mark {hash} promise` and register it in truefit.toml as a [[promise]] with the test that keeps it, or `truefit promise --mark {hash} not`"
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
