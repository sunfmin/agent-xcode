use super::*;
use serde_json::json;

fn files(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, text)| (String::from(*name), String::from(*text)))
        .collect()
}

#[test]
fn an_edition_is_its_languages_and_its_bundle_id() {
    let edition = edition(
        "global",
        &files(&[
            ("zh-Hans.toml", "name = \"计数\"\n"),
            (
                "en-US.toml",
                "keywords = \"count,tally\"\nname = \"Tally\"\nsupport_url = \"https://example.com\"\n",
            ),
            ("edition.toml", "bundle_id = \"com.example.tally\"\n"),
            ("README.md", "not a listing"),
        ]),
    )
    .unwrap();
    assert_eq!(edition.bundle_id.as_deref(), Some("com.example.tally"));
    assert_eq!(edition.listings.len(), 2);
    assert_eq!(edition.listings[0].locale, "en-US");
    assert_eq!(
        edition.listings[0].values,
        [
            (Field::NAME, String::from("Tally")),
            (Field::KEYWORDS, String::from("count,tally")),
            (Field::SUPPORT_URL, String::from("https://example.com")),
        ]
    );
}

/// An edition's app is looked up by its own bundle identifier, else by the
/// one `project.yml` gives the app; with neither it is refused, naming where
/// to write one.
#[test]
fn an_edition_s_bundle_id_is_its_own_else_the_app_s_else_refused() {
    let listing = ("en-US.toml", "name = \"Tally\"\n");
    let own = ("edition.toml", "bundle_id = \"com.example.tally.cn\"\n");
    let without = edition("cn", &files(&[listing])).unwrap();
    let with = edition("cn", &files(&[listing, own])).unwrap();
    let record = Some("name = \"Tally\"\nplatforms = [\"ios\"]\n");
    let project = Some("        PRODUCT_BUNDLE_IDENTIFIER: com.example.tally\n");
    let named = app("/work/tally", record, project).unwrap();
    let unnamed = app("/work/tally", record, None).unwrap();
    assert_eq!(with.bundle_id_in(&named).unwrap(), "com.example.tally.cn");
    assert_eq!(with.bundle_id_in(&unnamed).unwrap(), "com.example.tally.cn");
    assert_eq!(without.bundle_id_in(&named).unwrap(), "com.example.tally");
    let fault = without.bundle_id_in(&unnamed).unwrap_err();
    assert_eq!(fault.code, Refusal::BadStore);
    assert_eq!(
        fault.message,
        "store/cn/edition.toml names no bundle_id, and project.yml names no PRODUCT_BUNDLE_IDENTIFIER"
    );
}

#[test]
fn a_malformed_edition_names_every_fault_and_its_file() {
    let faults = edition(
        "global",
        &files(&[
            (
                "en-US.toml",
                "name = \"A name far longer than thirty characters\"\ncolour = \"red\"\n",
            ),
            ("de-DE.toml", "name = "),
            ("edition.toml", "team = \"X\"\n"),
        ]),
    )
    .unwrap_err();
    let messages: Vec<&str> = faults.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(faults.len(), 4, "{messages:?}");
    assert!(faults.iter().all(|f| f.code == Refusal::BadStore));
    assert!(
        messages
            .iter()
            .any(|m| m.contains("store/global/en-US.toml's `name` has 40 characters"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("store/global/en-US.toml holds `colour`"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("store/global/de-DE.toml is no TOML"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("edition.toml holds `team`"))
    );
    for misnamed in ["en_US.toml", ".toml"] {
        let faults = edition("cn", &files(&[(misnamed, "name = \"Tally\"\n")])).unwrap_err();
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(
            faults[0]
                .message
                .starts_with(&format!("store/cn/{misnamed} is named for no locale")),
            "{faults:?}"
        );
    }
    let empty = edition("cn", &[]).unwrap_err();
    assert!(
        empty[0].message.contains("store/cn holds no <locale>.toml"),
        "{empty:?}"
    );
}

#[test]
fn a_field_at_its_limit_is_taken_and_an_unknown_one_is_told_every_key() {
    let name = "N".repeat(30);
    let taken = edition(
        "global",
        &files(&[("en-US.toml", &format!("name = \"{name}\"\n"))]),
    )
    .unwrap();
    assert_eq!(taken.listings[0].values, [(Field::NAME, name)]);
    let faults = edition("global", &files(&[("en-US.toml", "colour = \"red\"\n")])).unwrap_err();
    assert!(
        faults[0].message.ends_with(
            "strings named `name`, `subtitle`, `privacy_policy_url`, `description`, `keywords`, `support_url`"
        ),
        "{faults:?}"
    );
}

#[test]
fn scenes_are_named_in_order() {
    assert_eq!(
        scenes("scenes = [\"counter\", \"counted-3\"]").unwrap(),
        ["counter", "counted-3"]
    );
    for malformed in ["scenes = []", "scenes = [\"a b\"]", "other = 1", "scenes ="] {
        assert_eq!(
            scenes(malformed).unwrap_err().code,
            Refusal::BadStore,
            "{malformed}"
        );
    }
}

fn listing(locale: &str, values: &[(Field, &str)]) -> Listing {
    Listing {
        locale: String::from(locale),
        values: values.iter().map(|(f, v)| (*f, String::from(*v))).collect(),
    }
}

#[test]
fn only_what_differs_is_written_and_a_missing_language_is_created() {
    let answer = json!({"data": [
        {"id": "L1", "type": "appInfoLocalizations", "attributes": {"locale": "en-US", "name": "Tally", "subtitle": "Old", "privacyPolicyUrl": null}},
    ]})
    .to_string();
    let held = held(Level::Info, &answer).unwrap();
    assert_eq!(
        held[0].values[1],
        (Field::SUBTITLE, Some(String::from("Old")))
    );
    let listings = [
        listing(
            "en-US",
            &[
                (Field::NAME, "Tally"),
                (Field::SUBTITLE, "Counts"),
                (Field::DESCRIPTION, "version-level"),
            ],
        ),
        listing("de-DE", &[(Field::NAME, "Zähler")]),
    ];
    let writes = writes(Level::Info, &listings, &held);
    assert_eq!(
        writes,
        [
            Write {
                locale: String::from("en-US"),
                id: Some(String::from("L1")),
                fields: vec![(
                    Field::SUBTITLE,
                    Some(String::from("Old")),
                    String::from("Counts")
                )],
            },
            Write {
                locale: String::from("de-DE"),
                id: None,
                fields: vec![(Field::NAME, None, String::from("Zähler"))],
            },
        ]
    );
    let changes = changes("global", None, &writes);
    assert_eq!(changes[0].field, "subtitle");
    assert_eq!(changes[1].was, None);

    let (method, path, body) = request(Level::Info, "I1", &writes[0]);
    assert_eq!(
        (method, path.as_str()),
        ("PATCH", "/v1/appInfoLocalizations/L1")
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        body["data"],
        json!({"type": "appInfoLocalizations", "id": "L1", "attributes": {"subtitle": "Counts"}})
    );
    let (method, path, body) = request(Level::Version, "V1", &writes[1]);
    assert_eq!(
        (method, path.as_str()),
        ("POST", "/v1/appStoreVersionLocalizations")
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["data"]["attributes"]["locale"], "de-DE");
    assert_eq!(
        body["data"]["relationships"]["appStoreVersion"]["data"],
        json!({"type": "appStoreVersions", "id": "V1"})
    );
}

#[test]
fn the_editable_info_and_version_are_found_and_the_newest_version_first() {
    let infos = json!({"data": [
        {"id": "I1", "attributes": {"state": "READY_FOR_DISTRIBUTION"}},
        {"id": "I2", "attributes": {"state": "PREPARE_FOR_SUBMISSION"}},
    ]})
    .to_string();
    assert_eq!(editable_info(&infos).unwrap().as_deref(), Some("I2"));
    let live = json!({"data": [{"id": "I1", "attributes": {"state": "READY_FOR_DISTRIBUTION"}}]});
    assert_eq!(editable_info(&live.to_string()).unwrap(), None);
    let answer = json!({"data": [
        {"id": "V9", "attributes": {"versionString": "1.9", "appStoreState": "READY_FOR_DISTRIBUTION"}},
        {"id": "V10", "attributes": {"versionString": "1.10", "appVersionState": "PENDING_DEVELOPER_RELEASE", "appStoreState": "PENDING_DEVELOPER_RELEASE"}},
        {"id": "V2", "attributes": {"versionString": "2.0", "appStoreState": "PREPARE_FOR_SUBMISSION"}},
    ]})
    .to_string();
    let versions = held_versions(&answer).unwrap();
    let order: Vec<&str> = versions.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(order, ["V2", "V10", "V9"]);
    assert_eq!(editable(&versions).unwrap().id, "V2");
    assert_eq!(releasable(&versions).unwrap().id, "V10");
}

#[test]
fn a_refusal_is_a_store_failed_quoting_app_store_connect() {
    let answer = r#"{"errors": [{"status": "401", "code": "NOT_AUTHORIZED", "title": "Authentication credentials are missing or invalid."}]}"#;
    let fault = held(Level::Version, answer).unwrap_err();
    assert_eq!(fault.code, Refusal::StoreFailed);
    assert!(
        fault.message.contains("401 NOT_AUTHORIZED"),
        "{}",
        fault.message
    );
    assert_eq!(accepted("", "deleting").unwrap(), ());
    assert_eq!(
        accepted(answer, "patching").unwrap_err().code,
        Refusal::StoreFailed
    );
}

#[test]
fn a_directory_whose_record_names_no_app_is_not_an_app() {
    for record in [None, Some("platforms = [\"ios\"]\n")] {
        let fault = app("/work/tally", record, None).unwrap_err();
        assert_eq!(fault.code, Refusal::NotAnApp, "{record:?}");
        assert_eq!(
            fault.message,
            "/work/tally holds no agent-xcode.toml naming an app"
        );
    }
    let named = app(
        "/work/tally",
        Some("name = \"Tally\"\nplatforms = [\"ios\"]\n"),
        None,
    )
    .unwrap();
    assert_eq!(
        (named.name.as_str(), named.platforms),
        ("Tally", vec!["IOS"])
    );
}

/// A PNG's first 33 bytes: its signature and its header chunk.
fn header(width: u32, height: u32, color: u8) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    bytes.extend(b"IHDR");
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, color, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

#[test]
fn a_png_header_says_its_size_and_whether_it_has_alpha() {
    assert_eq!(
        png(&header(1320, 2868, 2)),
        Some(Png {
            width: 1320,
            height: 2868,
            alpha: false
        })
    );
    assert!(png(&header(1, 1, 6)).unwrap().alpha);
    let mut transparent = header(1, 1, 2);
    transparent.extend(b"\0\0\0\x06tRNS");
    assert!(png(&transparent).unwrap().alpha);
    assert_eq!(png(b"GIF89a"), None);
    assert!(Display::Iphone.sizes().contains(&(1320, 2868)));
    assert!(!Display::Ipad.sizes().contains(&(1320, 2868)));
    assert_eq!(displays("IOS"), [Display::Iphone, Display::Ipad]);
    assert_eq!(displays("MAC_OS"), [Display::Desktop]);
}

#[test]
fn screenshots_are_the_same_only_with_every_md5_in_order() {
    let held = vec![
        (String::from("S1"), Some(String::from("a"))),
        (String::from("S2"), Some(String::from("b"))),
    ];
    assert!(same(&held, &[String::from("a"), String::from("b")]));
    assert!(!same(&held, &[String::from("b"), String::from("a")]));
    assert!(!same(&held, &[String::from("a")]));
    assert!(!same(&[(String::from("S1"), None)], &[String::from("a")]));
    assert_eq!(
        shot("en-US", Display::Ipad, 0, "counter"),
        ".build/store/shots/en-US/APP_IPAD_PRO_3GEN_129/01-counter.png"
    );
}

#[test]
fn a_committed_screenshot_that_failed_is_refused_with_its_errors() {
    let answer = |state: &str| {
        json!({"data": {"id": "S1", "attributes": {"assetDeliveryState": {"state": state, "errors": [{"code": "IMAGE_INCORRECT_CHECKSUM", "description": "bad"}]}}}}).to_string()
    };
    assert!(delivered(&answer("COMPLETE"), "01-a.png").is_ok());
    let fault = delivered(&answer("FAILED"), "01-a.png").unwrap_err();
    assert!(
        fault.message.contains("IMAGE_INCORRECT_CHECKSUM bad"),
        "{}",
        fault.message
    );
}

#[test]
fn the_review_bodies_link_what_app_store_connect_asks() {
    let body: Value = serde_json::from_str(&submission_body("A", "IOS")).unwrap();
    assert_eq!(body["data"]["attributes"]["platform"], "IOS");
    let body: Value = serde_json::from_str(&item_body("R", "V")).unwrap();
    assert_eq!(
        body["data"]["relationships"]["appStoreVersion"]["data"]["id"],
        "V"
    );
    let body: Value = serde_json::from_str(&submitted_body("R")).unwrap();
    assert_eq!(body["data"]["attributes"]["submitted"], true);
    let body: Value = serde_json::from_str(&release_body("V")).unwrap();
    assert_eq!(body["data"]["type"], "appStoreVersionReleaseRequests");
}

#[test]
fn the_screenshot_test_runs_a_package_plugin_unattended() {
    let app = App {
        name: String::from("Tally"),
        platforms: vec!["IOS"],
        bundle_id: None,
        screenshots: String::from("TallyScreenshots"),
    };
    assert_eq!(
        test_args(&app, "UDID").join(" "),
        "test -quiet -project Tally.xcodeproj -scheme TallyScreenshots -destination id=UDID -derivedDataPath .build/store/DerivedData -clonedSourcePackagesDirPath .build/store/packages -skipPackagePluginValidation"
    );
}

#[test]
fn storefronts_are_a_list_of_territory_ids_in_one_of_two_forms() {
    use storefronts::Storefronts;
    let read = |text: &str| {
        edition(
            "cn",
            &files(&[("en-US.toml", "name = \"Tally\"\n"), ("edition.toml", text)]),
        )
        .map(|edition| edition.storefronts)
    };
    let ids = |named: &[&str]| named.iter().map(|id| String::from(*id)).collect();
    assert_eq!(read("bundle_id = \"com.example.tally\"\n"), Ok(None));
    assert_eq!(
        read("storefronts = [\"USA\", \"CHN\", \"USA\"]\n"),
        Ok(Some(Storefronts::Only(ids(&["CHN", "USA"]))))
    );
    assert_eq!(
        read("storefronts_except = []\n"),
        Ok(Some(Storefronts::Except(Vec::new())))
    );
    for malformed in [
        "storefronts = []",
        "storefronts = \"CHN\"",
        "storefronts = [\"CHN\", 1]",
        "storefronts_except = [\"chn\"]",
        "storefronts_except = [\"CN\"]",
        "storefronts_except = [\"CHNA\"]",
        "storefronts = [\"CHN\"]\nstorefronts_except = []",
    ] {
        let faults = read(malformed).unwrap_err();
        assert_eq!(faults.len(), 1, "{malformed}: {faults:?}");
        assert_eq!(faults[0].code, Refusal::BadStore);
        assert!(
            faults[0].message.starts_with("store/cn/edition.toml"),
            "{malformed}: {faults:?}"
        );
    }
}

#[test]
fn a_change_names_the_storefronts_offered_on_a_tie_and_none_or_every_one_in_words() {
    use storefronts::Storefronts;
    let availability = json!({"data": {"id": "1"}}).to_string();
    let held = storefronts::held(&availability).unwrap().unwrap();
    let row = |territory: &str, available: bool| {
        json!({
            "id": territory,
            "attributes": {"available": available},
            "relationships": {"territory": {"data": {"id": territory}}},
        })
    };
    for (china, was) in [(true, "CHN"), (false, "no storefront")] {
        let page = json!({"data": [row("CHN", china), row("USA", false)]}).to_string();
        let every = Storefronts::Except(Vec::new());
        let difference = storefronts::differs("cn", &every, &held, &[page]).unwrap();
        let change = difference.change.unwrap();
        assert_eq!(
            (change.was.as_deref(), change.now.as_str()),
            (Some(was), "every storefront")
        );
    }
}

#[test]
fn a_next_page_is_its_path_and_one_elsewhere_is_not_taken_for_the_end() {
    let next = |links: Value| storefronts::next(&json!({"links": links}).to_string()).unwrap();
    assert_eq!(
        next(json!({"self": "https://api.appstoreconnect.apple.com/v1/territories"})),
        None
    );
    assert_eq!(
        next(json!({"next": "https://api.appstoreconnect.apple.com/v1/territories?cursor=Ag"}))
            .as_deref(),
        Some("/v1/territories?cursor=Ag")
    );
    assert_eq!(
        next(json!({"next": "https://elsewhere/v1"})).as_deref(),
        Some("https://elsewhere/v1")
    );
}
