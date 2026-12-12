//! The rules of the gate: `gate.sh` and the scripts it runs, read as one.

use agent_xcode_core::{Drift, Rule};
use regex::Regex;

use crate::{
    GATE, Repo, TRUEFIT, at, base, comment, dependency::Remotes, numbered, parent, vendored,
};

/// The gate as the rules read it: its scripts, `gate.sh` first, then each
/// script one of them names, once each (none when there is no `gate.sh`);
/// and each of their lines that is no comment, a continued line (ending in
/// `\`) joined to the next, with its script and the number of its first line.
pub(crate) struct Gate<'a> {
    scripts: Vec<&'a str>,
    lines: Vec<(&'a str, usize, String)>,
}

impl<'a> Gate<'a> {
    /// The gate of `repo`.
    pub(crate) fn of(repo: &'a Repo) -> Gate<'a> {
        let mut scripts: Vec<&str> = Vec::new();
        if repo.has(GATE) {
            scripts.push(GATE);
        }
        let others = repo.read(|path| path.ends_with(".sh") && !vendored(path));
        let mut next = 0;
        while let Some(script) = scripts.get(next).copied() {
            next = next.saturating_add(1);
            let text = repo.text(script).unwrap_or_default();
            for (path, _) in &others {
                if !scripts.contains(path) && !occurrences(text, script, path).is_empty() {
                    scripts.push(path);
                }
            }
        }
        let mut lines = Vec::new();
        for script in &scripts {
            let mut pending = String::new();
            let mut first = 1;
            for (number, line) in crate::numbered(repo.text(script).unwrap_or_default()) {
                if pending.is_empty() {
                    first = number;
                }
                pending.push_str(line.strip_suffix('\\').unwrap_or(line));
                if !line.ends_with('\\') {
                    lines.push((*script, first, std::mem::take(&mut pending)));
                }
            }
            lines.push((*script, first, pending));
        }
        lines.retain(|(_, _, line)| !line.is_empty() && !comment(line));
        Gate { scripts, lines }
    }
}

/// Where `text`, of the script at `script`, names the script at `path`: by
/// its path from the root, or from beside it; each at its byte offset.
fn occurrences(text: &str, script: &str, path: &str) -> Vec<usize> {
    let mut starts: Vec<usize> = text.match_indices(path).map(|(start, _)| start).collect();
    if parent(script) == parent(path) {
        let beside = format!("/{}", base(path));
        starts.extend(text.match_indices(&beside).map(|(start, _)| start));
    }
    starts
}

/// `render_gate`: no `gate.sh`, or none of the scripts it reaches runs
/// `xcodebuild test`.
pub(crate) fn render_gate(repo: &Repo, gate: &Gate) -> Vec<Drift> {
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
    if gate.lines.iter().any(|(_, _, line)| pattern.is_match(line)) {
        return Vec::new();
    }
    vec![at(
        Rule::RenderGate,
        GATE,
        None,
        format!(
            "no `xcodebuild test` in gate.sh or the scripts it runs ({}), so no gate runs the render tests",
            gate.scripts.join(", ")
        ),
        fix,
    )]
}

/// How a gate takes a simulator of its own: leased from agent-xcode's pool,
/// and released in its trap.
const LEASE: &str = "lease a simulator for the run with `agent-xcode simulator lease --holder $$`, pass it as `-destination id=<udid>`, and release it in the gate's `trap '… agent-xcode simulator release \"$udid\"' EXIT` (`agent-xcode simulator --help`)";

/// `gate_isolation`: each `xcodebuild` run of the gate that builds without a
/// directory of its own for its build or its packages, or on a simulator
/// named by `name=`; each line that uses the `booted` simulator; and a lease
/// from the pool no `trap` releases.
pub(crate) fn gate_isolation(gate: &Gate) -> Vec<Drift> {
    let mut drifts = isolated_builds(gate);
    drifts.extend(shared_simulators(gate));
    drifts
}

/// `gate_isolation`'s `xcodebuild` runs: each without a directory of its own
/// for its build or its packages, or on a simulator named by `name=`.
fn isolated_builds(gate: &Gate) -> Vec<Drift> {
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
    for (script, number, line) in &gate.lines {
        let Some(found) = run.find(line).filter(|_| !said(line)) else {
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
                Some(*number),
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
                Some(*number),
                String::from("this xcodebuild run names its simulator by `name=`, so runs in parallel share one device"),
                String::from(LEASE),
            ));
        }
    }
    drifts
}

/// `gate_isolation`'s simulators: each line, not one only printed, that
/// uses the `booted` simulator, the one every run on the host shares; and
/// each lease from the pool when no `trap` of the gate releases one.
fn shared_simulators(gate: &Gate) -> Vec<Drift> {
    let (Ok(booted), Ok(lease), Ok(release)) = (
        Regex::new(r#"(\bsimctl\b.*|-destination\s+\S*)\bbooted\b"#),
        Regex::new(r"\bsimulator\s+lease\b"),
        Regex::new(r"^\s*trap\s.*\bsimulator\s+release\b"),
    ) else {
        return Vec::new();
    };
    let released = gate.lines.iter().any(|(_, _, line)| release.is_match(line));
    let mut drifts = Vec::new();
    for (script, number, line) in &gate.lines {
        if said(line) {
            continue;
        }
        if booted.is_match(line) {
            drifts.push(at(
                Rule::GateIsolation,
                script,
                Some(*number),
                String::from("this line uses the `booted` simulator, so runs in parallel share one device and its state"),
                String::from(LEASE),
            ));
        }
        if lease.is_match(line) && !released {
            drifts.push(at(
                Rule::GateIsolation,
                script,
                Some(*number),
                String::from("this lease of a simulator is released by no `trap … EXIT`, so its device stays leased, unreset, until its holder ends, and the next run boots another"),
                String::from(LEASE),
            ));
        }
    }
    drifts
}

/// `gate_signing`: each line of the gate that signs with an identity, a
/// team, a profile or a certificate.
pub(crate) fn gate_signing(gate: &Gate) -> Vec<Drift> {
    let (Ok(identity), Ok(certificate)) = (
        Regex::new(r#"CODE_SIGN_IDENTITY\s*=\s*("[^"]*"|'[^']*'|\S*)"#),
        Regex::new(
            r"\bsecurity\s+import\b|\bDEVELOPMENT_TEAM\s*=\s*\S|\bPROVISIONING_PROFILE(_SPECIFIER)?\s*=\s*\S|-allowProvisioningUpdates\b",
        ),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for (script, number, line) in &gate.lines {
        let signed = identity.captures_iter(line).any(|captures| {
            let value = captures
                .get(1)
                .map(|value| value.as_str())
                .unwrap_or_default();
            !matches!(value.trim_matches(['"', '\'']), "" | "-")
        });
        if !said(line) && (signed || certificate.is_match(line)) {
            drifts.push(at(
                Rule::GateSigning,
                script,
                Some(*number),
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

/// `gate_executable`: each of the gate's scripts run as a program (not
/// only sourced, `. <script>` or `source <script>`, or printed) that is not
/// executable; `gate.sh` always runs.
pub(crate) fn gate_executable(repo: &Repo, gate: &Gate) -> Vec<Drift> {
    let Ok(sourced) = Regex::new(r"(^|[\s;&|])(\.|source)\s+\S*$") else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for path in &gate.scripts {
        let run = *path == GATE
            || gate.lines.iter().any(|(script, _, line)| {
                !said(line)
                    && occurrences(line, script, path)
                        .into_iter()
                        .any(|start| !sourced.is_match(line.get(..start).unwrap_or_default()))
            });
        if run && !repo.file(path).is_some_and(|file| file.executable) {
            drifts.push(at(
                Rule::GateExecutable,
                path,
                None,
                format!("{path} is not executable, so `./{path}` does not run it"),
                format!("`chmod +x {path}` and commit it, so git records it 100755"),
            ));
        }
    }
    drifts
}

/// `snapshot_record`: an app that depends on swift-snapshot-testing, and a
/// gate that does not keep it from recording.
pub(crate) fn snapshot_record(gate: &Gate, remotes: &Remotes) -> Vec<Drift> {
    let Ok(never) = Regex::new(r#"SNAPSHOT_TESTING_RECORD=["']?never\b"#) else {
        return Vec::new();
    };
    let depends = remotes
        .iter()
        .find(|remote| remote.url.contains("swift-snapshot-testing"));
    let Some(remote) = depends else {
        return Vec::new();
    };
    if gate.lines.iter().any(|(_, _, line)| never.is_match(line)) {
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

/// `truefit_check`: a gate none of whose lines runs `truefit check`; and a
/// `[promises] tests` in truefit.toml that pipes the suite's listing into
/// another command, whose exit, not the listing's, truefit then reads.
pub(crate) fn truefit_check(repo: &Repo, gate: &Gate) -> Vec<Drift> {
    let (Ok(run), Ok(pipe), Ok(key)) = (
        Regex::new(r"(^|[\s;&|(/])truefit\s+check\b"),
        Regex::new(r"(^|[^|])\|([^|]|$)"),
        Regex::new(r"^\s*tests\s*="),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    let runs = gate
        .lines
        .iter()
        .any(|(_, _, line)| !said(line) && run.is_match(line));
    if repo.has(GATE) && !runs {
        drifts.push(at(
            Rule::TruefitCheck,
            GATE,
            None,
            format!(
                "no line of gate.sh or the scripts it runs ({}) runs `truefit check`, so no gate holds a stand-in without a contract or a promise without its test",
                gate.scripts.join(", ")
            ),
            String::from(
                "run `truefit check` in gate.sh in place of `truefit contract` and `truefit promise`, as `agent-xcode new` writes it (`truefit check --help`); an app at an older skeleton takes it with `agent-xcode upgrade`",
            ),
        ));
    }
    let text = repo.text(TRUEFIT).unwrap_or_default();
    let listing = toml::from_str::<toml::Table>(text)
        .ok()
        .and_then(|table| Some(String::from(table.get("promises")?.get("tests")?.as_str()?)))
        .filter(|listing| pipe.is_match(listing) && !listing.contains("pipefail"));
    if let Some(listing) = listing {
        drifts.push(at(
            Rule::TruefitCheck,
            TRUEFIT,
            numbered(text)
                .find(|(_, line)| key.is_match(line))
                .map(|(number, _)| number),
            format!(
                "`[promises] tests` pipes the suite's listing into another command (`{listing}`), so a listing that fails reads as tests missing, not as the fault it is"
            ),
            String::from(
                "run the listing alone, `tests = \"swift test list --package-path Packages/<Name>Kit\"`, and name each promise's test as it lists it, `test <test>()`: truefit matches a name after `.` or `/`",
            ),
        ));
    }
    drifts
}
