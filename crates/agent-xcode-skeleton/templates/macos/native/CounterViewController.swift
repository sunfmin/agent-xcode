import AppKit
import {{Name}}Kit

/// The count, and a button for each intent: layout only, the model decides
/// (`agent-xcode help uikit-appkit`).
final class CounterViewController: NSViewController {
    /// The smallest content the window takes, which the render tests draw too.
    nonisolated static let minimumSize = CGSize(width: 320, height: 200)

    private let model: CounterModel
{{#l10n}}
    /// The language its words are in: the user's, or a render test's.
    private let locale: Locale
{{/l10n}}
    private let count = NSTextField(labelWithString: "")

{{#l10n}}
    init(model: CounterModel, locale: Locale = .current) {
        self.locale = locale
{{/l10n}}
{{^l10n}}
    init(model: CounterModel) {
{{/l10n}}
        self.model = model
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a nib") }

    override func loadView() {
        view = NSView(frame: CGRect(origin: .zero, size: Self.minimumSize))
        count.font = .preferredFont(forTextStyle: .largeTitle)
        count.alignment = .center
        // Each element a script finds has an identifier, `<screen>.<element>`
        // (`agent-xcode help render`).
        count.setAccessibilityIdentifier("counter.count")
        let buttons = NSStackView(views: [
{{#l10n}}
            button(word(.removeOne), image: "minus", identifier: "counter.remove", action: #selector(remove(_:))),
            button(word(.addOne), image: "plus", identifier: "counter.add", action: #selector(add(_:))),
{{/l10n}}
{{^l10n}}
            button("Remove one", image: "minus", identifier: "counter.remove", action: #selector(remove(_:))),
            button("Add one", image: "plus", identifier: "counter.add", action: #selector(add(_:))),
{{/l10n}}
        ])
        buttons.spacing = 12
        let stack = NSStackView(views: [count, buttons])
        stack.orientation = .vertical
        stack.spacing = 20
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            stack.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            stack.leadingAnchor.constraint(greaterThanOrEqualTo: view.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(lessThanOrEqualTo: view.trailingAnchor, constant: -20),
        ])
        observe()
    }

    /// Shows the model's state, and again each time what it read changes.
    private func observe() {
        withObservationTracking {
{{#l10n}}
            count.stringValue = word(.count(model.count.value))
{{/l10n}}
{{^l10n}}
            count.stringValue = model.label
{{/l10n}}
        } onChange: { [weak self] in
            Task { @MainActor in self?.observe() }
        }
    }

    @objc private func add(_ sender: Any?) { model.add() }
    @objc private func remove(_ sender: Any?) { model.remove() }
{{#l10n}}

    /// The catalog's words for `key`, in this screen's language.
    private func word(_ key: LocalizedStringResource) -> String {
        var key = key
        key.locale = locale
        return String(localized: key)
    }
{{/l10n}}

    private func button(_ title: String, image: String, identifier: String, action: Selector) -> NSButton {
        let button = NSButton(title: title, target: self, action: action)
        button.image = NSImage(systemSymbolName: image, accessibilityDescription: nil)
        button.imagePosition = .imageLeading
        button.controlSize = .large
        button.setAccessibilityLabel(title)
        button.setAccessibilityIdentifier(identifier)
        return button
    }
}
