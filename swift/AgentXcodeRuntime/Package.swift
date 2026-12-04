// swift-tools-version: 6.0
// What every app of ours would otherwise write for itself, kept once here: an
// app depends on this package at a commit.
import PackageDescription

let package = Package(
    name: "AgentXcodeRuntime",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [
        .library(name: "AgentXcodeRenderTesting", targets: ["AgentXcodeRenderTesting"])
    ],
    targets: [
        .target(name: "AgentXcodeRenderTesting"),
        .testTarget(
            name: "AgentXcodeRenderTestingTests",
            dependencies: ["AgentXcodeRenderTesting"]
        ),
    ]
)
