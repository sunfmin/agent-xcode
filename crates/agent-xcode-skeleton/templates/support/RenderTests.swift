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

/// A support backend on no network: it holds `messages` and marks one read when asked.
final class SupportBackend: SupportServer {
    private let state = Mutex<[SupportMessage]>([])

    init(messages: [SupportMessage] = []) {
        state.withLock { $0 = messages }
    }

    func submit(_ feedback: Feedback) async throws -> Int64 { 1 }

    func inbox() async throws -> [SupportMessage] { state.withLock { $0 } }

    func markRead(_ id: Int64) async throws {
        state.withLock {
            for index in $0.indices where $0[index].id == id { $0[index].read = true }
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
        form.screenshots = [Data([0x89, 0x50, 0x4e, 0x47]), Data([0xff, 0xd8, 0xff, 0xe0])]
        let (screenshot, log) = (
            word(.feedbackAttachScreenshot, in: row.language), word(.feedbackAttachLog(2), in: row.language)
        )
        let rendered = await render(
            "feedback-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate(screenshot)
                screen.activate(log)
                await screen.settle(Settle { _ in form.attachesLog && !form.attachesScreenshots })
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
            SupportMessage(
                id: 1, kind: "system", text: "Your subscription renews soon.", at: 1_795_000_000_000, read: true),
            SupportMessage(
                id: 2, kind: "reply", ticket: 1, text: "Fixed in the next version.", at: 1_796_000_000_000,
                read: false),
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
        #expect(rendered.says("Your subscription renews soon."))
        #expect(Set(rendered.identifiers) == ["inbox.title", "inbox.unread", "inbox.message"], "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: [], minimumControl: minimumControl, scrolls: true)
    }
}
