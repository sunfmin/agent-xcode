// swift-tools-version: 6.0
// What {{Name}} decides: no SwiftUI, UIKit or AppKit, so `swift test` runs it on the host
// (`agent-xcode help shape`). Its platforms are project.yml's deployment targets.
import PackageDescription

let package = Package(
    name: "{{Name}}Kit",
    platforms: [.iOS("{{min_ios}}"), .macOS("{{min_macos}}")],
    products: [.library(name: "{{Name}}Kit", targets: ["{{Name}}Kit"])],
    targets: [
        .target(name: "{{Name}}Kit"),
        .testTarget(name: "{{Name}}KitTests", dependencies: ["{{Name}}Kit"]),
    ]
)
