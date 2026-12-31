use egui_phosphor::regular as icon;
use framebolt_document::Tool;

use crate::{
    panels::{Home, Panel, PanelContext, PanelId, PanelSpec, Platform},
    skin, widgets,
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
    fn spec(&self) -> PanelSpec {
        PanelSpec::new(PanelId::TOOLS, "Tools", icon::TOOLBOX).home(Home::Left).min_size(egui::vec2(36.0, 36.0))
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext) {
        let touch = ctx.platform == Platform::Mobile;
        let cue = widgets::ScrollCue::for_platform(ctx.platform);
        let style = skin::current().map(|s| s.metrics());
        let button = if touch { 46.0 } else { style.map_or(36.0, |m| m.tool) };
        let gap = style.map_or(4.0, |m| m.tool_gap);
        let available = ui.available_size();
        let editor = &mut ctx.shared.editor;

        // A short, wide panel becomes a horizontal toolbar.
        let horizontal = available.y < button * 2.5 && available.x > available.y;

        // The least room the tools need: one column of buttons when the
        // panel is tall, one row when it's wide, plus a scroll bar if they
        // don't all fit. The desktop dock keeps the panel at least this big.
        let n = Tool::ALL.len() as f32;
        let bar = if cue == widgets::ScrollCue::Bar { ui.spacing().scroll.allocated_width() } else { 0.0 };
        let column = 4.0 + n * button + (n - 1.0) * gap;
        let row = n * button + (n - 1.0) * ui.spacing().item_spacing.x;
        let least = egui::vec2(
            button + if column > available.y { bar } else { 0.0 },
            button + if row > available.x { bar } else { 0.0 },
        );
        crate::panels::report_least_size(ui.ctx(), PanelId::TOOLS, least);
        let show_tool = |ui: &mut egui::Ui, editor: &mut framebolt_document::Editor, tool: Tool| {
            let tip = format!("{} ({})", tool.name(), tool.shortcut());
            if widgets::icon_button(ui, tool_icon(tool), &tip, editor.tool == tool, button).clicked() {
                editor.tool = tool;
            }
        };

        if horizontal {
            let out = cue.configure(egui::ScrollArea::horizontal()).auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tool in Tool::ALL {
                        show_tool(ui, editor, tool);
                    }
                });
            });
            widgets::scroll_hints(ui, &out, cue, false);
            skin::set_panel_scroll(ui.ctx(), PanelId::TOOLS, out.state.offset);
            return;
        }

        let out = cue.configure(egui::ScrollArea::vertical()).auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            // As many columns as fit, balanced so the last row isn't nearly
            // empty; then the buttons grow into spare room: a little on
            // desktop, where a mouse needs no big targets; up to half again
            // on touch.
            let count = Tool::ALL.len();
            let fit = (((ui.available_width() + gap) / (button + gap)).floor() as usize).clamp(1, count);
            let rows = count.div_ceil(fit);
            let columns = count.div_ceil(rows);
            let across = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
            let down = (available.y - 12.0 - gap * (rows as f32 - 1.0)) / rows as f32;
            let grow = if touch { 1.5 } else { 1.15 };
            let button = across.min(down).clamp(button, button * grow).floor();
            let show_tool = |ui: &mut egui::Ui, editor: &mut framebolt_document::Editor, tool: Tool| {
                let tip = format!("{} ({})", tool.name(), tool.shortcut());
                if widgets::icon_button(ui, tool_icon(tool), &tip, editor.tool == tool, button).clicked() {
                    editor.tool = tool;
                }
            };
            let spacing = ui.spacing().item_spacing;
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
            if skin::current().is_some() {
                ui.spacing_mut().item_spacing = spacing;
            }
        });
        widgets::scroll_hints(ui, &out, cue, false);
        skin::set_panel_scroll(ui.ctx(), PanelId::TOOLS, out.state.offset);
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
