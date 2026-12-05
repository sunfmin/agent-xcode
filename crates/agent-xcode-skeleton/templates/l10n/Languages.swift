import Foundation

// The languages of `agent-xcode help render`'s matrix, read from the app's catalog as the app
// ships it: each `<language>.lproj` Xcode compiled from Apps/Shared/Localizable.xcstrings
// (`agent-xcode help l10n`).

/// The language the app is developed in, the catalog's sourceLanguage: the rows that name no
/// language are drawn in it.
let development = Bundle.main.developmentLocalization ?? "en"

/// Each language the app ships.
let languages = Bundle.main.localizations.filter { $0 != "Base" }.sorted()

/// The language whose words, summed over every key, are longest: the likeliest to break a layout.
let longest = languages.max { length(of: $0) < length(of: $1) } ?? development

/// How many characters the catalog's words in `language` hold, every key's together.
func length(of language: String) -> Int {
    guard
        let url = Bundle.main.url(
            forResource: "Localizable", withExtension: "strings", subdirectory: nil, localization: language),
        let words = NSDictionary(contentsOf: url) as? [String: String]
    else { return 0 }
    return words.values.reduce(0) { $0 + $1.count }
}

/// The catalog's words for `key` in `language`, as a screen drawn in it shows them.
func word(_ key: LocalizedStringResource, in language: String) -> String {
    var key = key
    key.locale = Locale(identifier: language)
    return String(localized: key)
}
