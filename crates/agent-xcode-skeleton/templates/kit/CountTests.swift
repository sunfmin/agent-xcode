import Testing

@testable import {{Name}}Kit

@Test func aCountIsNeverNegative() {
    #expect(Count(-1) == nil)
    #expect(Count.zero.removing() == .zero)
}

@Test func aCountGoesUpAndDownByOne() throws {
    let two = try #require(Count(2))
    #expect(two.adding().value == 3)
    #expect(two.removing().value == 1)
}

@MainActor
@Test func theModelSaysTheCountItKeeps() {
    let model = CounterModel({{kit_model_args}})
    model.add()
    model.add()
    model.remove()
{{#l10n}}
    #expect(model.count.value == 1)
{{/l10n}}
{{^l10n}}
    #expect(model.label == "Count: 1")
{{/l10n}}
}
