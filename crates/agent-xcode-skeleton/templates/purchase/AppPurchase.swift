import Foundation

/// The subscription group the paywall sells: its ID in App Store Connect, which
/// Tests/StoreKit/{{Name}}.storekit holds too, to buy from with no account
/// (`agent-xcode help purchases`).
let appSubscriptionGroup = "21000001"

{{#consent}}
/// The terms of use and the privacy policy the paywall links, as App Review asks (Guideline
/// 3.1.2): the ones the user agreed to.
let appPolicies = (terms: appTerms.terms, privacyPolicy: appTerms.privacyPolicy)
{{/consent}}
{{^consent}}
/// Where the terms of use and the privacy policy are published.
let website = "https://example.com"

/// The terms of use and the privacy policy the paywall links, as App Review asks (Guideline
/// 3.1.2).
let appPolicies = (terms: URL(string: website + "/terms")!, privacyPolicy: URL(string: website + "/privacy")!)
{{/consent}}
