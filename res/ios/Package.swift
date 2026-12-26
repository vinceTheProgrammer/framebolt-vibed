// swift-tools-version: 6.0

// The iOS host app for Framebolt: a few lines of Swift that start the Rust app
// (platforms/ios, built as the static library libframebolt_ios.a).
//
// Build and install it on a connected iPhone from Linux or macOS with
// scripts/ios/run.sh, which builds the Rust library, copies it to rust-lib/
// and runs `xtool dev`.

import Foundation
import PackageDescription

let rustLibDir = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent()
    .appendingPathComponent("rust-lib")
    .path

let package = Package(
    name: "framebolt",
    platforms: [
        .iOS(.v15),
    ],
    products: [
        // xtool builds the app from the package's single library product.
        .library(name: "framebolt", targets: ["Framebolt"]),
    ],
    targets: [
        .target(
            name: "Framebolt",
            dependencies: ["FrameboltFFI"]
        ),
        .target(
            name: "FrameboltFFI",
            linkerSettings: [
                .unsafeFlags(["-L", rustLibDir, "-lframebolt_ios"]),
                // System frameworks used by winit, wgpu and the Rust standard library.
                .linkedFramework("UIKit"),
                .linkedFramework("Foundation"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("QuartzCore"),
                .linkedFramework("Metal"),
                .linkedFramework("Security"),
                .linkedLibrary("objc"),
            ]
        ),
    ]
)
