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

#if canImport(UIKit)
/// A form longer than its window: typing into its last field scrolls to it, which UIKit animates
/// for 300 ms, animations off or not.
struct LongForm: View {
    @State private var code = ""

    var body: some View {
        ScrollView {
            VStack(spacing: 12) {
                Text("Form")
                Color.clear.frame(height: 300)
                TextField("Code", text: $code)
                    .accessibilityIdentifier("form.code")
                Color.clear.frame(height: 300)
            }
        }
    }
}
#endif

/// A word that never stands still.
struct Drifting: View {
    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.02)) { context in
            Text("Adrift")
                .padding(.leading, context.date.timeIntervalSince1970.truncatingRemainder(dividingBy: 1) * 100)
        }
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

    #if canImport(UIKit)
    /// A screen still scrolling to the field typed into has not settled: where it settled is where
    /// it still is well after the scroll would have ended, so it is drawn the same on every run.
    @Test func aFormScrollingToItsFieldHasNotSettled() async {
        var tops: [CGFloat?] = []
        _ = await render(
            "scrolled", size: size, into: pictures,
            interact: { screen in
                @MainActor func top() -> CGFloat? { screen.surface.read().elements.first { $0.text == "Form" }?.frame.minY }
                tops.append(top())
                screen.type("123456", into: "form.code")
                await screen.settle()
                tops.append(top())
                try? await Task.sleep(for: .seconds(1))
                tops.append(top())
            },
            of: { LongForm() })

        #expect(tops.count == 3 && tops[0] != tops[2], "typing scrolled nothing: \(tops)")
        #expect(tops[1] == tops[2], "it settled while it scrolled: \(tops)")
    }
    #endif

    /// A screen that never stands still fails the test, naming what moves.
    @Test func whatNeverStandsStillIsNamed() async {
        await withKnownIssue {
            _ = await render(
                "adrift", size: size, into: pictures, settle: Settle(limit: .milliseconds(500)), of: { Drifting() })
        } matching: { issue in
            issue.comments.contains { $0.rawValue.contains("did not settle") && $0.rawValue.contains("still moving: Adrift") }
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
