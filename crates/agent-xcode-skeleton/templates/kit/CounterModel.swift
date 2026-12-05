import Observation

/// The counter screen's state and its intents: each platform's screen shows `count` and calls
/// `add()` and `remove()`, deciding nothing itself (`agent-xcode help shape`).
@MainActor
@Observable
public final class CounterModel {
    public private(set) var count: Count

    public init(count: Count = .zero) {
        self.count = count
    }

    public func add() { count = count.adding() }

    public func remove() { count = count.removing() }
{{^l10n}}

    /// What the screen says the count is.
    public var label: String { "Count: \(count.value)" }
{{/l10n}}
}
