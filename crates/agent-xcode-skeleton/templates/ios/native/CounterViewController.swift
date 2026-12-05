import {{Name}}Kit
import UIKit

/// The count, and a button for each intent: layout only, the model decides
/// (`agent-xcode help uikit-appkit`).
final class CounterViewController: UIViewController {
    private let model: CounterModel
{{#l10n}}
    /// The language its words are in: the user's, or a render test's.
    private let locale: Locale
{{/l10n}}
    private let count = UILabel()
    private let buttons = UIStackView()

{{#l10n}}
    init(model: CounterModel = CounterModel({{model_args}}), locale: Locale = .current) {
        self.locale = locale
{{/l10n}}
{{^l10n}}
    init(model: CounterModel = CounterModel({{model_args}})) {
{{/l10n}}
        self.model = model
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        count.font = .preferredFont(forTextStyle: .largeTitle)
        count.adjustsFontForContentSizeCategory = true
        count.textAlignment = .center
        count.numberOfLines = 0
        // Each element a script finds has an identifier, `<screen>.<element>`
        // (`agent-xcode help render`).
        count.accessibilityIdentifier = "counter.count"
{{#l10n}}
        buttons.addArrangedSubview(button(word(.removeOne), image: "minus", identifier: "counter.remove") { [model] in model.remove() })
        buttons.addArrangedSubview(button(word(.addOne), image: "plus", identifier: "counter.add") { [model] in model.add() })
{{/l10n}}
{{^l10n}}
        buttons.addArrangedSubview(button("Remove one", image: "minus", identifier: "counter.remove") { [model] in model.remove() })
        buttons.addArrangedSubview(button("Add one", image: "plus", identifier: "counter.add") { [model] in model.add() })
{{/l10n}}
        buttons.spacing = 16
        let stack = UIStackView(arrangedSubviews: [count, buttons])
        stack.axis = .vertical
        stack.alignment = .center
        stack.spacing = 24
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        let margins = view.layoutMarginsGuide
        NSLayoutConstraint.activate([
            stack.centerXAnchor.constraint(equalTo: margins.centerXAnchor),
            stack.centerYAnchor.constraint(equalTo: margins.centerYAnchor),
            stack.leadingAnchor.constraint(greaterThanOrEqualTo: margins.leadingAnchor),
            stack.trailingAnchor.constraint(lessThanOrEqualTo: margins.trailingAnchor),
        ])
        stackButtons()
        registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) { (self: Self, _) in
            self.stackButtons()
        }
        observe()
    }

    /// At an accessibility text size the buttons stack, so neither label breaks mid-word.
    private func stackButtons() {
        buttons.axis = traitCollection.preferredContentSizeCategory.isAccessibilityCategory ? .vertical : .horizontal
    }

    /// Shows the model's state, and again each time what it read changes.
    private func observe() {
        withObservationTracking {
{{#l10n}}
            count.text = word(.count(model.count.value))
{{/l10n}}
{{^l10n}}
            count.text = model.label
{{/l10n}}
        } onChange: { [weak self] in
            Task { @MainActor in self?.observe() }
        }
    }

{{#l10n}}
    /// The catalog's words for `key`, in this screen's language.
    private func word(_ key: LocalizedStringResource) -> String {
        var key = key
        key.locale = locale
        return String(localized: key)
    }

{{/l10n}}
    private func button(_ title: String, image: String, identifier: String, action: @escaping () -> Void) -> UIButton {
        var configuration = UIButton.Configuration.filled()
        configuration.title = title
        configuration.image = UIImage(systemName: image)
        configuration.imagePadding = 8
        configuration.buttonSize = .large
        let button = UIButton(configuration: configuration, primaryAction: UIAction { _ in action() })
        button.titleLabel?.adjustsFontForContentSizeCategory = true
        button.accessibilityLabel = title
        button.accessibilityIdentifier = identifier
        return button
    }
}
