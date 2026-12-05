use agent_xcode_core::{Fault, New, Refusal};

use crate::{Added, File, Target, add, plan};

/// The files `--with consent` writes whatever else the app chose, the terms
/// apart.
const CONSENT: [&str; 5] = [
    "Packages/TallyKit/Sources/TallyKit/Consent.swift",
    "Packages/TallyKit/Tests/TallyKitTests/ConsentTests.swift",
    "Apps/Shared/ConsentScreen.swift",
    "Apps/Shared/PrivacySettings.swift",
    "Apps/Shared/PrivacyInfo.xcprivacy",
];

/// Each key of the catalog the consent screen and the privacy settings name.
const KEYS: [&str; 9] = [
    "agree",
    "consentAI",
    "consentBody",
    "consentTitle",
    "decline",
    "privacy",
    "privacyPolicy",
    "terms",
    "withdraw",
];

/// What `new` makes of Tally on `platforms` with `ui`, `with` and
/// `editions`, in English and German.
fn made(platforms: &str, ui: &str, with: &str, editions: &str) -> Result<Vec<File>, Vec<Fault>> {
    let asked = New {
        name: String::from("Tally"),
        dir: None,
        platforms: String::from(platforms),
        ui: String::from(ui),
        min_ios: String::from("18.0"),
        min_macos: String::from("15.0"),
        bundle_id_prefix: String::from("com.example"),
        with: String::from(with),
        editions: String::from(editions),
        languages: if with.contains("l10n") {
            String::from("en,de")
        } else {
            String::new()
        },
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

/// With consent, the package holds the gate and its host tests, every app
/// target the consent screen, the privacy settings and the terms, each
/// platform's render tests draw both, and each entry shows the consent
/// screen until the user answers; the catalog holds their words in each
/// language. Without it, none of that.
#[test]
fn with_consent_the_entry_asks_first_and_the_package_gates_what_is_sent() {
    let with = made("ios,macos", "swiftui", "l10n,consent", "").unwrap();
    let written = paths(&with);
    for path in CONSENT.iter().chain(&[
        "Apps/Shared/AppTerms.swift",
        "Tests/Render/iOS/ConsentScreenRenderTests.swift",
        "Tests/Render/macOS/ConsentScreenRenderTests.swift",
    ]) {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    let gate = file(&with, CONSENT[0]);
    assert!(
        gate.contains("public func uplink(") && gate.contains("public func whenAllowed("),
        "{gate}"
    );
    let tests = file(&with, CONSENT[1]);
    assert!(
        tests.contains("@testable import TallyKit")
            && tests.contains("beforeTheUserAgreesNothingIsSentAndNothingThatReportsStarts")
            && tests.contains("#expect(network.requests.isEmpty)"),
        "{tests}"
    );
    for entry in ["Apps/iOS/TallyApp.swift", "Apps/macOS/TallyMacApp.swift"] {
        let entry = file(&with, entry);
        assert!(
            entry.contains("@State private var consent = Consent(terms: appTerms)")
                && entry.contains("if consent.state == .undecided {\n")
                && entry.contains("ConsentScreen(consent: consent)"),
            "{entry}"
        );
    }
    assert!(
        file(&with, "Apps/macOS/TallyMacApp.swift")
            .contains("Settings { PrivacySettings(consent: consent)")
    );
    let screen = file(&with, "Apps/iOS/CounterScreen.swift");
    assert!(
        screen.contains("PrivacySettings(consent: consent)")
            && screen.contains("\"counter.privacy\""),
        "{screen}"
    );
    let counter = file(&with, "Tests/Render/iOS/CounterScreenRenderTests.swift");
    assert!(
        counter.contains("import TallyKit\n")
            && counter.contains(
                "CounterScreen(consent: Consent(terms: appTerms, defaults: firstLaunch()))"
            )
            && counter.contains("\"counter.add\",\n                \"counter.privacy\",\n"),
        "{counter}"
    );
    for platform in ["iOS", "macOS"] {
        let render = file(
            &with,
            &format!("Tests/Render/{platform}/ConsentScreenRenderTests.swift"),
        );
        assert!(
            render.contains("@Test(arguments: Case.all)")
                && render.contains("\"consent-\\(row.name)\"")
                && render.contains("\"privacy-\\(row.name)\""),
            "{render}"
        );
    }
    let catalog = file(&with, "Apps/Shared/Localizable.xcstrings");
    for key in KEYS {
        assert!(
            catalog.contains(&format!("\n    \"{key}\" : {{\n")),
            "{key}"
        );
    }
    assert!(catalog.contains("\"value\" : \"Send the photos I choose to %@ for AI processing\""));
    assert!(file(&with, "agent-xcode.toml").contains("\nwith = [\"l10n\", \"consent\"]\n"));

    let without = made("ios,macos", "swiftui", "l10n", "").unwrap();
    let written = paths(&without);
    assert!(
        !written
            .iter()
            .any(|path| path.contains("Consent") || path.contains("AppTerms")),
        "{written:?}"
    );
    assert!(file(&without, "Apps/iOS/TallyApp.swift").contains("WindowGroup { CounterScreen() }"));
    assert!(!file(&without, "Apps/Shared/Localizable.xcstrings").contains("\"withdraw\""));
}

/// With editions, each edition's users agree to its own terms: one
/// `AppTerms.swift` in each edition's directory, none shared.
#[test]
fn each_edition_has_its_own_terms() {
    let with = made("ios", "swiftui", "l10n,consent", "global,cn").unwrap();
    let written = paths(&with);
    assert!(
        written.contains(&"Apps/Editions/global/AppTerms.swift"),
        "{written:?}"
    );
    assert!(
        written.contains(&"Apps/Editions/cn/AppTerms.swift"),
        "{written:?}"
    );
    assert!(
        !written.contains(&"Apps/Shared/AppTerms.swift"),
        "{written:?}"
    );
    assert!(
        file(&with, "Apps/Editions/cn/AppTerms.swift").contains("let appTerms = ConsentTerms(")
    );
}

/// Consent's words are the catalog's and its screens SwiftUI: without
/// `l10n` or with the native UI it is refused, each named at once, and it is
/// the whole app's, never one edition's.
#[test]
fn consent_without_l10n_with_the_native_ui_or_of_one_edition_is_refused() {
    let faults = made("ios", "native", "consent", "").unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadConsent, Refusal::BadConsent]);
    assert!(faults[0].fix.contains("--with l10n,consent"), "{faults:?}");
    assert!(faults[1].message.contains("native"), "{faults:?}");
    assert_eq!(
        codes(&made("ios", "swiftui", "l10n,consent@cn", "global,cn").unwrap_err()),
        [Refusal::BadEdition]
    );
}

/// `add consent` writes into an app made with `l10n` what `new --with
/// l10n,consent` would have, names what is left by hand, and records it;
/// an app without `l10n`, or native, is refused.
#[test]
fn add_consent_writes_what_new_writes_and_names_the_catalog_and_the_entries() {
    let plain = made("ios,macos", "swiftui", "l10n", "").unwrap();
    let none = |_: &str| false;
    let record = file(&plain, "agent-xcode.toml");
    let Added {
        files,
        kept,
        by_hand,
    } = add("consent", "", None, "Tally", Some(record), None, &none).unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", "swiftui", "l10n,consent", "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = CONSENT.to_vec();
    expected.extend([
        "Apps/Shared/AppTerms.swift",
        "Tests/Render/iOS/ConsentScreenRenderTests.swift",
        "Tests/Render/macOS/ConsentScreenRenderTests.swift",
        "agent-xcode.toml",
    ]);
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in &files {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 2, "{by_hand:?}");
    assert!(by_hand[0].fix.contains("`withdraw`"), "{by_hand:?}");

    let bare = made("ios", "swiftui", "", "").unwrap();
    let faults = add(
        "consent",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadConsent]);
    let native = made("ios", "native", "l10n", "").unwrap();
    let faults = add(
        "consent",
        "",
        None,
        "Tally",
        Some(file(&native, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(codes(&faults), [Refusal::BadConsent]);
}
