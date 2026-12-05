//! `agent-xcode`'s effect crate: `handle` answers every command. It reads the
//! world, asks `agent_xcode_core`, the skeleton and the doctor what to do, and
//! does it; the binary calls it in-process.

use std::path::PathBuf;

use agent_xcode_core::{Answer, Fault, Refusal, Request};

mod add;
mod api;
mod doctor;
mod inventory;
mod new;
mod release;
mod resources;
mod simctl;
mod simulator;
mod upgrade;
mod walk;

/// Answers `request`: the one function every command runs through.
pub fn handle(request: Request) -> Answer {
    match request {
        Request::New(asked) => new::new(&asked),
        Request::Add(asked) => add::add(&asked),
        Request::Upgrade(asked) => upgrade::upgrade(&asked),
        Request::Doctor(asked) => doctor::doctor(&asked),
        Request::Inventory(asked) => inventory::inventory(&asked),
        Request::Api(asked) => api::api(&asked),
        Request::Release(asked) => release::release(&asked),
        Request::Simulator(asked) => simulator::simulator(&asked),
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
