import AgentXcodeRenderTesting
import Foundation
{{#swiftui}}
import SwiftUI
{{/swiftui}}
{{#native}}
import AppKit
{{/native}}
import Testing
import {{Name}}Kit

@testable import {{Name}}Mac

/// One row of `agent-xcode help render`'s matrix on the Mac: each appearance and window size is
/// covered once. The Mac offers one text size here, the default.
{{#l10n}}
/// Each language the run draws gets a row (English and Simplified Chinese by default), and, when
/// it draws all, the longest one the dark appearance too.
{{/l10n}}
struct Case: Sendable, CustomTestStringConvertible {
    let name: String
    let size: CGSize
    let style: Appearance
{{#l10n}}
    var language = development
{{/l10n}}
    var testDescription: String { name }

{{#swiftui}}
    static let minimum = CounterScreen.minimumSize
{{/swiftui}}
{{#native}}
    static let minimum = CounterViewController.minimumSize
{{/native}}
    static let all: [Case] = [
        Case(name: "minimum-light", size: minimum, style: .light),
        Case(name: "large-dark", size: CGSize(width: 1200, height: 800), style: .dark),
    ]
{{#l10n}}
        + languages.map { Case(name: "minimum-\($0)", size: minimum, style: .light, language: $0) }
        + longestDrawn.map { Case(name: "minimum-dark-longest-\($0)", size: minimum, style: .dark, language: $0) }
{{/l10n}}
}

/// Off the simulator the test runs in the app's process: the pictures go to a directory of this
/// run's own under its temporary directory and leave through the result bundle (`agent-xcode help
/// render`). Of this run's own, so lightbox's manifest there names no picture of another run or
/// edition, and each one recorded names those before it.
let pictures = URL.temporaryDirectory.appending(
    path: "render/\(ProcessInfo.processInfo.globallyUniqueString)", directoryHint: .isDirectory)

@MainActor
@Suite(.serialized)
struct CounterScreenRenderTests {
    @Test(arguments: Case.all)
    func theCounterSaysItsCountAndTakesAClick(_ row: Case) async {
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
            language: row.language,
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
{{#l10n}}
{{#editions}}
            shows: Shows(
                screen: "counter", state: "counted-one",
                variants: ["language": row.language, "edition": appEdition.rawValue]),
{{/editions}}
{{^editions}}
            shows: Shows(screen: "counter", state: "counted-one", variants: ["language": row.language]),
{{/editions}}
{{/l10n}}
{{^l10n}}
{{#editions}}
            shows: Shows(screen: "counter", state: "counted-one", variants: ["edition": appEdition.rawValue]),
{{/editions}}
{{^editions}}
            shows: Shows(screen: "counter", state: "counted-one"),
{{/editions}}
{{/l10n}}
{{/native}}
            interact: { screen in
                screen.activate(add)
                await screen.settle(Settle { $0.contains(one) })
            },
{{#swiftui}}
            of: { CounterScreen(model: CounterModel({{model_args}})) })
{{/swiftui}}
{{#native}}
{{#l10n}}
            of: { CounterViewController(model: CounterModel({{model_args}}), locale: Locale(identifier: row.language)) })
{{/l10n}}
{{^l10n}}
            of: { CounterViewController(model: CounterModel({{model_args}})) })
{{/l10n}}
{{/native}}

        #expect(rendered.says(one))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(Set(rendered.identifiers) == ["counter.count", "counter.remove", "counter.add"], "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: [add, remove], minimumControl: nil)
    }
}
