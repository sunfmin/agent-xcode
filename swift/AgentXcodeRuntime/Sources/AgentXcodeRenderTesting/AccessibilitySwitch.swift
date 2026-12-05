import Darwin

#if canImport(AppKit) && !targetEnvironment(macCatalyst)
import AppKit
#endif

/// Puts a listener on the other end of the accessibility tree.
///
/// SwiftUI builds no accessibility tree unless something listens: with no assistive technology
/// running there are no elements, and a test that asks what the screen says hears silence.
/// - iOS: the switch the UI-testing runner throws, `_AXSSetAutomationEnabled` in libAccessibility.
///   UIKit's own views answer only in a test bundle an app hosts: the app loads UIKit's
///   accessibility once the switch is on, and xctest alone never does.
/// - macOS: the app's `AXEnhancedUserInterface`, which VoiceOver sets, read back through AppKit's
///   `NSAccessibilityEnhancedUserInterfaceEnabled`. It lives in this process only; libAccessibility's
///   switches on macOS are the user's preferences and are never touched.
///
/// Each is private and any OS release may take it away; then the render fails the test rather
/// than return an empty list.
@MainActor
enum AccessibilitySwitch {
    #if canImport(UIKit)
    static let library = "/usr/lib/libAccessibility.dylib"
    /// The symbol looked up; a test names a missing one, for its own task alone, to see the render
    /// fail: never for the tests running beside it.
    @TaskLocal static var symbol = "_AXSSetAutomationEnabled"
    #else
    static let library = "/System/Library/Frameworks/AppKit.framework/AppKit"
    @TaskLocal static var symbol = "NSAccessibilityEnhancedUserInterfaceEnabled"
    #endif

    /// Throws the switch on; answers why the tree cannot be heard, or nil when it can.
    static func turnOn() -> String? {
        guard let handle = dlopen(library, RTLD_NOW), let found = dlsym(handle, symbol) else {
            return "\(symbol) is not in \(library): nothing builds the accessibility tree, so no screen can say anything"
        }
        #if canImport(UIKit)
        unsafeBitCast(found, to: (@convention(c) (Bool) -> Void).self)(true)
        return nil
        #else
        // By message: the call is deprecated as API, and is still how an assistive client sets it.
        _ = NSApplication.shared.perform(
            NSSelectorFromString("accessibilitySetValue:forAttribute:"), with: NSNumber(value: true),
            with: "AXEnhancedUserInterface")
        if unsafeBitCast(found, to: (@convention(c) () -> Bool).self)() { return nil }
        return "AXEnhancedUserInterface did not take: SwiftUI builds no accessibility tree, so no screen can say anything"
        #endif
    }
}
