import AgentXcodeRenderTesting
import Foundation
{{#swiftui}}
import SwiftUI
{{/swiftui}}
{{#native}}
import UIKit
{{/native}}
import Testing

@testable import {{Name}}

/// One row of `agent-xcode help render`'s matrix: each appearance, text size and iPhone width is
/// covered once, not multiplied by every other.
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
    var testDescription: String { name }

    static let smallest = CGSize(width: 375, height: 667)
    static let largest = CGSize(width: 440, height: 956)
    static let all = [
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
        let rendered = await render(
            "counter-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate("Add one")
                await screen.settle(Settle { $0.contains("Count: 1") })
            },
{{#swiftui}}
            of: { CounterScreen().dynamicTypeSize(row.text) })
{{/swiftui}}
{{#native}}
            of: {
                let screen = CounterViewController()
                screen.traitOverrides.preferredContentSizeCategory = row.text
                return screen
            })
{{/native}}

        #expect(rendered.says("Count: 1"))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(Set(rendered.identifiers) == ["counter.count", "counter.remove", "counter.add"], "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: ["Add one", "Remove one"], minimumControl: 44)
    }
}
