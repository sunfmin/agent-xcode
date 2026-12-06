import Foundation
import Synchronization
import SwiftUI
import Testing

@testable import AgentXcodeRenderTesting

/// lightbox's manifest, `lightbox.json` beside the pictures: what each shows, by screen and state,
/// and the variants it was rendered in, those the harness knows filled in by it.
@MainActor
@Suite(.serialized)
struct ManifestTests {
    /// A directory of this test's own, empty: the manifest holds only what the test rendered.
    func directory(_ test: String) throws -> URL {
        let url = pictures.appending(path: "manifest-\(test)", directoryHint: .isDirectory)
        try? FileManager.default.removeItem(at: url)
        return url
    }

    func manifest(in directory: URL) throws -> Manifest {
        try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: directory.appending(path: "lightbox.json")))
    }

    /// One screen state at two sizes and two appearances: one screen, one state, four variants.
    @Test func oneStateAtTwoSizesAndTwoAppearancesIsFourVariantsOfIt() async throws {
        let directory = try directory("matrix")
        for size in [CGSize(width: 375, height: 667), CGSize(width: 440, height: 956)] {
            for style in [Appearance.light, .dark] {
                let name = "counter-zero-\(Int(size.width))-\(style)"
                _ = await render(
                    name, size: size, style: style, into: directory,
                    shows: Shows(screen: "counter", state: "zero", variants: ["edition": "global"]), of: { Counter() })
            }
        }

        let written = try manifest(in: directory)
        #expect(written.kind == "lightbox.manifest" && written.version == 1)
        #expect(
            written.images["counter-zero-375-light.png"]
                == Manifest.Entry(
                    screen: "counter", state: "zero",
                    variants: ["size": "375x667", "appearance": "light", "edition": "global"]))
        #expect(written.images.count == 4, "\(written.images.keys.sorted())")
        #expect(Set(written.images.values.map(\.screen)) == ["counter"])
        #expect(Set(written.images.values.map(\.state)) == ["zero"])
        #expect(Set(written.images.values.map(\.variants)).count == 4)
    }

    /// The text size and language render is given, it sets on the subject and names in the manifest.
    @Test func theTextSizeAndLanguageRenderIsGivenAreSetAndNamed() async throws {
        let directory = try directory("text-language")
        let rendered = await render(
            "counter-zero-ax3-de", size: CGSize(width: 375, height: 667), text: .accessibility3, language: "de",
            into: directory, shows: Shows(screen: "counter", state: "zero"),
            of: { Given() })

        #expect(rendered.says("accessibility3 de"), "\(rendered.words)")
        let variants = try #require(try manifest(in: directory).images["counter-zero-ax3-de.png"]).variants
        #expect(variants == ["size": "375x667", "appearance": "light", "text": "ax3", "language": "de"])
    }

    /// A test that names no screen still renders, and its picture is not in the manifest; one that
    /// named it before is taken out, so a renamed or reverted test leaves nothing stale.
    @Test func aPictureOfNoScreenIsLeftOutOfTheManifest() async throws {
        let directory = try directory("unnamed")
        let size = CGSize(width: 320, height: 240)
        _ = await render("named", size: size, into: directory, shows: Shows(screen: "counter", state: "zero"), of: { Counter() })
        _ = await render("unnamed", size: size, into: directory, of: { Counter() })
        #expect(try manifest(in: directory).images.keys.sorted() == ["named.png"])

        _ = await render("named", size: size, into: directory, of: { Counter() })
        #expect(try manifest(in: directory).images.isEmpty)
        #expect(FileManager.default.fileExists(atPath: directory.appending(path: "named.png").path))

        let none = try self.directory("none")
        _ = await render("unnamed", size: size, into: none, of: { Counter() })
        #expect(!FileManager.default.fileExists(atPath: none.appending(path: "lightbox.json").path))
    }

    /// What lightbox would refuse, or a screen its identifiers do not name, fails the test and
    /// leaves the picture out.
    @Test(arguments: [
        (Shows(screen: "", state: "zero"), "its screen is empty"),
        (Shows(screen: "counter", state: "zero", variants: ["size": "small"]), "「size」 is the harness's to name"),
        (Shows(screen: "counter", state: "zero", variants: ["edition": ""]), "「edition」: 「」 is empty"),
        (Shows(screen: "people", state: "zero"), "none of its identifiers is people.<element>: counter.tap"),
    ])
    func whatLightboxWouldRefuseFailsTheTest(_ shows: Shows, _ said: String) async throws {
        let directory = try directory("refused")
        let heard = Mutex<[String]>([])
        await withKnownIssue {
            _ = await render("refused", size: CGSize(width: 320, height: 240), into: directory, shows: shows, of: { Counter() })
        } matching: { issue in
            let comment = issue.comments.map(\.rawValue).joined()
            heard.withLock { $0.append(comment) }
            return comment.contains("refused.png is left out of lightbox's manifest") && comment.contains(said)
        }
        #expect(heard.withLock { $0.count } == 1, "\(heard.withLock { $0 })")
        #expect(!FileManager.default.fileExists(atPath: directory.appending(path: "lightbox.json").path))
    }
}

/// Says the text size and language its environment holds.
struct Given: View {
    @Environment(\.dynamicTypeSize) private var text
    @Environment(\.locale) private var locale

    var body: some View {
        Text(verbatim: "\(text) \(locale.identifier)")
            .accessibilityIdentifier("counter.given")
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
