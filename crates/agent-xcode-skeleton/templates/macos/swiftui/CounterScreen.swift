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
{{#l10n}}
            Text(.count(model.count.value))
{{/l10n}}
{{^l10n}}
            Text(model.label)
{{/l10n}}
                .font(.largeTitle)
                .accessibilityIdentifier("counter.count")
            HStack(spacing: 12) {
{{#l10n}}
                Button(.removeOne, systemImage: "minus") { model.remove() }
                    .accessibilityIdentifier("counter.remove")
                Button(.addOne, systemImage: "plus") { model.add() }
                    .accessibilityIdentifier("counter.add")
{{/l10n}}
{{^l10n}}
                Button("Remove one", systemImage: "minus") { model.remove() }
                    .accessibilityIdentifier("counter.remove")
                Button("Add one", systemImage: "plus") { model.add() }
                    .accessibilityIdentifier("counter.add")
{{/l10n}}
            }
            .labelStyle(.titleAndIcon)
            .controlSize(.large)
        }
        .padding()
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

#Preview { CounterScreen(model: CounterModel({{model_args}})) }
