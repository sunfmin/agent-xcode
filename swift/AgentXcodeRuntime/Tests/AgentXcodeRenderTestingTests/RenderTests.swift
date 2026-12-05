import Foundation
import ImageIO
import Synchronization
import SwiftUI
import Testing

@testable import AgentXcodeRenderTesting

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Where the pictures go: a directory the test process may write on every platform.
let pictures = URL.temporaryDirectory.appending(path: "AgentXcodeRenderTesting", directoryHint: .isDirectory)

struct Counter: View {
    @State private var taps = 0

    var body: some View {
        VStack(spacing: 24) {
            Text("Taps: \(taps)")
            Button("Tap") { taps += 1 }
                .accessibilityIdentifier("counter.tap")
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// A native screen: one label at a frame the test knows.
#if canImport(UIKit)
final class Native: UIViewController {
    override func loadView() {
        view = UIView()
        view.backgroundColor = .systemBackground
        let label = UILabel(frame: CGRect(x: 20, y: 40, width: 200, height: 30))
        label.text = "Native label"
        view.addSubview(label)
    }
}
#else
final class Native: NSViewController {
    override func loadView() {
        view = NSView(frame: CGRect(x: 0, y: 0, width: 320, height: 240))
        let label = NSTextField(labelWithString: "Native label")
        // AppKit counts from the bottom left: 240 - 40 - 30 puts its top 40 pt from the top.
        label.frame = CGRect(x: 20, y: 170, width: 200, height: 30)
        view.addSubview(label)
    }
}
#endif

/// A native screen with a button, as a native app makes one: an image inside it, and the count of
/// its presses in a label.
#if canImport(UIKit)
final class NativeButton: UIViewController {
    private var presses = 0
    private let label = UILabel()

    override func loadView() {
        view = UIView()
        view.backgroundColor = .systemBackground
        label.text = "Pressed: 0"
        label.frame = CGRect(x: 20, y: 40, width: 200, height: 30)
        var configuration = UIButton.Configuration.filled()
        configuration.title = "Press"
        configuration.image = UIImage(systemName: "plus")
        let button = UIButton(configuration: configuration, primaryAction: UIAction { [weak self] _ in self?.press() })
        button.accessibilityIdentifier = "native.press"
        button.frame = CGRect(x: 20, y: 100, width: 200, height: 50)
        view.addSubview(label)
        view.addSubview(button)
    }

    private func press() {
        presses += 1
        label.text = "Pressed: \(presses)"
    }
}
#else
final class NativeButton: NSViewController {
    private var presses = 0
    private let label = NSTextField(labelWithString: "Pressed: 0")

    override func loadView() {
        view = NSView(frame: CGRect(x: 0, y: 0, width: 320, height: 240))
        label.frame = CGRect(x: 20, y: 170, width: 200, height: 30)
        let button = NSButton(title: "Press", target: self, action: #selector(press))
        button.image = NSImage(systemSymbolName: "plus", accessibilityDescription: nil)
        button.imagePosition = .imageLeading
        button.setAccessibilityIdentifier("native.press")
        button.frame = CGRect(x: 20, y: 90, width: 200, height: 50)
        view.addSubview(label)
        view.addSubview(button)
    }

    @objc private func press() {
        presses += 1
        label.stringValue = "Pressed: \(presses)"
    }
}
#endif

@MainActor
@Suite(.serialized)
struct RenderTests {
    let size = CGSize(width: 320, height: 240)

    @Test func swiftUIViewSaysItsWordsWhereItDrewThem() async throws {
        let rendered = await render(
            "counter", size: size, style: .dark, into: pictures,
            interact: { screen in
                screen.activate("Tap")
                await screen.settle(Settle { $0.contains("Taps: 1") })
            },
            of: { Counter() })

        #expect(rendered.says("Taps: 1"))
        let text = try #require(rendered.frames(of: "Taps:").first)
        let button = try #require(rendered.frames(of: "Tap").last)
        let window = CGRect(origin: .zero, size: size)
        #expect(window.contains(text) && window.contains(button))
        #expect(text.maxY <= button.minY, "the count is above the button: \(text) \(button)")
        #expect(abs(text.midX - size.width / 2) < 1, "centred: \(text)")
        // And the picture has them there: nothing drawn above the count or below the button.
        let ink = try inkedRows(of: rendered.png, points: size.height)
        #expect(ink.lowerBound >= text.minY - 4 && ink.upperBound <= button.maxY + 4, "drawn over rows \(ink)")
        #expect(FileManager.default.fileExists(atPath: rendered.png.path))
    }

    @Test func nativeControllerSaysItsWordsWhereItDrewThem() async throws {
        let rendered = await render("native", size: size, into: pictures, of: { Native() })

        let frame = try #require(rendered.frames(of: "Native label").first)
        // Where the label was put, counted from the top left: AppKit draws a text field's frame for
        // accessibility a point inside its own, so the centre is what is held.
        #expect(abs(frame.midX - 120) <= 0.5 && abs(frame.midY - 55) <= 0.5, "\(frame)")
        #expect(abs(frame.width - 200) <= 2 && abs(frame.height - 30) <= 2, "\(frame)")
        // And the picture has it there, the right way up.
        let ink = try inkedRows(of: rendered.png, points: size.height)
        #expect(ink.lowerBound >= 40 && ink.upperBound <= 70, "drawn over rows \(ink)")
        #expect(FileManager.default.fileExists(atPath: rendered.png.path))
    }

    /// A native button is one element, as VoiceOver reads it: not again through its cell, its label
    /// or its image. And activating it presses it once.
    @Test func nativeButtonIsSaidOnceAndPressedOnce() async {
        let rendered = await render(
            "native-button", size: size, into: pictures,
            interact: { screen in
                screen.activate("Press")
                await screen.settle(Settle { $0.contains("Pressed: 1") })
            },
            of: { NativeButton() })

        #expect(rendered.words.filter { $0 == "Pressed: 1" }.count == 1, "\(rendered.words)")
        #expect(rendered.words.filter { $0 == "Press" }.count == 1, "\(rendered.words)")
    }

    /// Beside each PNG, `<name>.json`: the screen, the test's file, and each element's identifier
    /// and label, for `agent-xcode inventory`; SwiftUI's and native identifiers alike.
    @Test(arguments: ["swiftui", "native"])
    func theScreensIdentifiersAreWrittenBesideItsPicture(_ kind: String) async throws {
        let name = "identified-\(kind)"
        let rendered =
            kind == "swiftui"
            ? await render(name, size: size, into: pictures, of: { Counter() })
            : await render(name, size: size, into: pictures, of: { NativeButton() })
        let expected = kind == "swiftui" ? ("counter.tap", "Tap") : ("native.press", "Press")

        #expect(rendered.identifiers.contains(expected.0), "\(rendered.identified)")
        let json = rendered.png.deletingPathExtension().appendingPathExtension("json")
        let written = try JSONDecoder().decode(Inventory.self, from: Data(contentsOf: json))
        #expect(written.screen == name)
        #expect(written.file == #filePath)
        #expect(written.elements.contains(Identified(identifier: expected.0, label: expected.1)), "\(written.elements)")
    }

    @Test func missingAccessibilitySwitchFailsTheTest() async {
        // The switch's own failure, and, when nothing else turned the tree on before, the silence
        // that follows from it. The missing switch is this test's alone: the tests beside it in the
        // process still find theirs.
        let heard = Mutex<[String]>([])
        await withKnownIssue {
            await AccessibilitySwitch.$symbol.withValue("_AXSNoSuchSwitch") {
                _ = await render("no-switch", size: size, into: pictures, of: { Text("Unheard") })
            }
        } matching: { issue in
            let said = issue.comments.map(\.rawValue).joined()
            heard.withLock { $0.append(said) }
            return said.contains("_AXSNoSuchSwitch is not in") || said.contains("said nothing")
        }
        #expect(heard.withLock { $0.contains { $0.contains("_AXSNoSuchSwitch is not in") } })
    }
}

/// The rows of a picture, in points from its top, that hold anything but its background (its top
/// left pixel's colour): where the picture says something was drawn, to hold it to the frames.
func inkedRows(of png: URL, points height: CGFloat) throws -> ClosedRange<CGFloat> {
    let source = try #require(CGImageSourceCreateWithURL(png as CFURL, nil))
    let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
    let width = image.width, rows = image.height
    var bytes = [UInt8](repeating: 0, count: width * rows * 4)
    let context = try #require(
        CGContext(
            data: &bytes, width: width, height: rows, bitsPerComponent: 8, bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: rows))
    let background = bytes[0..<4]
    let inked = (0..<rows).filter { row in
        (0..<width).contains { column in
            let at = (row * width + column) * 4
            return zip(bytes[at..<at + 4], background).contains { abs(Int($0) - Int($1)) > 40 }
        }
    }
    let scale = CGFloat(rows) / height
    return CGFloat(try #require(inked.first)) / scale...CGFloat(try #require(inked.last) + 1) / scale
}
