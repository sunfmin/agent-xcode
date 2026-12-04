// swift-tools-version: 6.0
// What {{Name}} decides: no SwiftUI, UIKit or AppKit, so `swift test` runs it on the host
// (`agent-xcode help shape`). Its platforms are project.yml's deployment targets.
import PackageDescription

let package = Package(
    name: "{{Name}}Kit",
    platforms: [.iOS("{{min_ios}}"), .macOS("{{min_macos}}")],
    products: [.library(name: "{{Name}}Kit", targets: ["{{Name}}Kit"])],
{{#api}}
    dependencies: [
        // The backend's transport, at the revision project.yml pins, and the generator that
        // makes the client from openapi.json at each build (`agent-xcode help backend`).
        .package(url: "{{runtime_url}}", revision: "{{runtime}}"),
        .package(url: "https://github.com/apple/swift-openapi-generator", from: "1.14.4"),
        .package(url: "https://github.com/apple/swift-openapi-runtime", from: "1.13.4"),
    ],
    targets: [
        .target(
            name: "{{Name}}Kit",
            dependencies: [
                .product(name: "OpenAPIRuntime", package: "swift-openapi-runtime"),
                .product(name: "AgentXcodeHTTP", package: "agent-xcode"),
            ],
            plugins: [.plugin(name: "OpenAPIGenerator", package: "swift-openapi-generator")]
        ),
        .testTarget(
            name: "{{Name}}KitTests",
            dependencies: ["{{Name}}Kit", .product(name: "AgentXcodeHTTP", package: "agent-xcode")]
        ),
    ]
{{/api}}
{{^api}}
    targets: [
        .target(name: "{{Name}}Kit"),
        .testTarget(name: "{{Name}}KitTests", dependencies: ["{{Name}}Kit"]),
    ]
{{/api}}
)
