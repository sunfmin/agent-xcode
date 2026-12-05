import AppKit
import {{Name}}Kit

/// The app's entry: one window showing the counter, and a menu for each command, with its
/// shortcut (`agent-xcode help uikit-appkit`).
@main
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private let model = CounterModel({{model_args}})
    private var window: NSWindowController?

    static func main() {
        let application = NSApplication.shared
        let delegate = AppDelegate()
        application.delegate = delegate
        withExtendedLifetime(delegate) { application.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.mainMenu = menu()
        let window = NSWindow(contentViewController: CounterViewController(model: model))
{{#l10n}}
        window.title = String(localized: .appName)
{{/l10n}}
{{^l10n}}
        window.title = "{{Name}}"
{{/l10n}}
        window.contentMinSize = CounterViewController.minimumSize
        window.setContentSize(NSSize(width: 480, height: 320))
        window.setFrameAutosaveName("Counter")
        let controller = NSWindowController(window: window)
        controller.showWindow(nil)
        self.window = controller
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    @objc private func add(_ sender: Any?) { model.add() }
    @objc private func remove(_ sender: Any?) { model.remove() }

    private func menu() -> NSMenu {
        let app = NSMenu()
{{#l10n}}
        let quit = String(localized: .quit(String(localized: .appName)))
        app.addItem(withTitle: quit, action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let count = NSMenu(title: String(localized: .countMenu))
        count.addItem(withTitle: String(localized: .addOne), action: #selector(add(_:)), keyEquivalent: "=").target = self
        count.addItem(withTitle: String(localized: .removeOne), action: #selector(remove(_:)), keyEquivalent: "-").target = self
{{/l10n}}
{{^l10n}}
        app.addItem(withTitle: "Quit {{Name}}", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let count = NSMenu(title: "Count")
        count.addItem(withTitle: "Add One", action: #selector(add(_:)), keyEquivalent: "=").target = self
        count.addItem(withTitle: "Remove One", action: #selector(remove(_:)), keyEquivalent: "-").target = self
{{/l10n}}
        let bar = NSMenu()
        for submenu in [app, count] {
            let item = NSMenuItem(title: submenu.title, action: nil, keyEquivalent: "")
            item.submenu = submenu
            bar.addItem(item)
        }
        return bar
    }
}
