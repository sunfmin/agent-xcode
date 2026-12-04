import {{Name}}Kit
import UIKit

/// The count, and a button for each intent: layout only, the model decides
/// (`agent-xcode help uikit-appkit`).
final class CounterViewController: UIViewController {
    private let model: CounterModel
    private let count = UILabel()
    private let buttons = UIStackView()

    init(model: CounterModel = CounterModel()) {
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
        buttons.addArrangedSubview(button("Remove one", image: "minus", identifier: "counter.remove") { [model] in model.remove() })
        buttons.addArrangedSubview(button("Add one", image: "plus", identifier: "counter.add") { [model] in model.add() })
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
            count.text = model.label
        } onChange: { [weak self] in
            Task { @MainActor in self?.observe() }
        }
    }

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
