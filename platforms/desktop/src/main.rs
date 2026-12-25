mod error_dialog;

use framebolt::{FrameboltApp, platform_adapters::eframe::FrameboltEframeAdapter};

fn main() {
    if let Err(err) = run() {
        eprintln!("Framebolt failed to start: {err}");

        error_dialog::show(
            "Framebolt could not start",
            &format!(
                "{err}\n\nIf this mentions an adapter or GPU, your graphics driver may not \
                 support Metal, Vulkan, DirectX 12 or OpenGL."
            ),
        );

        std::process::exit(1);
    }
}

fn run() -> Result<(), eframe::Error> {
    let renderer = choose_renderer();

    let options = eframe::NativeOptions {
        renderer,
        ..Default::default()
    };

    let app = FrameboltApp::new();

    eframe::run_native(
        "Framebolt",
        options,
        Box::new(|cc| {
            app.configure_egui(&cc.egui_ctx);

            Ok(Box::new(FrameboltEframeAdapter { app }))
        }),
    )
}

/// Use wgpu when a GPU adapter is available, otherwise fall back to eframe's
/// OpenGL (glow) renderer, which also works on machines without Metal/Vulkan
/// such as many macOS VMs. The wgpu canvas is unavailable in that mode.
///
/// `FRAMEBOLT_RENDERER=wgpu` or `=glow` overrides the check.
fn choose_renderer() -> eframe::Renderer {
    match std::env::var("FRAMEBOLT_RENDERER").as_deref() {
        Ok("wgpu") => return eframe::Renderer::Wgpu,
        Ok("glow") => return eframe::Renderer::Glow,
        _ => {}
    }

    if has_wgpu_adapter() {
        eframe::Renderer::Wgpu
    } else {
        eprintln!(
            "Framebolt: no compatible GPU adapter found for wgpu; \
             falling back to the OpenGL renderer (canvas disabled)."
        );
        eframe::Renderer::Glow
    }
}

/// Probe for an adapter the same way eframe's wgpu backend will look for one.
fn has_wgpu_adapter() -> bool {
    use eframe::{egui_wgpu::WgpuSetupCreateNew, wgpu};

    let setup = WgpuSetupCreateNew::default();
    let instance = wgpu::Instance::new(&setup.instance_descriptor);

    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: setup.power_preference,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .is_ok()
}
