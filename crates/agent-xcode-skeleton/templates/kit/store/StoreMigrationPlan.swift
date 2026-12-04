import SwiftData

/// How a store of each older version becomes the newest: every version, oldest first, and a stage
/// from each to the next. One version so far, so no stage yet.
public enum StoreMigrationPlan: SchemaMigrationPlan {
    public static var schemas: [any VersionedSchema.Type] { [StoreSchemaV1.self] }

    public static var stages: [MigrationStage] { [] }
}
