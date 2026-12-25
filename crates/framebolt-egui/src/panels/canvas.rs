use crate::{
    callback::MyCallback,
    input::handle_canvas_input,
    panels::{Panel, PanelContext, PanelId},
};

pub struct CanvasPanel {
    interaction_state: CanvasInteractionState,
}

pub struct CanvasInteractionState {
    pub rotation_pivot: Option<glam::Vec2>,
    pub last_touch_center: Option<egui::Pos2>,
}

impl Default for CanvasPanel {
    fn default() -> Self {
        Self {
            interaction_state: CanvasInteractionState {
                rotation_pivot: None,
                last_touch_center: None,
            },
        }
    }
}

impl Panel for CanvasPanel {
    fn id(&self) -> PanelId {
        PanelId::Canvas
    }

    fn title(&self) -> &'static str {
        "Canvas"
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext) {
        let (Some(renderer), Some(queue)) = (ctx.shared.renderer.as_ref(), ctx.queue) else {
            show_canvas_unavailable(ui);
            return;
        };

        let size = ui.available_size();

        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::drag());

        handle_canvas_input(
            ui,
            renderer.clone(),
            &mut self.interaction_state,
            ctx.platform,
            rect,
            &response,
        );

        let ppp = ui.ctx().pixels_per_point();

        {
            let mut renderer_guard = renderer.lock();

            renderer_guard.update_camera(queue, rect.width() * ppp, rect.height() * ppp);
        }

        let callback = egui_wgpu::Callback::new_paint_callback(
            rect,
            MyCallback {
                renderer: renderer.clone(),
            },
        );

        ui.painter().add(callback);
    }
}

/// Shown instead of the canvas when there is no wgpu device, i.e. when the app
/// fell back to the OpenGL renderer because no compatible GPU was found.
fn show_canvas_unavailable(ui: &mut egui::Ui) {
    ui.centered_and_justified(|ui| {
        ui.label(
            "The canvas needs a GPU with Metal, Vulkan, DirectX 12 or OpenGL ES 3 support, \
             and none was found.\n\
             Framebolt is running in compatibility mode without it.",
        );
    });
}
