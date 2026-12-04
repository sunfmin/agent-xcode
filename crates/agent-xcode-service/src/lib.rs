//! `agent-xcode`'s effect crate: `handle` answers every command. It reads the
//! world, asks `agent_xcode_core` and the skeleton what to do, and does it;
//! the binary calls it in-process.

use agent_xcode_core::{Answer, Request};

mod add;
mod new;

/// Answers `request`: the one function every command runs through.
pub fn handle(request: Request) -> Answer {
    match request {
        Request::New(asked) => new::new(&asked),
        Request::Add(asked) => add::add(&asked),
        Request::Doctor => Answer::Doctor {
            findings: Vec::new(),
        },
    }
}
