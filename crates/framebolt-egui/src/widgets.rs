//! Small reusable widgets.

use egui::{Color32, Response, RichText, Sense, Stroke, Ui, Vec2};
use framebolt_document::Rgba;

use crate::{paint, theme};

/// A square icon button that can show a selected state.
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str, selected: bool, size: f32) -> Response {
    let text = RichText::new(icon).size(size * 0.55);
    let text = if selected { text.color(theme::ACCENT) } else { text };
    ui.add(
        egui::Button::new(text)
            .selected(selected)
            .min_size(Vec2::splat(size)),
    )
    .on_hover_text(tooltip)
}

/// An icon button without selection state.
pub fn action_button(ui: &mut Ui, icon: &str, tooltip: &str, size: f32) -> Response {
    icon_button(ui, icon, tooltip, false, size)
}

/// Same as [`action_button`], but greyed out when `enabled` is false.
pub fn action_button_enabled(
    ui: &mut Ui,
    enabled: bool,
    icon: &str,
    tooltip: &str,
    size: f32,
) -> Response {
    ui.add_enabled_ui(enabled, |ui| action_button(ui, icon, tooltip, size))
        .inner
}

/// Draws a colour swatch with a checkerboard for transparency.
pub fn swatch(ui: &mut Ui, color: Rgba, size: Vec2, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if color.a() < 255 {
            let half = rect.size() / 2.0;
            for (i, (x, y)) in [(0.0, 0.0), (1.0, 1.0)].into_iter().enumerate() {
                let _ = i;
                let r = egui::Rect::from_min_size(rect.min + egui::vec2(x * half.x, y * half.y), half);
                painter.rect_filled(r, 0.0, Color32::from_gray(200));
            }
            for (x, y) in [(1.0, 0.0), (0.0, 1.0)] {
                let r = egui::Rect::from_min_size(rect.min + egui::vec2(x * half.x, y * half.y), half);
                painter.rect_filled(r, 0.0, Color32::from_gray(120));
            }
        }
        painter.rect_filled(rect, 4.0, paint::color(color));
        let stroke = if selected {
            Stroke::new(2.0_f32, theme::ACCENT)
        } else if response.hovered() {
            Stroke::new(1.0_f32, Color32::WHITE)
        } else {
            Stroke::new(1.0_f32, Color32::from_gray(70))
        };
        painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
    }
    response
}

/// A swatch that opens a colour picker when clicked.
pub fn color_picker_swatch(ui: &mut Ui, color: &mut Rgba, size: Vec2, tooltip: &str) -> Response {
    let response = swatch(ui, *color, size, false).on_hover_text(tooltip);
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 200.0;
            let mut c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), color.a());
            if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::OnlyBlend) {
                *color = Rgba(c.to_srgba_unmultiplied());
            }
            ui.separator();
            palette(ui, color, 18.0);
        });
    response
}

pub const PALETTE: [Rgba; 18] = [
    Rgba([20, 20, 24, 255]),
    Rgba([88, 90, 98, 255]),
    Rgba([170, 172, 180, 255]),
    Rgba([255, 255, 255, 255]),
    Rgba([232, 72, 72, 255]),
    Rgba([255, 140, 60, 255]),
    Rgba([255, 196, 64, 255]),
    Rgba([250, 230, 120, 255]),
    Rgba([120, 200, 90, 255]),
    Rgba([40, 150, 110, 255]),
    Rgba([70, 190, 220, 255]),
    Rgba([60, 110, 220, 255]),
    Rgba([120, 80, 200, 255]),
    Rgba([220, 110, 200, 255]),
    Rgba([255, 205, 180, 255]),
    Rgba([200, 140, 100, 255]),
    Rgba([120, 80, 50, 255]),
    Rgba([0, 0, 0, 0]),
];

/// A grid of preset colours. Returns true when one was picked.
pub fn palette(ui: &mut Ui, color: &mut Rgba, size: f32) -> bool {
    let mut picked = false;
    let columns = ((ui.available_width() + 4.0) / (size + 4.0)).floor().max(1.0) as usize;
    egui::Grid::new(ui.next_auto_id())
        .spacing(egui::vec2(4.0, 4.0))
        .min_col_width(size)
        .min_row_height(size)
        .show(ui, |ui| {
            for (i, c) in PALETTE.iter().enumerate() {
                let tooltip = if c.a() == 0 { "Transparent" } else { "Preset colour" };
                if swatch(ui, *c, Vec2::splat(size), *c == *color)
                    .on_hover_text(tooltip)
                    .clicked()
                {
                    *color = *c;
                    picked = true;
                }
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
    picked
}
