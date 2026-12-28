use egui::Vec2;
use egui_phosphor::regular as icon;
use framebolt_document::{Rgba, Tool};

use crate::{
    panels::{Panel, PanelContext, PanelId, Platform},
    skin, theme, widgets,
};

#[derive(Default)]
pub struct ToolsPanel;

pub fn tool_icon(tool: Tool) -> &'static str {
    match tool {
        Tool::Brush => icon::PAINT_BRUSH,
        Tool::Eraser => icon::ERASER,
        Tool::Fill => icon::PAINT_BUCKET,
        Tool::Eyedropper => icon::EYEDROPPER,
        Tool::Move => icon::ARROWS_OUT_CARDINAL,
        Tool::Rotate => icon::ARROWS_CLOCKWISE,
        Tool::Scale => icon::ARROWS_OUT,
        Tool::Rectangle => icon::RECTANGLE,
        Tool::Ellipse => icon::CIRCLE,
        Tool::Lasso => icon::LASSO,
    }
}

impl Panel for ToolsPanel {
    fn id(&self) -> PanelId {
        PanelId::Tools
    }

    fn title(&self) -> &'static str {
        "Tools"
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext) {
        let touch = ctx.platform == Platform::Mobile;
        let style = skin::current().map(|s| s.metrics());
        let button = if touch { 46.0 } else { style.map_or(36.0, |m| m.tool) };
        let gap = style.map_or(4.0, |m| m.tool_gap);
        let available = ui.available_size();
        let editor = &mut ctx.shared.editor;

        // A short, wide panel becomes a horizontal toolbar.
        let horizontal = available.y < button * 2.5 && available.x > available.y;
        let show_tool = |ui: &mut egui::Ui, editor: &mut framebolt_document::Editor, tool: Tool| {
            let tip = format!("{} ({})", tool.name(), tool.shortcut());
            if widgets::icon_button(ui, tool_icon(tool), &tip, editor.tool == tool, button).clicked() {
                editor.tool = tool;
            }
        };

        if horizontal {
            egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tool in Tool::ALL {
                        show_tool(ui, editor, tool);
                    }
                    skin::separator(ui);
                    color_pair(ui, &mut editor.stroke_color, &mut editor.fill_color, button);
                });
            });
            return;
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            let columns = (((ui.available_width() + gap) / (button + gap)).floor() as usize).clamp(1, 5);
            let spacing = ui.spacing().item_spacing;
            if skin::current().is_some_and(|s| s.honeycomb()) {
                let cells = widgets::honeycomb(ui, Tool::ALL.len(), button, gap, 5);
                for (tool, rect) in Tool::ALL.into_iter().zip(cells) {
                    let tip = format!("{} ({})", tool.name(), tool.shortcut());
                    if widgets::icon_button_at(ui, rect, tool_icon(tool), &tip, editor.tool == tool).clicked() {
                        editor.tool = tool;
                    }
                }
            } else {
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                egui::Grid::new("tool_grid")
                    .spacing([gap, gap])
                    .min_col_width(button)
                    .show(ui, |ui| {
                    for (i, tool) in Tool::ALL.into_iter().enumerate() {
                        show_tool(ui, editor, tool);
                        if (i + 1) % columns == 0 {
                            ui.end_row();
                        }
                    }
                });
            }
            if skin::current().is_some() {
                ui.spacing_mut().item_spacing = spacing;
            }

            ui.add_space(8.0);
            skin::separator(ui);
            if columns >= 3 {
                theme::section_heading(ui, "Colour");
            }
            color_pair(ui, &mut editor.stroke_color, &mut editor.fill_color, button);

            if columns >= 2 {
                ui.add_space(4.0);
                tool_size_slider(ui, editor);
            }
        });
    }
}

/// Overlapping stroke (front) and fill (back) swatches, plus a swap button.
pub fn color_pair(ui: &mut egui::Ui, stroke: &mut Rgba, fill: &mut Rgba, size: f32) {
    let swatch = Vec2::splat(size * 0.8);
    // Stack the swatches in narrow strips (the mobile tool bar).
    let narrow = ui.available_width() < swatch.x * 2.0 + 8.0;
    let swatches = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::splat(if skin::current().is_some() { 5.0 } else { 2.0 });
        widgets::color_picker_swatch(ui, stroke, swatch, "Stroke colour");
        widgets::color_picker_swatch(ui, fill, swatch, "Fill colour");
    };
    if narrow {
        ui.vertical_centered(swatches);
    } else {
        ui.horizontal(swatches);
    }
    let label = if narrow {
        icon::ARROWS_LEFT_RIGHT.to_string()
    } else {
        format!("{}  Swap", icon::ARROWS_LEFT_RIGHT)
    };
    let swap = |ui: &mut egui::Ui| {
        skin::small_button(ui, label)
            .on_hover_text("Swap stroke and fill colours")
            .clicked()
    };
    let clicked = if narrow { ui.vertical_centered(swap).inner } else { swap(ui) };
    if clicked {
        std::mem::swap(stroke, fill);
    }
}

/// Brush width or eraser radius, whichever the current tool uses.
pub fn tool_size_slider(ui: &mut egui::Ui, editor: &mut framebolt_document::Editor) {
    match editor.tool {
        Tool::Eraser => {
            skin::slider(ui, &mut editor.eraser_radius, 1.0..=200.0, true, false, "Radius");
        }
        Tool::Brush | Tool::Rectangle | Tool::Ellipse => {
            skin::slider(ui, &mut editor.brush_width, 0.5..=200.0, true, false, "Width");
        }
        _ => {}
    }
}
