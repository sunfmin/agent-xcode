//! `simhangar`, the one place that builds its command lines: the pool of
//! trimmed simulators this host's gates lease (`simhangar --help`). Each call
//! answers simhangar's JSON, or its refusal as agent-xcode's.

use std::io;
use std::process::{Command, Output, Stdio};

use agent_xcode_core::{Fault, Refusal};

/// Runs `simhangar <args>`, its stderr passed through (a lease's
/// `{"waiting": …}`): the JSON object it answered, or its first fault as
/// agent-xcode's.
pub(crate) fn run(args: &[String]) -> Result<serde_json::Value, Fault> {
    let line = format!("simhangar {}", args.join(" "));
    let output = Command::new("simhangar")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output();
    answered(&line, output)
}

/// What `line` answered, run as `output`: the JSON object it printed, or why
/// not as agent-xcode's fault.
fn answered(line: &str, output: io::Result<Output>) -> Result<serde_json::Value, Fault> {
    let output = output.map_err(|error| Fault {
            code: Refusal::SimulatorFailed,
            message: format!("`{line}` could not run: {error}"),
            fix: String::from(
                "install simhangar, which keeps this host's simulators: `brew install sunfmin/tap/simhangar`, then `simhangar doctor`",
            ),
        })?;
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        failed(format!(
            "`{line}` answered no JSON ({error}): {}",
            String::from_utf8_lossy(&output.stdout).trim()
        ))
    })?;
    if output.status.success() && answer.get("error").is_none() {
        return Ok(answer);
    }
    Err(refused(line, &answer))
}

/// simhangar's refusal `answer` to `line`, its first fault as agent-xcode's:
/// its message and its fix kept, its code one of agent-xcode's.
fn refused(line: &str, answer: &serde_json::Value) -> Fault {
    let fault = &answer["faults"][0];
    let said = |key: &str| fault[key].as_str().map(String::from);
    let code = match fault["code"].as_str() {
        Some("usage" | "unknown_need") => Refusal::Usage,
        Some("no_simulator") => Refusal::NoSimulator,
        _ => Refusal::SimulatorFailed,
    };
    Fault {
        code,
        message: said("message").unwrap_or_else(|| format!("`{line}` refused: {answer}")),
        fix: said("fix").unwrap_or_else(|| format!("run `{line}` and read what it answers")),
    }
}

/// A `simulator_failed` fault: `why`.
fn failed(why: String) -> Fault {
    Fault {
        code: Refusal::SimulatorFailed,
        message: why,
        fix: String::from("run `simhangar doctor`, and fix what it finds"),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    use super::*;

    #[test]
    fn a_simhangar_that_cannot_run_or_answers_no_json_is_a_simulator_failed_with_its_fix() {
        let line = "simhangar lease";
        let missing = answered(line, Err(io::Error::from(io::ErrorKind::NotFound))).unwrap_err();
        assert_eq!(missing.code, Refusal::SimulatorFailed, "{missing:?}");
        assert!(
            missing
                .message
                .starts_with("`simhangar lease` could not run: "),
            "{missing:?}"
        );
        assert!(
            missing.fix.contains("`brew install sunfmin/tap/simhangar`"),
            "{missing:?}"
        );
        let printed = Output {
            status: ExitStatus::from_raw(0),
            stdout: b" not json \n".to_vec(),
            stderr: Vec::new(),
        };
        let garbled = answered(line, Ok(printed)).unwrap_err();
        assert_eq!(garbled.code, Refusal::SimulatorFailed, "{garbled:?}");
        assert!(
            garbled
                .message
                .starts_with("`simhangar lease` answered no JSON (")
                && garbled.message.ends_with("): not json"),
            "{garbled:?}"
        );
        assert_eq!(garbled.fix, "run `simhangar doctor`, and fix what it finds");
    }
}
