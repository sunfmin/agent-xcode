//! A command with verbs serializes as `agent-cli help handle` says: the
//! command under `command`, its verb under `verb`, both in one object, the
//! verb's fields beside them.

use agent_xcode_core::{Request, Simulator, Store, StoreAction};
use serde_json::{Value, json};

fn round_trip(request: Request, expected: Value) {
    assert_eq!(serde_json::to_value(&request).unwrap(), expected);
    assert_eq!(
        serde_json::from_value::<Request>(expected).unwrap(),
        request
    );
}

#[test]
fn simulator_s_verb_is_under_verb() {
    round_trip(
        Request::Simulator(Simulator::Release {
            udid: "U".into(),
            idle: Some(5),
            off: true,
        }),
        json!({"command": "simulator", "verb": "release", "udid": "U", "idle": 5, "off": true}),
    );
}

#[test]
fn store_s_verb_is_under_verb_beside_its_other_fields() {
    round_trip(
        Request::Store(Store {
            action: StoreAction::Push { dry_run: true },
            dir: None,
            edition: Some("main".into()),
        }),
        json!({"command": "store", "verb": "push", "dry_run": true, "dir": null, "edition": "main"}),
    );
}
