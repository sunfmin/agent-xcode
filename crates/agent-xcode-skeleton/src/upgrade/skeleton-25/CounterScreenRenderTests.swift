import AgentXcodeRenderTesting
import Foundation
import SwiftUI
import Testing
import {{Name}}Kit

@testable import {{Name}}

/// One row of `agent-xcode help render`'s matrix: each appearance, text size and iPhone width is
/// covered once, not multiplied by every other.
/// Each language the run draws gets a row (English and Simplified Chinese by default), and, when
/// it draws all, the longest one the accessibility text size too.
struct Case: Sendable, CustomTestStringConvertible {
    let name: String
    let size: CGSize
    let style: Appearance
    let text: DynamicTypeSize
    var language = development
    var testDescription: String { name }

    static let smallest = CGSize(width: 375, height: 667)
    static let largest = CGSize(width: 440, height: 956)
    static let all: [Case] = [
        Case(name: "smallest-light", size: smallest, style: .light, text: .large),
        Case(name: "largest-dark", size: largest, style: .dark, text: .large),
        Case(name: "smallest-ax3-dark", size: smallest, style: .dark, text: .accessibility3),
        Case(name: "largest-ax3-light", size: largest, style: .light, text: .accessibility3),
    ]
        + languages.map { Case(name: "smallest-\($0)", size: smallest, style: .light, text: .large, language: $0) }
        + longestDrawn.map { Case(name: "smallest-ax3-longest-\($0)", size: smallest, style: .dark, text: .accessibility3, language: $0) }
}

/// Where the pictures go: beside this file on the simulator (git-ignored), else the test's own
/// temporary directory; either way into the result bundle too.
let pictures: URL = {
    #if targetEnvironment(simulator)
    URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../out/iOS", directoryHint: .isDirectory)
    #else
    URL.temporaryDirectory.appending(path: "render", directoryHint: .isDirectory)
    #endif
}()

@MainActor
@Suite(.serialized)
struct CounterScreenRenderTests {
    @Test(arguments: Case.all)
    func theCounterSaysItsCountAndTakesATap(_ row: Case) async {
        let (add, remove, one) = (word(.addOne, in: row.language), word(.removeOne, in: row.language), word(.count(1), in: row.language))
        let rendered = await render(
            "counter-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate(add)
                await screen.settle(Settle { $0.contains(one) })
            },
            of: {
                CounterScreen(consent: Consent(terms: appTerms, defaults: firstLaunch()))
                    .environment(Account(backend: appBackend, store: MemoryTokenStore()))
                    .dynamicTypeSize(row.text).environment(\.locale, Locale(identifier: row.language))
            })

        #expect(rendered.says(one))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == [
                "counter.count", "counter.remove", "counter.add",
                "counter.privacy",
                "counter.account",
            ], "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size,
            controls: [
                add, remove,
                word(.privacy, in: row.language),
                word(.account, in: row.language),
            ], minimumControl: 44)
    }
}
