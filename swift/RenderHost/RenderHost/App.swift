import SwiftUI

/// The app the iOS render tests run in: UIKit loads its accessibility only in an app, and a
/// screen gets real safe areas only on an app's scene.
@main
struct RenderHost: App {
    var body: some Scene {
        WindowGroup { Color.clear }
    }
}
