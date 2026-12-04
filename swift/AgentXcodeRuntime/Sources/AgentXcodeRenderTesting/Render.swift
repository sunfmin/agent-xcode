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

/// One rendered screen: the PNG it was written to, and everything it said, each with its frame.
///
/// The words come from the accessibility tree, the same account VoiceOver reads out: a screen
/// that says nothing here says nothing to anybody.
public struct Rendered: Sendable {
    public let png: URL
    public let elements: [Element]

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
    public var words: [String] { surface.elements().map(\.text) }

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

/// What a platform gives the one render flow: a window holding the subject, its words, its
/// picture, and its controls.
@MainActor
protocol Surface {
    func layout()
    func elements() -> [Element]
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
    do {
        guard let data = surface.png() else { throw CocoaError(.fileWriteUnknown) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try data.write(to: url, options: .atomic)
        // Also into the test's results: off this host (a simulator, a phone) the directory is the
        // test process's, and the result bundle is how the picture leaves it.
        Attachment.record(data, named: "\(name).png", sourceLocation: sourceLocation)
    } catch {
        Issue.record("\(name) could not be written to \(url.path): \(error)", sourceLocation: sourceLocation)
    }
    let rendered = Rendered(png: url, elements: surface.elements())
    // A screen that says nothing is a harness that heard nothing, and it would pass every
    // `#expect(!rendered.says(…))` there is.
    if rendered.elements.isEmpty {
        Issue.record(
            "\(name) said nothing: no accessibility element on screen, so nothing about it can be checked",
            sourceLocation: sourceLocation)
    }
    return rendered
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
