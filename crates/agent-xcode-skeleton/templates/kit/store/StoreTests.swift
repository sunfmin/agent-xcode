import Foundation
import SwiftData
import Testing

@testable import {{Name}}Kit

@Test func aCountSavedInAStoreInMemoryReadsBack() throws {
    let container = try Store.open(.memory)
    let context = ModelContext(container)
    context.insert(SavedCount(try #require(Count(3)), savedAt: .distantPast))
    try context.save()
    let saved = try ModelContext(container).fetch(FetchDescriptor<SavedCount>())
    #expect(saved.map { $0.count } == [Count(3)])
}

/// The round trip: what one open wrote to a file, the next open of that file reads. Each new
/// version adds a test like it that writes with the version before (`Store`).
@Test func aStoreWrittenToAFileReadsBackWhenOpenedAgain() throws {
    let directory = FileManager.default.temporaryDirectory.appending(path: "store-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let url = directory.appending(path: "{{Name}}.store")
    do {
        let context = ModelContext(try Store.open(.file(url), at: StoreSchemaV1.self))
        context.insert(StoreSchemaV1.SavedCount(try #require(Count(2)), savedAt: .distantPast))
        try context.save()
    }
    let saved = try ModelContext(Store.open(.file(url))).fetch(FetchDescriptor<SavedCount>())
    #expect(saved.map { $0.count } == [Count(2)])
    #expect(saved.map { $0.savedAt } == [.distantPast])
}
