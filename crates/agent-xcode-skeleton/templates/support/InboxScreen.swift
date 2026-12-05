import SwiftUI
import {{Name}}Kit

/// The user's inbox: the operators' replies and the system's messages, newest first, each unread
/// one marked until the user opens it, which the backend then records (`agent-xcode help support`).
struct InboxScreen: View {
    let inbox: Inbox

    var body: some View {
        AuthPage {
            Text(.inboxTitle)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("inbox.title")
            if inbox.messages.isEmpty {
                Text(.inboxEmpty)
                    .foregroundStyle(.secondary)
                    .accessibilityIdentifier("inbox.empty")
            }
            ForEach(inbox.messages) { message in
                HStack(alignment: .firstTextBaseline) {
                    if !message.read {
                        Text(.inboxUnread)
                            .font(.caption.bold())
                            .foregroundStyle(.tint)
                            .accessibilityIdentifier("inbox.unread")
                    }
                    // Opened, it is read: the backend records it.
                    Button { Task { await inbox.read(message) } } label: { row(message) }
                        .buttonStyle(.plain)
                        .accessibilityLabel(Text(message.title))
                        .accessibilityValue(Text(message.body))
                        .accessibilityIdentifier("inbox.message")
                }
            }
        }
        .refreshable { await inbox.refresh() }
    }

    /// A message: its title, when it was sent, and its words.
    private func row(_ message: SupportMessage) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(message.title).font(.headline)
            Text(Date(timeIntervalSince1970: Double(message.sent) / 1000), format: .dateTime.day().month().year())
                .font(.caption)
                .foregroundStyle(.secondary)
            Text(message.body)
        }
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        .contentShape(.rect)
    }
}

#Preview { InboxScreen(inbox: Inbox()) }
