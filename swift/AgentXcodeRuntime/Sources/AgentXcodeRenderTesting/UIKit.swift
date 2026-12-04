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

    func elements() -> [Element] {
        var found: [Element] = []
        walk { object in
            for text in [object.accessibilityLabel, object.accessibilityValue].compactMap(\.self) where !text.isEmpty {
                found.append(Element(text: text, frame: frame(of: object)))
            }
            return false
        }
        return found
    }

    func identified() -> [Identified] {
        var found: [Identified] = []
        walk { object in
            // SwiftUI's elements answer the identifier by message, as they do to XCUITest.
            let identifier = (object as AnyObject).accessibilityIdentifier ?? nil
            let said = [identifier, object.accessibilityLabel].map { $0.flatMap { $0.isEmpty ? nil : $0 } }
            if said.contains(where: { $0 != nil }) {
                found.append(Identified(identifier: said[0], label: said[1]))
            }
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
