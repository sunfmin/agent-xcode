import Foundation
import Synchronization
import SwiftUI
import Testing

@testable import AgentXcodeRenderTesting

/// A title typed into a field, then added by a button: the list says it.
struct Adder: View {
    @State private var title = ""
    @State private var titles: [String] = []

    var body: some View {
        VStack(spacing: 12) {
            TextField("Title", text: $title)
                .accessibilityIdentifier("adder.title")
            Button("Add") {
                titles.append(title)
                title = ""
            }
            ForEach(titles, id: \.self) { Text("Added \($0)") }
        }
        .padding()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// Rows a user deletes by a swipe, which VoiceOver offers as the row's custom action 「Delete」.
struct Rows: View {
    @State private var rows = ["Milk", "Eggs"]

    var body: some View {
        List {
            ForEach(rows, id: \.self) { row in
                Text(row)
                    .accessibilityIdentifier("rows.\(row)")
                    .accessibilityAction(named: "Delete") { rows.removeAll { $0 == row } }
            }
        }
    }
}

/// A stepper, adjustable by VoiceOver's swipe up and down.
struct Count: View {
    @State private var count = 1

    var body: some View {
        Stepper("Count: \(count)", value: $count, in: 0...9)
            .accessibilityIdentifier("count.stepper")
            .padding()
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// A word that moves once 「Go」 is pressed, as a form scrolls to the field typed into: it waits 40
/// ms, then moves for `seconds`. What the screen says never changes.
struct Gliding: View {
    let seconds: Double
    @State private var went: Date?

    var body: some View {
        VStack(alignment: .leading) {
            Button("Go") { went = Date() }
            TimelineView(.periodic(from: .now, by: 0.01)) { _ in
                let gone = went.map { min(max(Date().timeIntervalSince($0) - 0.04, 0), seconds) } ?? 0
                Text("Glider").padding(.leading, gone * 100)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

@MainActor
@Suite(.serialized)
struct InteractionTests {
    let size = CGSize(width: 320, height: 240)

    @Test func textTypedIntoAFieldIsAddedByTheButton() async {
        let rendered = await render(
            "typed", size: size, into: pictures,
            interact: { screen in
                screen.type("Buy milk", into: "adder.title")
                await screen.settle(Settle { $0.contains("Buy milk") })
                screen.activate("Add")
                await screen.settle(Settle { $0.contains("Added Buy milk") })
            },
            of: { Adder() })

        #expect(rendered.says("Added Buy milk"), "\(rendered.words)")
    }

    /// A field typed into and still being edited is one element, read by its identifier, saying
    /// what was typed once: on the Mac, not again for its field editor.
    @Test func aFieldBeingEditedIsReadOnceByItsIdentifier() async {
        let rendered = await render(
            "editing", size: size, into: pictures,
            interact: { screen in
                screen.type("Buy milk", into: "adder.title")
                await screen.settle(Settle { $0.contains("Buy milk") })
            },
            of: { Adder() })

        #expect(rendered.identifiers.contains("adder.title"), "\(rendered.identified)")
        #expect(rendered.words.filter { $0 == "Buy milk" }.count == 1, "\(rendered.words)")
    }

    /// A screen whose words stay the same and still move has not settled: it is drawn where they
    /// stop, the same on every run.
    @Test func aScreenStillMovingHasNotSettled() async {
        var before: CGFloat?
        let rendered = await render(
            "glided", size: size, into: pictures,
            interact: { screen in
                before = screen.surface.read().elements.first { $0.text == "Glider" }?.frame.minX
                screen.activate("Go")
            },
            of: { Gliding(seconds: 0.5) })

        let moved = zip(rendered.frames(of: "Glider"), [before].compactMap(\.self)).map { $0.minX - $1 }
        #expect(moved.count == 1 && abs(moved[0] - 50) < 1, "it moves 50 points, and was drawn after \(moved)")
    }

    /// A screen that never stands still fails the test, naming what moves.
    @Test func whatNeverStandsStillIsNamed() async {
        await withKnownIssue {
            _ = await render(
                "gliding", size: size, into: pictures,
                interact: { screen in
                    screen.activate("Go")
                    await screen.settle(Settle(limit: .milliseconds(500)))
                },
                of: { Gliding(seconds: 2) })
        } matching: { issue in
            issue.comments.contains { $0.rawValue.contains("did not settle") && $0.rawValue.contains("still moving: Glider") }
        }
    }

    @Test func aRowsDeleteActionRemovesIt() async {
        let rendered = await render(
            "deleted", size: size, into: pictures,
            interact: { screen in
                screen.perform("Delete", on: "Milk")
                await screen.settle(Settle { !$0.contains("Milk") })
            },
            of: { Rows() })

        #expect(!rendered.says("Milk"), "\(rendered.words)")
        #expect(rendered.says("Eggs"), "\(rendered.words)")
    }

    @Test func aStepperIsIncrementedAndDecremented() async {
        let rendered = await render(
            "stepped", size: size, into: pictures,
            interact: { screen in
                screen.increment("count.stepper")
                await screen.settle(Settle { $0.contains { $0.contains("Count: 2") } })
                screen.increment("count.stepper")
                await screen.settle(Settle { $0.contains { $0.contains("Count: 3") } })
                screen.decrement("count.stepper")
                await screen.settle(Settle { $0.contains { $0.contains("Count: 2") } })
            },
            of: { Count() })

        #expect(rendered.says("Count: 2"), "\(rendered.words)")
    }

    /// An element or an action the screen lacks fails the test, naming what the screen has.
    @Test(arguments: ["type", "perform", "action", "increment", "decrement"])
    func whatTheScreenLacksFailsNamingWhatItHas(_ interaction: String) async {
        let heard = Mutex<[String]>([])
        await withKnownIssue {
            _ = await render(
                "lacks-\(interaction)", size: size, into: pictures,
                interact: { screen in
                    switch interaction {
                    case "type": screen.type("x", into: "nowhere")
                    case "perform": screen.perform("Delete", on: "nowhere")
                    case "action": screen.perform("Archive", on: "Milk")
                    case "increment": screen.increment("nowhere")
                    default: screen.decrement("nowhere")
                    }
                },
                of: { Rows() })
        } matching: { issue in
            let said = issue.comments.map(\.rawValue).joined()
            heard.withLock { $0.append(said) }
            return true
        }
        let said = heard.withLock { $0.joined(separator: "\n") }
        #expect(said.contains(interaction == "action" ? "Archive" : "nowhere"), "\(said)")
        #expect(said.contains("rows.Milk") && said.contains("Eggs"), "names what the screen has: \(said)")
        if interaction == "action" { #expect(said.contains("Delete"), "names the actions it has: \(said)") }
    }
}
