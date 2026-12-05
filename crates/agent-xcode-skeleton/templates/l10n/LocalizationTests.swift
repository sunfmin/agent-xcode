import Foundation
import Testing

// What `agent-xcode help l10n` holds of the app's words, read from its sources on the host: the
// catalog, Apps/Shared/Localizable.xcstrings, translated whole into each of its languages, and
// no app target's Swift writing words for the user as a literal.

/// The app's repository, four directories above this file.
let repository = URL(filePath: #filePath).deletingLastPathComponent()
    .appending(path: "../../../..", directoryHint: .isDirectory).standardizedFileURL

/// Every key of the catalog, in every language it has (its sourceLanguage and each one any key is
/// translated into), has a translated, non-empty value: a key one language lacks is named with
/// that language.
@Test func everyKeyOfTheCatalogIsTranslatedIntoEachLanguage() throws {
    let file = repository.appending(path: "Apps/Shared/Localizable.xcstrings")
    let catalog = try #require(
        try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any],
        "\(file.path) is no String Catalog")
    let strings = catalog["strings"] as? [String: [String: Any]] ?? [:]
    let source = catalog["sourceLanguage"] as? String ?? "en"
    let localizations = strings.mapValues { $0["localizations"] as? [String: Any] ?? [:] }
    let languages = localizations.values.reduce(into: Set([source])) { $0.formUnion($1.keys) }
    var untranslated: [String] = []
    for (key, entry) in strings.sorted(by: { $0.key < $1.key }) where entry["shouldTranslate"] as? Bool != false {
        for language in languages.sorted() where !translated(localizations[key]?[language]) {
            untranslated.append("`\(key)` has no \(language)")
        }
    }
    #expect(
        untranslated.isEmpty,
        "Apps/Shared/Localizable.xcstrings: \(untranslated.joined(separator: "; ")): translate each, its state `translated`")
}

/// Whether a key's localization in one language is translated: each of its string units (one, or
/// one per plural or device variation) has the state `translated` and a value.
func translated(_ localization: Any?) -> Bool {
    func units(_ node: Any?) -> [[String: Any]] {
        guard let node = node as? [String: Any] else { return [] }
        if let unit = node["stringUnit"] as? [String: Any] { return [unit] }
        return node.values.flatMap(units)
    }
    let found = units(localization)
    return !found.isEmpty
        && found.allSatisfy { $0["state"] as? String == "translated" && ($0["value"] as? String ?? "").isEmpty == false }
}

/// No Swift file of an app target (Apps/) writes words for the user as a literal: each is named by
/// its file and line, to become a key of the catalog that the view names by its symbol.
@Test func noAppTargetWritesWordsForTheUserAsALiteral() throws {
    // Where a literal is words for the user: the first argument of a SwiftUI view or modifier
    // that shows text, and a title, label or text set in UIKit or AppKit. `Text(verbatim:)` is
    // how a view shows a string no language changes.
    let shown = #/(\b(Text|Button|Label|Toggle|TextField|SecureField|Picker|Menu|Section|Link|NavigationLink|CommandMenu|ContentUnavailableView)\(|\.(navigationTitle|help|accessibilityLabel|accessibilityHint|accessibilityValue|alert|confirmationDialog)\(|\b(title|text|stringValue|placeholder|placeholderString|toolTip|accessibilityLabel|message|prompt)\s*=\s*|\b(title|withTitle|labelWithString|string|message|placeholder):\s*)"[^"]/#
    let apps = repository.appending(path: "Apps", directoryHint: .isDirectory)
    let files = (FileManager.default.enumerator(atPath: apps.path)?.allObjects as? [String] ?? [])
        .filter { $0.hasSuffix(".swift") }
        .sorted()
    #expect(files.isEmpty == false, "no Swift file under \(apps.path)")
    var literals: [String] = []
    for file in files {
        let lines = try String(contentsOf: apps.appending(path: file), encoding: .utf8).components(separatedBy: "\n")
        for (index, line) in lines.enumerated()
        where !line.trimmingCharacters(in: .whitespaces).hasPrefix("//") && line.contains(shown) {
            literals.append("Apps/\(file):\(index + 1): \(line.trimmingCharacters(in: .whitespaces))")
        }
    }
    #expect(
        literals.isEmpty,
        """
        words for the user written as a literal; give each a key in Apps/Shared/Localizable.xcstrings, \
        translated into every language, and write `Text(.key)` (`String(localized: .key)` in UIKit and AppKit):
        \(literals.joined(separator: "\n"))
        """)
}
