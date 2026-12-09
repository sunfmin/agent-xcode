import SwiftUI
import {{Name}}Kit

/// The number, the code texted to it and the button that sends the code, counting down until
/// another may be asked and saying when the backend refused one for asking too often; then
/// `confirm`, which `action` does. Its identifiers are `<screen>.phone`, `<screen>.send`,
/// `<screen>.code` and `<screen>.confirm` (`agent-xcode help accounts`).
struct PhoneForm: View {
    @Bindable var phone: PhoneOTPProvider
    let screen: String
    let confirm: LocalizedStringResource
    let action: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            TextField(text: $phone.phone, prompt: Text(.phoneNumber)) { Text(.phoneNumber) }
                #if os(iOS)
                .textContentType(.telephoneNumber)
                .keyboardType(.phonePad)
                #endif
                .frame(minHeight: 44)
                .accessibilityIdentifier("\(screen).phone")
            // Each second, how long until another code may be asked, by the provider's clock, which
            // a render test stops.
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let left = phone.secondsLeft
                VStack(alignment: .leading, spacing: 12) {
                    Button { Task { await phone.sendCode() } } label: {
                        Text(left > 0 ? LocalizedStringResource.phoneResendIn(left) : .phoneSendCode)
                            .frame(maxWidth: .infinity, minHeight: 44)
                    }
                    .buttonStyle(.bordered)
                    .disabled(left > 0 || phone.phone.isEmpty)
                    .accessibilityIdentifier("\(screen).send")
                    if phone.tooSoon, left > 0 {
                        Text(.phoneTooSoon(left))
                            .foregroundStyle(.red)
                            .accessibilityIdentifier("\(screen).tooSoon")
                    }
                }
            }
            TextField(text: $phone.code, prompt: Text(.phoneCode)) { Text(.phoneCode) }
                #if os(iOS)
                .textContentType(.oneTimeCode)
                .keyboardType(.numberPad)
                #endif
                .frame(minHeight: 44)
                .accessibilityIdentifier("\(screen).code")
            Button(action: action) {
                Text(confirm).frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .disabled(phone.phone.isEmpty || phone.code.isEmpty)
            .accessibilityIdentifier("\(screen).confirm")
        }
    }
}
