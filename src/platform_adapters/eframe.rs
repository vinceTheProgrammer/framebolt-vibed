use framebolt_egui::renderer::RenderContext;

use crate::FrameboltApp;

pub struct FrameboltEframeAdapter {
    pub app: FrameboltApp,
}

impl eframe::App for FrameboltEframeAdapter {
    fn update(
        &mut self,
        ctx: &egui::Context,
        frame: &mut eframe::Frame,
    ) {
        // No wgpu render state means eframe is running on its OpenGL (glow)
        // fallback renderer.
        let render = frame.wgpu_render_state().map(|render_state| RenderContext {
            device: &render_state.device,
            queue: &render_state.queue,
            target_format: render_state.target_format,
        });

        self.app.render(ctx, render.as_ref());
    }
}