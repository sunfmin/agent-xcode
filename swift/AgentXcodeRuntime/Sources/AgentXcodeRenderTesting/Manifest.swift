import Foundation
import SwiftUI
import Testing

/// What a picture shows, as lightbox groups it: the screen, that screen's state, and the
/// dimensions it was rendered in that only the test knows (an edition). The harness adds those it
/// knows itself: the size, the appearance, and the text size and language it was given.
public struct Shows: Sendable, Equatable {
    public var screen: String
    public var state: String
    public var variants: [String: String]

    public init(screen: String, state: String, variants: [String: String] = [:]) {
        self.screen = screen
        self.state = state
        self.variants = variants
    }
}

/// lightbox's manifest, `lightbox.json` in the pictures' directory: each picture by its path from
/// there, with its screen, state and variants. Its shape is lightbox's (`lightbox add --help`).
struct Manifest: Codable, Equatable {
    struct Entry: Codable, Equatable {
        let screen: String
        let state: String
        let variants: [String: String]
    }

    static let kind = "lightbox.manifest"
    static let version = 1
    static let file = "lightbox.json"

    var kind = Manifest.kind
    var version = Manifest.version
    var images: [String: Entry] = [:]
}

/// The variants the harness knows of a picture, by lightbox's dimension names.
func knownVariants(size: CGSize, style: Appearance, text: DynamicTypeSize? = nil, language: String? = nil)
    -> [String: String]
{
    var variants = [
        "size": "\(Int(size.width.rounded()))x\(Int(size.height.rounded()))",
        "appearance": style == .dark ? "dark" : "light",
    ]
    variants["text"] = text.map(textName)
    variants["language"] = language
    return variants
}

/// A text size by the short name a picture's name has used for it: `l` the default, `ax3` the third
/// accessibility size.
func textName(_ size: DynamicTypeSize) -> String {
    switch size {
    case .xSmall: "xs"
    case .small: "s"
    case .medium: "m"
    case .large: "l"
    case .xLarge: "xl"
    case .xxLarge: "xxl"
    case .xxxLarge: "xxxl"
    case .accessibility1: "ax1"
    case .accessibility2: "ax2"
    case .accessibility3: "ax3"
    case .accessibility4: "ax4"
    case .accessibility5: "ax5"
    @unknown default: "\(size)"
    }
}

/// Puts `<name>.png`'s entry in the manifest of `directory`, or takes it out when the test names
/// no screen: the manifest names only what a test says it shows.
@MainActor
func recordInManifest(
    _ name: String, shows: Shows?, known: [String: String], identifiers: [String], into directory: URL,
    sourceLocation: SourceLocation
) {
    let url = directory.appending(path: Manifest.file)
    var manifest = Manifest()
    if let data = try? Data(contentsOf: url) {
        guard let read = try? JSONDecoder().decode(Manifest.self, from: data),
            read.kind == Manifest.kind, read.version == Manifest.version
        else {
            Issue.record(
                "\(url.path) is not lightbox's manifest, version \(Manifest.version): \(name).png is left out of it",
                sourceLocation: sourceLocation)
            return
        }
        manifest = read
    }
    let image = "\(name).png"
    let before = manifest
    if let shows {
        guard let entry = entry(of: name, shows, known: known, identifiers: identifiers, sourceLocation: sourceLocation)
        else { return }
        manifest.images[image] = entry
    } else {
        manifest.images[image] = nil
    }
    guard manifest != before else { return }
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
    write(Manifest.file, into: directory, sourceLocation: sourceLocation) { try? encoder.encode(manifest) }
}

/// The entry of a picture, or nil, failing the test, when lightbox would refuse it or it names a
/// screen none of its identifiers does.
@MainActor
private func entry(
    of name: String, _ shows: Shows, known: [String: String], identifiers: [String], sourceLocation: SourceLocation
) -> Manifest.Entry? {
    var wrong: [String] = []
    if shows.screen.isEmpty { wrong.append("its screen is empty") }
    if shows.state.isEmpty { wrong.append("its state is empty") }
    for (dimension, value) in shows.variants.sorted(by: { $0.key < $1.key }) {
        if dimension.isEmpty || value.isEmpty { wrong.append("its variant 「\(dimension)」: 「\(value)」 is empty") }
        if known[dimension] != nil {
            wrong.append("its variant 「\(dimension)」 is the harness's to name, from what render was given")
        }
    }
    let scoped = identifiers.filter { $0.contains(".") }
    if !shows.screen.isEmpty, !scoped.isEmpty, !scoped.contains(where: { $0.hasPrefix("\(shows.screen).") }) {
        wrong.append(
            "it shows screen 「\(shows.screen)」, but none of its identifiers is \(shows.screen).<element>: \(scoped.joined(separator: " | "))"
        )
    }
    guard wrong.isEmpty else {
        Issue.record(
            "\(name).png is left out of lightbox's manifest: \(wrong.joined(separator: "; "))",
            sourceLocation: sourceLocation)
        return nil
    }
    return Manifest.Entry(
        screen: shows.screen, state: shows.state, variants: shows.variants.merging(known) { test, _ in test })
}
