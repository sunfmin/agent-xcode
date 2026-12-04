How UIKit and AppKit are written here: a screen SwiftUI cannot draw, and a whole app made with `--ui native`.

## When to reach for them

- In a SwiftUI app, UIKit or AppKit come in only where SwiftUI has nothing that fits (a text view with custom layout, a camera preview, a control the platform has only in UIKit or AppKit), never because it is the API you remember. The hand-in names each one and why.
- Wrap one with `UIViewRepresentable` / `NSViewRepresentable` (or the `…ViewControllerRepresentable` pair) in a file of its own: `make…` builds it once, `update…` sets it from the SwiftUI state each time and only where a value changed, and a `Coordinator` is its delegate and sends intents back through a binding or the model. No state lives only in the wrapped view.
- The other way, SwiftUI inside a native app, is a `UIHostingController` / `NSHostingController` (or `NSHostingView`) the view controller adds as a child, with the model passed in.

## A native app, and a native screen

- Everything [shape](help:shape) says holds: the package decides, the view controller shows state and sends intents. One `@Observable` model per screen with state worth testing; the view controller holds it, reads it where the OS tracks observation for you (`updateProperties()` from iOS 26, `viewWillLayoutSubviews` with `UIObservationTrackingEnabled` in the Info.plist on iOS 18; `viewWillLayout` / `updateViewConstraints` from macOS 26), or else through `withObservationTracking` re-armed on each change, and calls its methods from each action. No logic in a view controller worth a test.
- Layout is Auto Layout in code, anchors activated in one place, or a stack view. No storyboards and no XIBs: like a hand-edited project file, they are the files parallel changes conflict on. The app's entry is a `UIApplicationDelegate` with a `UIWindowSceneDelegate` (iOS), or an `NSApplicationDelegate` with windows made by an `NSWindowController` (macOS), each declared in `project.yml`'s `info` settings.
- Lists are `UICollectionView` with a compositional layout and a diffable data source (iOS), `NSTableView` or `NSCollectionView` with a diffable data source (macOS); a snapshot is applied from the model's state, never patched by index paths.
- Navigation is the platform's container: `UINavigationController`, `UISplitViewController` (which also shapes the iPad), `UITabBarController`; on macOS an `NSSplitViewController` and the window's toolbar.
- The same accessibility holds: every control has an `accessibilityLabel`, text uses `UIFont.preferredFont(forTextStyle:)` with `adjustsFontForContentSizeCategory`, colours are the system's semantic ones or asset colours with dark variants.
- Main-thread work stays on the main actor: view controllers are `@MainActor` already; heavy work goes off it as [concurrency](help:concurrency) says, never by `DispatchQueue.main.async`.
- A native screen is rendered and asserted on as [render](help:render) says: the harness hosts the view controller in a window instead of a hosting controller.
