use agent_xcode_core::{Fault, New, Refusal};

use crate::{Added, File, Target, add, plan};

/// The files `--with purchase` writes whatever else the app chose, the
/// platforms' and the editions' apart.
const PURCHASE: [&str; 5] = [
    "Packages/TallyKit/Sources/TallyKit/Purchase/PurchaseClient.swift",
    "Packages/TallyKit/Sources/TallyKit/Purchase/EntitlementStore.swift",
    "Packages/TallyKit/Tests/TallyKitTests/PurchaseTests.swift",
    "Apps/Shared/Paywall.swift",
    "Tests/StoreKit/Tally.storekit",
];

/// Each key of the catalog the paywall and the account's way to it name.
const KEYS: [&str; 7] = [
    "manageSubscription",
    "paywallBody",
    "paywallTitle",
    "privacyPolicy",
    "restorePurchases",
    "subscription",
    "terms",
];

/// What `new` makes of Tally on `platforms` with `with` and `editions`,
/// SwiftUI, in English and German.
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

/// With purchase, the package holds the StoreKit client, the entitlements
/// and their host tests; every app target the paywall; the account reaches
/// it; each entry keeps the entitlements while signed in; the iOS render
/// tests buy from the StoreKit configuration; and the catalog holds the
/// paywall's words. Without it, none of that.
#[test]
fn with_purchase_the_backend_judges_each_transaction_and_the_account_reaches_the_paywall() {
    let with = made("ios,macos", "l10n,auth,purchase", "").unwrap();
    let written = paths(&with);
    for path in PURCHASE.iter().chain(&[
        "Apps/Shared/AppPurchase.swift",
        "Tests/StoreKit/PurchaseStoreKitTests.swift",
        "Tests/Render/iOS/PaywallRenderTests.swift",
        "Tests/Render/macOS/PaywallRenderTests.swift",
    ]) {
        assert!(written.contains(path), "{path}: {written:?}");
        assert!(!file(&with, path).contains("{{"), "{path}");
    }
    assert!(
        file(
            &with,
            "Packages/TallyKit/Sources/TallyKit/Auth/AuthClient.swift"
        )
        .contains("\n    static func expectOK(")
    );
    let paywall = file(&with, PURCHASE[3]);
    assert!(
        paywall.contains("SubscriptionStoreView(groupID: group)")
            && paywall.contains(".inAppPurchaseOptions")
            && [
                "paywall.restore",
                "paywall.manage",
                "paywall.terms",
                "paywall.privacy"
            ]
            .iter()
            .all(|identifier| paywall.contains(&format!("\"{identifier}\""))),
        "{paywall}"
    );
    let account = file(&with, "Apps/Shared/AccountScreen.swift");
    assert!(
        account.contains(
            "@Environment(EntitlementStore.self) private var entitlements: EntitlementStore?"
        ) && account.contains("Paywall(entitlements: entitlements)"),
        "{account}"
    );
    for entry in ["Apps/iOS/TallyApp.swift", "Apps/macOS/TallyMacApp.swift"] {
        let entry = file(&with, entry);
        assert!(
            entry.contains("EntitlementStore(client: StoreKitPurchaseClient())")
                && entry.contains(".task { await entitlements.start(for: account) }"),
            "{entry}"
        );
    }
    let project = file(&with, "project.yml");
    assert!(
        project.contains(
            "      - path: Tests/StoreKit/Tally.storekit\n        buildPhase: resources\n"
        ) && project
            .matches("storeKitConfiguration: Tests/StoreKit/Tally.storekit")
            .count()
            == 2,
        "{project}"
    );
    let tests = file(&with, "Tests/StoreKit/PurchaseStoreKitTests.swift");
    assert!(
        tests.contains("SKTestSession(configurationFileNamed: \"Tally\")")
            && tests.contains("session.refundTransaction("),
        "{tests}"
    );
    assert!(file(&with, "Tests/StoreKit/Tally.storekit").contains("\"id\" : \"21000001\""));
    assert!(
        file(&with, "Apps/Shared/AppPurchase.swift")
            .contains("let appSubscriptionGroup = \"21000001\"")
    );
    let catalog = file(&with, "Apps/Shared/Localizable.xcstrings");
    for key in KEYS {
        assert!(
            catalog.contains(&format!("\n    \"{key}\" : {{\n")),
            "{key}"
        );
    }
    assert!(catalog.contains("\"value\" : \"Käufe wiederherstellen\""));
    assert!(
        file(&with, "agent-xcode.toml").contains("\nwith = [\"l10n\", \"auth\", \"purchase\"]\n")
    );

    let without = made("ios,macos", "l10n,auth", "").unwrap();
    let written = paths(&without);
    assert!(
        !written.iter().any(|path| path.contains("Purchase")
            || path.contains("Paywall")
            || path.contains("StoreKit")),
        "{written:?}"
    );
    assert!(!file(&without, "Apps/Shared/AccountScreen.swift").contains("EntitlementStore"));
    assert!(!file(&without, "project.yml").contains("storeKitConfiguration"));
    let catalog = file(&without, "Apps/Shared/Localizable.xcstrings");
    assert!(!catalog.contains("\"restorePurchases\"") && !catalog.contains("\"terms\""));
}

/// A macOS app has the paywall and its render tests, but no StoreKit
/// tests, which run on the iOS simulator.
#[test]
fn a_mac_app_draws_the_paywall_but_buys_only_in_the_ios_tests() {
    let with = made("macos", "l10n,auth,purchase", "").unwrap();
    let written = paths(&with);
    assert!(written.contains(&"Tests/Render/macOS/PaywallRenderTests.swift"));
    assert!(!written.contains(&"Tests/StoreKit/PurchaseStoreKitTests.swift"));
}

/// StoreKitTest buys through StoreKit's services, which a trimmed simulator
/// runs only for a lease naming them: the gate of an iOS app with purchase
/// leases `--needs storekit`, one without names none.
#[test]
fn an_ios_app_with_purchase_leases_its_simulator_with_storekit_on() {
    let with = made("ios", "l10n,auth,purchase", "").unwrap();
    let gate = file(&with, "gate.sh");
    assert!(gate.contains("needs=\"--needs storekit\"\n"), "{gate}");
    assert!(
        gate.contains("simhangar lease --holder $$ $needs"),
        "{gate}"
    );
    let without = made("ios", "l10n,auth", "").unwrap();
    let gate = file(&without, "gate.sh");
    assert!(
        gate.contains("needs=\n") && !gate.contains("storekit"),
        "{gate}"
    );
}

/// With consent, the paywall links the terms and privacy policy the user
/// agreed to, one home for each; with editions, each edition sells its own
/// subscription group.
#[test]
fn the_paywall_links_the_consented_terms_and_each_edition_has_its_group() {
    let with = made("ios", "l10n,consent,auth,purchase", "global,cn").unwrap();
    let written = paths(&with);
    for edition in ["global", "cn"] {
        let values = format!("Apps/Editions/{edition}/AppPurchase.swift");
        assert!(written.contains(&values.as_str()), "{written:?}");
        assert!(
            file(&with, &values).contains(
                "let appPolicies = (terms: appTerms.terms, privacyPolicy: appTerms.privacyPolicy)"
            ),
            "{values}"
        );
    }
    assert!(!written.contains(&"Apps/Shared/AppPurchase.swift"));
}

/// Purchase ties each purchase to the signed-in user: without `auth` it is
/// refused, and it is the whole app's, never one edition's.
#[test]
fn purchase_without_auth_or_of_one_edition_is_refused() {
    let faults = made("ios", "l10n,purchase", "").unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadPurchase]
    );
    assert!(
        faults[0].fix.contains("--with l10n,auth,purchase"),
        "{faults:?}"
    );
    let faults = made("ios", "l10n,auth,purchase@cn", "global,cn").unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadEdition]
    );
}

/// `add purchase` writes into an app made with `auth` what `new --with
/// l10n,auth,purchase` would have, names what is left by hand, and records
/// it; an app without `auth` is refused.
#[test]
fn add_purchase_writes_what_new_writes_and_names_the_project_and_the_entries() {
    let plain = made("ios,macos", "l10n,auth", "").unwrap();
    let none = |_: &str| false;
    let Added {
        files,
        kept,
        by_hand,
    } = add(
        "purchase",
        "",
        None,
        "Tally",
        Some(file(&plain, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    let with = made("ios,macos", "l10n,auth,purchase", "").unwrap();
    let mut added = paths(&files);
    added.sort_unstable();
    let mut expected: Vec<&str> = PURCHASE.to_vec();
    expected.extend([
        "Apps/Shared/AppPurchase.swift",
        "Tests/StoreKit/PurchaseStoreKitTests.swift",
        "Tests/Render/iOS/PaywallRenderTests.swift",
        "Tests/Render/macOS/PaywallRenderTests.swift",
        "agent-xcode.toml",
    ]);
    expected.sort_unstable();
    assert_eq!(added, expected);
    for one in &files {
        assert_eq!(one.contents, file(&with, &one.path), "{}", one.path);
    }
    assert_eq!(by_hand.len(), 4, "{by_hand:?}");
    assert!(
        by_hand[0].fix.contains("`restorePurchases`") && by_hand[0].fix.contains("`terms`"),
        "{by_hand:?}"
    );

    let bare = made("ios", "l10n", "").unwrap();
    let faults = add(
        "purchase",
        "",
        None,
        "Tally",
        Some(file(&bare, "agent-xcode.toml")),
        None,
        &none,
    )
    .unwrap_err();
    assert_eq!(
        faults.iter().map(|fault| fault.code).collect::<Vec<_>>(),
        [Refusal::BadPurchase]
    );
}
