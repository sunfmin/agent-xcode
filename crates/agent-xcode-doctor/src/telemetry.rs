//! The rule of an app made `--with telemetry`: its tracking plan and data
//! inventory keep their formats, and the Swift generated from the plan is
//! what `agent-xcode telemetry` generates from it now.

use agent_xcode_core::{Drift, Rule};
use agent_xcode_skeleton::{DATA_INVENTORY, TRACKING_PLAN, tracked_events};

use crate::{RECORD, Repo};

/// Each drift of the plan, the inventory and the events generated from
/// them, for an app whose record `table` lists `telemetry`.
pub(crate) fn plan(repo: &Repo, table: &toml::Table) -> Vec<Drift> {
    let listed = table
        .get("with")
        .and_then(toml::Value::as_array)
        .is_some_and(|with| with.iter().any(|one| one.as_str() == Some("telemetry")));
    let record = repo.text(RECORD).unwrap_or_default();
    if !listed {
        return Vec::new();
    }
    let drift = |file: &str, finding: String, fix: &str| Drift {
        rule: Rule::TelemetryPlan,
        file: String::from(file),
        line: None,
        finding,
        fix: String::from(fix),
    };
    let mut drifts = Vec::new();
    for file in [TRACKING_PLAN, DATA_INVENTORY] {
        if repo.text(file).is_none() {
            drifts.push(drift(
                file,
                format!("the app is made `--with telemetry`, and holds no {file}"),
                "write it as `agent-xcode help telemetry` says, then run `agent-xcode telemetry`",
            ));
        }
    }
    let (Some(plan), Some(inventory)) = (repo.text(TRACKING_PLAN), repo.text(DATA_INVENTORY))
    else {
        return drifts;
    };
    match tracked_events(record, plan, inventory) {
        Err(faults) => {
            for fault in faults {
                let file = if fault.starts_with(DATA_INVENTORY) {
                    DATA_INVENTORY
                } else {
                    TRACKING_PLAN
                };
                drifts.push(drift(
                    file,
                    fault,
                    "change the file as the finding says (`agent-xcode help telemetry` has its format), then run `agent-xcode telemetry`",
                ));
            }
        }
        Ok(expected) => {
            if repo.text(&expected.path) != Some(expected.contents.as_str()) {
                drifts.push(drift(
                    &expected.path,
                    format!(
                        "{} is not what `agent-xcode telemetry` generates from {TRACKING_PLAN} now: it is missing, edited, or the plan changed since",
                        expected.path
                    ),
                    "run `agent-xcode telemetry`, and change the app's code where it no longer builds; never edit the generated file",
                ));
            }
        }
    }
    drifts
}
