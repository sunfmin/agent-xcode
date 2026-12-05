#if canImport(AppKit) && !targetEnvironment(macCatalyst)
import AppKit
import SwiftUI
import Testing

@MainActor
enum Animations {
    static var enabled: Bool {
        get { NSAnimationContext.current.allowsImplicitAnimation }
        set {
            NSAnimationContext.current.allowsImplicitAnimation = newValue
            NSAnimationContext.current.duration = newValue ? 0.25 : 0
        }
    }
}

/// What a native screen is on this platform.
public typealias PlatformViewController = NSViewController

@MainActor
func hosting(_ view: some View) -> PlatformViewController { NSHostingController(rootView: view) }

@MainActor
func surface(_ controller: PlatformViewController, size: CGSize, style: Appearance) -> any Surface {
    AppKitSurface(controller, size: size, style: style)
}

/// A borderless window of the stated size, never ordered front: nothing on the host's screen.
@MainActor
final class AppKitSurface: Surface {
    let window: NSWindow

    init(_ controller: NSViewController, size: CGSize, style: Appearance) {
        _ = NSApplication.shared
        window = NSWindow(
            contentRect: CGRect(origin: .zero, size: size), styleMask: [.borderless], backing: .buffered,
            defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: style == .dark ? .darkAqua : .aqua)
        window.contentViewController = controller
        window.setContentSize(size)
        content.wantsLayer = true
        layout()
    }

    private var content: NSView { window.contentView! }

    func layout() {
        content.layoutSubtreeIfNeeded()
        content.displayIfNeeded()
    }

    /// The layer tree, drawn over the window's background: SwiftUI draws into layers, which
    /// `cacheDisplay` never replays, and leaves the background to the window.
    func png() -> Data? {
        let size = content.bounds.size
        let scale = window.backingScaleFactor
        guard let layer = content.layer, let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
            let context = CGContext(
                data: nil, width: Int(size.width * scale), height: Int(size.height * scale), bitsPerComponent: 8,
                bytesPerRow: 0, space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        // The context counts from the bottom left, as a plain layer does; a flipped one (SwiftUI's)
        // counts from the top left.
        if layer.isGeometryFlipped {
            context.translateBy(x: 0, y: size.height * scale)
            context.scaleBy(x: scale, y: -scale)
        } else {
            context.scaleBy(x: scale, y: scale)
        }
        window.effectiveAppearance.performAsCurrentDrawingAppearance {
            context.setFillColor(window.backgroundColor.cgColor)
        }
        context.fill(CGRect(origin: .zero, size: size))
        layer.render(in: context)
        return context.makeImage().flatMap { NSBitmapImageRep(cgImage: $0).representation(using: .png, properties: [:]) }
    }

    func read() -> Accessibility {
        var found = Accessibility()
        walk { object in
            // A control's cell says what its control says, where it is: the control says it once.
            if object is NSCell { return false }
            // A field being edited says its words through its field editor too: the field says
            // them once.
            if (object as? NSTextView)?.isFieldEditor == true { return false }
            let texts = [object.accessibilityLabel?(), object.accessibilityTitle?(), (object.accessibilityValue as (() -> Any?)?)?() as? String]
            var said: [String] = []
            for case let text? in texts where !text.isEmpty && !said.contains(text) {
                said.append(text)
                found.elements.append(Element(text: text, frame: frame(of: object)))
            }
            // A titled control is read by its title; its label may be its image's description.
            // A control's identifier may be on its cell (SwiftUI's text field's is).
            let identifier = object.accessibilityIdentifier?().flatMap { $0.isEmpty ? nil : $0 }
                ?? (object as? NSControl)?.cell?.accessibilityIdentifier()
            found.identify(identifier, texts[1].flatMap { $0.isEmpty ? nil : $0 } ?? texts[0])
            return false
        }
        return found
    }

    func activate(_ label: String) -> Bool {
        walk { object in
            guard !(object is NSCell),
                object.accessibilityLabel?() == label || object.accessibilityTitle?() == label,
                let pressed = object.accessibilityPerformPress?()
            else { return false }
            // An NSButton takes the press and still answers false: a control that took it is done.
            return pressed || object is NSControl
        }
    }

    /// A keyboard's typing: the field becomes first responder and its field editor inserts the
    /// text at the end, which tells the field it changed, as a key press does.
    func type(_ text: String, into element: String) -> Bool {
        walk { object in
            guard matches(object, element),
                let field = (object as? NSTextField) ?? ((object as? NSCell)?.controlView as? NSTextField),
                field.isEditable, window.makeFirstResponder(field),
                let editor = field.currentEditor() as? NSTextView
            else { return false }
            editor.insertText(text, replacementRange: NSRange(location: (editor.string as NSString).length, length: 0))
            return true
        }
    }

    func perform(_ action: String, on element: String) -> Bool {
        walk { object in
            guard matches(object, element),
                let found = array(object, "accessibilityCustomActions").lazy
                    .compactMap({ $0 as? NSAccessibilityCustomAction }).first(where: { $0.name == action })
            else { return false }
            if let handler = found.handler { return handler() }
            guard let target = found.target as? NSObject, let selector = found.selector else { return false }
            _ = target.perform(selector, with: found)
            return true
        }
    }

    func actions(of element: String) -> [String]? {
        var actions: [String]?
        walk { object in
            guard matches(object, element) else { return false }
            actions = array(object, "accessibilityCustomActions").compactMap { ($0 as? NSObject)?.value(forKey: "name") as? String }
            return true
        }
        return actions
    }

    func adjust(_ element: String, up: Bool) -> Bool {
        walk { object in
            guard matches(object, element) else { return false }
            if let stepper = object as? NSStepperCell { return step(stepper, up: up) }
            let adjusted = up ? object.accessibilityPerformIncrement?() : object.accessibilityPerformDecrement?()
            return adjusted ?? false
        }
    }

    /// A stepper's step, as its arrow takes it: the value moves by its increment within its bounds
    /// (or wraps), and the cell sends its action. Not by `accessibilityPerformIncrement`, whose step
    /// flashes the arrow in an event loop of its own, which runs the main queue's pending blocks,
    /// Swift's stop of the main run loop among them: the test process exits mid-test.
    private func step(_ stepper: NSStepperCell, up: Bool) -> Bool {
        guard stepper.isEnabled, let control = stepper.controlView as? NSControl else { return false }
        var value = stepper.doubleValue + (up ? stepper.increment : -stepper.increment)
        if value > stepper.maxValue { value = stepper.valueWraps ? stepper.minValue : stepper.maxValue }
        if value < stepper.minValue { value = stepper.valueWraps ? stepper.maxValue : stepper.minValue }
        stepper.doubleValue = value
        control.sendAction(stepper.action, to: stepper.target)
        return true
    }

    /// Whether `object` is the element named `element`: by its identifier, label, title, or words
    /// (a static text's are its value). A control's identifier may be on its cell, so cells count.
    private func matches(_ object: AnyObject, _ element: String) -> Bool {
        let value = (object.accessibilityValue as (() -> Any?)?)?() as? String
        return [object.accessibilityIdentifier?(), object.accessibilityLabel?(), object.accessibilityTitle?(), value]
            .contains(element)
    }

    func close() {
        window.contentViewController = nil
        window.close()
    }

    /// An element's frame, given in screen points from the bottom left, in the window's points
    /// from its top left.
    private func frame(of object: AnyObject) -> CGRect {
        let inWindow = window.convertFromScreen(object.accessibilityFrame?() ?? .zero)
        let height = content.bounds.height
        return CGRect(x: inWindow.minX, y: height - inWindow.maxY, width: inWindow.width, height: inWindow.height)
    }

    /// What `object` answers to the getter `selector`, an array, untyped: SwiftUI's arrays (a
    /// `List`'s rows, its custom actions) hold objects that are not what the declared element type
    /// says, and a typed read of them traps.
    private func array(_ object: AnyObject, _ selector: String) -> [Any] {
        let selector = NSSelectorFromString(selector)
        guard object.responds(to: selector), let array = object.perform(selector)?.takeUnretainedValue() as? NSArray
        else { return [] }
        return array as [AnyObject]
    }

    /// Visits the accessibility tree from the content view; stops at the first visit that
    /// answers true.
    @discardableResult
    private func walk(_ visit: (AnyObject) -> Bool) -> Bool {
        var seen: Set<ObjectIdentifier> = []
        func go(_ node: Any) -> Bool {
            guard let element = node as? NSObject, seen.insert(ObjectIdentifier(element)).inserted else { return false }
            // SwiftUI's nodes declare no protocol: they are reached by message, as the AX server does.
            let object: AnyObject = element
            if visit(object) { return true }
            // SwiftUI hands its nodes out in navigation order only; AppKit views, as children.
            for child in array(object, "accessibilityChildrenInNavigationOrder") + array(object, "accessibilityChildren")
            where go(child) { return true }
            if let view = element as? NSView {
                for child in view.subviews where go(child) { return true }
            }
            return false
        }
        return go(content)
    }
}
#endif
