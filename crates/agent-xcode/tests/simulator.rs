//! `agent-xcode simulator`, passed through to simhangar: the command lines it
//! runs and its answers, as the gates that still call it read them. simhangar
//! is a stub here, written by each test, answering as simhangar's manual
//! says (`simhangar help all`).
#![cfg(unix)]

mod scratch;

use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

use scratch::Scratch;

/// A `bin` in `dir` holding a stub `simhangar` that records its arguments in
/// `dir/ran` and runs `answer`, a shell script given them as `$@`.
fn stub(dir: &Path, answer: &str) -> std::path::PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let simhangar = bin.join("simhangar");
    fs::write(
        &simhangar,
        format!(
            "#!/bin/sh\necho \"$*\" >>'{}'\n{answer}\n",
            dir.join("ran").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&simhangar, fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// Runs `agent-xcode simulator <args>` with `bin` alone as its `PATH`: its
/// stdout, its exit code, and what simhangar ran with.
fn simulator(dir: &Path, bin: &Path, args: &[&str]) -> (String, i32, Vec<String>) {
    let output = Command::new(env!("CARGO_BIN_EXE_agent-xcode"))
        .arg("simulator")
        .args(args)
        .env("PATH", bin)
        .output()
        .unwrap();
    let ran = fs::read_to_string(dir.join("ran")).unwrap_or_default();
    (
        String::from_utf8(output.stdout).unwrap(),
        output.status.code().unwrap(),
        ran.lines().map(String::from).collect(),
    )
}

#[test]
fn a_lease_answers_the_udid_alone_leased_to_its_caller_with_each_need() {
    let dir = Scratch::new("simulator-lease");
    let bin = stub(
        &dir,
        r#"echo '{"udid":"U1","name":"simhangar iPhone 18 Pro","device_type":"com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro","runtime":"com.apple.CoreSimulator.SimRuntime.iOS-27-3","from":"idle","needs":[],"turned_on":[],"untrimmed":[],"ms":812}'"#,
    );
    let (answer, code, ran) = simulator(&dir, &bin, &["lease", "--needs", "push"]);
    assert_eq!((answer.as_str(), code), ("{\"udid\":\"U1\"}\n", 0));
    // Its caller, this test, holds the lease: simhangar's own default, its
    // parent, would be agent-xcode, which ends at once. The needs named are
    // the lease's alone.
    assert_eq!(
        ran,
        [format!(
            "lease --holder {} --needs push",
            std::process::id()
        )]
    );
    let (_, _, ran) = simulator(
        &dir,
        &bin,
        &[
            "lease",
            "--holder",
            "42",
            "--device-type",
            "com.apple.CoreSimulator.SimDeviceType.iPad-Pro-13-inch-M5",
            "--runtime",
            "27.3",
            "--boot-within",
            "60",
        ],
    );
    // A lease that names none turns on what the gates still calling this
    // were measured to need, as the pool's untrimmed simulator gave them.
    assert_eq!(
        ran[1],
        "lease --runtime 27.3 --device com.apple.CoreSimulator.SimDeviceType.iPad-Pro-13-inch-M5 --holder 42 --boot-within 60 --needs storekit"
    );
}

#[test]
fn a_refusal_is_simhangar_s_with_its_message_and_fix() {
    let dir = Scratch::new("simulator-refused");
    let bin = stub(
        &dir,
        r#"echo '{"error":"no runtime","faults":[{"code":"no_simulator","message":"no iOS runtime is installed","fix":"xcodebuild -downloadPlatform iOS"}]}'; exit 1"#,
    );
    let (answer, code, _) = simulator(&dir, &bin, &["lease", "--holder", "1"]);
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "no_simulator", "{answer}");
    assert_eq!(
        answer["faults"][0]["message"],
        "no iOS runtime is installed"
    );
    assert_eq!(
        answer["faults"][0]["fix"],
        "xcodebuild -downloadPlatform iOS"
    );
    let bin = stub(
        &dir,
        r#"echo '{"error":"x","faults":[{"code":"not_leased","message":"no lease of U9","fix":"release only what lease answered"}]}'; exit 1"#,
    );
    let (answer, code, _) = simulator(&dir, &bin, &["release", "U9"]);
    assert_eq!(code, 1, "{answer}");
    assert!(answer.contains(r#""code":"not_leased""#), "{answer}");
}

#[test]
fn an_unknown_need_is_a_usage_and_a_failed_exit_a_refusal_without_its_error() {
    let dir = Scratch::new("simulator-usage");
    let bin = stub(
        &dir,
        r#"echo '{"error":"x","faults":[{"code":"unknown_need","message":"no need wifi","fix":"name one of simhangar help needs"}]}'; exit 2"#,
    );
    let (answer, code, _) = simulator(&dir, &bin, &["lease", "--needs", "wifi"]);
    assert_ne!(code, 0, "{answer}");
    assert!(answer.contains(r#""code":"usage""#), "{answer}");
    // A simhangar that ends failed is refused even when its JSON names no
    // error.
    let bin = stub(&dir, "echo '{}'; exit 1");
    let (answer, code, _) = simulator(&dir, &bin, &["status"]);
    assert_eq!(code, 1, "{answer}");
    assert!(answer.contains(r#""code":"simulator_failed""#), "{answer}");
}

#[test]
fn without_simhangar_it_is_refused_naming_its_install() {
    let dir = Scratch::new("simulator-missing");
    let (answer, code, _) = simulator(&dir, &dir, &["status"]);
    assert_eq!(code, 1, "{answer}");
    assert!(answer.contains(r#""code":"simulator_failed""#), "{answer}");
    assert!(
        answer.contains("brew install sunfmin/tap/simhangar"),
        "{answer}"
    );
}

#[test]
fn a_release_status_and_reap_answer_as_agent_xcode_s_pool_did() {
    let dir = Scratch::new("simulator-pool");
    let bin = stub(
        &dir,
        r#"case $1 in
release) echo '{"released":"U1","uninstalled":["com.example.app"],"kept":[],"turned_off":["com.apple.apsd"],"ms":1830}' ;;
status) echo '{"limit":2,"devices":[{"udid":"U1","name":"simhangar iPhone 18 Pro","runtime":"R","device_type":"T","state":"leased","holder":4242,"since":null,"idle_for":600,"dirty":false,"on":[]},{"udid":"U2","name":"n","runtime":"R","device_type":"T","state":"idle","holder":null,"since":1797500000,"idle_for":600,"dirty":true,"on":[]}],"queue":[]}' ;;
reap) echo '{"shut_down":["U2"],"deleted":["U3"]}' ;;
esac"#,
    );
    let (answer, code, _) = simulator(&dir, &bin, &["release", "U1"]);
    assert_eq!(
        (answer.as_str(), code),
        (
            "{\"released\":\"U1\",\"uninstalled\":[\"com.example.app\"]}\n",
            0
        )
    );
    simulator(&dir, &bin, &["release", "U1", "--idle", "30"]);
    simulator(&dir, &bin, &["release", "U1", "--off"]);
    let (answer, code, _) = simulator(&dir, &bin, &["status"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer,
        concat!(
            r#"{"devices":[{"udid":"U1","runtime":"R","device_type":"T","state":"leased","leased_by":4242,"idle_for":600,"apps":[]},"#,
            r#"{"udid":"U2","runtime":"R","device_type":"T","state":"stale","idle_since":1797500000,"idle_for":600,"apps":[]}]}"#,
            "\n"
        )
    );
    let (answer, _, ran) = simulator(&dir, &bin, &["reap", "--after", "0"]);
    assert_eq!(answer, "{\"reaped\":[\"U2\",\"U3\"]}\n");
    assert_eq!(
        ran,
        [
            "release U1",
            "release U1 --idle 30",
            "release U1 --idle 0",
            "status",
            "reap --after 0"
        ]
    );
}
