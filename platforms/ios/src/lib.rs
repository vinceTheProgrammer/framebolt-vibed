//! iOS entry points. Everything here is iOS-only; on other targets this crate is empty.
#![cfg(target_os = "ios")]

use framebolt::{FrameboltApp, platform_adapters::eframe::FrameboltEframeAdapter};

/// Run Framebolt on the current (main) thread.
///
/// On iOS, winit takes over the process by calling `UIApplicationMain`,
/// so this only returns if eframe fails to start.
pub fn run() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    let framebolt_app = FrameboltApp::new();

    eframe::run_native(
        "Framebolt",
        options,
        Box::new(|cc| {
            framebolt_app.configure_egui(&cc.egui_ctx);

            Ok(Box::new(FrameboltEframeAdapter {
                app: framebolt_app,
            }))
        }),
    )
}

/// C entry point for hosting Framebolt from a Swift/Objective-C app
/// (e.g. the xtool project in `res/ios2`), linked as a static library.
#[unsafe(no_mangle)]
pub extern "C" fn start_rust_app() {
    if let Err(err) = run() {
        eprintln!("Framebolt failed to start: {err}");
    }
}
