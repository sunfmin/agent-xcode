//! `agent-xcode simulator`: simhangar's pool, passed through
//! (`simhangar --help`), answering as agent-xcode's own pool did, for the
//! gates that still call it (docs/adr/0024-simulators-leased-from-simhangar.md).

use agent_xcode_core::{Answer, Device, Fault, Simulator};

use crate::simhangar;

/// Answers `agent-xcode simulator`.
pub fn simulator(asked: &Simulator) -> Answer {
    match passed(asked) {
        Ok(answer) => answer,
        Err(fault) => Answer::refused(vec![fault]),
    }
}

/// simhangar's answer to `asked`, as agent-xcode's pool answered it.
fn passed(asked: &Simulator) -> Result<Answer, Fault> {
    let answer = simhangar::run(&args(asked, parent()))?;
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    let texts = |value: &serde_json::Value| -> Vec<String> {
        value
            .as_array()
            .map(|items| items.iter().map(text).collect())
            .unwrap_or_default()
    };
    Ok(match asked {
        Simulator::Lease { .. } => Answer::Leased {
            udid: text(&answer["udid"]),
        },
        Simulator::Release { .. } => Answer::Released {
            released: text(&answer["released"]),
            uninstalled: texts(&answer["uninstalled"]),
        },
        Simulator::Status => Answer::Pool {
            devices: answer["devices"]
                .as_array()
                .map(|devices| devices.iter().map(device).collect())
                .unwrap_or_default(),
        },
        Simulator::Reap { .. } => Answer::Reaped {
            reaped: [texts(&answer["shut_down"]), texts(&answer["deleted"])].concat(),
        },
    })
}

/// The features a lease that names none turns on: what the gates still
/// calling this command were measured to need of a trimmed simulator, as the
/// untrimmed one of agent-xcode's pool gave it. An app's StoreKitTest
/// purchases time out without `storekit` (imealagent's gate, skeleton 39).
const UNNAMED: &[&str] = &["storekit"];

/// simhangar's command line for `asked`, the lease's holder `parent` when
/// it names none: simhangar's own default, its parent, is this process,
/// which ends at once.
fn args(asked: &Simulator, parent: u32) -> Vec<String> {
    let mut args = Vec::new();
    let mut flag = |name: &str, value: String| {
        args.push(format!("--{name}"));
        args.push(value);
    };
    let verb = match asked {
        Simulator::Lease {
            runtime,
            device_type,
            holder,
            boot_within,
            needs,
        } => {
            if let Some(runtime) = runtime {
                flag("runtime", runtime.clone());
            }
            if let Some(device_type) = device_type {
                flag("device", device_type.clone());
            }
            flag("holder", holder.unwrap_or(parent).to_string());
            if let Some(within) = boot_within {
                flag("boot-within", within.to_string());
            }
            let needs = if needs.is_empty() {
                UNNAMED.iter().map(|need| String::from(*need)).collect()
            } else {
                needs.clone()
            };
            for need in needs {
                flag("needs", need);
            }
            "lease"
        }
        Simulator::Release { idle, off, .. } => {
            match (off, idle) {
                (true, _) => flag("idle", String::from("0")),
                (false, Some(idle)) => flag("idle", idle.to_string()),
                (false, None) => {}
            }
            "release"
        }
        Simulator::Status => "status",
        Simulator::Reap { after } => {
            flag("after", after.to_string());
            "reap"
        }
    };
    let mut line = vec![String::from(verb)];
    if let Simulator::Release { udid, .. } = asked {
        line.push(udid.clone());
    }
    line.extend(args);
    line
}

/// One device of simhangar's `status`, as agent-xcode's pool listed it: a
/// device whose holder died, `dirty`, is `stale`.
fn device(device: &serde_json::Value) -> Device {
    let text = |key: &str| device[key].as_str().unwrap_or_default().to_owned();
    let number = |key: &str| device[key].as_u64();
    Device {
        udid: text("udid"),
        runtime: text("runtime"),
        device_type: text("device_type"),
        state: if device["dirty"].as_bool() == Some(true) {
            String::from("stale")
        } else {
            text("state")
        },
        leased_by: number("holder").and_then(|holder| u32::try_from(holder).ok()),
        idle_since: number("since"),
        idle_for: number("idle_for").unwrap_or_default(),
        apps: Vec::new(),
    }
}

/// The process that ran this one, the lease's holder when none is given. Only
/// Unix names it; elsewhere, where no simulator runs, this process stands in.
fn parent() -> u32 {
    #[cfg(unix)]
    return std::os::unix::process::parent_id();
    #[cfg(not(unix))]
    return std::process::id();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(asked: Simulator) -> String {
        args(&asked, 7).join(" ")
    }

    #[test]
    fn each_action_is_simhangar_s_command_line() {
        let lease = Simulator::Lease {
            runtime: Some(String::from("27.2")),
            device_type: Some(String::from("iPad")),
            holder: None,
            boot_within: Some(60),
            needs: vec![String::from("push"), String::from("photos")],
        };
        assert_eq!(
            line(lease),
            "lease --runtime 27.2 --device iPad --holder 7 --boot-within 60 --needs push --needs photos"
        );
        let plain = Simulator::Lease {
            runtime: None,
            device_type: None,
            holder: Some(42),
            boot_within: None,
            needs: Vec::new(),
        };
        assert_eq!(line(plain), "lease --holder 42 --needs storekit");
        let release = |idle, off| Simulator::Release {
            udid: String::from("U"),
            idle,
            off,
        };
        assert_eq!(line(release(None, false)), "release U");
        assert_eq!(line(release(Some(9), false)), "release U --idle 9");
        assert_eq!(line(release(Some(9), true)), "release U --idle 0");
        assert_eq!(line(Simulator::Status), "status");
        assert_eq!(line(Simulator::Reap { after: 3 }), "reap --after 3");
    }

    #[test]
    fn a_device_whose_holder_died_is_stale() {
        let listed = serde_json::json!({"udid": "U", "runtime": "R", "device_type": "T", "state": "idle", "holder": null, "since": 5, "idle_for": 600, "dirty": true, "on": []});
        let device = device(&listed);
        assert_eq!(device.state, "stale");
        assert_eq!((device.leased_by, device.idle_since), (None, Some(5)));
        let leased =
            serde_json::json!({"udid": "U", "state": "leased", "holder": 4242, "dirty": false});
        assert_eq!(super::device(&leased).leased_by, Some(4242));
    }
}
