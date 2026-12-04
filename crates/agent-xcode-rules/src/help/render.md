Render tests: draw the app's real screens in a test, hold them to what they say, their layout and the pixels words cannot describe, across sizes, appearances and text sizes; look at the pictures; run them in the gate.

A **render test** draws a real screen of the app, the way the app draws it, inside an app-hosted test bundle. It writes the picture as a PNG for a person or agent to look at, and asserts on:

- **what the screen says:** its accessibility tree, which is also what VoiceOver reads;
- **its layout:** the frames of those elements;
- **pixels:** only where words cannot say it, such as which end of a bar is white, or whether a board fills the width.

It keeps no reference image: one breaks on every simulator or Xcode update and differs by architecture; the assertions above do not. Every screen a change adds or changes gets them, SwiftUI or native.

## The harness

The harness is agent-xcode's Swift runtime, the product `AgentXcodeRenderTesting` of the package at the root of agent-xcode's repository: an app depends on it in `project.yml`, pinned to a commit, as `agent-xcode new` writes it, rather than keep a copy.

- A unit-test target hosted by the app, using `@testable import` of the app, plus the package's test fakes for the edges (scripted engine, in-memory store, fixed clock).
- `render(name, size:, style:, of:)`, where the subject is a SwiftUI view or a view controller:
  - on iOS, puts it in a `UIHostingController` (or the view controller itself) in a new `UIWindow` on the app's scene (real safe areas), or in a window of a stated size;
  - on macOS, puts it in an `NSHostingController` (or the `NSViewController`) as the content of a new `NSWindow` of the stated content size, ordered front;
  - waits until the screen has settled (below);
  - draws: `drawHierarchy(in:afterScreenUpdates: true)` into `UIGraphicsImageRenderer` on iOS, `cacheDisplay(in:to:)` into an `NSBitmapImageRep` of the content view on macOS;
  - writes `<repo>/…/out/<name>.png` (git-ignored), and beside it `<name>.json`: the name, the test's file, and each accessibility element's identifier and label, which `agent-xcode inventory` reads;
  - returns the PNG's URL, the words (the accessibility labels and values, walked through views and elements together), each word's frame, and the identifiers;
  - closes or hides the window afterwards.
- SwiftUI builds no accessibility tree on iOS unless something is listening. One way to switch it on is a private symbol (`_AXSSetAutomationEnabled`, through `dlsym`), which can vanish in any iOS release. A harness that uses it fails the test when the switch is not found, never returning an empty word list that silently passes `#expect(!says(…))`.
- Give each element a script or a test finds an `accessibilityIdentifier` (`.accessibilityIdentifier("counter.add")` in SwiftUI, the property on a native view), named `<screen>.<element>`: a script finds elements by it, so it outlives a change of words or language.
- Interact through accessibility (`accessibilityActivate()` on the element with that label, `accessibilityPerformPress()` on macOS), never by setting state behind the view's back.
- Suites are `@MainActor` and `.serialized`: one key window at a time.

## Settling

Wait for a condition, never a count of sleeps. For example: the model's state says the async answer has arrived, the expected word is present, or two successive renders give the same words. Bound the wait and fail with what was last seen. Turn animations off in the test (`.transaction { $0.animation = nil }` on a SwiftUI subject, `UIView.setAnimationsEnabled(false)`, or `NSAnimationContext` with a zero duration).

## The matrix

Each screen the change touches gets one render test per row it can differ in, written as `@Test(arguments:)`:

- appearance: light and dark (`overrideUserInterfaceStyle` on window and controller; `appearance` on the `NSWindow`);
- text size: the default and one accessibility size (`.dynamicTypeSize(.accessibility3)` on a SwiftUI subject, the trait collection's `preferredContentSizeCategory` on a native one); on macOS, the default and the largest text size the app offers;
- width: on iPhone, the smallest the deployment target supports (375×667 pt) and the largest (440×956 pt); on iPad, full screen in both orientations and the Split View and Slide Over widths the app supports (down to 320 pt wide); on macOS, the window's minimum content size and a large one;
- language: each one the app ships, plus the longest one when the app is localized ([l10n](help:l10n));
- state: empty, loading, error, long content, as the screen has them.

Do not multiply every row by every other. Cover each row once, and add combinations only where a bug was found.

## What to assert

- **Words:** the screen says what the acceptance criteria say it shows, and not what it must hide.
- **Layout, from word frames:**
  - every labelled element is inside the window and its safe area;
  - no two labelled elements' frames overlap;
  - every control is at least 44×44 pt on iOS and iPadOS (on macOS, the system control sizes hold);
  - at the accessibility text size, nothing is pushed out of the window or overlapped.
- **Pixels,** read from the PNG at stated points: only for a fact that words and frames cannot carry.

## Looking at the pictures

After the run, open each PNG of the screens your change touched. In the hand-in, write one plain line per picture saying what it shows. A picture that contradicts its assertions (blank, clipped, the wrong screen) is a failure to fix, even when the test passed. A model's opinion of a picture is never the gate.

## Off the simulator

On the Mac and on a device the test bundle runs in the app's sandbox, so it cannot write into the repo. When the test runs off the simulator (`#if !targetEnvironment(simulator)`, which a macOS test is too), the harness:

- writes each PNG under `URL.temporaryDirectory`, so its own file checks still hold;
- records each PNG as a Swift Testing attachment: `Attachment.record(pngData, named: "<name>.png")`, with `pngData` as `Data` and `import Foundation` in the file. Attaching the `UIImage` compiles, but off the simulator the bundle then fails to load (`Symbol not found … AttachableAsImage … _Testing_UIKit`).

The pictures then leave through the result bundle: `xcrun xcresulttool export attachments --path <bundle> --output-path <dir>`.

## In the gate

- Render tests that no gate runs rot. The gate runs `xcodebuild test -only-testing:<RenderTarget>` for each platform as [build-and-test](help:build-and-test) runs xcodebuild.
- If the render tests make the fast gate too slow, they go in the slow gate, and the fast gate keeps the package's tests and, where it is quick, the macOS render pass.
- A few XCUITest journeys belong in the slow gate too, each calling `try app.performAccessibilityAudit()` on the screens it reaches. The audit finds clipped text, Dynamic Type breakage, poor contrast and small hit regions with no reference image.

## Reference-image snapshots (only when the repo opts in)

swift-snapshot-testing is a third-party package: use it only where the spec or the issue names it. When it is named:

- the gate runs with `SNAPSHOT_TESTING_RECORD=never`, so a run never records its way to green;
- keep `precision` at 1 and absorb rendering noise with `perceptualPrecision: 0.98`, never by lowering `precision`;
- the device and runtime are pinned and checked by the gate;
- references are re-recorded only in a change of their own, when Xcode moves.
