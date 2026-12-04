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
struct Case: Sendable, CustomTestStringConvertible {
    let name: String
    let size: CGSize
    let style: Appearance
    var testDescription: String { name }

    static let all = [
{{#swiftui}}
        Case(name: "minimum-light", size: CounterScreen.minimumSize, style: .light),
{{/swiftui}}
{{#native}}
        Case(name: "minimum-light", size: CounterViewController.minimumSize, style: .light),
{{/native}}
        Case(name: "large-dark", size: CGSize(width: 1200, height: 800), style: .dark),
    ]
}

/// Off the simulator the test runs in the app's process: the pictures go to its temporary
/// directory and leave through the result bundle (`agent-xcode help render`).
let pictures = URL.temporaryDirectory.appending(path: "render", directoryHint: .isDirectory)

@MainActor
@Suite(.serialized)
struct CounterScreenRenderTests {
    @Test(arguments: Case.all)
    func theCounterSaysItsCountAndTakesAClick(_ row: Case) async {
        let rendered = await render(
            "counter-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate("Add one")
                await screen.settle(Settle { $0.contains("Count: 1") })
            },
{{#swiftui}}
            of: { CounterScreen(model: CounterModel()) })
{{/swiftui}}
{{#native}}
            of: { CounterViewController(model: CounterModel()) })
{{/native}}

        #expect(rendered.says("Count: 1"))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(Set(rendered.identifiers) == ["counter.count", "counter.remove", "counter.add"], "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: ["Add one", "Remove one"], minimumControl: nil)
    }
}
