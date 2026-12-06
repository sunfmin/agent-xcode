import AgentXcodeRenderTesting
import Foundation
{{#swiftui}}
import SwiftUI
{{/swiftui}}
{{#native}}
import UIKit
{{/native}}
import Testing
{{#consent}}
import {{Name}}Kit
{{/consent}}
{{^consent}}
{{#auth}}
import {{Name}}Kit
{{/auth}}
{{/consent}}

@testable import {{Name}}

/// One row of `agent-xcode help render`'s matrix: each appearance, text size and iPhone width is
/// covered once, not multiplied by every other.
{{#l10n}}
/// Each language the run draws gets a row (English and Simplified Chinese by default), and, when
/// it draws all, the longest one the accessibility text size too.
{{/l10n}}
struct Case: Sendable, CustomTestStringConvertible {
    let name: String
    let size: CGSize
    let style: Appearance
{{#swiftui}}
    let text: DynamicTypeSize
{{/swiftui}}
{{#native}}
    let text: UIContentSizeCategory
{{/native}}
{{#l10n}}
    var language = development
{{/l10n}}
    var testDescription: String { name }
{{#native}}
    /// Its text size by lightbox's name for it (`agent-xcode help render`, "Shows"): the native
    /// screen sets its own, so the test names it.
    var textName: String { [.large: "l", .accessibilityExtraLarge: "ax3"][text] ?? text.rawValue }
{{/native}}

    static let smallest = CGSize(width: 375, height: 667)
    static let largest = CGSize(width: 440, height: 956)
    static let all: [Case] = [
        Case(name: "smallest-light", size: smallest, style: .light, text: .large),
        Case(name: "largest-dark", size: largest, style: .dark, text: .large),
{{#swiftui}}
        Case(name: "smallest-ax3-dark", size: smallest, style: .dark, text: .accessibility3),
        Case(name: "largest-ax3-light", size: largest, style: .light, text: .accessibility3),
{{/swiftui}}
{{#native}}
        Case(name: "smallest-ax3-dark", size: smallest, style: .dark, text: .accessibilityExtraLarge),
        Case(name: "largest-ax3-light", size: largest, style: .light, text: .accessibilityExtraLarge),
{{/native}}
    ]
{{#l10n}}
        + languages.map { Case(name: "smallest-\($0)", size: smallest, style: .light, text: .large, language: $0) }
{{#swiftui}}
        + longestDrawn.map { Case(name: "smallest-ax3-longest-\($0)", size: smallest, style: .dark, text: .accessibility3, language: $0) }
{{/swiftui}}
{{#native}}
        + longestDrawn.map { Case(name: "smallest-ax3-longest-\($0)", size: smallest, style: .dark, text: .accessibilityExtraLarge, language: $0) }
{{/native}}
{{/l10n}}
}

/// Where the pictures go: beside this file on the simulator (git-ignored), else a directory of this
/// run's own under the test's temporary directory, so lightbox's manifest there names no picture
/// of another run; either way into the result bundle too.
let pictures: URL = {
    #if targetEnvironment(simulator)
    URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../out/iOS", directoryHint: .isDirectory)
    #else
    URL.temporaryDirectory.appending(
        path: "render/\(ProcessInfo.processInfo.globallyUniqueString)", directoryHint: .isDirectory)
    #endif
}()

@MainActor
@Suite(.serialized)
struct CounterScreenRenderTests {
    @Test(arguments: Case.all)
    func theCounterSaysItsCountAndTakesATap(_ row: Case) async {
{{#l10n}}
        let (add, remove, one) = (word(.addOne, in: row.language), word(.removeOne, in: row.language), word(.count(1), in: row.language))
{{/l10n}}
{{^l10n}}
        let (add, remove, one) = ("Add one", "Remove one", "Count: 1")
{{/l10n}}
        let rendered = await render(
            "counter-\(row.name)", size: row.size, style: row.style,
{{#swiftui}}
{{#l10n}}
            text: row.text, language: row.language,
{{/l10n}}
{{^l10n}}
            text: row.text,
{{/l10n}}
{{/swiftui}}
            into: pictures,
            // What lightbox's batch page groups the picture by: this screen, counted to one
            // (`agent-xcode help render`, "Shows").
{{#swiftui}}
{{#editions}}
            shows: Shows(screen: "counter", state: "counted-one", variants: ["edition": appEdition.rawValue]),
{{/editions}}
{{^editions}}
            shows: Shows(screen: "counter", state: "counted-one"),
{{/editions}}
{{/swiftui}}
{{#native}}
            shows: Shows(
                screen: "counter", state: "counted-one",
                variants: [
                    "text": row.textName,
{{#l10n}}
                    "language": row.language,
{{/l10n}}
{{#editions}}
                    "edition": appEdition.rawValue,
{{/editions}}
                ]),
{{/native}}
            interact: { screen in
                screen.activate(add)
                await screen.settle(Settle { $0.contains(one) })
            },
{{#swiftui}}
{{#l10n}}
            of: {
{{#consent}}
                CounterScreen(consent: Consent(terms: appTerms, defaults: firstLaunch()))
{{/consent}}
{{^consent}}
                CounterScreen()
{{/consent}}
{{#auth}}
                    .environment(Account(backend: appBackend, store: MemoryTokenStore()))
{{/auth}}
            })
{{/l10n}}
{{^l10n}}
            of: { CounterScreen() })
{{/l10n}}
{{/swiftui}}
{{#native}}
            of: {
{{#l10n}}
                let screen = CounterViewController(locale: Locale(identifier: row.language))
{{/l10n}}
{{^l10n}}
                let screen = CounterViewController()
{{/l10n}}
                screen.traitOverrides.preferredContentSizeCategory = row.text
                return screen
            })
{{/native}}

        #expect(rendered.says(one))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == [
                "counter.count", "counter.remove", "counter.add",
{{#consent}}
                "counter.privacy",
{{/consent}}
{{#auth}}
                "counter.account",
{{/auth}}
            ], "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size,
            controls: [
                add, remove,
{{#consent}}
                word(.privacy, in: row.language),
{{/consent}}
{{#auth}}
                word(.account, in: row.language),
{{/auth}}
            ], minimumControl: 44)
    }
}
