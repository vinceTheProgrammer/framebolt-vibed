use egui::RichText;
use egui_phosphor::regular as icon;
use framebolt_document::{Editor, Tool};

use crate::{
    panels::{Home, Panel, PanelContext, PanelId, PanelSpec, tools::tool_size_slider},
    skin, theme, widgets,
};

/// Tool options, selection, layer and document settings.
#[derive(Default)]
pub struct PropertiesPanel;

impl Panel for PropertiesPanel {
    fn spec(&self) -> PanelSpec {
        PanelSpec::new(PanelId::PROPERTIES, "Properties", icon::SLIDERS).home(Home::Right).min_size(egui::vec2(130.0, 100.0))
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext) {
        let editor = &mut ctx.shared.editor;
        let cue = widgets::ScrollCue::for_platform(ctx.platform);
        let out = cue
            .configure(egui::ScrollArea::vertical())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if skin::current().is_some() {
                    // Room for shadows and glows, and for the corner cuts.
                    ui.set_width((ui.available_width() - 6.0).max(0.0));
                }
                // A wide panel lays the sections out side by side.
                let columns = section_columns(ui.available_width());
                if columns == 1 {
                    sections(ui, editor, &[0, 1, 2, 3]);
                } else {
                    let groups: &[&[usize]] = match columns {
                        2 => &[&[0, 1], &[2, 3]],
                        3 => &[&[0], &[1, 2], &[3]],
                        _ => &[&[0], &[1], &[2], &[3]],
                    };
                    ui.columns(columns, |cols| {
                        for (ui, group) in cols.iter_mut().zip(groups) {
                            // Room between columns for shadows and glows.
                            ui.set_width((ui.available_width() - 10.0).max(0.0));
                            // Columns stretch their buttons; keep them their own size.
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| sections(ui, editor, group));
                        }
                    });
                }
            });
        widgets::scroll_hints(ui, &out, cue, false);
        skin::set_panel_scroll(ui.ctx(), PanelId::PROPERTIES, out.state.offset);
    }
}

/// How many columns of sections fit in `width`.
fn section_columns(width: f32) -> usize {
    match width {
        w if w >= 1120.0 => 4,
        w if w >= 840.0 => 3,
        w if w >= 520.0 => 2,
        _ => 1,
    }
}

/// The sections numbered in `which` (tool, selection, layer, document), one
/// under another.
fn sections(ui: &mut egui::Ui, editor: &mut Editor, which: &[usize]) {
    for (i, section) in which.iter().enumerate() {
        if i > 0 {
            skin::separator(ui);
        }
        match section {
            0 => tool_section(ui, editor),
            1 => selection_section(ui, editor),
            2 => layer_section(ui, editor),
            _ => document_section(ui, editor),
        }
    }
}

/// Show a widget on a copy of `value` and write it back with an undo
/// checkpoint at the start of each interaction.
fn undoable<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    get: impl Fn(&Editor) -> T,
    set: impl Fn(&mut Editor, T),
    widget: impl FnOnce(&mut egui::Ui, &mut T) -> egui::Response,
) -> egui::Response {
    let mut value = get(editor);
    let response = widget(ui, &mut value);
    if value != get(editor) {
        let id = response.id.with("undo_group");
        let in_progress = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if !in_progress {
            editor.checkpoint();
        }
        set(editor, value);
        editor.dirty = true;
        // Ask before `data_mut`: it holds the context lock that `has_focus` needs.
        let active = response.dragged() || response.has_focus();
        ui.data_mut(|d| d.insert_temp(id, active));
    } else if !response.dragged() && !response.has_focus() {
        ui.data_mut(|d| d.remove::<bool>(response.id.with("undo_group")));
    }
    response
}

fn tool_section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::section_heading(ui, "Tool");
    ui.label(RichText::new(editor.tool.name()).strong());
    ui.label(RichText::new(tool_hint(editor.tool)).small().weak());
    tool_size_slider(ui, editor);
    if matches!(editor.tool, Tool::Rectangle | Tool::Ellipse) {
        ui.horizontal(|ui| {
            skin::checkbox(ui, &mut editor.shape_stroke, "Outline");
            skin::checkbox(ui, &mut editor.shape_fill, "Fill");
        });
    }

    ui.add_space(4.0);
    egui::Grid::new("colours").num_columns(2).show(ui, |ui| {
        ui.label("Stroke");
        widgets::color_picker_swatch(ui, &mut editor.stroke_color, egui::vec2(48.0, 20.0), "Stroke colour");
        ui.end_row();
        ui.label("Fill");
        widgets::color_picker_swatch(ui, &mut editor.fill_color, egui::vec2(48.0, 20.0), "Fill colour");
        ui.end_row();
    });
    widgets::palette(ui, &mut editor.stroke_color, 20.0);
}

fn tool_hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Brush => "Draw freehand. End a stroke where it began to make a fillable shape.",
        Tool::Eraser => "Cuts strokes and removes shapes it touches.",
        Tool::Fill => "Fills a closed shape, recolours a stroke, or fills the background.",
        Tool::Eyedropper => "Picks the stroke colour. Shift-click picks the fill colour.",
        Tool::Move => "Drag shapes. Shift constrains to one axis.",
        Tool::Rotate => "Drag to rotate the selection. Shift snaps to 15°.",
        Tool::Scale => "Drag away from or towards the centre to resize.",
        Tool::Rectangle => "Drag to draw. Shift makes a square.",
        Tool::Ellipse => "Drag to draw. Shift makes a circle.",
        Tool::Lasso => "Draw around shapes to select them. Shift adds to the selection.",
    }
}

fn selection_section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::section_heading(ui, "Selection");
    editor.clamp();
    let count = editor.selection.len();
    if count == 0 {
        ui.label(RichText::new("Nothing selected. Use the lasso or move tool.").small().weak());
        if skin::button(ui, "Select all").clicked() {
            editor.select_all();
        }
        return;
    }
    ui.label(format!("{count} shape{} selected", if count == 1 { "" } else { "s" }));

    let editable = editor.layer_editable();
    ui.add_enabled_ui(editable, |ui| {
        ui.horizontal_wrapped(|ui| {
            if skin::button(ui, format!("{} Stroke colour", icon::PAINT_BRUSH)).on_hover_text("Apply the stroke colour and width").clicked() {
                let (color, width) = (editor.stroke_color, editor.brush_width);
                edit_selected(editor, |s| {
                    let scale = s.scale_factor().max(1e-3);
                    if let Some(stroke) = &mut s.stroke {
                        stroke.color = color;
                        stroke.width = width / scale;
                    }
                });
            }
            if skin::button(ui, format!("{} Fill colour", icon::PAINT_BUCKET)).clicked() {
                let fill = editor.fill_color;
                edit_selected(editor, |s| {
                    if s.is_closed() {
                        s.fill = Some(fill);
                    }
                });
            }
            if skin::button(ui, "Remove fill").clicked() {
                edit_selected(editor, |s| s.fill = None);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if skin::button(ui, format!("{} Duplicate", icon::COPY)).clicked() {
                duplicate_selection(editor);
            }
            if skin::button(ui, format!("{} Forward", icon::ARROW_UP)).on_hover_text("Bring to front").clicked() {
                reorder_selection(editor, true);
            }
            if skin::button(ui, format!("{} Back", icon::ARROW_DOWN)).on_hover_text("Send to back").clicked() {
                reorder_selection(editor, false);
            }
            if skin::button(ui, format!("{} Delete", icon::TRASH)).clicked() {
                editor.delete_selection();
            }
        });
    });
}

fn edit_selected(editor: &mut Editor, f: impl Fn(&mut framebolt_document::Shape)) {
    editor.checkpoint();
    let selection = editor.selection.clone();
    if let Some(d) = editor.drawing_mut() {
        for i in selection {
            if let Some(s) = d.shapes.get_mut(i) {
                f(s);
            }
        }
    }
}

fn duplicate_selection(editor: &mut Editor) {
    editor.checkpoint();
    let mut selection = editor.selection.clone();
    selection.sort_unstable();
    let Some(d) = editor.drawing_mut() else { return };
    let offset = framebolt_document::glam::Affine2::from_translation([20.0, -20.0].into());
    let start = d.shapes.len();
    for &i in &selection {
        let mut copy = d.shapes[i].clone();
        copy.apply_transform(offset);
        d.shapes.push(copy);
    }
    let end = d.shapes.len();
    editor.selection = (start..end).collect();
}

fn reorder_selection(editor: &mut Editor, to_front: bool) {
    editor.checkpoint();
    let mut selection = editor.selection.clone();
    selection.sort_unstable();
    let Some(d) = editor.drawing_mut() else { return };
    let picked: Vec<_> = selection.iter().map(|&i| d.shapes[i].clone()).collect();
    for &i in selection.iter().rev() {
        d.shapes.remove(i);
    }
    let n = picked.len();
    if to_front {
        let start = d.shapes.len();
        d.shapes.extend(picked);
        editor.selection = (start..start + n).collect();
    } else {
        d.shapes.splice(0..0, picked);
        editor.selection = (0..n).collect();
    }
}

fn layer_section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::section_heading(ui, "Layer");
    let layer = editor.layer;
    undoable(
        ui,
        editor,
        |e| e.doc.layers[layer].name.clone(),
        |e, v| e.doc.layers[layer].name = v,
        |ui, v| skin::text_field(ui, v),
    );
    undoable(
        ui,
        editor,
        |e| e.doc.layers[layer].opacity,
        |e, v| e.doc.layers[layer].opacity = v,
        |ui, v| skin::slider(ui, v, 0.0..=1.0, false, true, "Opacity"),
    );
    ui.horizontal(|ui| {
        undoable(ui, editor, |e| e.doc.layers[layer].visible, |e, v| e.doc.layers[layer].visible = v, |ui, v| skin::checkbox(ui, v, "Visible"));
        undoable(ui, editor, |e| e.doc.layers[layer].locked, |e, v| e.doc.layers[layer].locked = v, |ui, v| skin::checkbox(ui, v, "Locked"));
    });

    theme::section_heading(ui, "Onion skin");
    ui.horizontal(|ui| {
        skin::checkbox(ui, &mut editor.onion_skin, "Show");
        ui.add_enabled_ui(editor.onion_skin, |ui| {
            skin::drag_value(ui, egui::DragValue::new(&mut editor.onion_frames).range(1..=5).suffix(" keys"))
        });
    });
}

fn document_section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::section_heading(ui, "Document");
    egui::Grid::new("document").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label("Size");
        ui.horizontal(|ui| {
            undoable(ui, editor, |e| e.doc.width, |e, v| e.doc.width = v, |ui, v| skin::drag_value(ui, egui::DragValue::new(v).range(16..=7680)));
            ui.label("×");
            undoable(ui, editor, |e| e.doc.height, |e, v| e.doc.height = v, |ui, v| skin::drag_value(ui, egui::DragValue::new(v).range(16..=4320)));
        });
        ui.end_row();
        ui.label("Frame rate");
        undoable(ui, editor, |e| e.doc.fps, |e, v| e.doc.fps = v, |ui, v| skin::drag_value(ui, egui::DragValue::new(v).range(1..=120).suffix(" fps")));
        ui.end_row();
        ui.label("Length");
        undoable(
            ui,
            editor,
            |e| e.doc.frame_count,
            |e, v| {
                e.doc.set_frame_count(v);
                e.clamp();
            },
            |ui, v| skin::drag_value(ui, egui::DragValue::new(v).range(1..=10000).suffix(" frames")),
        );
        ui.end_row();
        ui.label("");
        ui.label(RichText::new(format!("{:.2} s", editor.doc.duration_secs())).weak());
        ui.end_row();
        ui.label("Background");
        let mut bg = editor.doc.background;
        let before = bg;
        widgets::color_picker_swatch(ui, &mut bg, egui::vec2(48.0, 20.0), "Background colour");
        if bg != before {
            editor.checkpoint();
            bg.0[3] = 255;
            editor.doc.background = bg;
        }
        ui.end_row();
    });
}
