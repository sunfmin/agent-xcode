//! `agent-xcode store`, the real binary on a stand-in of App Store Connect's
//! API (tests/fake/curl, its contract in truefit.toml): what `push` finds
//! differs and what it writes, the screenshots it uploads and replaces,
//! App Review's details, the storefronts, `status` and whether each material is ready, and
//! `submit` and `publish`, which only the owner runs. Each
//! test has an app, a state of App Store Connect and an API key of its own.

mod scratch;
mod stand_in;

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use scratch::Scratch;
use serde_json::{Value, json};

/// The binary cargo built for these tests.
const BINARY: &str = env!("CARGO_BIN_EXE_agent-xcode");

/// What App Store Connect holds when a test starts: the app, its info in
/// English, an iOS version being prepared with an English listing, and a
/// live Mac version.
fn connect() -> Value {
    json!({
        "next": 10,
        "apps": {"1": {"bundleId": "com.example.tally", "name": "Tally"}},
        "appInfos": {"2": {"app": "1", "state": "PREPARE_FOR_SUBMISSION"}},
        "appInfoLocalizations": {"3": {"appInfo": "2", "locale": "en-US", "name": "Tally", "subtitle": "Old"}},
        "appStoreVersions": {
            "4": {"app": "1", "platform": "IOS", "versionString": "1.0", "appStoreState": "PREPARE_FOR_SUBMISSION"},
            "5": {"app": "1", "platform": "MAC_OS", "versionString": "0.9", "appStoreState": "READY_FOR_DISTRIBUTION"}
        },
        "appStoreVersionLocalizations": {"6": {"appStoreVersion": "4", "locale": "en-US", "description": "old", "supportUrl": "https://example.com/help"}}
    })
}

/// One test's app, App Store Connect and key.
struct Host {
    root: Scratch,
    app: PathBuf,
    p8: String,
}

impl Host {
    fn new(test: &str) -> Host {
        let root = Scratch::new(&format!("store-{test}"));
        let app = root.join("Tally");
        fs::create_dir_all(app.join("store/main")).unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake/curl");
        std::os::unix::fs::symlink(fake, root.join("bin/curl")).unwrap();
        fs::write(
            app.join("agent-xcode.toml"),
            "name = \"Tally\"\nplatforms = [\"ios\", \"macos\"]\n",
        )
        .unwrap();
        fs::write(
            app.join("project.yml"),
            "targets:\n  Tally:\n    settings:\n      base:\n        PRODUCT_BUNDLE_IDENTIFIER: com.example.tally\n",
        )
        .unwrap();
        fs::write(
            app.join("store/main/en-US.toml"),
            "name = \"Tally\"\nsubtitle = \"Counts\"\ndescription = \"Counts things.\"\nkeywords = \"count,tally\"\nsupport_url = \"https://example.com/help\"\n",
        )
        .unwrap();
        fs::write(
            app.join("store/main/de-DE.toml"),
            "name = \"Zähler\"\ndescription = \"Zählt.\"\n",
        )
        .unwrap();
        fs::write(root.join("asc.json"), connect().to_string()).unwrap();
        Host {
            p8: key(&root),
            root,
            app,
        }
    }

    /// The binary with `args`, on this host's app, stand-in and key.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(BINARY);
        command
            .args(args)
            .args(["--dir", self.app.to_str().unwrap()]);
        self.environment(&mut command);
        command
    }

    /// `command` given this host's stand-in as `curl` and its key, and run by
    /// no factorium worker.
    fn environment<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.root.join("bin").display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .env("FAKE_ASC_STATE", self.root.join("asc.json"))
            .env("ASC_KEY_ID", "KEY")
            .env("ASC_ISSUER_ID", "ISSUER")
            .env("ASC_PRIVATE_KEY_B64", &self.p8)
            .env_remove("FACTORIUM_WORKER")
            .env_remove("TRUEFIT_FAULT")
    }

    /// Runs `command`: its answer and its exit code.
    fn answer(&self, mut command: Command) -> (Value, i32) {
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let answer = serde_json::from_str(&stdout).unwrap_or_else(|_| {
            panic!(
                "no JSON: {stdout} {}",
                String::from_utf8_lossy(&output.stderr)
            )
        });
        (answer, output.status.code().unwrap())
    }

    fn run(&self, args: &[&str]) -> (Value, i32) {
        self.answer(self.command(args))
    }

    /// What App Store Connect holds now.
    fn connect(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.root.join("asc.json")).unwrap()).unwrap()
    }

    /// Each request the stand-in answered, `<method> <path>`.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.root.join("asc.json.calls"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// Writes a screenshot `name` of `locale` on `display`, a PNG header of
    /// `width` by `height` (RGB) and then `body`.
    fn shot(
        &self,
        locale: &str,
        display: &str,
        name: &str,
        (width, height): (u32, u32),
        body: &str,
    ) {
        let dir = self
            .app
            .join(".build/store/shots")
            .join(locale)
            .join(display);
        fs::create_dir_all(&dir).unwrap();
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        bytes.extend(b"IHDR");
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
        bytes.extend(body.as_bytes());
        fs::write(dir.join(name), bytes).unwrap();
    }
}

/// A P-256 key's `.p8`, base64, made by `openssl` for one test.
fn key(root: &Path) -> String {
    let pem = root.join("key.pem");
    let made = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "openssl ecparam -name prime256v1 -genkey -noout | openssl pkcs8 -topk8 -nocrypt -out '{}'",
            pem.display()
        ))
        .status()
        .unwrap();
    assert!(made.success());
    let output = Command::new("base64").arg("-i").arg(&pem).output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Each change of an answer, as `<platform or info> <locale> <field>: <was> -> <now>`.
fn changes(answer: &Value) -> Vec<String> {
    answer["changes"]
        .as_array()
        .unwrap_or_else(|| panic!("no changes: {answer}"))
        .iter()
        .map(|change| {
            format!(
                "{} {} {}: {} -> {}",
                change["platform"].as_str().unwrap_or("info"),
                change["locale"].as_str().unwrap_or("-"),
                change["field"].as_str().unwrap(),
                change["was"].as_str().unwrap_or("none"),
                change["now"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn a_dry_run_answers_each_difference_and_changes_nothing() {
    let host = Host::new("dry-run");
    let (answer, code) = host.run(&["store", "push", "--dry-run"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(answer["pushed"], false);
    assert_eq!(
        changes(&answer),
        [
            "info de-DE name: none -> Zähler",
            "info en-US subtitle: Old -> Counts",
            "IOS de-DE description: none -> Zählt.",
            "IOS en-US description: old -> Counts things.",
            "IOS en-US keywords: none -> count,tally",
        ]
    );
    let findings = answer["findings"].to_string();
    assert!(findings.contains("no version on MAC_OS"), "{findings}");
    assert!(
        findings.contains("no screenshots under .build/store/shots"),
        "{findings}"
    );
    assert_eq!(host.connect(), connect());
    assert!(
        host.calls().iter().all(|call| call.starts_with("GET ")),
        "{:?}",
        host.calls()
    );
}

#[test]
fn a_push_makes_app_store_connect_hold_the_listing_and_the_next_finds_no_change() {
    let host = Host::new("push");
    let (answer, code) = host.run(&["store", "push"]);
    assert_eq!(
        (code, answer["pushed"].clone()),
        (0, json!(true)),
        "{answer}"
    );
    assert_eq!(changes(&answer).len(), 5, "{answer}");
    let held = host.connect();
    assert_eq!(held["appInfoLocalizations"]["3"]["subtitle"], "Counts");
    assert_eq!(
        held["appStoreVersionLocalizations"]["6"]["keywords"],
        "count,tally"
    );
    let german: Vec<&Value> = held["appStoreVersionLocalizations"]
        .as_object()
        .unwrap()
        .values()
        .filter(|l| l["locale"] == "de-DE")
        .collect();
    assert_eq!(german.len(), 1);
    assert_eq!(german[0]["description"], "Zählt.");
    assert_eq!(german[0]["appStoreVersion"], "4");
    // The live Mac version is never written.
    assert!(
        !host
            .calls()
            .iter()
            .any(|call| call.contains("/appStoreVersions/5/") && !call.starts_with("GET"))
    );

    let (again, code) = host.run(&["store", "push"]);
    assert_eq!(
        (code, changes(&again)),
        (0, Vec::<String>::new()),
        "{again}"
    );
}

#[test]
fn screenshots_are_uploaded_in_order_and_replaced_only_when_they_differ() {
    let host = Host::new("screenshots");
    host.shot(
        "en-US",
        "APP_IPHONE_67",
        "01-counter.png",
        (1320, 2868),
        "first",
    );
    host.shot(
        "en-US",
        "APP_IPHONE_67",
        "02-counted.png",
        (1320, 2868),
        "second",
    );
    let (answer, code) = host.run(&["store", "push"]);
    assert_eq!(code, 0, "{answer}");
    assert!(
        changes(&answer).contains(&String::from(
            "IOS en-US screenshots APP_IPHONE_67: none -> 2 screenshots"
        )),
        "{answer}"
    );
    let shots = |held: &Value| -> Vec<(String, String, String)> {
        held["appScreenshots"]
            .as_object()
            .map(|shots| {
                let mut listed: Vec<(u64, (String, String, String))> = shots
                    .iter()
                    .map(|(id, shot)| {
                        (
                            id.parse().unwrap(),
                            (
                                shot["fileName"].as_str().unwrap().to_owned(),
                                shot["assetDeliveryState"]["state"].as_str().unwrap().to_owned(),
                                held["appScreenshotSets"][shot["appScreenshotSet"].as_str().unwrap()]["screenshotDisplayType"]
                                    .as_str()
                                    .unwrap()
                                    .to_owned(),
                            ),
                        )
                    })
                    .collect();
                listed.sort();
                listed.into_iter().map(|(_, shot)| shot).collect()
            })
            .unwrap_or_default()
    };
    let complete = |name: &str| {
        (
            String::from(name),
            String::from("COMPLETE"),
            String::from("APP_IPHONE_67"),
        )
    };
    assert_eq!(
        shots(&host.connect()),
        [complete("01-counter.png"), complete("02-counted.png")]
    );

    let (same, _) = host.run(&["store", "push", "--dry-run"]);
    assert!(
        !changes(&same).iter().any(|c| c.contains("screenshots")),
        "{same}"
    );

    host.shot(
        "en-US",
        "APP_IPHONE_67",
        "02-counted.png",
        (1320, 2868),
        "changed",
    );
    let (changed, code) = host.run(&["store", "push"]);
    assert_eq!(code, 0, "{changed}");
    assert!(
        changes(&changed).contains(&String::from(
            "IOS en-US screenshots APP_IPHONE_67: 2 screenshots -> 2 screenshots"
        )),
        "{changed}"
    );
    assert_eq!(
        shots(&host.connect()),
        [complete("01-counter.png"), complete("02-counted.png")]
    );
    let deleted = host
        .calls()
        .iter()
        .filter(|call| call.starts_with("DELETE /v1/appScreenshots/"))
        .count();
    assert_eq!(deleted, 2);
}

#[test]
fn a_screenshot_of_a_language_no_listing_has_or_another_platform_s_display_is_not_uploaded() {
    let host = Host::new("screenshot-elsewhere");
    host.shot(
        "fr-FR",
        "APP_IPHONE_67",
        "01-counter.png",
        (1320, 2868),
        "french",
    );
    host.shot(
        "en-US",
        "APP_DESKTOP",
        "01-counter.png",
        (2880, 1800),
        "mac",
    );
    let (answer, code) = host.run(&["store", "push"]);
    assert_eq!(code, 0, "{answer}");
    assert!(
        !changes(&answer).iter().any(|c| c.contains("screenshots")),
        "{answer}"
    );
    assert!(
        host.connect()
            .get("appScreenshots")
            .is_none_or(|shots| { shots.as_object().is_none_or(serde_json::Map::is_empty) })
    );
}

#[test]
fn shots_run_the_test_on_a_leased_newest_pro_max_and_leave_it_shut_down() {
    let host = Host::new("shots-device");
    fs::write(
        host.app.join("store/screenshots.toml"),
        "scenes = [\"counter\"]\n",
    )
    .unwrap();
    let bin = host.root.join("bin");
    stand_in::link(&bin);
    // Each records its arguments in one log, in the order they ran; simhangar
    // answers as its manual says.
    let log = host.root.join("ran");
    let lease = r#"{"udid":"U1","name":"simhangar iPhone 18 Pro Max","device_type":"com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro-Max","runtime":"com.apple.CoreSimulator.SimRuntime.iOS-27-3","from":"new","needs":[],"turned_on":[],"untrimmed":[],"ms":812}"#;
    let release = r#"{"released":"U1","uninstalled":["com.example.tally"],"kept":[],"turned_off":[],"ms":1830}"#;
    for (program, answer) in [
        ("xcodegen", String::new()),
        ("xcodebuild", String::new()),
        (
            "simhangar",
            format!("case $1 in lease) echo '{lease}' ;; release) echo '{release}' ;; esac\n"),
        ),
    ] {
        let path = bin.join(program);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\necho \"{program} $*\" >>'{}'\n{answer}exit 0\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
    let mut shots = host.command(&["store", "shots"]);
    shots.env("PATH", &bin);
    let (answer, code) = host.answer(shots);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "bad_screenshot", "{answer}");
    assert!(
        answer["faults"][0]["message"].as_str().unwrap().ends_with(
            "APP_IPHONE_67/de-DE/counter.png is missing: the screenshot test did not write it"
        ),
        "{answer}"
    );
    let ran = fs::read_to_string(&log).unwrap();
    let ran: Vec<&str> = ran.lines().collect();
    assert_eq!(ran.len(), 4, "{ran:#?}");
    assert_eq!(ran[0], "xcodegen generate", "{ran:#?}");
    // The newest Pro Max, leased to this command, and shut down at its
    // release, kept for the next `store shots` to boot.
    let held = ran[1]
        .strip_prefix("simhangar lease --device com.apple.CoreSimulator.SimDeviceType.iPhone-18-Pro-Max --holder ")
        .unwrap_or_else(|| panic!("{ran:#?}"));
    assert!(held.parse::<u32>().is_ok(), "{ran:#?}");
    assert!(
        ran[2].starts_with("xcodebuild ")
            && ran[2].contains("-scheme TallyScreenshots -destination id=U1 "),
        "{ran:#?}"
    );
    assert_eq!(ran[3], "simhangar release U1 --idle 0", "{ran:#?}");
}

#[test]
fn shots_refused_a_lease_answer_its_fault_as_agent_xcode_s() {
    let host = Host::new("shots-refused");
    fs::write(
        host.app.join("store/screenshots.toml"),
        "scenes = [\"counter\"]\n",
    )
    .unwrap();
    let bin = host.root.join("bin");
    stand_in::link(&bin);
    for program in ["xcodegen", "xcodebuild"] {
        let path = bin.join(program);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
    let refusal = |code: &str| {
        format!(
            r#"echo '{{"error":"refused","faults":[{{"code":"{code}","message":"said {code}","fix":"fix {code}"}}]}}'; exit 1"#
        )
    };
    // simhangar's codes kept as agent-xcode's, its message and fix with them;
    // a failed exit is refused even when its JSON names no error.
    for (lease, code, message) in [
        (refusal("unknown_need"), "usage", "said unknown_need"),
        (refusal("usage"), "usage", "said usage"),
        (refusal("no_simulator"), "no_simulator", "said no_simulator"),
        (refusal("busy"), "simulator_failed", "said busy"),
        (
            String::from(r#"echo '{"udid":"U1"}'; exit 1"#),
            "simulator_failed",
            "refused",
        ),
    ] {
        let path = bin.join("simhangar");
        fs::write(&path, format!("#!/bin/sh\n{lease}\n")).unwrap();
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let mut shots = host.command(&["store", "shots"]);
        shots.env("PATH", &bin);
        let (answer, _) = host.answer(shots);
        let fault = &answer["faults"][0];
        assert_eq!(fault["code"], code, "{lease}: {answer}");
        assert!(
            fault["message"].as_str().unwrap().contains(message),
            "{lease}: {answer}"
        );
    }
}

#[test]
fn a_screenshot_whose_md5_openssl_fails_or_gives_short_is_refused() {
    let host = Host::new("screenshot-md5");
    host.shot(
        "en-US",
        "APP_IPHONE_67",
        "01-counter.png",
        (1320, 2868),
        "first",
    );
    let real = Command::new("sh")
        .args(["-c", "command -v openssl"])
        .output()
        .unwrap();
    let real = String::from_utf8_lossy(&real.stdout).trim().to_owned();
    let fake = host.root.join("bin/openssl");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\n[ \"$1 $2\" = \"dgst -md5\" ] || exec '{real}' \"$@\"\necho \"$FAKE_MD5 *$4\"\nexit $FAKE_MD5_EXIT\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    for (hash, exit) in [("0123456789abcdef0123456789abcdef", "1"), ("0123", "0")] {
        let mut push = host.command(&["store", "push", "--dry-run"]);
        push.env("FAKE_MD5", hash).env("FAKE_MD5_EXIT", exit);
        let (answer, code) = host.answer(push);
        assert_ne!(code, 0, "{hash} {exit}: {answer}");
        assert!(
            answer.to_string().contains("openssl gave no MD5"),
            "{hash} {exit}: {answer}"
        );
    }
}

#[test]
fn a_screenshot_of_a_size_its_display_does_not_take_is_refused_before_any_request() {
    let host = Host::new("screenshot-size");
    host.shot(
        "en-US",
        "APP_IPAD_PRO_3GEN_129",
        "01-counter.png",
        (1320, 2868),
        "iphone-sized",
    );
    let (answer, code) = host.run(&["store", "push"]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "bad_screenshot");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("is 1320x2868: App Store Connect takes 2064x2752"),
        "{answer}"
    );
    assert!(host.calls().is_empty());
}

#[test]
fn a_key_app_store_connect_does_not_take_is_refused_quoting_it() {
    let host = Host::new("unauthorized");
    let mut command = host.command(&["store", "push", "--dry-run"]);
    command.env("TRUEFIT_FAULT", "unauthorized");
    let (answer, code) = host.answer(command);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "store_failed");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("401 NOT_AUTHORIZED"),
        "{answer}"
    );
}

#[test]
fn without_the_key_each_credential_missing_is_named() {
    let host = Host::new("no-key");
    let mut command = host.command(&["store", "status"]);
    command
        .env_remove("ASC_ISSUER_ID")
        .env("ASC_PRIVATE_KEY_B64", "");
    let (answer, code) = host.answer(command);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "no_credentials");
    assert_eq!(
        answer["error"],
        "the environment lacks ASC_ISSUER_ID, ASC_PRIVATE_KEY_B64"
    );
    assert!(host.calls().is_empty());
}

#[test]
fn a_malformed_store_is_refused_naming_each_file() {
    let host = Host::new("malformed");
    fs::write(host.app.join("store/main/en-US.toml"), "colour = \"red\"\n").unwrap();
    let (answer, code) = host.run(&["store", "push", "--dry-run"]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "bad_store");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("store/main/en-US.toml holds `colour`"),
        "{answer}"
    );
    let (answer, _) = host.run(&["store", "status", "--edition", "cn"]);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("has no edition `cn`: its editions are main"),
        "{answer}"
    );
}

#[test]
fn only_the_owner_submits_for_review_and_never_a_factorium_worker() {
    let host = Host::new("submit");
    let (answer, code) = host.run(&["store", "submit"]);
    assert_eq!(
        (code, answer["faults"][0]["code"].clone()),
        (1, json!("not_the_owner")),
        "{answer}"
    );
    let mut worker = host.command(&["store", "submit", "--owner"]);
    worker.env("FACTORIUM_WORKER", "some-worker");
    let (answer, code) = host.answer(worker);
    assert_eq!(
        (code, answer["faults"][0]["code"].clone()),
        (1, json!("not_the_owner")),
        "{answer}"
    );
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("FACTORIUM_WORKER"),
        "{answer}"
    );
    assert!(host.calls().is_empty(), "{:?}", host.calls());

    let (answer, code) = host.run(&["store", "submit", "--owner"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer["submitted"],
        json!([{"edition": "main", "platform": "IOS", "version": "1.0", "state": "WAITING_FOR_REVIEW"}])
    );
    let (again, code) = host.run(&["store", "submit", "--owner"]);
    assert_eq!(code, 1, "{again}");
    assert!(
        again["error"]
            .as_str()
            .unwrap()
            .contains("no version of main is ready to submit"),
        "{again}"
    );
}

#[test]
fn only_the_owner_releases_a_version_that_passed_review() {
    let host = Host::new("publish");
    let mut held = connect();
    held["appStoreVersions"]["4"]["appStoreState"] = json!("PENDING_DEVELOPER_RELEASE");
    fs::write(host.root.join("asc.json"), held.to_string()).unwrap();
    let (answer, code) = host.run(&["store", "publish"]);
    assert_eq!(
        (code, answer["faults"][0]["code"].clone()),
        (1, json!("not_the_owner")),
        "{answer}"
    );
    let (answer, code) = host.run(&["store", "publish", "--owner"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer["published"],
        json!([{"edition": "main", "platform": "IOS", "version": "1.0", "state": "READY_FOR_DISTRIBUTION"}])
    );
}

/// A `review.toml` with a contact, notes and a review account read from
/// `REVIEW_NAME` and `REVIEW_PASSWORD`.
const REVIEW: &str = "contact_first_name = \"Ada\"\ncontact_last_name = \"Lovelace\"\ncontact_phone = \"+1 555 0100\"\ncontact_email = \"ada@example.com\"\nnotes = \"Tap + to count.\"\ndemo_account_name_env = \"REVIEW_NAME\"\ndemo_account_password_env = \"REVIEW_PASSWORD\"\n";

#[test]
fn a_push_creates_the_review_details_never_showing_the_password_and_the_next_finds_no_change() {
    let host = Host::new("review");
    fs::write(host.app.join("store/main/review.toml"), REVIEW).unwrap();
    let push = || {
        let mut command = host.command(&["store", "push"]);
        command
            .env("REVIEW_NAME", "reviewer@example.com")
            .env("REVIEW_PASSWORD", "s3cret-pw");
        host.answer(command)
    };
    let (answer, code) = push();
    assert_eq!(code, 0, "{answer}");
    assert!(!answer.to_string().contains("s3cret-pw"), "{answer}");
    let review: Vec<String> = changes(&answer)
        .into_iter()
        .filter(|change| change.starts_with("IOS - "))
        .collect();
    assert_eq!(
        review,
        [
            "IOS - contact_first_name: none -> Ada",
            "IOS - contact_last_name: none -> Lovelace",
            "IOS - contact_phone: none -> +1 555 0100",
            "IOS - contact_email: none -> ada@example.com",
            "IOS - notes: none -> Tap + to count.",
            "IOS - demo_account_required: none -> true",
            "IOS - demo_account_name: none -> reviewer@example.com",
            "IOS - demo_account_password: none -> (not shown)",
        ]
    );
    let held = host.connect();
    let details: Vec<&Value> = held["appStoreReviewDetails"]
        .as_object()
        .unwrap()
        .values()
        .collect();
    assert_eq!(details.len(), 1, "{held}");
    assert_eq!(details[0]["appStoreVersion"], "4");
    assert_eq!(details[0]["demoAccountRequired"], true);
    assert_eq!(details[0]["demoAccountPassword"], "s3cret-pw");
    // The live Mac version's review details are never written.
    assert!(
        !host
            .calls()
            .iter()
            .any(|call| call.starts_with("POST /v1/appStoreReviewDetails") && call.contains('5'))
    );

    let before = host.calls().len();
    let (again, code) = push();
    assert_eq!(
        (code, changes(&again)),
        (0, Vec::<String>::new()),
        "{again}"
    );
    // Nothing differs, so the review details are not written again.
    let written: Vec<String> = host.calls()[before..]
        .iter()
        .filter(|call| call.contains("appStoreReviewDetails") && !call.starts_with("GET"))
        .cloned()
        .collect();
    assert!(written.is_empty(), "{written:?}");
}

#[test]
fn a_review_account_whose_variable_is_unset_is_refused_naming_it() {
    let host = Host::new("review-unset");
    fs::write(host.app.join("store/main/review.toml"), REVIEW).unwrap();
    let mut command = host.command(&["store", "push", "--dry-run"]);
    command
        .env("REVIEW_NAME", "reviewer@example.com")
        .env_remove("REVIEW_PASSWORD");
    let (answer, code) = host.answer(command);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "no_credentials");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("lacks REVIEW_PASSWORD,"),
        "{answer}"
    );
    assert!(host.calls().is_empty(), "{:?}", host.calls());
}

#[test]
fn status_answers_each_material_ready_or_not_with_a_fix_for_each_not_ready() {
    let host = Host::new("ready");
    fs::write(
        host.app.join("store/main/en-US.toml"),
        "name = \"Tally\"\ndescription = \"old\"\nprivacy_policy_url = \"https://example.com/privacy\"\n",
    )
    .unwrap();
    fs::remove_file(host.app.join("store/main/de-DE.toml")).unwrap();
    let mut held = connect();
    held["appInfoLocalizations"]["3"]["privacyPolicyUrl"] = json!("https://example.com/privacy");
    held["appStoreVersionLocalizations"]["6"]["keywords"] = json!("count");
    held["appScreenshotSets"] = json!({"7": {"appStoreVersionLocalization": "6", "screenshotDisplayType": "APP_IPHONE_67"}});
    held["appScreenshots"] = json!({"8": {"appScreenshotSet": "7", "fileName": "01-counter.png"}});
    held["appStoreReviewDetails"] = json!({"9": {"appStoreVersion": "4", "contactFirstName": "Ada", "demoAccountRequired": false}});
    held["ageRatingDeclarations"] = json!({"11": {"appInfo": "2", "violenceRealistic": "NONE"}});
    fs::write(host.root.join("asc.json"), held.to_string()).unwrap();

    let (answer, code) = host.run(&["store", "status"]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        answer["versions"],
        json!([
            {"edition": "main", "platform": "IOS", "version": "1.0", "state": "PREPARE_FOR_SUBMISSION"},
            {"edition": "main", "platform": "MAC_OS", "version": "0.9", "state": "READY_FOR_DISTRIBUTION"}
        ]),
        "each platform's newest version and its state"
    );
    let materials: Vec<String> = answer["materials"]
        .as_array()
        .unwrap_or_else(|| panic!("no materials: {answer}"))
        .iter()
        .map(|m| {
            format!(
                "{} {} {}: {}",
                m["platform"].as_str().unwrap_or("info"),
                m["locale"].as_str().unwrap_or("-"),
                m["material"].as_str().unwrap(),
                m["ready"]
            )
        })
        .collect();
    assert_eq!(
        materials,
        [
            "info en-US name: true",
            "info en-US subtitle: true",
            "info en-US privacy_policy_url: true",
            "info - age rating: false",
            "IOS - version: true",
            "IOS en-US description: true",
            "IOS en-US keywords: true",
            "IOS en-US support_url: true",
            "IOS en-US screenshots APP_IPHONE_67: true",
            "IOS en-US screenshots APP_IPAD_PRO_3GEN_129: false",
            "IOS - review details: false",
            "MAC_OS - version: false",
        ]
    );
    let findings = answer["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 4, "{answer}");
    let said = |n: usize| {
        (
            findings[n]["finding"].as_str().unwrap(),
            findings[n]["fix"].as_str().unwrap(),
        )
    };
    assert!(
        said(0).0.contains("main's age rating is not declared")
            && said(0).1.starts_with("a person answers"),
        "{answer}"
    );
    assert!(
        said(1).0.contains("screenshots APP_IPAD_PRO_3GEN_129")
            && said(1).1.contains("store shots"),
        "{answer}"
    );
    assert!(
        said(2).0.contains("`contact_last_name` unset")
            && said(2).1.contains("store/main/review.toml"),
        "{answer}"
    );
    assert!(
        said(3).0.contains("no version on MAC_OS") && said(3).1.starts_with("a person makes"),
        "{answer}"
    );
    assert!(
        host.calls().iter().all(|call| call.starts_with("GET ")),
        "{:?}",
        host.calls()
    );
}

impl Host {
    /// A host whose edition's `edition.toml` is `edition`, its App Store
    /// Connect knowing the storefronts `territories`, the app's availability
    /// not set.
    fn storefronts(test: &str, edition: &str, territories: &[&str]) -> Host {
        let host = Host::new(test);
        host.edition(edition);
        let mut held = connect();
        for territory in territories {
            held["territories"][territory] = json!({"currency": "USD"});
        }
        host.hold(&held);
        host
    }

    fn edition(&self, text: &str) {
        fs::write(self.app.join("store/main/edition.toml"), text).unwrap();
    }

    fn hold(&self, held: &Value) {
        fs::write(self.root.join("asc.json"), held.to_string()).unwrap();
    }

    /// The storefronts App Store Connect offers the app in, sorted, and
    /// whether it offers it in those Apple adds later.
    fn offered(&self) -> (Vec<String>, Value) {
        let held = self.connect();
        let mut offered: Vec<String> = held["territoryAvailabilities"]
            .as_object()
            .unwrap_or_else(|| panic!("no availability: {held}"))
            .values()
            .filter(|row| row["available"] == true)
            .map(|row| row["territory"].as_str().unwrap().to_owned())
            .collect();
        offered.sort();
        let later = held["appAvailabilities"]["1"]["availableInNewTerritories"].clone();
        (offered, later)
    }

    /// Whether `store status` answers the storefronts ready (none when it
    /// answers no such material), and the finding and the fix it gives of
    /// them, empty when none.
    fn storefronts_ready(&self) -> (Option<bool>, String) {
        let (answer, code) = self.run(&["store", "status"]);
        assert_eq!(code, 0, "{answer}");
        let ready = answer["materials"]
            .as_array()
            .unwrap()
            .iter()
            .find(|material| material["material"] == "storefronts")
            .map(|material| material["ready"].as_bool().unwrap());
        let said = answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["finding"].as_str().unwrap().contains("storefronts"))
            .map(|finding| {
                format!(
                    "{} | {}",
                    finding["finding"].as_str().unwrap(),
                    finding["fix"].as_str().unwrap()
                )
            })
            .collect();
        (ready, said)
    }

    /// The requests that changed an availability.
    fn availability_writes(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|call| !call.starts_with("GET ") && call.contains("vailabilities"))
            .collect()
    }
}

/// The changes of the storefronts in `answer`.
fn storefront_changes(answer: &Value) -> Vec<String> {
    changes(answer)
        .into_iter()
        .filter(|change| change.contains("storefronts"))
        .collect()
}

#[test]
fn an_edition_of_one_storefront_or_of_every_one_but_it_pushes_what_it_says_once_then_what_differs_alone()
 {
    // The one storefront is the last of more than a page of them: every
    // page is read.
    let pages: Vec<String> = (b'A'..=b'J')
        .flat_map(|a| (b'A'..=b'Z').map(move |b| format!("Z{}{}", char::from(a), char::from(b))))
        .collect();
    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
    let mut except = None;
    for (test, edition, territories, now, offered, later) in [
        (
            "storefronts-only",
            "storefronts = [\"ZJZ\"]\n",
            pages.as_slice(),
            "ZJZ",
            vec!["ZJZ"],
            false,
        ),
        (
            "storefronts-except",
            "storefronts_except = [\"CHN\"]\n",
            &["USA", "CHN", "FRA", "JPN"][..],
            "every storefront but CHN",
            vec!["FRA", "JPN", "USA"],
            true,
        ),
    ] {
        let host = Host::storefronts(test, edition, territories);
        let (ready, said) = host.storefronts_ready();
        assert_eq!(ready, Some(false), "{test}");
        assert!(
            said.ends_with("| run `agent-xcode store push`"),
            "{test}: {said}"
        );

        let change = format!("info - storefronts: none -> {now}");
        let (dry, code) = host.run(&["store", "push", "--dry-run"]);
        assert_eq!(
            (code, storefront_changes(&dry)),
            (0, vec![change.clone()]),
            "{test}"
        );
        assert_eq!(host.availability_writes(), Vec::<String>::new(), "{test}");

        let (pushed, code) = host.run(&["store", "push"]);
        assert_eq!(
            (code, storefront_changes(&pushed)),
            (0, vec![change]),
            "{test}"
        );
        assert_eq!(
            host.offered(),
            (
                offered.into_iter().map(String::from).collect(),
                json!(later)
            ),
            "{test}"
        );
        assert_eq!(
            host.storefronts_ready(),
            (Some(true), String::new()),
            "{test}"
        );

        let (again, code) = host.run(&["store", "push"]);
        assert_eq!((code, changes(&again)), (0, Vec::<String>::new()), "{test}");
        assert_eq!(
            host.availability_writes(),
            ["POST /v2/appAvailabilities"],
            "{test}"
        );
        except = Some(host);
    }

    // A storefront that differs from the file is not ready, and a push
    // changes it alone.
    let host = except.unwrap();
    let mut held = host.connect();
    held["territoryAvailabilities"]["1-CHN"]["available"] = json!(true);
    held["territoryAvailabilities"]["1-FRA"]["available"] = json!(false);
    host.hold(&held);

    let (ready, said) = host.storefronts_ready();
    assert_eq!(ready, Some(false));
    assert!(
        said.contains("every storefront but FRA")
            && said.contains("store/main/edition.toml says every storefront but CHN")
            && said.ends_with("| run `agent-xcode store push`"),
        "{said}"
    );
    let (pushed, code) = host.run(&["store", "push"]);
    assert_eq!(
        (code, storefront_changes(&pushed)),
        (
            0,
            vec![String::from(
                "info - storefronts: every storefront but FRA -> every storefront but CHN"
            )]
        )
    );
    assert_eq!(
        host.availability_writes()[1..],
        [
            "PATCH /v1/territoryAvailabilities/1-CHN",
            "PATCH /v1/territoryAvailabilities/1-FRA"
        ]
    );
    assert_eq!(host.storefronts_ready(), (Some(true), String::new()));

    // Once set, the storefronts Apple adds later stay offered when the
    // edition then names its storefronts: those are a person's to change.
    host.edition("storefronts = [\"CHN\"]\n");
    let (ready, said) = host.storefronts_ready();
    assert_eq!(ready, Some(false));
    assert!(
        said.contains("run `agent-xcode store push`, then a person"),
        "{said}"
    );
    let (pushed, code) = host.run(&["store", "push"]);
    assert_eq!(code, 0, "{pushed}");
    assert_eq!(host.offered(), (vec![String::from("CHN")], json!(true)));
    let findings = pushed["findings"].to_string();
    assert!(
        findings.contains("storefronts Apple adds later") && findings.contains("a person"),
        "{findings}"
    );

    // The storefronts of today are as the file says; those to come are not.
    let (ready, said) = host.storefronts_ready();
    assert_eq!(ready, Some(false));
    assert!(said.contains("| a person"), "{said}");
    let mut held = host.connect();
    held["appAvailabilities"]["1"]["availableInNewTerritories"] = json!(false);
    host.hold(&held);
    assert_eq!(host.storefronts_ready(), (Some(true), String::new()));
}

#[test]
fn a_storefront_app_store_connect_does_not_list_is_refused_and_nothing_written() {
    let host = Host::storefronts(
        "storefronts-unlisted",
        "storefronts_except = [\"CHM\"]\n",
        &["USA", "CHN"],
    );
    let refused = |host: &Host, args: &[&str]| {
        let (answer, code) = host.run(args);
        assert_eq!(code, 1, "{answer}");
        assert_eq!(answer["faults"][0]["code"], "bad_store");
        let said = answer["error"].as_str().unwrap();
        assert!(
            said.contains("store/main/edition.toml") && said.contains("CHM"),
            "{said}"
        );
    };
    refused(&host, &["store", "push"]);
    assert_eq!(host.availability_writes(), Vec::<String>::new());
    host.edition("storefronts_except = [\"CHN\"]\n");
    host.run(&["store", "push"]);
    host.edition("storefronts_except = [\"CHM\"]\n");
    refused(&host, &["store", "push"]);
    refused(&host, &["store", "status"]);
}

#[test]
fn an_edition_giving_both_forms_or_a_malformed_storefront_is_refused_naming_its_file() {
    let host = Host::new("storefronts-malformed");
    for edition in [
        "storefronts = [\"CHN\"]\nstorefronts_except = [\"USA\"]\n",
        "storefronts = [\"cn\"]\n",
    ] {
        host.edition(edition);
        let (answer, code) = host.run(&["store", "push", "--dry-run"]);
        assert_eq!(code, 1, "{answer}");
        assert_eq!(answer["faults"][0]["code"], "bad_store", "{answer}");
        assert!(
            answer["error"]
                .as_str()
                .unwrap()
                .contains("store/main/edition.toml"),
            "{answer}"
        );
    }
    assert!(host.calls().is_empty());
}

#[test]
fn an_edition_that_says_no_storefronts_leaves_availability_unread() {
    let host = Host::new("storefronts-unsaid");
    host.edition("bundle_id = \"com.example.tally\"\n");
    let (answer, code) = host.run(&["store", "push"]);
    assert_eq!((code, changes(&answer).len()), (0, 5), "{answer}");
    assert_eq!(host.storefronts_ready(), (None, String::new()));
    assert!(
        !host.calls().iter().any(|call| call.contains("vailabilit")),
        "{:?}",
        host.calls()
    );
}

/// truefit.toml's contract of the stand-in, `[[standin]] app-store-connect`.
fn contract() -> toml::Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../truefit.toml");
    let whole: toml::Value = toml::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    named(&whole["standin"], "app-store-connect")
}

/// The table of `tables` whose `name` is `name`.
fn named(tables: &toml::Value, name: &str) -> toml::Value {
    let tables = tables.as_array().unwrap();
    let found = tables.iter().find(|t| t["name"].as_str() == Some(name));
    found.unwrap_or_else(|| panic!("no {name}")).clone()
}

/// The words of a command line in truefit.toml.
fn words(line: &toml::Value) -> Vec<String> {
    let line = line.as_array().unwrap().iter();
    line.map(|word| word.as_str().unwrap().to_owned()).collect()
}

impl Host {
    /// `line` run from `dir` as the contract's `real` side is, the stand-in
    /// the `curl` on PATH: its stdout, its stderr and whether it succeeded.
    fn contract_run(&self, dir: &Path, line: &[String], worker: &str) -> (String, String, bool) {
        let output = self
            .environment(&mut Command::new(&line[0]))
            .args(&line[1..])
            .current_dir(dir)
            .env("FACTORIUM_WORKER", worker)
            .output()
            .unwrap();
        (
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
            output.status.success(),
        )
    }
}

/// The repository's root, where truefit runs a `ready`.
fn repository() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap()
}

/// The contract's `side` (`run` or `real`) given `case`'s arguments, its
/// wrapper by its whole path, as truefit starts it.
fn case_line(side: &str, case: &str) -> Vec<String> {
    let contract = contract();
    let mut line = words(&contract[side]);
    line[0] = repository().join(&line[0]).display().to_string();
    line.extend(words(&named(&contract["case"], case)["args"]));
    line
}

#[test]
fn the_contracts_stand_in_answers_from_any_directory() {
    let host = Host::new("contract-directory");
    let line = case_line("run", "app-infos");
    let (stdout, stderr, _) = host.contract_run(&host.root, &line, "");
    assert_eq!(
        stdout,
        "exit 0\n{\"data\":[{\"attributes\":{\"state\":\"PREPARE_FOR_SUBMISSION\"},\"id\":\"2\",\"type\":\"appInfos\"}]}\n",
        "{stderr}"
    );
}

#[test]
fn the_contracts_real_run_is_ready_only_with_its_app_record_read_by_one_get() {
    let host = Host::new("contract-ready");
    let ready = words(&contract()["ready"]);
    let (_, stderr, held) = host.contract_run(&repository(), &ready, "");
    assert!(!held, "ready with no record: {stderr}");
    assert_eq!(host.calls(), ["GET /v1/apps"], "{stderr}");

    // The bundle id under another id is not the record the cases name.
    let mut other = connect();
    other["apps"] =
        json!({"11": {"bundleId": "com.example.storecontract", "name": "Store Contract"}});
    fs::write(host.root.join("asc.json"), other.to_string()).unwrap();
    assert!(!host.contract_run(&repository(), &ready, "").2);

    let record = repository().join("crates/agent-xcode/tests/fake/asc/asc.json");
    fs::copy(record, host.root.join("asc.json")).unwrap();
    let (_, stderr, held) = host.contract_run(&repository(), &ready, "");
    assert!(held, "not ready with the record: {stderr}");
    assert_eq!(host.calls(), ["GET /v1/apps"; 3]);
}

#[test]
fn the_contract_sends_no_release_under_a_factorium_worker() {
    let host = Host::new("contract-release");
    let name = "release-a-version-not-approved";
    let case = named(&contract()["case"], name);
    let ready = words(&case["ready"]);
    assert!(!host.contract_run(&repository(), &ready, "some-worker").2);
    assert!(host.contract_run(&repository(), &ready, "").2);

    // Whatever truefit.toml says, the wrapper itself refuses it.
    let line = case_line("real", name);
    let (stdout, stderr, sent) = host.contract_run(&host.root, &line, "some-worker");
    assert!(!sent, "{stdout}");
    assert!(stderr.contains("FACTORIUM_WORKER"), "{stderr}");
    assert!(host.calls().is_empty(), "{:?}", host.calls());

    // The owner's run sends it, and a worker's gate still runs the stand-in.
    for (side, worker) in [("real", ""), ("run", "some-worker")] {
        let (stdout, stderr, _) = host.contract_run(&host.root, &case_line(side, name), worker);
        assert!(stdout.contains("\"status\":\"409\""), "{stdout}{stderr}");
    }
    assert_eq!(host.calls(), ["POST /v1/appStoreVersionReleaseRequests"; 2]);
}
