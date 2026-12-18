//! `agent-xcode`'s effect crate: `handle` answers every command. It reads the
//! world, asks `agent_xcode_core`, the skeleton and the doctor what to do, and
//! does it; the binary calls it in-process.

use std::path::PathBuf;

use agent_xcode_core::{Answer, Fault, Refusal, Request};

mod add;
mod api;
mod connect;
mod doctor;
mod inventory;
mod metal;
mod new;
mod release;
mod resources;
mod simctl;
mod simhangar;
mod simulator;
mod store;
mod telemetry;
mod upgrade;
mod walk;

/// Answers `request`: the one function every command runs through.
pub fn handle(request: Request) -> Answer {
    match request {
        Request::New(asked) => new::new(&asked),
        Request::Add(asked) => add::add(&asked),
        Request::Upgrade(asked) => upgrade::upgrade(&asked),
        Request::Doctor(asked) => doctor::doctor(&asked),
        Request::Next(asked) => doctor::next(&asked),
        Request::Inventory(asked) => inventory::inventory(&asked),
        Request::Api(asked) => api::api(&asked),
        Request::Release(asked) => release::release(&asked),
        Request::Simulator(asked) => simulator::simulator(&asked),
        Request::Store(asked) => store::store(&asked),
        Request::Telemetry(asked) => telemetry::telemetry(&asked),
    }
}

/// The app's repository `--dir` names, `.` when not given; refused when it
/// is no directory.
fn repository(dir: Option<&str>) -> Result<PathBuf, Answer> {
    let dir = PathBuf::from(dir.unwrap_or("."));
    if dir.is_dir() {
        return Ok(dir);
    }
    Err(Answer::refused(vec![Fault {
        code: Refusal::NoRepository,
        message: format!("{} is no directory", dir.display()),
        fix: String::from("give `--dir` the app's repository, a directory"),
    }]))
}

/// Runs `program` with `args` and `envs` in `dir`, its output in
/// `<logs>/<log>.log` there: the refusal naming its last error when it
/// fails.
fn logged(
    dir: &std::path::Path,
    logs: &str,
    program: &str,
    args: &[String],
    envs: &[(String, String)],
    log: &str,
) -> Result<(), Fault> {
    let logs = dir.join(logs);
    let path = logs.join(format!("{log}.log"));
    let failed = |message: String| Fault {
        code: Refusal::BuildFailed,
        message,
        fix: format!(
            "read {} for the whole run, fix what it names, and run the command again",
            path.display()
        ),
    };
    std::fs::create_dir_all(&logs)
        .map_err(|error| failed(format!("{} could not be made: {error}", logs.display())))?;
    let output = std::process::Command::new(program)
        .args(args)
        .envs(envs.iter().map(|(name, value)| (name, value)))
        .current_dir(dir)
        .output()
        .map_err(|error| failed(format!("`{program}` could not run: {error}")))?;
    let said = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let _ = std::fs::write(&path, &said);
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&said);
    let first = said
        .lines()
        .find(|line| line.contains("error:"))
        .or_else(|| said.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("it said nothing");
    Err(failed(format!(
        "`{program} {}` failed: {}",
        args.first().map(String::as_str).unwrap_or_default(),
        first.trim()
    )))
}
