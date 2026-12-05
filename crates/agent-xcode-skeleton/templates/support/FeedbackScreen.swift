import PhotosUI
import SwiftUI
import {{Name}}Kit

/// The feedback form: the user's words, a screenshot they pick, and the app's log, each attachment
/// sent only while its box is ticked, and the box saying what it attaches (`agent-xcode help
/// support`).
struct FeedbackScreen: View {
    @Bindable var form: FeedbackForm
    let server: any SupportServer
    @State private var picked: PhotosPickerItem?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        AuthPage {
            Text(.feedbackTitle)
                .font(.largeTitle.bold())
                .accessibilityIdentifier("feedback.title")
            switch form.phase {
            case .sent:
                Text(.feedbackSent)
                    .accessibilityIdentifier("feedback.sent")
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
                PhotosPicker(selection: $picked, matching: .images) {
                    Text(.feedbackChooseScreenshot).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.bordered)
                .accessibilityIdentifier("feedback.chooseScreenshot")
                .onChange(of: picked) { _, item in
                    Task { form.screenshot = try? await item?.loadTransferable(type: Data.self) }
                }
                if form.screenshot != nil {
                    Toggle(isOn: $form.attachesScreenshot) { Text(.feedbackAttachScreenshot) }
                        .frame(minHeight: 44)
                        .accessibilityIdentifier("feedback.attachScreenshot")
                }
                if let log = form.log {
                    Toggle(isOn: $form.attachesLog) { Text(.feedbackAttachLog(log().count)) }
                        .frame(minHeight: 44)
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

#Preview {
    FeedbackScreen(
        form: FeedbackForm(log: { ["launched"] }),
        server: Account(backend: appBackend, store: MemoryTokenStore()).client)
}
