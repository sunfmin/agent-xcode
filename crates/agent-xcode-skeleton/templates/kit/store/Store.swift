import Foundation
import SwiftData

/// The models of the newest version, by the names the app uses.
public typealias SavedCount = Store.Current.SavedCount

/// Where the store is kept: in memory, for tests and previews, or in a file, for the app.
public enum StoreLocation: Sendable {
    case memory
    case file(URL)
}

/// {{Name}}'s store: SwiftData, versioned from its first release (`agent-xcode help shape`). Tests,
/// previews and the app open it through `open`, the one path, so a test runs the store the app
/// runs.
///
/// A stored model changes only as a new version, never in place:
///
/// 1. Copy the newest `StoreSchemaV<n>.swift` to `StoreSchemaV<n+1>.swift`, rename its enum, raise
///    its `versionIdentifier`, and change its models there. The old file stays as it shipped.
/// 2. Point `Current` at the new version.
/// 3. Append the new version to `StoreMigrationPlan.schemas`, and to its `stages` a stage from the
///    old version to the new: `.lightweight` when SwiftData infers the change (a property added
///    with a default, one removed), else `.custom` with the code that moves the data.
/// 4. Add a test that writes a store with the old version, `open(.file(url), at:
///    StoreSchemaV<n>.self)`, then opens it with `open(.file(url))` and finds what it wrote.
public enum Store {
    /// The newest version, the one the app reads and writes.
    public typealias Current = StoreSchemaV1

    /// The store at `location`, migrated to `Current`.
    public static func open(_ location: StoreLocation) throws -> ModelContainer {
        try container(location, schema: Schema(versionedSchema: Current.self), migrationPlan: StoreMigrationPlan.self)
    }

    /// The store at `location` as `version` wrote it, migrating nothing: how a test writes a store
    /// of a version before `Current`.
    static func open(_ location: StoreLocation, at version: any VersionedSchema.Type) throws -> ModelContainer {
        try container(location, schema: Schema(versionedSchema: version), migrationPlan: nil)
    }

    private static func container(
        _ location: StoreLocation, schema: Schema, migrationPlan: (any SchemaMigrationPlan.Type)?
    ) throws -> ModelContainer {
        let configuration =
            switch location {
            case .memory: ModelConfiguration(schema: schema, isStoredInMemoryOnly: true)
            case .file(let url): ModelConfiguration(schema: schema, url: url)
            }
        return try ModelContainer(for: schema, migrationPlan: migrationPlan, configurations: [configuration])
    }
}
