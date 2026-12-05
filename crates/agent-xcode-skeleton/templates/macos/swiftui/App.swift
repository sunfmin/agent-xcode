import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}MacApp: App {
    @State private var model = CounterModel({{model_args}})

    var body: some Scene {
        WindowGroup {
            CounterScreen(model: model)
                .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
        }
        .defaultSize(width: 480, height: 320)
        .commands {
{{#l10n}}
            CommandMenu(Text(.countMenu)) {
                Button(.addOne) { model.add() }.keyboardShortcut("=")
                Button(.removeOne) { model.remove() }.keyboardShortcut("-")
            }
{{/l10n}}
{{^l10n}}
            CommandMenu("Count") {
                Button("Add One") { model.add() }.keyboardShortcut("=")
                Button("Remove One") { model.remove() }.keyboardShortcut("-")
            }
{{/l10n}}
        }
    }
}
