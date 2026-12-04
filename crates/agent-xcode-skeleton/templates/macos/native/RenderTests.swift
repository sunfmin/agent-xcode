import AgentXcodeRenderTesting
import Foundation
import AppKit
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
        Case(name: "minimum-light", size: CounterViewController.minimumSize, style: .light),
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
            of: { CounterViewController(model: CounterModel()) })

        #expect(rendered.says("Count: 1"))
        expectLaidOut(rendered, in: row.size, controls: ["Add one", "Remove one"], minimumControl: nil)
    }
}
