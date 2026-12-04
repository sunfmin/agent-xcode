import SwiftUI
import {{Name}}Kit

/// The count, and a button for each intent: layout only, the model decides
/// (`agent-xcode help shape`).
struct CounterScreen: View {
    /// The smallest content the window takes, which the render tests draw too.
    nonisolated static let minimumSize = CGSize(width: 320, height: 200)

    @Bindable var model: CounterModel

    var body: some View {
        VStack(spacing: 20) {
            // Each element a script finds has an identifier, `<screen>.<element>`
            // (`agent-xcode help render`).
            Text(model.label)
                .font(.largeTitle)
                .accessibilityIdentifier("counter.count")
            HStack(spacing: 12) {
                Button("Remove one", systemImage: "minus") { model.remove() }
                    .accessibilityIdentifier("counter.remove")
                Button("Add one", systemImage: "plus") { model.add() }
                    .accessibilityIdentifier("counter.add")
            }
            .labelStyle(.titleAndIcon)
            .controlSize(.large)
        }
        .padding()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

#Preview { CounterScreen(model: CounterModel()) }
