//! The rules of the gate: `gate.sh` and the scripts it runs, read as one.

use agent_xcode_core::{Drift, Rule};
use regex::Regex;

use crate::{GATE, Repo, at, base, comment, dependency::Remotes, parent, vendored};

/// The gate's scripts: `gate.sh`, then each script one of them names, once
/// each; none when there is no `gate.sh`.
pub(crate) fn scripts<'a>(repo: &'a Repo) -> Vec<&'a str> {
    if !repo.has(GATE) {
        return Vec::new();
    }
    let others = repo.read(|path| path.ends_with(".sh") && !vendored(path));
    let mut reached: Vec<&str> = vec![GATE];
    let mut next = 0;
    while let Some(script) = reached.get(next).copied() {
        next = next.saturating_add(1);
        let text = repo.text(script).unwrap_or_default();
        for (path, _) in &others {
            if !reached.contains(path) && names(text, script, path) {
                reached.push(path);
            }
        }
    }
    reached
}

/// Whether the script at `script`, whose text is `text`, names the script at
/// `path`: by its path from the root, or from beside it.
fn names(text: &str, script: &str, path: &str) -> bool {
    text.contains(path)
        || (parent(script) == parent(path) && text.contains(&format!("/{}", base(path))))
}

/// Each line of the gate's scripts that is no comment, a continued line
/// (ending in `\`) joined to the next: its script, the number of its first
/// line, and its text.
fn lines<'a>(repo: &'a Repo, scripts: &[&'a str]) -> Vec<(&'a str, usize, String)> {
    let mut lines = Vec::new();
    for script in scripts {
        let mut pending = String::new();
        let mut first = 1;
        for (number, line) in crate::numbered(repo.text(script).unwrap_or_default()) {
            if pending.is_empty() {
                first = number;
            }
            match line.strip_suffix('\\') {
                Some(continued) => pending.push_str(continued),
                None => {
                    pending.push_str(line);
                    let joined = std::mem::take(&mut pending);
                    if !comment(&joined) {
                        lines.push((*script, first, joined));
                    }
                }
            }
        }
        if !pending.is_empty() && !comment(&pending) {
            lines.push((*script, first, pending));
        }
    }
    lines
}

/// `render_gate`: no `gate.sh`, or none of the scripts it reaches runs
/// `xcodebuild test`.
pub(crate) fn render_gate(repo: &Repo) -> Vec<Drift> {
    let fix = String::from(
        "make `./gate.sh` run each platform's render tests: `xcodebuild test -scheme <scheme> -only-testing:<render test target>`, as `agent-xcode help render` says",
    );
    if !repo.has(GATE) {
        return vec![at(
            Rule::RenderGate,
            GATE,
            None,
            String::from("there is no gate.sh, so no gate runs the render tests"),
            fix,
        )];
    }
    let Ok(pattern) = Regex::new(r"\bxcodebuild\b.*\btest(-without-building)?\b") else {
        return Vec::new();
    };
    let reached = scripts(repo);
    if lines(repo, &reached)
        .iter()
        .any(|(_, _, line)| pattern.is_match(line))
    {
        return Vec::new();
    }
    vec![at(
        Rule::RenderGate,
        GATE,
        None,
        format!(
            "no `xcodebuild test` in gate.sh or the scripts it runs ({}), so no gate runs the render tests",
            reached.join(", ")
        ),
        fix,
    )]
}

/// `gate_isolation`: each `xcodebuild` run of the gate that builds without a
/// directory of its own for its build or its packages, or on a simulator
/// named by `name=`.
pub(crate) fn gate_isolation(repo: &Repo) -> Vec<Drift> {
    let (Ok(run), Ok(asks), Ok(destination)) = (
        Regex::new(
            r#"(^|[\s;&|(])xcodebuild\s+(-\w|"?\$|test\b|build\b|build-for-testing\b|test-without-building\b|archive\b|clean\b|analyze\b|docbuild\b)"#,
        ),
        Regex::new(
            r"\s-(version|showsdks|list|showBuildSettings|showdestinations|showTestPlans|downloadPlatform|downloadAllPlatforms|importPlatform|runFirstLaunch|checkFirstLaunchStatus|license|help|usage|exportArchive|find\w*)\b",
        ),
        Regex::new(r#"-destination\s+("[^"]*"|'[^']*'|\S+)"#),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for (script, number, line) in lines(repo, &scripts(repo)) {
        let Some(found) = run.find(&line).filter(|_| !said(&line)) else {
            continue;
        };
        let command = line.get(found.start()..).unwrap_or_default();
        if asks.is_match(command) {
            continue;
        }
        let missing: Vec<&str> = ["-derivedDataPath", "-clonedSourcePackagesDirPath"]
            .into_iter()
            .filter(|flag| !command.contains(flag))
            .collect();
        if !missing.is_empty() {
            drifts.push(at(
                Rule::GateIsolation,
                script,
                Some(number),
                format!("this xcodebuild run has no {}, so worktrees share its build or its packages", missing.join(" and no ")),
                String::from("give each xcodebuild run `-derivedDataPath` and `-clonedSourcePackagesDirPath` under a directory of the worktree's own (`.build/gate/...`)"),
            ));
        }
        let named = destination.captures_iter(command).any(|captures| {
            captures
                .get(1)
                .is_some_and(|named| named.as_str().contains("name="))
        });
        if named {
            drifts.push(at(
                Rule::GateIsolation,
                script,
                Some(number),
                String::from("this xcodebuild run names its simulator by `name=`, so runs in parallel share one device"),
                String::from("make a simulator for the run with `xcrun simctl create`, pass it as `-destination id=<udid>`, and delete it when the run ends"),
            ));
        }
    }
    drifts
}

/// `gate_signing`: each line of the gate that signs with an identity, a
/// team, a profile or a certificate.
pub(crate) fn gate_signing(repo: &Repo) -> Vec<Drift> {
    let (Ok(identity), Ok(certificate)) = (
        Regex::new(r#"CODE_SIGN_IDENTITY\s*=\s*("[^"]*"|'[^']*'|\S*)"#),
        Regex::new(
            r"\bsecurity\s+import\b|\bDEVELOPMENT_TEAM\s*=\s*\S|\bPROVISIONING_PROFILE(_SPECIFIER)?\s*=\s*\S|-allowProvisioningUpdates\b",
        ),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for (script, number, line) in lines(repo, &scripts(repo)) {
        let signed = identity.captures_iter(&line).any(|captures| {
            let value = captures
                .get(1)
                .map(|value| value.as_str())
                .unwrap_or_default();
            !matches!(value.trim_matches(['"', '\'']), "" | "-")
        });
        if !said(&line) && (signed || certificate.is_match(&line)) {
            drifts.push(at(
                Rule::GateSigning,
                script,
                Some(number),
                format!("`{}` signs the gate's build with an identity, so it needs an account", line.trim()),
                String::from("build with `CODE_SIGNING_ALLOWED=NO`, or sign ad hoc with `CODE_SIGN_IDENTITY=-` where a macOS test host needs it; never a certificate"),
            ));
        }
    }
    drifts
}

/// Whether `line` only prints what it holds: an `echo` or a `printf`.
fn said(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("echo ") || line.starts_with("printf ")
}

/// The gate's scripts that one of them runs as a program, `gate.sh` first:
/// not those only sourced (`. <script>`, `source <script>`) or printed.
fn run<'a>(repo: &'a Repo) -> Vec<&'a str> {
    let reached = scripts(repo);
    let Ok(sourced) = Regex::new(r"(^|[\s;&|])(\.|source)\s+\S*$") else {
        return reached;
    };
    let lines = lines(repo, &reached);
    let mut run: Vec<&str> = Vec::new();
    for path in reached {
        let named = lines.iter().any(|(script, _, line)| {
            let mut starts: Vec<usize> = Vec::new();
            if !said(line) {
                starts.extend(line.match_indices(path).map(|(start, _)| start));
                if parent(script) == parent(path) {
                    let beside = format!("/{}", base(path));
                    starts.extend(line.match_indices(&beside).map(|(start, _)| start));
                }
            }
            starts
                .into_iter()
                .any(|start| !sourced.is_match(line.get(..start).unwrap_or_default()))
        });
        if path == GATE || named {
            run.push(path);
        }
    }
    run
}

/// `gate_executable`: each of the gate's scripts run as a program that is
/// not executable.
pub(crate) fn gate_executable(repo: &Repo) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for script in run(repo) {
        if !repo.file(script).is_some_and(|file| file.executable) {
            drifts.push(at(
                Rule::GateExecutable,
                script,
                None,
                format!("{script} is not executable, so `./{script}` does not run it"),
                format!("`chmod +x {script}` and commit it, so git records it 100755"),
            ));
        }
    }
    drifts
}

/// `snapshot_record`: an app that depends on swift-snapshot-testing, and a
/// gate that does not keep it from recording.
pub(crate) fn snapshot_record(repo: &Repo, remotes: &Remotes) -> Vec<Drift> {
    let Ok(never) = Regex::new(r#"SNAPSHOT_TESTING_RECORD=["']?never\b"#) else {
        return Vec::new();
    };
    let depends = remotes
        .iter()
        .find(|remote| remote.url.contains("swift-snapshot-testing"));
    let Some(remote) = depends else {
        return Vec::new();
    };
    if lines(repo, &scripts(repo))
        .iter()
        .any(|(_, _, line)| never.is_match(line))
    {
        return Vec::new();
    }
    vec![at(
        Rule::SnapshotRecord,
        GATE,
        None,
        format!(
            "{} depends on swift-snapshot-testing, and the gate does not set SNAPSHOT_TESTING_RECORD=never, so a run can record its way to green",
            remote.file
        ),
        String::from("`export SNAPSHOT_TESTING_RECORD=never` in gate.sh before its tests run"),
    )]
}
