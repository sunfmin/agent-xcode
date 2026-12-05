import XCTest

/// The App Store's screenshots: `agent-xcode store shots` runs this, the
/// scheme {{Name}}Screenshots's one test, on each display's simulator,
/// giving the locales and the scenes to take and where to write them
/// (`agent-xcode store shots --help`). The gate never runs it.
final class StoreScreenshots: XCTestCase {
    @MainActor
    func testTakesEachSceneInEachLocale() throws {
        let environment = ProcessInfo.processInfo.environment
        guard let shots = environment["AGENT_XCODE_SHOTS"] else {
            throw XCTSkip("`agent-xcode store shots` runs this, giving AGENT_XCODE_SHOTS")
        }
        let locales = (environment["AGENT_XCODE_LOCALES"] ?? "").split(separator: ",").map(String.init)
        let scenes = (environment["AGENT_XCODE_SCENES"] ?? "").split(separator: ",").map(String.init)
        for locale in locales {
            let folder = URL(fileURLWithPath: shots).appendingPathComponent(locale)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            for scene in scenes {
                let app = XCUIApplication()
                app.launchArguments = ["-AppleLanguages", "(\(locale))", "-AppleLocale", locale.replacingOccurrences(of: "-", with: "_")]
                app.launch()
                XCTAssertTrue(show(scene, in: app), "no scene \(scene) here: add it to show(_:in:), or take it out of store/screenshots.toml")
                let png = XCUIScreen.main.screenshot().pngRepresentation
                try png.write(to: folder.appendingPathComponent("\(scene).png"))
                app.terminate()
            }
        }
    }

    /// Brings `scene`, a name store/screenshots.toml lists, on screen in
    /// `app`, just launched: whether it knows the scene.
    @MainActor
    private func show(_ scene: String, in app: XCUIApplication) -> Bool {
        switch scene {
        case "counter":
            return app.buttons["counter.add"].waitForExistence(timeout: 10)
        case "counted":
            guard app.buttons["counter.add"].waitForExistence(timeout: 10) else { return false }
            for _ in 0..<3 {
                app.buttons["counter.add"].tap()
            }
            return true
        default:
            return false
        }
    }
}
