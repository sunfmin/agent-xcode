import SwiftUI
import {{Name}}Kit

@main
struct {{Name}}MacApp: App {
    @State private var model = CounterModel()

    var body: some Scene {
        WindowGroup {
            CounterScreen(model: model)
                .frame(minWidth: CounterScreen.minimumSize.width, minHeight: CounterScreen.minimumSize.height)
        }
        .defaultSize(width: 480, height: 320)
        .commands {
            CommandMenu("Count") {
                Button("Add One") { model.add() }.keyboardShortcut("=")
                Button("Remove One") { model.remove() }.keyboardShortcut("-")
            }
        }
    }
}
