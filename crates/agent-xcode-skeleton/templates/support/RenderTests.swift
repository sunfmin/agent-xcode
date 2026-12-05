import AgentXcodeRenderTesting
import Foundation
import Synchronization
import SwiftUI
import Testing
import {{Name}}Kit

#if os(iOS)
@testable import {{Name}}
#else
@testable import {{Name}}Mac
#endif

/// A support backend on no network: it holds `messages` and marks one read when asked, keeping
/// what it was sent.
final class SupportBackend: SupportServer {
    private let state = Mutex<(sent: [Feedback], messages: [SupportMessage])>(([], []))

    init(messages: [SupportMessage] = []) {
        state.withLock { $0.messages = messages }
    }

    var sent: [Feedback] { state.withLock { $0.sent } }
    var read: [String] { state.withLock { $0.messages.filter(\.read).map(\.id) } }

    func submit(_ feedback: Feedback) async throws -> String {
        state.withLock { $0.sent.append(feedback) }
        return "t1"
    }

    func inbox() async throws -> [SupportMessage] { state.withLock { $0.messages } }

    func markRead(_ id: String) async throws -> [SupportMessage] {
        state.withLock {
            for index in $0.messages.indices where $0.messages[index].id == id { $0.messages[index].read = true }
            return $0.messages
        }
    }
}

/// The feedback form and the inbox, empty and holding messages, across `agent-xcode help render`'s
/// matrix, the counter's rows, on each platform (`agent-xcode help support`).
@MainActor
@Suite(.serialized)
struct SupportRenderTests {
    @Test(arguments: Case.all)
    func theFeedbackFormSaysWhatItAttachesAndAttachesOnlyWhatIsTicked(_ row: Case) async {
        let form = FeedbackForm(log: { ["launched", "counted twice"] })
        form.text = "It counts twice."
        form.screenshot = Data([0x89, 0x50, 0x4e, 0x47])
        let (screenshot, log) = (
            word(.feedbackAttachScreenshot, in: row.language), word(.feedbackAttachLog(2), in: row.language)
        )
        let rendered = await render(
            "feedback-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate(screenshot)
                screen.activate(log)
                await screen.settle(Settle { _ in form.attachesLog && !form.attachesScreenshot })
            },
            of: { shown(FeedbackScreen(form: form, server: SupportBackend()), in: row) })

        #expect(form.feedback == Feedback(text: "It counts twice.", log: ["launched", "counted twice"]))
        #expect(rendered.says(log))
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == [
                "feedback.title", "feedback.message", "feedback.chooseScreenshot", "feedback.attachScreenshot",
                "feedback.attachLog", "feedback.send",
            ],
            "\(rendered.identified)")
        let controls = [word(.feedbackChooseScreenshot, in: row.language), word(.feedbackSend, in: row.language)]
        expectLaidOut(rendered, in: row.size, controls: controls, minimumControl: minimumControl, scrolls: true)
    }

    @Test(arguments: Case.all)
    func anEmptyInboxSaysSo(_ row: Case) async {
        let rendered = await render(
            "inbox-empty-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { shown(InboxScreen(inbox: Inbox()), in: row) })

        #expect(rendered.says(word(.inboxEmpty, in: row.language)))
        #expect(Set(rendered.identifiers) == ["inbox.title", "inbox.empty"], "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: [], minimumControl: minimumControl, scrolls: true)
    }

    @Test(arguments: Case.all)
    func theInboxMarksEachUnreadMessage(_ row: Case) async {
        let backend = SupportBackend(messages: [
            SupportMessage(id: "m2", kind: "reply", title: "Re: counting twice", body: "Fixed in the next version.",
                sent: 1_796_000_000_000, read: false),
            SupportMessage(id: "m1", kind: "system", title: "Your subscription renews soon", body: "On 1 January.",
                sent: 1_795_000_000_000, read: true),
        ])
        let inbox = Inbox()
        let running = Task { await inbox.start(server: backend) }
        let rendered = await render(
            "inbox-\(row.name)", size: row.size, style: row.style, into: pictures,
            settle: Settle { _ in inbox.messages.count == 2 },
            of: { shown(InboxScreen(inbox: inbox), in: row) })
        running.cancel()

        #expect(inbox.unread == 1)
        #expect(rendered.says(word(.inboxUnread, in: row.language)))
        #expect(rendered.says("Your subscription renews soon"))
        #expect(Set(rendered.identifiers) == ["inbox.title", "inbox.unread", "inbox.message"], "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size, controls: ["Re: counting twice", "Your subscription renews soon"],
            minimumControl: minimumControl, scrolls: true)
    }
}
