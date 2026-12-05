//! `agent-xcode telemetry`: generates an app's events again from its
//! tracking plan, checked against its data inventory, and, with
//! `compliance`, its declarations from its SDK and data inventories; and
//! stages them.

use std::{fs, path::PathBuf};

use agent_xcode_core::{Answer, Telemetry};
use agent_xcode_skeleton::{DATA_INVENTORY, SDK_INVENTORY, TRACKING_PLAN, regenerate};

use crate::add::put_and_stage;

/// Reads the app's record, plan and inventories at `asked.dir`, and writes
/// the Swift they generate; or every fault of them.
pub fn telemetry(asked: &Telemetry) -> Answer {
    let dir = PathBuf::from(asked.dir.clone().unwrap_or_else(|| String::from(".")));
    let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
    let (record, plan, inventory, sdks) = (
        read("agent-xcode.toml"),
        read(TRACKING_PLAN),
        read(DATA_INVENTORY),
        read(SDK_INVENTORY),
    );
    let generated = match regenerate(
        &dir.display().to_string(),
        record.as_deref(),
        plan.as_deref(),
        inventory.as_deref(),
        sdks.as_deref(),
    ) {
        Ok(generated) => generated,
        Err(faults) => return Answer::refused(faults),
    };
    let written = generated
        .iter()
        .map(|file| dir.join(&file.path).display().to_string())
        .collect();
    let findings = put_and_stage(&dir, &generated, "telemetry");
    Answer::New { written, findings }
}
