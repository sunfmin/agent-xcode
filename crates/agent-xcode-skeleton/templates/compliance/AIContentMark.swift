import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// The labels an image the AI generated carries when it leaves the app, as China's measures for
/// labelling AI-generated content ask (ãäººå·¥æºè½çæåæåå®¹æ è¯åæ³ã, in force from 2025-09-01):
/// the explicit one, the app's `AIContentLabel` drawn in its corner, and the implicit one, in its
/// metadata (`agent-xcode help compliance`).
public enum AIContentMark {
    /// IPTC's digital source type of media a trained model made.
    public static let digitalSourceType =
        "http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"

    /// The XMP namespace and prefix of the implicit label's `AIGC` field, as transcribed from
    /// TC260's practice guide for file metadata: check them, and `Label`'s value, against GB
    /// 45438-2025's annex E before the app ships.
    static let aigcNamespace = "http://www.tc260.org.cn/ns/AIGC/1.0/"
    static let aigcPrefix = "TC260"
    static let iptcNamespace = "http://iptc.org/std/Iptc4xmpExt/2008-02-29/"
    static let iptcPrefix = "Iptc4xmpExt"

    private static var sortedEncoder: JSONEncoder {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        return encoder
    }

    /// The implicit label read back from an exported image.
    public struct Label: Equatable, Sendable, Codable {
        /// `1`: the content is AI-generated.
        public var label: String
        /// Who generated it: the service provider’s name or code.
        public var contentProducer: String
        /// Its own number, unique to this content.
        public var produceID: String

        enum CodingKeys: String, CodingKey {
            case label = "Label"
            case contentProducer = "ContentProducer"
            case produceID = "ProduceID"
        }

        public init(label: String, contentProducer: String, produceID: String) {
            self.label = label
            self.contentProducer = contentProducer
            self.produceID = produceID
        }
    }

    /// `image` as a PNG, `badge` drawn in its bottom trailing corner and both labels in its
    /// metadata, `producer` named as who made it and `id` as its number; nil when it cannot be
    /// encoded.
    public static func png(_ image: CGImage, badge: CGImage, producer: String, id: String) -> Data? {
        guard
            let space = CGColorSpace(name: CGColorSpace.sRGB),
            let context = CGContext(
                data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: 0, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        // Core Graphics counts from the bottom: the badge sits a margin from the bottom trailing
        // corner, scaled down when the image is narrower than it.
        let margin = max(4, min(image.width, image.height) / 50)
        let scale = min(1, Double(image.width - 2 * margin) / Double(max(badge.width, 1)))
        let size = CGSize(width: Double(badge.width) * scale, height: Double(badge.height) * scale)
        context.draw(
            badge,
            in: CGRect(
                x: Double(image.width - margin) - size.width, y: Double(margin), width: size.width,
                height: size.height))
        guard let composed = context.makeImage() else { return nil }

        let metadata = CGImageMetadataCreateMutable()
        let label = Label(label: "1", contentProducer: producer, produceID: id)
        guard
            CGImageMetadataRegisterNamespaceForPrefix(
                metadata, iptcNamespace as CFString, iptcPrefix as CFString, nil),
            CGImageMetadataRegisterNamespaceForPrefix(
                metadata, aigcNamespace as CFString, aigcPrefix as CFString, nil),
            let encoded = try? sortedEncoder.encode(label),
            let json = String(data: encoded, encoding: .utf8),
            CGImageMetadataSetValueWithPath(
                metadata, nil, "\(iptcPrefix):DigitalSourceType" as CFString,
                digitalSourceType as CFString),
            CGImageMetadataSetValueWithPath(
                metadata, nil, "\(aigcPrefix):AIGC" as CFString, json as CFString)
        else { return nil }

        let data = NSMutableData()
        guard
            let destination = CGImageDestinationCreateWithData(
                data, UTType.png.identifier as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImageAndMetadata(destination, composed, metadata, nil)
        return CGImageDestinationFinalize(destination) ? data as Data : nil
    }

    /// The implicit label of the image `data`, and whether it says IPTC's digital source type of AI
    /// media: nil for an image without one.
    public static func label(of data: Data) -> Label? {
        guard
            let source = CGImageSourceCreateWithData(data as CFData, nil),
            let metadata = CGImageSourceCopyMetadataAtIndex(source, 0, nil),
            let type = CGImageMetadataCopyStringValueWithPath(
                metadata, nil, "\(iptcPrefix):DigitalSourceType" as CFString) as String?,
            type == digitalSourceType,
            let json = CGImageMetadataCopyStringValueWithPath(
                metadata, nil, "\(aigcPrefix):AIGC" as CFString) as String?
        else { return nil }
        return try? JSONDecoder().decode(Label.self, from: Data(json.utf8))
    }
}
