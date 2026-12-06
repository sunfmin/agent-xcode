use super::*;
use serde_json::json;

/// `text` as the `review.toml` of the edition `main`.
fn parsed(text: &str) -> Result<Review, Vec<Fault>> {
    review("store/main/review.toml", &text.parse().unwrap())
}

/// The review detail `8` holding `attributes`.
fn holding(attributes: Value) -> Held {
    held(
        &json!({"data": {"type": "appStoreReviewDetails", "id": "8", "attributes": attributes}})
            .to_string(),
    )
    .unwrap()
    .unwrap()
}

const FULL: &str = "contact_first_name = \"Ada\"\ncontact_last_name = \"Lovelace\"\ncontact_phone = \"+1 555 0100\"\ncontact_email = \"ada@example.com\"\nnotes = \"Tap + to count.\"\ndemo_account_name_env = \"REVIEW_NAME\"\ndemo_account_password_env = \"REVIEW_PASSWORD\"\n";

fn env(name: &str) -> Option<String> {
    match name {
        "REVIEW_NAME" => Some(String::from("reviewer@example.com")),
        "REVIEW_PASSWORD" => Some(String::from("s3cret")),
        _ => None,
    }
}

#[test]
fn a_review_gives_its_details_and_names_the_accounts_variables() {
    let review = parsed(FULL).unwrap();
    assert_eq!(review.values.len(), 5);
    assert_eq!(
        review.values[0],
        (Detail::CONTACT_FIRST_NAME, String::from("Ada"))
    );
    assert_eq!(
        review.account,
        Some(Account {
            name_env: String::from("REVIEW_NAME"),
            password_env: String::from("REVIEW_PASSWORD"),
        })
    );
    let wanted = wanted(&review, env).unwrap();
    assert!(wanted.contains(&(Detail::ACCOUNT_REQUIRED, String::from("true"))));
    assert!(wanted.contains(&(Detail::ACCOUNT_PASSWORD, String::from("s3cret"))));
}

#[test]
fn without_an_account_no_sign_in_is_required() {
    let review = parsed("notes = \"No sign-in.\"\n").unwrap();
    assert_eq!(review.account, None);
    assert_eq!(
        wanted(&review, env).unwrap(),
        [
            (Detail::NOTES, String::from("No sign-in.")),
            (Detail::ACCOUNT_REQUIRED, String::from("false")),
        ]
    );
}

#[test]
fn an_account_variable_unset_is_refused_naming_it() {
    let review = parsed(FULL).unwrap();
    let fault = wanted(&review, |name| {
        (name == "REVIEW_NAME").then(|| String::from("someone"))
    })
    .unwrap_err();
    assert_eq!(fault.code, Refusal::NoCredentials);
    assert!(
        fault.message.contains("lacks REVIEW_PASSWORD,"),
        "{}",
        fault.message
    );
    assert!(!fault.message.contains("REVIEW_NAME"), "{}", fault.message);
}

#[test]
fn a_malformed_review_names_every_fault() {
    let notes = "x".repeat(4001);
    let faults = parsed(&format!(
        "notes = \"{notes}\"\ncolour = \"red\"\ndemo_account_name_env = \"not a variable\"\n"
    ))
    .unwrap_err();
    let messages: Vec<&str> = faults.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(faults.len(), 3, "{messages:?}");
    assert!(
        messages
            .iter()
            .any(|m| m.contains("store/main/review.toml's `notes` has 4001 characters")),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.contains("holds `colour`")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("names no environment variable")),
        "{messages:?}"
    );
    let one = parsed("demo_account_name_env = \"REVIEW_NAME\"\n").unwrap_err();
    assert!(one[0].message.contains("give both"), "{one:?}");
}

#[test]
fn a_review_file_is_an_editions_and_no_language() {
    let edition = crate::store::edition(
        "main",
        &[
            (
                String::from("en-US.toml"),
                String::from("name = \"Tally\"\n"),
            ),
            (String::from("review.toml"), String::from(FULL)),
        ],
    )
    .unwrap();
    assert_eq!(edition.listings.len(), 1);
    assert!(edition.review.is_some());
}

#[test]
fn the_held_detail_is_read_and_none_when_app_store_connect_has_none() {
    let answer = json!({"data": {"type": "appStoreReviewDetails", "id": "8", "attributes": {
        "contactFirstName": "Ada", "demoAccountRequired": true, "demoAccountPassword": "old"
    }}});
    let held = held(&answer.to_string()).unwrap().unwrap();
    assert_eq!(held.id, "8");
    assert_eq!(held.of(Detail::ACCOUNT_REQUIRED).as_deref(), Some("true"));
    assert_eq!(held.of(Detail::CONTACT_LAST_NAME), None);
    let missing = json!({"errors": [{"status": "404", "code": "NOT_FOUND"}]});
    assert_eq!(super::held(&missing.to_string()).unwrap(), None);
    assert_eq!(super::held("{\"data\": null}").unwrap(), None);
    let refused = json!({"errors": [{"status": "403", "code": "FORBIDDEN"}]});
    assert!(super::held(&refused.to_string()).is_err());
}

#[test]
fn only_what_differs_is_written_and_the_password_never_shown() {
    let review = parsed(FULL).unwrap();
    let wanted = wanted(&review, env).unwrap();
    let held = holding(json!({"contactFirstName": "Ada", "demoAccountPassword": "old"}));
    let writes = writes(&wanted, Some(&held));
    let keys: Vec<&str> = writes.iter().map(|(d, _, _)| d.key).collect();
    assert_eq!(
        keys,
        [
            "contact_last_name",
            "contact_phone",
            "contact_email",
            "notes",
            "demo_account_required",
            "demo_account_name",
            "demo_account_password",
        ]
    );
    let changes = changes("main", "IOS", &writes);
    let shown = serde_json::to_string(&changes).unwrap();
    assert!(
        !shown.contains("s3cret") && !shown.contains("old"),
        "{shown}"
    );
    assert!(changes.iter().all(|c| c.locale.is_none()));
    let (method, path, body) = request("4", Some(&held), &writes);
    assert_eq!(
        (method, path.as_str()),
        ("PATCH", "/v1/appStoreReviewDetails/8")
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["data"]["attributes"]["demoAccountRequired"], true);
    assert_eq!(body["data"]["attributes"]["demoAccountPassword"], "s3cret");
    let (method, _, body) = request("4", None, &writes);
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(method, "POST");
    assert_eq!(
        body["data"]["relationships"]["appStoreVersion"]["data"]["id"],
        "4"
    );

    let same = holding(json!({
        "contactFirstName": "Ada", "contactLastName": "Lovelace", "contactPhone": "+1 555 0100",
        "contactEmail": "ada@example.com", "notes": "Tap + to count.", "demoAccountRequired": true,
        "demoAccountName": "reviewer@example.com", "demoAccountPassword": "s3cret"
    }));
    assert!(super::writes(&wanted, Some(&same)).is_empty());
    assert!(lacking(Some(&review), Some(&same)).is_empty());
}

#[test]
fn what_app_review_would_lack_is_named() {
    let review = parsed(FULL).unwrap();
    assert_eq!(
        lacking(Some(&review), None),
        ["App Store Connect holds no review details"]
    );
    let held = holding(json!({"contactFirstName": "Grace", "demoAccountRequired": false}));
    let lacking = lacking(Some(&review), Some(&held));
    assert_eq!(
        lacking,
        [
            "`contact_last_name` unset",
            "`contact_phone` unset",
            "`contact_email` unset",
            "`contact_first_name` differs from `review.toml`",
            "`demo_account_required` is false, and `review.toml` says otherwise",
        ]
    );
}

#[test]
fn notes_of_exactly_the_limit_are_taken() {
    let notes = "x".repeat(4000);
    let review = parsed(&format!("notes = \"{notes}\"\n")).unwrap();
    assert_eq!(review.values, [(Detail::NOTES, notes)]);
}
