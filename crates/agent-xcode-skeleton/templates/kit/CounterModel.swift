import Observation

/// The counter screen's state and its intents: each platform's screen shows `count` and calls
/// `add()` and `remove()`, deciding nothing itself (`agent-xcode help shape`).
@MainActor
@Observable
public final class CounterModel {
    public private(set) var count: Count
{{#editions}}

    /// The edition this app is, which its entry passes in: what differs between editions is
    /// decided by this value, never by `#if` (`agent-xcode help platforms`).
    public let edition: Edition

    public init(edition: Edition, count: Count = .zero) {
        self.edition = edition
        self.count = count
    }
{{/editions}}
{{^editions}}

    public init(count: Count = .zero) {
        self.count = count
    }
{{/editions}}

    public func add() { count = count.adding() }

    public func remove() { count = count.removing() }
{{^l10n}}

    /// What the screen says the count is.
    public var label: String { "Count: \(count.value)" }
{{/l10n}}
}
