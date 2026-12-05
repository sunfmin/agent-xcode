import CoreGraphics
import Foundation
import ImageIO
import Testing
import {{Name}}Kit

/// The compliance page's lists, made from the declarations, and the labels of an exported image,
/// on the host (`agent-xcode help compliance`).
struct ComplianceTests {
    let declared = Declarations(
        sdks: [
            DeclaredSDK(
                name: "Maps", developer: "Maps Inc.", version: "1.0", purpose: "Shows the map.",
                collects: ["coarse_location"], privacyPolicy: "https://maps.example/privacy", editions: []),
            DeclaredSDK(
                name: "Chat", developer: "Chat Ltd.", version: "2.0", purpose: "Signs in.", collects: [],
                privacyPolicy: "https://chat.example/privacy", editions: ["cn"]),
        ],
        collected: [
            DeclaredData(name: "usage", description: "Events.", purposes: ["analytics"], retentionDays: 365)
        ])

    @Test func anEditionListsTheSDKsItLinksAndSharesWithThoseThatCollect() {
        let cn = ComplianceInfo(edition: "cn", appFiling: "A-1", models: [], declared: declared)
        let global = ComplianceInfo(edition: "global", appFiling: "A-2", models: [], declared: declared)
        let one = ComplianceInfo(edition: nil, appFiling: "A-3", models: [], declared: declared)

        #expect(cn.sdks.map(\.name) == ["Maps", "Chat"])
        #expect(global.sdks.map(\.name) == ["Maps"])
        #expect(one.sdks.map(\.name) == ["Maps"])
        #expect(cn.shared.map(\.name) == ["Maps"])
        #expect(cn.collected == declared.collected)
    }

    @Test func thePageListsWhatTheGeneratedDeclarationsHold() {
        let page = ComplianceInfo(edition: nil, appFiling: "A-1", models: [])

        #expect(page.collected == Declarations.app.collected)
        #expect(page.sdks == Declarations.app.sdks.filter(\.editions.isEmpty))
        #expect(page.collected.isEmpty == false, "data-inventory.yaml declares nothing collected")
    }

    @Test func anExportedImageCarriesTheBadgeInItsCornerAndTheLabelInItsMetadata() throws {
        let image = try solid(width: 200, height: 100, red: 0, blue: 1)
        let badge = try solid(width: 40, height: 20, red: 1, blue: 0)

        let png = try #require(AIContentMark.png(image, badge: badge, producer: "Example", id: "c-1"))

        let label = try #require(AIContentMark.label(of: png))
        #expect(label == AIContentMark.Label(label: "1", contentProducer: "Example", produceID: "c-1"))
        let pixels = try rgb(of: png)
        #expect(pixels(180, 85) == [255, 0, 0], "no badge in the bottom trailing corner")
        #expect(pixels(10, 10) == [0, 0, 255], "the image is not kept around the badge")
    }

    @Test func anImageWithoutTheLabelHasNone() throws {
        let image = try solid(width: 10, height: 10, red: 0, blue: 1)
        let data = NSMutableData()
        let destination = try #require(CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil))
        CGImageDestinationAddImage(destination, image, nil)
        #expect(CGImageDestinationFinalize(destination))

        #expect(AIContentMark.label(of: data as Data) == nil)
    }

    /// An image of one colour.
    private func solid(width: Int, height: Int, red: CGFloat, blue: CGFloat) throws -> CGImage {
        let context = try #require(bitmap(width: width, height: height))
        context.setFillColor(CGColor(srgbRed: red, green: 0, blue: blue, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        return try #require(context.makeImage())
    }

    /// The red, green and blue of the pixel at `x`, `y` from the top left of the PNG `data`.
    private func rgb(of data: Data) throws -> (Int, Int) -> [UInt8] {
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        let context = try #require(bitmap(width: image.width, height: image.height))
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        let (width, row) = (image.width, context.bytesPerRow)
        let start = try #require(context.data).assumingMemoryBound(to: UInt8.self)
        let bytes = Array(UnsafeBufferPointer(start: start, count: row * image.height))
        return { x, y in
            let at = y * row + min(x, width - 1) * 4
            return [bytes[at], bytes[at + 1], bytes[at + 2]]
        }
    }

    private func bitmap(width: Int, height: Int) -> CGContext? {
        CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    }
}
