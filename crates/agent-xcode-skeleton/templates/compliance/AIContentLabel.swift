import CoreGraphics
import Foundation
import SwiftUI
import {{Name}}Kit

/// The one "AI-generated" label: every piece of content the app's AI generated or synthesized
/// shows it where it is shown, and carries it when exported, as China's measures for labelling
/// AI-generated content ask (`agent-xcode help compliance`).
struct AIContentLabel: View {
    var body: some View {
        Label { Text(.aiGenerated) } icon: { Image(systemName: "sparkles") }
            .font(.caption.bold())
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            .background(.regularMaterial, in: .capsule)
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("ai.label")
    }

    /// The label as an image to draw into an exported picture, at `scale`.
    static func badge(scale: CGFloat, locale: Locale) -> CGImage? {
        let renderer = ImageRenderer(
            content: AIContentLabel().environment(\.locale, locale).environment(\.colorScheme, .light))
        renderer.scale = scale
        return renderer.cgImage
    }

    /// `image`, which the AI generated, as a PNG to share or save: the label in its corner and in
    /// its metadata, naming the app as its producer and `id` as its number.
    static func exported(_ image: CGImage, id: String, locale: Locale) -> Data? {
        let scale = max(1, CGFloat(min(image.width, image.height)) / 400)
        guard let badge = badge(scale: scale, locale: locale) else { return nil }
        return AIContentMark.png(image, badge: badge, producer: aiContentProducer, id: id)
    }
}

extension View {
    /// The view, content the AI generated, with the label in its top trailing corner.
    func aiGenerated() -> some View {
        overlay(alignment: .topTrailing) { AIContentLabel().padding(8) }
    }
}

/// A result the AI generated, as a card: its title and its text, labelled as AI-generated above them. The
/// app's AI results are shown in it, or in a view of their own carrying `.aiGenerated()`.
struct AIResultCard: View {
    let title: String
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            AIContentLabel()
            Text(title).font(.headline)
            Text(text)
        }
        .padding()
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.background.secondary, in: .rect(cornerRadius: 12))
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("ai.card")
    }
}

#Preview { AIContentLabel().padding() }
