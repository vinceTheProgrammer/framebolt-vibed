use egui::{Align2, Color32, RichText, Sense};
use egui_phosphor::regular as icon;
use framebolt_canvas::Camera2D;
use framebolt_document::glam::Vec2;

use crate::{
    callback::MyCallback,
    input::{CanvasInteractionState, handle_canvas_input},
    paint::{self, View},
    panels::{Panel, PanelContext, PanelId, Platform},
    skin,
    tools::ToolState,
    widgets,
};

#[derive(Default)]
pub struct CanvasPanel {
    camera: Camera2D,
    interaction_state: CanvasInteractionState,
    tools: ToolState,
    /// Viewport size the camera was last fitted to. While the user has not
    /// moved the view, the paper is refitted whenever the panel resizes.
    fitted_to: Option<Vec2>,
    navigated: bool,
}

impl Panel for CanvasPanel {
    fn id(&self) -> PanelId {
        PanelId::Canvas
    }

    fn title(&self) -> &'static str {
        "Canvas"
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext) {
        let size = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let viewport = Vec2::new(rect.width(), rect.height());
        let doc_size = {
            let doc = &ctx.shared.editor.doc;
            Vec2::new(doc.width as f32, doc.height as f32)
        };

        let resized = self.fitted_to != Some(viewport) && !self.navigated;
        if (resized || ctx.shared.fit_request) && rect.width() > 1.0 {
            self.camera.fit(doc_size, viewport, 32.0);
            self.fitted_to = Some(viewport);
            self.navigated = false;
            ctx.shared.fit_request = false;
        }
        let camera_before = (self.camera.position, self.camera.zoom, self.camera.rotation);

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(14, 15, 18));

        handle_canvas_input(
            ui,
            &mut self.camera,
            &mut self.interaction_state,
            &mut self.tools,
            &mut ctx.shared.editor,
            ctx.platform,
            rect,
            &response,
        );

        if (self.camera.position, self.camera.zoom, self.camera.rotation) != camera_before {
            self.navigated = true;
        }

        let editor = &ctx.shared.editor;
        let doc = &editor.doc;

        if let Some(s) = skin::current() {
            let paper = doc.paper();
            let view = View { camera: &self.camera, rect };
            let corners = [
                Vec2::new(paper.min.x, paper.max.y),
                Vec2::new(paper.max.x, paper.max.y),
                Vec2::new(paper.max.x, paper.min.y),
                Vec2::new(paper.min.x, paper.min.y),
            ]
            .map(|p| view.to_screen(p));
            s.canvas(&painter, rect, &corners);
        }

        // The paper comes from the GPU renderer when there is one, otherwise
        // from egui's painter (OpenGL fallback).
        match (ctx.shared.renderer.as_ref(), ctx.queue) {
            (Some(renderer), Some(queue)) => {
                let bg = doc.background;
                let color = [bg.r(), bg.g(), bg.b(), bg.a()].map(|c| c as f32 / 255.0);
                renderer.lock().update_camera(
                    queue,
                    &self.camera,
                    rect.width(),
                    rect.height(),
                    [doc.width as f32, doc.height as f32],
                    color,
                );
                painter.add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    MyCallback {
                        renderer: renderer.clone(),
                    },
                ));
            }
            _ => {
                paint::paint_paper(&painter, &View { camera: &self.camera, rect }, doc);
            }
        }

        let view = View {
            camera: &self.camera,
            rect,
        };
        paint::paint_frame(&painter, &view, editor);
        paint::paint_paper_border(&painter, &view, doc);
        paint::paint_selection(&painter, &view, editor, skin::accent());
        self.tools.paint_preview(&painter, &view, editor, skin::accent());

        if response.hovered() && !matches!(editor.tool, framebolt_document::Tool::Move) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        self.hud(ui, ctx, rect);
    }
}

impl CanvasPanel {
    /// Frame/layer readout and view buttons floating over the canvas.
    fn hud(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext, rect: egui::Rect) {
        let editor = &ctx.shared.editor;
        let painter = ui.painter_at(rect);

        // On a small touch screen the readout would collide with the zoom
        // buttons, and the top bar already shows the frame.
        if !(ctx.platform == Platform::Mobile && rect.width() < 560.0) {
            Self::readout(&painter, editor, rect);
        }
        self.view_buttons(ui, ctx, rect);
    }

    fn readout(painter: &egui::Painter, editor: &framebolt_document::Editor, rect: egui::Rect) {
        let layer = editor.current_layer();
        let mut info = format!(
            "Frame {} / {}   ·   {}",
            editor.frame + 1,
            editor.doc.frame_count,
            layer.name
        );
        if layer.locked {
            info.push_str("  (locked)");
        } else if !layer.visible {
            info.push_str("  (hidden)");
        }
        let galley = painter.layout_no_wrap(info, egui::FontId::proportional(12.5), Color32::from_gray(220));
        let pos = rect.left_top() + egui::vec2(10.0, 10.0);
        let bg = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(8.0, 4.0));
        let (pos, bg) = match skin::current() {
            Some(s) => {
                let offset = egui::vec2(12.0, 6.0);
                let bg = bg.expand2(egui::vec2(7.0, 3.0)).translate(offset);
                painter.add(s.plate(painter, bg, skin::State::default(), skin::Role::Hud, 2));
                (pos + offset, bg)
            }
            None => (pos, bg),
        };
        if skin::current().is_none() {
            painter.rect_filled(bg, 6.0, Color32::from_black_alpha(150));
        }
        painter.galley(pos, galley, Color32::WHITE);
    }

    /// Zoom and fit buttons in the top-right corner.
    fn view_buttons(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext, rect: egui::Rect) {
        let button = if ctx.platform == Platform::Mobile { 40.0 } else { 28.0 };
        let inset = if skin::current().is_some() { 18.0 } else { 10.0 };
        let area_pos = rect.right_top() + egui::vec2(-inset, inset.min(12.0));
        egui::Area::new(ui.id().with("canvas_hud"))
            .order(egui::Order::Foreground)
            .fixed_pos(area_pos)
            .pivot(Align2::RIGHT_TOP)
            .constrain_to(rect)
            .show(ui.ctx(), |ui| {
                let slot = ui.painter().add(egui::Shape::Noop);
                let frame = match skin::current() {
                    Some(_) => egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 4)),
                    None => egui::Frame::new()
                        .fill(Color32::from_black_alpha(150))
                        .corner_radius(8.0)
                        .inner_margin(4.0),
                };
                let shown = frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let center = Vec2::new(rect.width() * 0.5, rect.height() * 0.5);
                            let viewport = Vec2::new(rect.width(), rect.height());
                            if widgets::action_button(ui, icon::MINUS, "Zoom out", button).clicked() {
                                self.zoom_by(0.8, center, viewport);
                                self.navigated = true;
                            }
                            let zoom = format!("{:.0}%", self.camera.zoom * 100.0);
                            if ui
                                .add(egui::Button::new(RichText::new(zoom).monospace()).frame(false))
                                .on_hover_text("Reset to 100%")
                                .clicked()
                            {
                                self.camera.zoom = 1.0;
                                self.navigated = true;
                            }
                            if widgets::action_button(ui, icon::PLUS, "Zoom in", button).clicked() {
                                self.zoom_by(1.25, center, viewport);
                                self.navigated = true;
                            }
                            if widgets::action_button(ui, icon::CORNERS_OUT, "Fit to view (0)", button).clicked() {
                                ctx.shared.fit_request = true;
                            }
                            if self.camera.rotation.abs() > 0.001
                                && widgets::action_button(ui, icon::ARROW_COUNTER_CLOCKWISE, "Reset rotation", button)
                                    .clicked()
                            {
                                self.camera.rotation = 0.0;
                            }
                        });
                    });
                if let Some(s) = skin::current() {
                    let plate = s.plate(ui.painter(), shown.response.rect, skin::State::default(), skin::Role::Hud, 6);
                    ui.painter().set(slot, plate);
                }
            });
    }

    fn zoom_by(&mut self, factor: f32, pivot: Vec2, viewport: Vec2) {
        self.camera.apply(
            framebolt_canvas::CameraCommand {
                zoom_factor: factor,
                pivot,
                ..Default::default()
            },
            viewport,
        );
    }
}
