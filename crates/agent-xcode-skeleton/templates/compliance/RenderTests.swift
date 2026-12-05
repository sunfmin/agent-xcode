import AgentXcodeRenderTesting
import CoreGraphics
import Foundation
import SwiftUI
import Testing
import {{Name}}Kit

#if os(iOS)
@testable import {{Name}}
#else
@testable import {{Name}}Mac
#endif

/// The compliance page and a result card the AI generated, across `agent-xcode help render`'s
/// matrix, the counter's rows, on each platform (`agent-xcode help compliance`).
@MainActor
@Suite(.serialized)
struct ComplianceRenderTests {
    /// The edition's page, or, for an edition that shows none, the page its declarations would make.
    let compliance = appCompliance ?? ComplianceInfo(edition: nil, appFiling: "-", models: [])

    @Test(arguments: Case.all)
    func theCompliancePageListsWhatTheDeclarationsHold(_ row: Case) async {
        let rendered = await render(
            "compliance-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { inRow(ComplianceScreen(compliance: compliance), row) })

        #expect(rendered.says(word(.complianceFiling(compliance.appFiling), in: row.language)))
        // Each name the declarations and the edition's configuration hold: change sdk-inventory.yaml
        // or data-inventory.yaml, run `agent-xcode telemetry`, and the page says the new ones.
        for name in compliance.models.map(\.name) + compliance.sdks.map(\.name) + compliance.collected.map(\.name) {
            #expect(rendered.says(name), "the page does not say \(name)")
        }
        for sdk in compliance.shared {
            #expect(rendered.says(sdk.developer), "the sharing list does not name \(sdk.developer)")
        }
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == [
                "compliance.title", "compliance.filing", "compliance.models", "compliance.sdks",
                "compliance.collected", "compliance.shared",
            ],
            "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: [], minimumControl: nil, scrolls: true)
    }

    @Test(arguments: Case.all)
    func aResultTheAIGeneratedIsLabelledAboveIt(_ row: Case) async {
        let (title, text) = ("Lunch", "About 650 kcal, mostly rice and chicken.")
        let rendered = await render(
            "ai-card-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { inRow(AIResultCard(title: title, text: text).padding(), row) })

        let label = word(.aiGenerated, in: row.language)
        #expect(rendered.says(label))
        #expect(rendered.identifiers.contains("ai.label"), "\(rendered.identified)")
        let (labelled, titled) = (rendered.frames(of: label).first, rendered.frames(of: title).first)
        #expect(labelled != nil && titled != nil && labelled!.maxY <= titled!.minY, "the label is not above the result")
        expectLaidOut(rendered, in: row.size, controls: [], minimumControl: nil, scrolls: false)
    }

    @Test func anExportedImageCarriesTheLabelInItsCornerAndItsMetadata() throws {
        let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        let context = try #require(
            CGContext(
                data: nil, width: 800, height: 600, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: 800, height: 600))
        let image = try #require(context.makeImage())

        let png = try #require(AIContentLabel.exported(image, id: "result-1", locale: Locale(identifier: "en")))

        let label = try #require(AIContentMark.label(of: png))
        #expect(label.contentProducer == aiContentProducer)
        #expect(label.produceID == "result-1")
    }
}

/// `screen` in the row's language and, on iOS, its text size.
@MainActor
private func inRow(_ screen: some View, _ row: Case) -> some View {
    #if os(iOS)
    screen.dynamicTypeSize(row.text).environment(\.locale, Locale(identifier: row.language))
    #else
    screen.environment(\.locale, Locale(identifier: row.language))
    #endif
}
