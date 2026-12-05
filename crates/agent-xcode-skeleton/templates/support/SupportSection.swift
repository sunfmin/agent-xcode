import SwiftUI
import {{Name}}Kit

/// The account's ways to support, which App Review asks an app to offer: the feedback form, the
/// inbox with how many messages are unread, and this edition's own way, `appWeChatService` when it
/// gives one (`agent-xcode help support`).
struct SupportSection: View {
    let account: Account
    /// The app's log, which the feedback form offers to attach; nil when the app keeps none.
    let log: (@Sendable () -> [String])?
    var weChatService = appWeChatService
    @Environment(Inbox.self) private var inbox: Inbox?
    /// The form the user is writing, made when they open it and kept while the sheet is up.
    @State private var feedback: FeedbackForm?
    @State private var showsFeedback = false
    @State private var showsInbox = false

    var body: some View {
        Button {
            feedback = FeedbackForm(log: log)
            showsFeedback = true
        } label: {
            Text(.supportContact).frame(maxWidth: .infinity, minHeight: 44)
        }
        .buttonStyle(.bordered)
        .accessibilityIdentifier("account.support")
        .sheet(isPresented: $showsFeedback) {
            if let feedback { FeedbackScreen(form: feedback, server: account.client) }
        }
        if let inbox {
            Button { showsInbox = true } label: {
                Text(.supportMessages(inbox.unread)).frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.bordered)
            .accessibilityIdentifier("account.inbox")
            .sheet(isPresented: $showsInbox) { InboxScreen(inbox: inbox) }
        }
        if let weChatService {
            Link(destination: weChatService) {
                Text(.supportWeChat).frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.bordered)
            .accessibilityIdentifier("account.wechatService")
        }
    }
}
