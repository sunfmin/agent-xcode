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
        // WeChat's OpenSDK, which Tencent ships for CocoaPods and by hand only: an app's edition
        // that signs in with WeChat links it from here (`agent-xcode help accounts`). iOS only.
        .library(name: "WechatOpenSDK", targets: ["AgentXcodeWeChat"]),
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
        // The SDK as Tencent publishes it, pinned by its checksum (`swift package compute-checksum`);
        // a new version is a new URL and checksum here.
        .binaryTarget(
            name: "WechatOpenSDK",
            url: "https://dldir1.qq.com/WechatWebDev/opensdk/XCFramework/OpenSDK2.1.0.zip",
            checksum: "1f46ce001d14c9aaad598d6ebfd50ddb4113afa31e13a3fbf2366f0488ff1310"
        ),
        // What the SDK links beside it, as its podspec names them; on macOS, nothing.
        .target(
            name: "AgentXcodeWeChat",
            dependencies: [.target(name: "WechatOpenSDK", condition: .when(platforms: [.iOS]))],
            path: "\(runtime)/Sources/AgentXcodeWeChat",
            linkerSettings: [
                .linkedFramework("Security", .when(platforms: [.iOS])),
                .linkedFramework("UIKit", .when(platforms: [.iOS])),
                .linkedFramework("CoreGraphics", .when(platforms: [.iOS])),
                .linkedFramework("WebKit", .when(platforms: [.iOS])),
                .linkedLibrary("z", .when(platforms: [.iOS])),
                .linkedLibrary("sqlite3", .when(platforms: [.iOS])),
                .linkedLibrary("c++", .when(platforms: [.iOS])),
            ]
        ),
    ]
)
