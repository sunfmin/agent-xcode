// swift-tools-version: 6.0
// What every app of ours would otherwise write for itself, kept once here: an
// app depends on this package at a commit of this repository, which is why its
// manifest is at the root, its code under swift/AgentXcodeRuntime.
import PackageDescription

let runtime = "swift/AgentXcodeRuntime"

let package = Package(
    name: "AgentXcodeRuntime",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [
        .library(name: "AgentXcodeRenderTesting", targets: ["AgentXcodeRenderTesting"]),
        .library(name: "AgentXcodeHTTP", targets: ["AgentXcodeHTTP"]),
    ],
    dependencies: [
        // The transport the client swift-openapi-generator writes calls through.
        .package(url: "https://github.com/apple/swift-openapi-runtime", from: "1.13.4")
    ],
    targets: [
        .target(name: "AgentXcodeRenderTesting", path: "\(runtime)/Sources/AgentXcodeRenderTesting"),
        .testTarget(
            name: "AgentXcodeRenderTestingTests",
            dependencies: ["AgentXcodeRenderTesting"],
            path: "\(runtime)/Tests/AgentXcodeRenderTestingTests"
        ),
        .target(
            name: "AgentXcodeHTTP",
            dependencies: [.product(name: "OpenAPIRuntime", package: "swift-openapi-runtime")],
            path: "\(runtime)/Sources/AgentXcodeHTTP"
        ),
        .testTarget(
            name: "AgentXcodeHTTPTests",
            dependencies: ["AgentXcodeHTTP"],
            path: "\(runtime)/Tests/AgentXcodeHTTPTests"
        ),
    ]
)
