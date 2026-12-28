//! Framebolt's look: a dark, low-contrast chrome so the artwork stands out,
//! with one warm accent colour.

use crate::skin;
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(255, 176, 46);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(120, 84, 26);

const BG_0: Color32 = Color32::from_rgb(18, 19, 22);
const BG_1: Color32 = Color32::from_rgb(27, 28, 32);
const BG_2: Color32 = Color32::from_rgb(36, 38, 43);
const BG_3: Color32 = Color32::from_rgb(48, 50, 57);
const TEXT: Color32 = Color32::from_rgb(214, 216, 222);

pub fn apply(ctx: &egui::Context, skin: Option<&dyn skin::Skin>) {
    if let Some(skin) = skin {
        skin::apply(ctx, skin);
        return;
    }
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        let mut v = Visuals::dark();
        v.panel_fill = BG_1;
        v.window_fill = BG_1;
        v.extreme_bg_color = BG_0;
        v.faint_bg_color = BG_2;
        v.code_bg_color = BG_0;
        v.window_stroke = Stroke::new(1.0_f32, BG_3);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.selection.bg_fill = ACCENT_DIM;
        v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        v.hyperlink_color = ACCENT;
        v.override_text_color = Some(TEXT);
        v.slider_trailing_fill = true;

        let radius = CornerRadius::same(6);
        v.widgets.noninteractive.bg_fill = BG_1;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BG_3);
        v.widgets.noninteractive.corner_radius = radius;
        v.widgets.inactive.bg_fill = BG_2;
        v.widgets.inactive.weak_bg_fill = BG_2;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.corner_radius = radius;
        v.widgets.hovered.bg_fill = BG_3;
        v.widgets.hovered.weak_bg_fill = BG_3;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(90));
        v.widgets.hovered.corner_radius = radius;
        v.widgets.active.bg_fill = ACCENT_DIM;
        v.widgets.active.weak_bg_fill = ACCENT_DIM;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        v.widgets.active.corner_radius = radius;
        v.widgets.open.bg_fill = BG_3;
        v.widgets.open.weak_bg_fill = BG_3;
        v.widgets.open.corner_radius = radius;
        style.visuals = v;

        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.spacing.window_margin = egui::Margin::same(12);
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.interact_size.y = 24.0;

        style.text_styles.insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Button, FontId::new(13.5, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
        style.text_styles.insert(TextStyle::Heading, FontId::new(17.0, FontFamily::Proportional));
    });
}

/// Bigger hit targets for touch screens.
pub fn apply_touch_spacing(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.spacing.interact_size.y = 36.0;
        style.spacing.button_padding = egui::vec2(10.0, 8.0);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.slider_width = 160.0;
    });
}

/// Small grey section heading used in side panels.
pub fn section_heading(ui: &mut egui::Ui, text: &str) {
    if skin::heading(ui, text) {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .small()
            .strong()
            .color(Color32::from_gray(140)),
    );
}
