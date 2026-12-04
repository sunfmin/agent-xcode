import CoreGraphics
import Foundation
import SwiftUI
import Testing

/// Light or dark: the one axis of appearance every platform's window takes.
public enum Appearance: Sendable {
    case light, dark
}

/// One thing the screen says, and where it was drawn, in the window's points from its top left.
public struct Element: Equatable, Sendable {
    public let text: String
    public let frame: CGRect
}

/// One accessibility element as the screen's inventory lists it: the identifier a script finds it
/// by, and the label VoiceOver reads; an element with neither is not listed.
public struct Identified: Codable, Equatable, Sendable {
    public let identifier: String?
    public let label: String?
}

/// What `render` writes beside each PNG, `<name>.json`, and `agent-xcode inventory` reads: the
/// screen's name, the file of the test that rendered it, and its elements in the order walked.
struct Inventory: Codable {
    let screen: String
    let file: String
    let elements: [Identified]
}

/// One rendered screen: the PNG it was written to, everything it said, each with its frame, and
/// its elements' identifiers and labels, as written to `<name>.json` beside the PNG.
///
/// The words come from the accessibility tree, the same account VoiceOver reads out: a screen
/// that says nothing here says nothing to anybody.
public struct Rendered: Sendable {
    public let png: URL
    public let elements: [Element]
    public let identified: [Identified]

    /// Every accessibility identifier on screen, in the order walked.
    public var identifiers: [String] { identified.compactMap(\.identifier) }

    public var words: [String] { elements.map(\.text) }
    /// Whether any word on screen contains `text`.
    public func says(_ text: String) -> Bool { words.contains { $0.contains(text) } }
    /// Where each word containing `text` was drawn.
    public func frames(of text: String) -> [CGRect] {
        elements.filter { $0.text.contains(text) }.map(\.frame)
    }
}

/// When a screen counts as settled: two harvests of its words in a row are the same and `until`
/// holds of them, within `limit`. Past the limit the test fails with the words last seen.
///
/// The default limit is 5 s: in a simulator process that switched the accessibility tree on itself
/// (a device's first run), SwiftUI's tree follows a change about 2 s after the screen draws it.
public struct Settle: Sendable {
    public var limit: Duration
    public var until: @MainActor @Sendable ([String]) -> Bool

    public init(limit: Duration = .seconds(5), until: @escaping @MainActor @Sendable ([String]) -> Bool = { _ in true }) {
        self.limit = limit
        self.until = until
    }
}

/// The screen while it is being rendered, handed to `interact`: what a finger, or VoiceOver,
/// can do to it.
@MainActor
public final class Screen {
    let surface: any Surface
    let sourceLocation: SourceLocation

    init(surface: any Surface, sourceLocation: SourceLocation) {
        self.surface = surface
        self.sourceLocation = sourceLocation
    }

    /// The words on screen now.
    public var words: [String] { surface.read().elements.map(\.text) }

    /// Activates the element labelled `label` through its accessibility action
    /// (`accessibilityActivate()` on UIKit, `accessibilityPerformPress()` on AppKit), the way
    /// VoiceOver does: no state is set behind the view's back. Fails the test when nothing with
    /// that label takes the action.
    @discardableResult
    public func activate(_ label: String) -> Bool {
        if surface.activate(label) { return true }
        Issue.record(
            "nothing labelled 「\(label)」 could be activated; the screen says: \(words.joined(separator: " | "))",
            sourceLocation: sourceLocation)
        return false
    }

    /// Waits until the screen has settled again, as `Settle` says.
    public func settle(_ settle: Settle = Settle()) async {
        let clock = ContinuousClock()
        let deadline = clock.now.advanced(by: settle.limit)
        var last: [String]?
        while true {
            await Task.yield()
            try? await Task.sleep(for: .milliseconds(25))
            surface.layout()
            let now = words
            if now == last, settle.until(now) { return }
            if clock.now >= deadline {
                Issue.record(
                    "the screen did not settle in \(settle.limit); it last said: \(now.joined(separator: " | "))",
                    sourceLocation: sourceLocation)
                return
            }
            last = now
        }
    }
}

/// What one walk of the accessibility tree found: each word with its frame, and each element with
/// an identifier or a label.
struct Accessibility {
    var elements: [Element] = []
    var identified: [Identified] = []

    mutating func identify(_ identifier: String?, _ label: String?) {
        let (identifier, label) = (identifier.flatMap { $0.isEmpty ? nil : $0 }, label.flatMap { $0.isEmpty ? nil : $0 })
        if identifier != nil || label != nil { identified.append(Identified(identifier: identifier, label: label)) }
    }
}

/// What a platform gives the one render flow: a window holding the subject, its words, its
/// picture, and its controls.
@MainActor
protocol Surface {
    func layout()
    func read() -> Accessibility
    func png() -> Data?
    func activate(_ label: String) -> Bool
    func close()
}

/// The one render flow every platform and every kind of subject goes through.
@MainActor
func render(
    _ name: String,
    into directory: URL,
    settle: Settle,
    interact: ((Screen) async -> Void)?,
    sourceLocation: SourceLocation,
    surface make: () -> any Surface
) async -> Rendered {
    if let deaf = AccessibilitySwitch.turnOn() {
        Issue.record(Comment(rawValue: deaf), sourceLocation: sourceLocation)
    }
    let animating = Animations.enabled
    Animations.enabled = false
    defer { Animations.enabled = animating }

    let surface = make()
    defer { surface.close() }
    let screen = Screen(surface: surface, sourceLocation: sourceLocation)
    await screen.settle(settle)
    if let interact {
        await interact(screen)
        await screen.settle()
    }

    let url = directory.appending(path: "\(name).png")
    let read = surface.read()
    let rendered = Rendered(png: url, elements: read.elements, identified: read.identified)
    let inventory = Inventory(screen: name, file: sourceLocation.filePath, elements: rendered.identified)
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
    write("\(name).png", into: directory, sourceLocation: sourceLocation) { surface.png() }
    write("\(name).json", into: directory, sourceLocation: sourceLocation) { try? encoder.encode(inventory) }
    // A screen that says nothing is a harness that heard nothing, and it would pass every
    // `#expect(!rendered.says(…))` there is.
    if rendered.elements.isEmpty {
        Issue.record(
            "\(name) said nothing: no accessibility element on screen, so nothing about it can be checked",
            sourceLocation: sourceLocation)
    }
    return rendered
}

/// Writes what `data` answers to `<directory>/<file>`, and into the test's results: off this host
/// (a simulator, a phone) the directory is the test process's, and the result bundle is how the
/// file leaves it.
@MainActor
func write(_ file: String, into directory: URL, sourceLocation: SourceLocation, data: () -> Data?) {
    let url = directory.appending(path: file)
    do {
        guard let data = data() else { throw CocoaError(.fileWriteUnknown) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try data.write(to: url, options: .atomic)
        Attachment.record(data, named: file, sourceLocation: sourceLocation)
    } catch {
        Issue.record("\(file) could not be written to \(url.path): \(error)", sourceLocation: sourceLocation)
    }
}

/// Renders a SwiftUI view in a window of `size` points, writes `<directory>/<name>.png`, and
/// answers what it said and where. Waits for the screen to settle (`settle`), lets `interact`
/// work it through accessibility, then settles again before the picture.
///
/// On iOS, run it in a test bundle an app hosts: UIKit's own views answer accessibility only
/// in an app.
@MainActor
public func render(
    _ name: String,
    size: CGSize,
    style: Appearance = .light,
    into directory: URL,
    settle: Settle = Settle(),
    interact: ((Screen) async -> Void)? = nil,
    sourceLocation: SourceLocation = #_sourceLocation,
    of subject: () -> some View
) async -> Rendered {
    let view = subject().transaction {
        $0.disablesAnimations = true
        $0.animation = nil
    }
    return await render(
        name, size: size, style: style, into: directory, settle: settle, interact: interact,
        sourceLocation: sourceLocation, of: { hosting(view) })
}

/// Renders a native view controller (`UIViewController`, `NSViewController`), as the SwiftUI
/// overload does.
@MainActor
public func render(
    _ name: String,
    size: CGSize,
    style: Appearance = .light,
    into directory: URL,
    settle: Settle = Settle(),
    interact: ((Screen) async -> Void)? = nil,
    sourceLocation: SourceLocation = #_sourceLocation,
    of controller: () -> PlatformViewController
) async -> Rendered {
    await render(
        name, into: directory, settle: settle, interact: interact, sourceLocation: sourceLocation,
        surface: { surface(controller(), size: size, style: style) })
}
