import Foundation
import {{Name}}Kit

/// Where the terms and the privacy policy are published.
let website = "https://example.com"

/// The terms and the privacy policy the app's users agree to before anything that reports
/// starts, and who its AI processing sends their photos to: raise `version` whenever either
/// document changes, and every user is asked again (`agent-xcode help privacy`).
let appTerms = ConsentTerms(
    version: 1,
    terms: URL(string: website + "/terms")!,
    privacyPolicy: URL(string: website + "/privacy")!,
    aiProcessor: "Example AI")
