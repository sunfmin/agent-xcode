use agent_xcode_core::{Fault, New, Refusal};

use super::{HEADER, MAX_NAME, events, regenerate};
use crate::{Added, File, Target, add, plan};

/// The files `--with telemetry` writes whatever else the app chose, the
/// editions' apart.
const TELEMETRY: [&str; 6] = [
    "tracking-plan.yaml",
    "data-inventory.yaml",
    "Packages/TallyKit/Sources/TallyKit/Telemetry/Telemetry.swift",
    "Packages/TallyKit/Sources/TallyKit/Telemetry/Diagnostics.swift",
    "Packages/TallyKit/Sources/TallyKit/Telemetry/TrackedEvents.swift",
    "Packages/TallyKit/Tests/TallyKitTests/TelemetryTests.swift",
];

/// What `new` makes of Tally on `platforms` with `with` and `editions`,
/// SwiftUI, in English.
fn made(platforms: &str, with: &str, editions: &str) -> Result<Vec<File>, Vec<Fault>> {
    let asked = New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from("swiftui"),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::from(with),
        editions: String::from(editions),
        languages: String::new(),
        openapi: String::new(),
        in_repo: false,
        dry_run: false,
    };
    plan(&asked, "Tally", Target::Missing, "abc123", None, None)
}

fn file<'a>(files: &'a [File], path: &str) -> &'a str {
    &files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("no {path}"))
        .contents
}

fn paths(files: &[File]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

fn codes(faults: &[Fault]) -> Vec<Refusal> {
    faults.iter().map(|fault| fault.code).collect()
}

/// An inventory listing nothing personal.
const NOTHING_PERSONAL: &str = "data:\n  - name: usage\n    category: product_interaction\n    purposes: [analytics]\n    linked_to_user: false\n    tracking: false\n    retention_days: 30\n";

/// With telemetry, the app holds its tracking plan and inventory, the
/// package the telemetry, MetricKit's diagnostics, their host tests and the
/// Swift generated from the plan; each entry makes the telemetry from its
/// consent and tracks the plan's event. Without it, none of that.
#[test]
fn with_telemetry_the_plan_generates_the_events_each_entry_tracks() {
    let with = made("ios,macos", "l10n,consent,telemetry", "").unwrap();
    let written = paths(&with);
    for path in TELEMETRY.iter().chain(&["Apps/Shared/AppTelemetry.swift"]) {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let generated = file(&with, TELEMETRY[4]);
    assert!(generated.starts_with(&format!("{HEADER}\n")), "{generated}");
    assert!(
        generated.contains(
            "    public static func appOpened(platform: String) -> TrackedEvent {\n        var properties: [String: TelemetryValue] = [:]\n        properties[\"platform\"] = .string(platform)\n        return TrackedEvent(\"app_opened\", properties, editions: [])\n"
        ),
        "{generated}"
    );
    assert!(
        file(&with, "Apps/Shared/AppTelemetry.swift")
            .contains("let telemetryEdition: String? = nil\n"),
        "no edition"
    );
    for (entry, platform) in [
        ("Apps/iOS/TallyApp.swift", "ios"),
        ("Apps/macOS/TallyMacApp.swift", "macos"),
    ] {
        let entry = file(&with, entry);
        assert!(
            entry.contains("    @State private var consent: Consent\n")
                && entry.contains("Telemetry(consent: consent, endpoint: appTelemetry, network: URLSessionUplink())")
                && entry.contains("Diagnostics(telemetry: telemetry, consent: consent)")
                && entry.contains(&format!(
                    ".task {{ telemetry.track(.appOpened(platform: \"{platform}\")) }}"
                )),
            "{entry}"
        );
    }
    assert!(
        file(&with, "agent-xcode.toml")
            .contains("\nwith = [\"l10n\", \"consent\", \"telemetry\"]\n")
    );

    let without = made("ios,macos", "l10n,consent", "").unwrap();
    let written = paths(&without);
    assert!(
        !written
            .iter()
            .any(|path| path.contains("Telemetry") || path.ends_with(".yaml")),
        "{written:?}"
    );
    let entry = file(&without, "Apps/iOS/TallyApp.swift");
    assert!(
        entry.contains("    @State private var consent = Consent(terms: appTerms)\n")
            && !entry.contains("init()"),
        "{entry}"
    );
}

/// With editions, each edition sends to its own endpoint and names itself
/// in each report.
#[test]
fn each_edition_has_its_endpoint() {
    let with = made("ios", "l10n,consent,telemetry", "global,cn").unwrap();
    let written = paths(&with);
    assert!(!written.contains(&"Apps/Shared/AppTelemetry.swift"));
    for edition in ["global", "cn"] {
        let values = file(
            &with,
            &format!("Apps/Editions/{edition}/AppTelemetry.swift"),
        );
        assert!(
            values.contains(&format!(
                "let telemetryBackend = \"https://{edition}.example.com\"\n"
            )) && values.contains(&format!("let telemetryEdition: String? = \"{edition}\"\n")),
            "{values}"
        );
    }
}

/// Telemetry reports only through the consent's gate: without `consent` it
/// is refused, and it is the whole app's, never one edition's.
#[test]
fn telemetry_without_consent_or_of_one_edition_is_refused() {
    let faults = made("ios", "l10n,telemetry", "").unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadTelemetry]);
    assert!(
        faults[0].fix.contains("--with l10n,consent,telemetry"),
        "{faults:?}"
    );
    let faults = made("ios", "l10n,consent,telemetry@cn", "global,cn").unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadEdition]);
}

/// `add telemetry` writes into an app made with `consent` what `new --with
/// l10n,consent,telemetry` would have, the generated events among them, and
/// names the entries left by hand; an app without `consent` is refused.
#[test]
fn add_telemetry_writes_what_new_writes_and_names_the_entries() {
    let plain = made("ios,macos", "l10n,consent", "").unwrap();
    let none = |_: &str| false;
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "telemetry",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", "l10n,consent,telemetry", "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = TELEMETRY.to_vec();
    expected.extend(["Apps/Shared/AppTelemetry.swift", "agent-xcode.toml"]);
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in &files {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 1, "{by_hand:?}");
    // Each piece of Swift the finding names is one the entry `new` makes
    // holds: it names no method the templates lack.
    let entry = file(&with, "Apps/iOS/TallyApp.swift");
    let named: Vec<&str> = by_hand[0]
        .fix
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|code| !code.starts_with("agent-xcode "))
        .collect();
    assert!(named.len() >= 4, "{by_hand:?}");
    for code in named {
        assert!(
            entry.contains(code),
            "`{code}` is in no entry `new` makes: {entry}"
        );
    }

    let bare = made("ios", "l10n", "").unwrap();
    let faults = add(
        "telemetry",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadTelemetry]);
}

/// Each event is a function of its properties, typed as the plan types
/// them, an optional one defaulting to nil, one of some editions naming
/// them; the descriptions are its documentation.
#[test]
fn the_plan_generates_a_typed_function_for_each_event() {
    let plan = "events:
  photo_logged:
    description: |-
      The user logged a meal's photo.
      Once per photo.
    editions: [cn]
    properties:
      meal_kind:
        type: string
        description: breakfast, lunch or dinner.
        personal: false
      calories:
        type: int
        description: What the AI counted.
        personal: true
        optional: true
      ratio:
        type: double
        description: The share eaten.
        personal: false
      shared:
        type: bool
        description: Whether it was shared.
        personal: false
  app_closed:
    description: The app went to the background.
";
    let inventory = "data:
  - name: meals
    category: health
    purposes: [app_functionality, analytics]
    linked_to_user: true
    tracking: false
    retention_days: 365
    fields: [photo_logged.calories]
";
    let swift = events(plan, inventory, &["global", "cn"]).unwrap();
    assert!(
        swift.contains(
            "    /// The user logged a meal's photo.
    /// Once per photo.
    /// - Parameter mealKind: breakfast, lunch or dinner.
    /// - Parameter calories: What the AI counted.
    /// - Parameter ratio: The share eaten.
    /// - Parameter shared: Whether it was shared.
    public static func photoLogged(mealKind: String, calories: Int? = nil, ratio: Double, shared: Bool) -> TrackedEvent {
        var properties: [String: TelemetryValue] = [:]
        properties[\"meal_kind\"] = .string(mealKind)
        if let calories { properties[\"calories\"] = .int(calories) }
        properties[\"ratio\"] = .double(ratio)
        properties[\"shared\"] = .bool(shared)
        return TrackedEvent(\"photo_logged\", properties, editions: [\"cn\"])
    }
"
        ),
        "{swift}"
    );
    assert!(
        swift.contains(
            "    public static func appClosed() -> TrackedEvent {
        let properties: [String: TelemetryValue] = [:]
        return TrackedEvent(\"app_closed\", properties, editions: [])
    }
}
"
        ),
        "{swift}"
    );
    assert!(swift.contains("    fileprivate init("), "{swift}");
}

/// A plan or an inventory that breaks its format is refused, each fault
/// naming its file and place, all at once.
#[test]
fn a_plan_or_inventory_that_breaks_its_format_names_each_place() {
    let plan = "events:
  Bad-Name:
    description: x
  default:
    description: a keyword
  a_1:
    description: one
  a1:
    description: the same in Swift
  counted:
    description: Counted.
    editions: [moon]
    colour: red
    properties:
      count:
        type: integer
        description: The count.
      email:
        type: string
        description: Theirs.
        personal: true
";
    let inventory = "data:
  - name: usage
    category: telemetry
    purposes: [spying]
    linked_to_user: maybe
    tracking: false
    retention_days: 0
    fields: [counted.missing]
";
    let faults = events(plan, inventory, &["global"]).unwrap_err();
    for expected in [
        "tracking-plan.yaml: events.Bad-Name: an event's name is lowercase words",
        "tracking-plan.yaml: events.default: an event's name",
        "tracking-plan.yaml: events.a1: its Swift name, `a1`, is another event's too",
        "tracking-plan.yaml: events.counted.editions: `moon` is no edition of the app's agent-xcode.toml, which has global",
        "tracking-plan.yaml: events.counted: `colour` is none of its keys, `description`, `properties`, `editions`",
        "tracking-plan.yaml: events.counted.properties.count.type: `integer` is none of string, int, double and bool",
        "tracking-plan.yaml: events.counted.properties.count.personal: say whether it holds personal information",
        "tracking-plan.yaml: events.counted.properties.email: it holds personal information, and no item of data-inventory.yaml lists `counted.email` in its `fields`",
        "data-inventory.yaml: data[0].category: `telemetry` is none of App Store Connect's kinds of data",
        "data-inventory.yaml: data[0].purposes: `spying` is none of",
        "data-inventory.yaml: data[0].linked_to_user: `true` or `false`",
        "data-inventory.yaml: data[0].retention_days: how many days",
        "data-inventory.yaml: data[0].fields: `counted.missing` is no `<event>.<property>` of tracking-plan.yaml",
    ] {
        assert!(
            faults.iter().any(|fault| fault.starts_with(expected)),
            "{expected}: {faults:#?}"
        );
    }
    assert_eq!(faults.len(), 13, "{faults:#?}");

    let faults = events("events: [", NOTHING_PERSONAL, &[]).unwrap_err();
    assert!(
        faults[0].starts_with("tracking-plan.yaml is no YAML: "),
        "{faults:?}"
    );
    let faults = events(
        "events:\n  counted:\n    description: x\n    editions: [cn]\n",
        "data: []\nother: 1\n",
        &[],
    )
    .unwrap_err();
    assert_eq!(
        faults,
        [
            "tracking-plan.yaml: events.counted.editions: `cn` is no edition of the app's agent-xcode.toml, which has none: leave out `editions`"
        ]
    );
}

/// A value of another shape than its key takes is refused at its place, and
/// what is read past it still is: a fault shows a scalar as written, and a
/// list or a mapping as `…`.
#[test]
fn a_value_of_another_shape_is_refused_at_its_place() {
    let plan = "events:
  listed: [1]
  closed:
    description: Closed.
    editions: cn
    properties: [count]
  opened:
    description: Opened.
    editions: [1, true, 1.5, ~, [cn]]
    properties:
      Bad-Name:
        type: int
      a_1: int
      b_1:
        type: int
        description: One.
        personal: false
        optional: maybe
      b1:
        type: int
        description: The same in Swift.
        personal: false
";
    let rest = "    category: product_interaction\n    purposes: [analytics]\n    linked_to_user: false\n    tracking: false\n    retention_days: 30\n";
    let inventory = format!(
        "data:\n  - usage\n  - name: one\n{rest}    fields: opened.b_1\n  - name: one\n{rest}    fields: [opened, opened.b_1]\n"
    );
    let no_edition = |shown: &str| {
        format!(
            "tracking-plan.yaml: events.opened.editions: `{shown}` is no edition of the app's agent-xcode.toml, which has global, cn"
        )
    };
    assert_eq!(
        events(plan, &inventory, &["global", "cn"]).unwrap_err(),
        [
            String::from(
                "tracking-plan.yaml: events.listed: no mapping of `description`, `properties`, `editions`"
            ),
            String::from(
                "tracking-plan.yaml: events.closed.editions: a list of the editions that track the event, such as `[cn]`"
            ),
            String::from(
                "tracking-plan.yaml: events.closed.properties: a mapping of each property's name to its `type`, `description` and `personal`"
            ),
            no_edition("1"),
            no_edition("true"),
            no_edition("1.5"),
            no_edition("null"),
            no_edition("…"),
            format!(
                "tracking-plan.yaml: events.opened.properties.Bad-Name: a property's name is lowercase words joined by `_`, starting with a letter, at most {MAX_NAME} characters, and no Swift keyword"
            ),
            String::from(
                "tracking-plan.yaml: events.opened.properties.a_1: no mapping of `type`, `description`, `personal`, `optional`"
            ),
            String::from(
                "tracking-plan.yaml: events.opened.properties.b_1.optional: `true` or `false`"
            ),
            String::from(
                "tracking-plan.yaml: events.opened.properties.b1: its Swift name, `b1`, is another property's too"
            ),
            String::from(
                "data-inventory.yaml: data[0]: no mapping of `name`, `description`, `category`, `purposes`, `linked_to_user`, `tracking`, `retention_days`, `fields`"
            ),
            String::from(
                "data-inventory.yaml: data[1].fields: a list of the plan's properties it holds, each `<event>.<property>`"
            ),
            String::from("data-inventory.yaml: data[2].name: `one` names another item too"),
            String::from(
                "data-inventory.yaml: data[2].fields: `opened` is no `<event>.<property>` of tracking-plan.yaml"
            ),
        ]
    );
    assert_eq!(
        events("", "items: []\n", &[]).unwrap_err(),
        [
            "tracking-plan.yaml is empty",
            "data-inventory.yaml: `data` is missing or no list of what the app collects",
        ]
    );
    assert_eq!(
        events("- opened\n", NOTHING_PERSONAL, &[]).unwrap_err(),
        ["tracking-plan.yaml: no mapping of `events`"]
    );
}

/// A name with an empty word, a description of blanks, and an item whose
/// purposes are an empty list, no list or missing are each refused, once.
#[test]
fn an_empty_word_a_blank_description_or_purposes_not_listed_are_refused_once() {
    let plan = "events:
  app__opened:
    description: Opened.
  closed:
    description: '  '
    properties:
      count:
        type: int
        description: ' '
        personal: false
";
    let item = "    category: product_interaction\n    linked_to_user: false\n    tracking: false\n    retention_days: 30\n";
    let inventory = format!(
        "data:\n  - name: none\n    purposes: []\n{item}  - name: one\n    purposes: analytics\n{item}  - name: missing\n{item}"
    );
    let faults = events(plan, &inventory, &[]).unwrap_err();
    let expected = [
        "tracking-plan.yaml: events.app__opened: an event's name is lowercase words",
        "tracking-plan.yaml: events.closed.description: say what it means",
        "tracking-plan.yaml: events.closed.properties.count.description: say what it means",
        "data-inventory.yaml: data[0].purposes: a list of one or more of",
        "data-inventory.yaml: data[1].purposes: a list of one or more of",
        "data-inventory.yaml: data[2]: it lacks `purposes`",
    ];
    for expected in expected {
        assert!(
            faults.iter().any(|fault| fault.starts_with(expected)),
            "{expected}: {faults:#?}"
        );
    }
    assert_eq!(faults.len(), expected.len(), "{faults:#?}");
}

/// `agent-xcode telemetry` generates the events of an app made with
/// telemetry from its plan; an app without telemetry, or without its plan,
/// is refused.
#[test]
fn regenerate_writes_the_events_of_the_plan_or_refuses() {
    let with = made("ios", "l10n,consent,telemetry", "").unwrap();
    let record = file(&with, "agent-xcode.toml");
    let plan = format!(
        "{}  app_closed:\n    description: The app went to the background.\n",
        file(&with, "tracking-plan.yaml")
    );
    let inventory = file(&with, "data-inventory.yaml");
    let generated = regenerate("Tally", Some(record), Some(&plan), Some(inventory), None).unwrap();
    assert_eq!(generated.len(), 1, "no compliance, no declarations");
    let generated = &generated[0];
    assert_eq!(generated.path, TELEMETRY[4]);
    assert!(
        generated
            .contents
            .contains("public static func appClosed()")
    );
    assert!(
        generated
            .contents
            .contains("public static func appOpened(platform: String)")
    );

    let faults = regenerate("Tally", Some(record), None, Some(inventory), None).unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadTrackingPlan]);
    let faults = regenerate(
        "Tally",
        Some(record),
        Some("events: 1"),
        Some(inventory),
        None,
    )
    .unwrap_err();
    assert_eq!(
        codes(&faults),
        [Refusal::BadTrackingPlan; 2],
        "the plan's events and the inventory's field of them"
    );
    let without = made("ios", "l10n,consent", "").unwrap();
    let faults = regenerate(
        "Tally",
        Some(file(&without, "agent-xcode.toml")),
        Some(&plan),
        Some(inventory),
        None,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadTelemetry]);
    let faults = regenerate("Tally", None, Some(&plan), Some(inventory), None).unwrap_err();
    assert_eq!(codes(&faults), [Refusal::NotAnApp]);
}
