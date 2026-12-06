import PhotosUI
import SwiftUI
import {{Name}}Kit

/// The feedback form: the user's words, the screenshots they pick, and the app's log, each
/// attachment sent only while its box is ticked, and the box saying what it attaches
/// (`agent-xcode help support`).
struct FeedbackScreen: View {
    @Bindable var form: FeedbackForm
    let server: any SupportServer
    @State private var picked: [PhotosPickerItem] = []
    @Environment(\.dismiss) private var dismiss
{{#push}}
    /// The notifications: the feedback sent, the user is asked to let its answer through, the context
    /// the system's prompt waits for (`agent-xcode help push`).
    @Environment(PushNotifications.self) private var push: PushNotifications?
{{/push}}

    var body: some View {
        AuthPage {
            Text(.feedbackTitle)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("feedback.title")
            switch form.phase {
            case .sent:
                Text(.feedbackSent)
                    .accessibilityIdentifier("feedback.sent")
{{#push}}
                    .task { await push?.ask() }
{{/push}}
                Button { dismiss() } label: {
                    Text(.done).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("feedback.done")
            case .editing, .sending, .failed:
                TextField(text: $form.text, prompt: Text(.feedbackMessage), axis: .vertical) { Text(.feedbackMessage) }
                    .lineLimit(4...10)
                    .textFieldStyle(.roundedBorder)
                    .accessibilityIdentifier("feedback.message")
                PhotosPicker(
                    selection: $picked, maxSelectionCount: FeedbackForm.screenshotsAtMost, matching: .images
                ) {
                    Text(.feedbackChooseScreenshot).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.bordered)
                .accessibilityIdentifier("feedback.chooseScreenshot")
                .onChange(of: picked) { _, items in
                    Task {
                        var screenshots: [Data] = []
                        for item in items {
                            if let data = try? await item.loadTransferable(type: Data.self) { screenshots.append(data) }
                        }
                        form.screenshots = screenshots
                    }
                }
                if !form.screenshots.isEmpty {
                    AttachmentBox(isOn: $form.attachesScreenshots, words: Text(.feedbackAttachScreenshot))
                        .accessibilityIdentifier("feedback.attachScreenshot")
                }
                if let log = form.log {
                    AttachmentBox(isOn: $form.attachesLog, words: Text(.feedbackAttachLog(log().count)))
                        .accessibilityIdentifier("feedback.attachLog")
                }
                if form.phase == .failed {
                    Text(.feedbackFailed)
                        .foregroundStyle(.red)
                        .accessibilityIdentifier("feedback.failed")
                }
                Button { Task { await form.send(to: server) } } label: {
                    Text(.feedbackSend).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.borderedProminent)
                .disabled(!form.canSend)
                .accessibilityIdentifier("feedback.send")
            }
        }
    }
}

/// A box the user ticks to attach something, its words saying what: one element, selected while
/// ticked.
struct AttachmentBox: View {
    @Binding var isOn: Bool
    let words: Text

    var body: some View {
        Button { isOn.toggle() } label: {
            Label {
                words.multilineTextAlignment(.leading)
            } icon: {
                Image(systemName: isOn ? "checkmark.square.fill" : "square")
            }
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        }
        .buttonStyle(.borderless)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

#Preview {
    FeedbackScreen(
        form: FeedbackForm(log: { ["launched"] }),
        server: Account(backend: appBackend, store: MemoryTokenStore()).client)
}
