//! The rule of an app made `--with telemetry`: its tracking plan and data
//! inventory keep their formats, and the Swift generated from the plan is
//! what `agent-xcode telemetry` generates from it now. With `compliance`, the
//! same of its SDK inventory and the declarations generated from it.

use agent_xcode_core::{Drift, Rule};
use agent_xcode_skeleton::{
    DATA_INVENTORY, SDK_INVENTORY, TRACKING_PLAN, declared, takes_compliance, tracked_events,
};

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
    match tracked_events(record, repo.text(TRACKING_PLAN), repo.text(DATA_INVENTORY)) {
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

/// Each drift of the SDK inventory and the declarations generated from it
/// and the data inventory, for an app whose record takes `compliance`.
pub(crate) fn declarations(repo: &Repo) -> Vec<Drift> {
    let record = repo.text(RECORD).unwrap_or_default();
    if !takes_compliance(record) {
        return Vec::new();
    }
    let drift = |file: &str, finding: String, fix: &str| Drift {
        rule: Rule::ComplianceDeclarations,
        file: String::from(file),
        line: None,
        finding,
        fix: String::from(fix),
    };
    match declared(record, repo.text(SDK_INVENTORY), repo.text(DATA_INVENTORY)) {
        Err(faults) => faults
            .into_iter()
            .map(|fault| {
                drift(
                    SDK_INVENTORY,
                    fault,
                    "change the file as the finding says (`agent-xcode help compliance` has its format), then run `agent-xcode telemetry`",
                )
            })
            .collect(),
        Ok(expected) if repo.text(&expected.path) != Some(expected.contents.as_str()) => {
            vec![drift(
                &expected.path,
                format!(
                    "{} is not what `agent-xcode telemetry` generates from {SDK_INVENTORY} and {DATA_INVENTORY} now: it is missing, edited, or one of them changed since, so the compliance page lists what they no longer declare",
                    expected.path
                ),
                "run `agent-xcode telemetry`; never edit the generated file",
            )]
        }
        Ok(_) => Vec::new(),
    }
}
