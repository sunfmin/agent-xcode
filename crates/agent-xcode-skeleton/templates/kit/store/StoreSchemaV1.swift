import Foundation
import SwiftData

/// The store's first version: its models as they were when it shipped, never changed once
/// released. A changed model is a new version, as `Store` says.
public enum StoreSchemaV1: VersionedSchema {
    public static var versionIdentifier: Schema.Version { Schema.Version(1, 0, 0) }

    public static var models: [any PersistentModel.Type] { [SavedCount.self] }

    /// A count the user kept, and when.
    @Model
    public final class SavedCount {
        public var value: Int
        public var savedAt: Date

        public init(_ count: Count, savedAt: Date) {
            value = count.value
            self.savedAt = savedAt
        }

        /// What it holds, as `Count`'s rule reads it: a stored value below zero reads as zero.
        public var count: Count { Count(value) ?? .zero }
    }
}
