/// A count of something, never below zero: its one initializer holds the rule, so nothing past it
/// checks again (`agent-xcode help shape`).
public struct Count: Equatable, Sendable {
    public let value: Int

    /// A count of `value`, or nil when `value` is negative.
    public init?(_ value: Int) {
        guard value >= 0 else { return nil }
        self.value = value
    }

    public static let zero = Count(0)!

    /// One more.
    public func adding() -> Count { Count(value + 1) ?? self }

    /// One fewer, or the same at zero.
    public func removing() -> Count { Count(value - 1) ?? self }
}
