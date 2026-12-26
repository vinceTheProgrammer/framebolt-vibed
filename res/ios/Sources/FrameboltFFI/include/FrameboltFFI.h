// C interface of the Rust static library built from platforms/ios
// (libframebolt_ios.a). Linked by the FrameboltFFI target in Package.swift.
#pragma once

/// Start Framebolt on the main thread. winit takes over the process with
/// UIApplicationMain, so this only returns if the app fails to start.
void start_rust_app(void);
