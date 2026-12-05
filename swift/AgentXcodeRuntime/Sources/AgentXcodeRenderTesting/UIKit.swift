#if canImport(UIKit)
import SwiftUI
import Testing
import UIKit

@MainActor
enum Animations {
    static var enabled: Bool {
        get { UIView.areAnimationsEnabled }
        set { UIView.setAnimationsEnabled(newValue) }
    }
}

/// What a native screen is on this platform.
public typealias PlatformViewController = UIViewController

@MainActor
func hosting(_ view: some View) -> PlatformViewController { UIHostingController(rootView: view) }

@MainActor
func surface(_ controller: PlatformViewController, size: CGSize, style: Appearance) -> any Surface {
    UIKitSurface(controller, size: size, style: style)
}

/// A window on the host app's scene when there is one (real safe areas), else a bare window.
@MainActor
final class UIKitSurface: Surface {
    let window: UIWindow

    init(_ controller: UIViewController, size: CGSize, style: Appearance) {
        let scene = Self.application?.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first
        window = scene.map { UIWindow(windowScene: $0) } ?? UIWindow()
        window.frame = CGRect(origin: .zero, size: size)
        let interfaceStyle: UIUserInterfaceStyle = style == .dark ? .dark : .light
        window.overrideUserInterfaceStyle = interfaceStyle
        controller.overrideUserInterfaceStyle = interfaceStyle
        window.rootViewController = controller
        window.makeKeyAndVisible()
        window.layoutIfNeeded()
    }

    /// The app, in a test bundle an app hosts; nil in one run by xctest alone.
    private static var application: UIApplication? {
        UIApplication.perform(NSSelectorFromString("sharedApplication"))?.takeUnretainedValue() as? UIApplication
    }

    func layout() { window.layoutIfNeeded() }

    func png() -> Data? {
        let window = self.window
        return UIGraphicsImageRenderer(bounds: window.bounds).pngData { context in
            if !window.drawHierarchy(in: window.bounds, afterScreenUpdates: true) {
                window.layer.render(in: context.cgContext)
            }
        }
    }

    func read() -> Accessibility {
        var found = Accessibility()
        walk { object in
            for text in [object.accessibilityLabel, object.accessibilityValue].compactMap(\.self) where !text.isEmpty {
                found.elements.append(Element(text: text, frame: frame(of: object)))
            }
            // SwiftUI's elements answer the identifier by message, as they do to XCUITest.
            found.identify((object as AnyObject).accessibilityIdentifier ?? nil, object.accessibilityLabel)
            return false
        }
        return found
    }

    func activate(_ label: String) -> Bool {
        walk { object in
            guard object.accessibilityLabel == label else { return false }
            if object.accessibilityActivate() { return true }
            // A control answers false and leaves VoiceOver to tap it: a tap ends in touchUpInside, which
            // a button also sends on as its primary action.
            guard let control = object as? UIControl, control.isEnabled else { return false }
            control.sendActions(for: .touchUpInside)
            return true
        }
    }

    /// A keyboard's typing: the field becomes first responder and the text is inserted where its
    /// cursor is, its end, as a key press inserts it (`UIKeyInput.insertText`).
    func type(_ text: String, into element: String) -> Bool {
        walk { object in
            guard matches(object, element), let input = Self.input(in: object), input.becomeFirstResponder()
            else { return false }
            input.insertText(text)
            return true
        }
    }

    func perform(_ action: String, on element: String) -> Bool {
        walk { object in
            guard matches(object, element),
                let found = object.accessibilityCustomActions?.first(where: { $0.name == action })
            else { return false }
            if let handler = found.actionHandler { return handler(found) }
            guard let target = found.target as? NSObject else { return false }
            _ = target.perform(found.selector, with: found)
            return true
        }
    }

    func actions(of element: String) -> [String]? {
        var actions: [String]?
        walk { object in
            guard matches(object, element) else { return false }
            actions = (object.accessibilityCustomActions ?? []).map(\.name)
            return true
        }
        return actions
    }

    func adjust(_ element: String, up: Bool) -> Bool {
        walk { object in
            guard matches(object, element) else { return false }
            if let stepper = object as? UIStepper { return step(stepper, up: up) }
            guard object.accessibilityTraits.contains(.adjustable) else { return false }
            if up { object.accessibilityIncrement() } else { object.accessibilityDecrement() }
            return true
        }
    }

    /// A stepper's step, as its button takes it: VoiceOver reads a `UIStepper` as two buttons, not
    /// one adjustable element, so the value moves by its step within its bounds (or wraps), and the
    /// stepper sends `valueChanged`.
    private func step(_ stepper: UIStepper, up: Bool) -> Bool {
        guard stepper.isEnabled else { return false }
        var value = stepper.value + (up ? stepper.stepValue : -stepper.stepValue)
        if value > stepper.maximumValue { value = stepper.wraps ? stepper.minimumValue : stepper.maximumValue }
        if value < stepper.minimumValue { value = stepper.wraps ? stepper.maximumValue : stepper.minimumValue }
        stepper.value = value
        stepper.sendActions(for: .valueChanged)
        return true
    }

    /// Whether `object` is the element named `element`: by its identifier, label, or value.
    private func matches(_ object: NSObject, _ element: String) -> Bool {
        [(object as AnyObject).accessibilityIdentifier ?? nil, object.accessibilityLabel, object.accessibilityValue]
            .contains(element)
    }

    /// The text input `object` is, or the first one inside it.
    private static func input(in object: NSObject) -> (UIResponder & UIKeyInput)? {
        if let input = object as? UIResponder & UIKeyInput { return input }
        return (object as? UIView)?.subviews.lazy.compactMap { input(in: $0) }.first
    }

    func close() {
        window.isHidden = true
        window.rootViewController = nil
    }

    /// An element's frame, given in screen points, in the window's.
    private func frame(of object: NSObject) -> CGRect {
        let onScreen = object.accessibilityFrame
        guard let space = window.windowScene?.coordinateSpace else { return onScreen }
        return window.convert(onScreen, from: space)
    }

    /// Visits views and accessibility elements together, as SwiftUI hangs its words off elements
    /// that are not views; stops at the first visit that answers true.
    @discardableResult
    private func walk(_ visit: (NSObject) -> Bool) -> Bool {
        var seen: Set<ObjectIdentifier> = []
        func go(_ node: Any) -> Bool {
            guard let object = node as? NSObject, seen.insert(ObjectIdentifier(object)).inserted else { return false }
            // What VoiceOver skips: a hidden view (a List keeps a deleted row's cell, hidden, for
            // reuse) and whatever hides its elements.
            if object.accessibilityElementsHidden || (object as? UIView)?.isHidden == true { return false }
            if visit(object) { return true }
            // An element is what VoiceOver reads whole: a button, not the label and image inside it.
            if object.isAccessibilityElement { return false }
            if let elements = object.accessibilityElements {
                for element in elements where go(element) { return true }
            } else {
                let count = object.accessibilityElementCount()
                if count != NSNotFound {
                    for index in 0..<max(count, 0) {
                        if let element = object.accessibilityElement(at: index), go(element) { return true }
                    }
                }
            }
            if let view = object as? UIView {
                for child in view.subviews where go(child) { return true }
            }
            return false
        }
        return go(window)
    }
}
#endif
