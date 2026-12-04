//! `agent-xcode`'s effect crate: `handle` answers every command. It reads the
//! world, asks `agent_xcode_core`, the skeleton and the doctor what to do, and
//! does it; the binary calls it in-process.

use agent_xcode_core::{Answer, Request};

mod add;
mod doctor;
mod new;

/// Answers `request`: the one function every command runs through.
pub fn handle(request: Request) -> Answer {
    match request {
        Request::New(asked) => new::new(&asked),
        Request::Add(asked) => add::add(&asked),
        Request::Doctor(asked) => doctor::doctor(&asked),
    }
}
