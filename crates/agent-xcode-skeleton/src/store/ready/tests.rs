use super::*;
use serde_json::json;

const PLACE: Place = Place {
    edition: "main",
    platform: Some("IOS"),
    locale: Some("en-US"),
};

#[test]
fn a_listing_field_is_ready_when_held_as_the_file_says() {
    let listing = Listing {
        locale: String::from("en-US"),
        values: vec![
            (Field::DESCRIPTION, String::from("Counts.")),
            (Field::KEYWORDS, String::from("count")),
        ],
    };
    let held = [Held {
        id: String::from("6"),
        locale: String::from("en-US"),
        values: vec![
            (Field::DESCRIPTION, Some(String::from("Counts."))),
            (Field::KEYWORDS, Some(String::from("old"))),
            (Field::SUPPORT_URL, None),
        ],
    }];
    let judged = listing_of(&listing, &held);
    let expected: Vec<(String, bool)> = [
        ("description", true),
        ("keywords", false),
        ("support_url", false),
    ]
    .into_iter()
    .map(|(key, ready)| (String::from(key), ready))
    .collect();
    assert_eq!(judged, expected);
    let (_, findings) = split(listing_judged(&listing, &held));
    assert_eq!(findings.len(), 2);
    assert!(
        findings[0]
            .finding
            .contains("main's en-US `keywords` on IOS other than store/main/en-US.toml"),
        "{findings:?}"
    );
    assert_eq!(findings[0].fix, "run `agent-xcode store push`");
    assert!(
        findings[1]
            .fix
            .starts_with("give `support_url` in store/main/en-US.toml"),
        "{findings:?}"
    );
}

fn listing_judged(listing: &Listing, held: &[Held]) -> Vec<Judged> {
    super::listing(PLACE, Level::Version, listing, held.first())
}

fn listing_of(listing: &Listing, held: &[Held]) -> Vec<(String, bool)> {
    listing_judged(listing, held)
        .into_iter()
        .map(|j| (j.material.material, j.material.ready))
        .collect()
}

#[test]
fn a_subtitle_is_optional_and_a_name_is_not() {
    let listing = Listing {
        locale: String::from("en-US"),
        values: vec![],
    };
    let info = Place {
        platform: None,
        ..PLACE
    };
    let judged: Vec<(String, bool)> = super::listing(info, Level::Info, &listing, None)
        .into_iter()
        .map(|j| (j.material.material, j.material.ready))
        .collect();
    assert_eq!(
        judged,
        [
            (String::from("name"), false),
            (String::from("subtitle"), true),
            (String::from("privacy_policy_url"), false),
        ]
    );
}

#[test]
fn screenshots_the_age_rating_and_the_version_name_their_fix() {
    assert!(screenshots(PLACE, Display::Iphone, 2).finding.is_none());
    let none = screenshots(PLACE, Display::Ipad, 0).finding.unwrap();
    assert!(
        none.finding.contains("screenshots APP_IPAD_PRO_3GEN_129"),
        "{none:?}"
    );
    assert!(none.fix.contains("store shots"), "{none:?}");
    let mac = screenshots(PLACE, Display::Desktop, 0).finding.unwrap();
    assert!(
        mac.fix.contains(".build/store/shots/en-US/APP_DESKTOP/"),
        "{mac:?}"
    );
    let rating = age_rating(PLACE, false).finding.unwrap();
    assert!(rating.fix.starts_with("a person answers"), "{rating:?}");
    let live = [HeldVersion {
        id: String::from("5"),
        version: String::from("0.9"),
        state: String::from("READY_FOR_DISTRIBUTION"),
    }];
    let (judged, picked) = version(PLACE, &live);
    assert!(picked.is_none());
    let finding = judged.finding.unwrap();
    assert!(
        finding
            .finding
            .contains("(its newest, 0.9, is READY_FOR_DISTRIBUTION)"),
        "{finding:?}"
    );
    assert!(finding.fix.starts_with("a person makes"), "{finding:?}");
}

#[test]
fn the_age_rating_is_declared_when_every_question_is_answered() {
    let mut attributes = serde_json::Map::new();
    for question in QUESTIONS {
        attributes.insert(String::from(question), json!("NONE"));
    }
    let answer = json!({"data": {"id": "2", "attributes": attributes.clone()}});
    assert!(declared(&answer.to_string()).unwrap());
    attributes.insert(String::from("violenceRealistic"), json!(null));
    let answer = json!({"data": {"id": "2", "attributes": attributes}});
    assert!(!declared(&answer.to_string()).unwrap());
    let missing = json!({"errors": [{"status": "404"}]});
    assert!(!declared(&missing.to_string()).unwrap());
}

#[test]
fn a_field_the_file_gives_and_app_store_connect_lacks_is_not_ready() {
    let listing = Listing {
        locale: String::from("en-US"),
        values: vec![(Field::SUPPORT_URL, String::from("https://example.com/help"))],
    };
    let held = [Held {
        id: String::from("6"),
        locale: String::from("en-US"),
        values: vec![(Field::SUPPORT_URL, None)],
    }];
    let judged = listing_judged(&listing, &held);
    let support = judged
        .iter()
        .find(|j| j.material.material == "support_url")
        .unwrap();
    assert!(!support.material.ready);
    let finding = support.finding.as_ref().unwrap();
    assert!(
        finding
            .finding
            .contains("App Store Connect holds no main's en-US `support_url` on IOS"),
        "{finding:?}"
    );
    assert_eq!(finding.fix, "run `agent-xcode store push`");
}
