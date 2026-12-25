//! Modal dialogs: new project, open, save as, export, and export progress.
//!
//! File paths are typed rather than picked with a native dialog so the same
//! UI works on every platform, mobile included.

use std::path::{Path, PathBuf};

use egui::{Align, Layout, RichText};
use framebolt_document::Document;
use framebolt_media::{ExportFormat, ExportHandle, ExportSettings, ExportState, available_formats};

use crate::{app::SharedApp, theme};

pub enum Dialog {
    NewProject {
        width: u32,
        height: u32,
        fps: u32,
        frames: usize,
    },
    Open {
        path: String,
        error: Option<String>,
    },
    SaveAs {
        path: String,
        error: Option<String>,
    },
    Export(ExportForm),
}

pub struct ExportForm {
    pub path: String,
    pub format: ExportFormat,
    pub scale: f32,
    pub first: usize,
    pub last: usize,
    pub formats: Vec<(ExportFormat, Result<(), String>)>,
    pub error: Option<String>,
}

/// Where new files go by default.
pub fn default_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| PathBuf::from(home).join("Framebolt"))
        .unwrap_or_else(std::env::temp_dir)
}

fn project_stem(shared: &SharedApp) -> String {
    shared
        .editor
        .path
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "untitled".into())
}

impl Dialog {
    pub fn new_project(doc: &Document) -> Dialog {
        Dialog::NewProject {
            width: doc.width,
            height: doc.height,
            fps: doc.fps,
            frames: 24,
        }
    }

    pub fn open(shared: &SharedApp) -> Dialog {
        let path = shared
            .editor
            .path
            .clone()
            .unwrap_or_else(|| default_dir().join("untitled.framebolt"));
        Dialog::Open {
            path: path.display().to_string(),
            error: None,
        }
    }

    pub fn save_as(shared: &SharedApp) -> Dialog {
        let path = shared
            .editor
            .path
            .clone()
            .unwrap_or_else(|| default_dir().join("untitled.framebolt"));
        Dialog::SaveAs {
            path: path.display().to_string(),
            error: None,
        }
    }

    pub fn export(shared: &SharedApp) -> Dialog {
        let formats = available_formats();
        let format = formats
            .iter()
            .find(|(_, ok)| ok.is_ok())
            .map_or(ExportFormat::Mp4, |(f, _)| *f);
        let path = default_dir().join(format!("{}.{}", project_stem(shared), format.extension()));
        Dialog::Export(ExportForm {
            path: path.display().to_string(),
            format,
            scale: 1.0,
            first: 0,
            last: shared.editor.doc.frame_count - 1,
            formats,
            error: None,
        })
    }
}

/// Save to the current path, or ask for one.
pub fn save(shared: &mut SharedApp) {
    match shared.editor.path.clone() {
        Some(path) => {
            if let Err(e) = shared.editor.save_to(&path) {
                shared.dialog = Some(Dialog::SaveAs {
                    path: path.display().to_string(),
                    error: Some(e),
                });
            }
        }
        None => shared.dialog = Some(Dialog::save_as(shared)),
    }
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() && !dir.exists() => {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
        }
        _ => Ok(()),
    }
}

pub fn show(ctx: &egui::Context, shared: &mut SharedApp) {
    show_export_progress(ctx, shared);

    let Some(mut dialog) = shared.dialog.take() else {
        return;
    };

    let mut keep_open = true;
    let modal = egui::Modal::new(egui::Id::new("framebolt_dialog")).show(ctx, |ui| {
        ui.set_width(380.0_f32.min(ctx.content_rect().width() - 40.0));
        match &mut dialog {
            Dialog::NewProject {
                width,
                height,
                fps,
                frames,
            } => {
                ui.heading("New project");
                ui.add_space(6.0);
                if shared.editor.dirty {
                    ui.colored_label(theme::ACCENT, "Unsaved changes in the current project will be lost.");
                }
                egui::Grid::new("new_project").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label("Size");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(width).range(16..=7680).suffix(" px"));
                        ui.label("×");
                        ui.add(egui::DragValue::new(height).range(16..=4320).suffix(" px"));
                    });
                    ui.end_row();
                    ui.label("Presets");
                    ui.horizontal_wrapped(|ui| {
                        for (label, w, h) in [("1080p", 1920, 1080), ("720p", 1280, 720), ("Square", 1080, 1080), ("Vertical", 1080, 1920)] {
                            if ui.small_button(label).clicked() {
                                (*width, *height) = (w, h);
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Frame rate");
                    ui.add(egui::DragValue::new(fps).range(1..=120).suffix(" fps"));
                    ui.end_row();
                    ui.label("Length");
                    ui.add(egui::DragValue::new(frames).range(1..=10000).suffix(" frames"));
                    ui.end_row();
                });
                ui.add_space(8.0);
                buttons(ui, "Create", true, &mut keep_open, || {
                    let mut doc = Document::new(*width, *height, *fps);
                    doc.frame_count = (*frames).max(1);
                    shared.editor.new_document(doc);
                    shared.fit_request = true;
                    true
                });
            }

            Dialog::Open { path, error } => {
                ui.heading("Open project");
                ui.add_space(6.0);
                if shared.editor.dirty {
                    ui.colored_label(theme::ACCENT, "Unsaved changes in the current project will be lost.");
                }
                path_field(ui, path);
                error_label(ui, error);
                let p = PathBuf::from(path.trim());
                let mut err = None;
                buttons(ui, "Open", !path.trim().is_empty(), &mut keep_open, || {
                    match shared.editor.open(&p) {
                        Ok(()) => {
                            shared.fit_request = true;
                            true
                        }
                        Err(e) => {
                            err = Some(e);
                            false
                        }
                    }
                });
                if err.is_some() {
                    *error = err;
                }
            }

            Dialog::SaveAs { path, error } => {
                ui.heading("Save project");
                ui.add_space(6.0);
                path_field(ui, path);
                ui.label(RichText::new("Projects are saved as .framebolt files (JSON).").small().weak());
                error_label(ui, error);
                let mut p = PathBuf::from(path.trim());
                if p.extension().is_none() {
                    p.set_extension("framebolt");
                }
                let mut err = None;
                buttons(ui, "Save", !path.trim().is_empty(), &mut keep_open, || {
                    match ensure_parent(&p).and_then(|()| shared.editor.save_to(&p)) {
                        Ok(()) => true,
                        Err(e) => {
                            err = Some(e);
                            false
                        }
                    }
                });
                if err.is_some() {
                    *error = err;
                }
            }

            Dialog::Export(form) => export_form(ui, shared, form, &mut keep_open),
        }
    });

    if modal.should_close() {
        keep_open = false;
    }
    if keep_open && shared.dialog.is_none() {
        shared.dialog = Some(dialog);
    }
}

fn path_field(ui: &mut egui::Ui, path: &mut String) {
    ui.label("File");
    ui.add(egui::TextEdit::singleline(path).desired_width(f32::INFINITY));
}

fn error_label(ui: &mut egui::Ui, error: &Option<String>) {
    if let Some(e) = error {
        ui.colored_label(egui::Color32::from_rgb(240, 100, 100), e);
    }
}

/// Cancel / confirm row. `confirm` returns whether the dialog should close.
fn buttons(
    ui: &mut egui::Ui,
    confirm_label: &str,
    enabled: bool,
    keep_open: &mut bool,
    confirm: impl FnOnce() -> bool,
) {
    ui.add_space(8.0);
    let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        let confirm_button = egui::Button::new(RichText::new(confirm_label).strong()).fill(theme::ACCENT_DIM);
        let pressed_enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.add_enabled(enabled, confirm_button).clicked() || (enabled && pressed_enter)) && confirm() {
            *keep_open = false;
        }
        if ui.button("Cancel").clicked() {
            *keep_open = false;
        }
    });
}

fn export_form(ui: &mut egui::Ui, shared: &mut SharedApp, form: &mut ExportForm, keep_open: &mut bool) {
    let doc = &shared.editor.doc;
    ui.heading("Export animation");
    ui.add_space(6.0);

    egui::Grid::new("export_form").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Format");
        ui.vertical(|ui| {
            for (format, available) in &form.formats {
                let response = ui.add_enabled(
                    available.is_ok(),
                    egui::RadioButton::new(form.format == *format, format.label()),
                );
                if let Err(why) = available {
                    response.on_disabled_hover_text(why);
                } else if response.clicked() && form.format != *format {
                    form.format = *format;
                    let mut p = PathBuf::from(form.path.trim());
                    p.set_extension(format.extension());
                    form.path = p.display().to_string();
                }
            }
        });
        ui.end_row();

        ui.label("Size");
        ui.horizontal(|ui| {
            for (label, scale) in [("25%", 0.25), ("50%", 0.5), ("100%", 1.0), ("200%", 2.0)] {
                ui.selectable_value(&mut form.scale, scale, label);
            }
        });
        ui.end_row();
        ui.label("");
        let settings = settings_for(form);
        let (w, h) = settings.output_size(doc);
        ui.label(RichText::new(format!("{w} × {h} px at {} fps", doc.fps)).weak());
        ui.end_row();

        ui.label("Frames");
        ui.horizontal(|ui| {
            let max = doc.frame_count;
            let mut first = form.first + 1;
            let mut last = form.last + 1;
            ui.add(egui::DragValue::new(&mut first).range(1..=max));
            ui.label("to");
            ui.add(egui::DragValue::new(&mut last).range(1..=max));
            form.first = first.saturating_sub(1).min(max - 1);
            form.last = last.saturating_sub(1).clamp(form.first, max - 1);
            if ui.small_button("All").clicked() {
                form.first = 0;
                form.last = max - 1;
            }
        });
        ui.end_row();
    });

    ui.add_space(4.0);
    path_field(ui, &mut form.path);
    if form.format == ExportFormat::PngSequence {
        ui.label(RichText::new("Frames are written as name_0001.png, name_0002.png, …").small().weak());
    }
    error_label(ui, &form.error);

    let busy = shared.export.as_ref().is_some_and(|e| e.is_running());
    if busy {
        ui.label(RichText::new("Another export is still running.").weak());
    }
    let any_available = form.formats.iter().any(|(_, ok)| ok.is_ok());
    if !any_available {
        ui.colored_label(theme::ACCENT, "No export formats are available: the needed GStreamer plugins are missing.");
    }

    let settings = settings_for(form);
    let mut err = None;
    buttons(ui, "Export", any_available && !busy && !form.path.trim().is_empty(), keep_open, || {
        if let Err(e) = ensure_parent(&settings.path) {
            err = Some(e);
            return false;
        }
        shared.export = Some(ExportHandle::start(shared.editor.doc.clone(), settings));
        true
    });
    if err.is_some() {
        form.error = err;
    }
}

fn settings_for(form: &ExportForm) -> ExportSettings {
    ExportSettings {
        path: PathBuf::from(form.path.trim()),
        format: form.format,
        scale: form.scale,
        first_frame: form.first,
        last_frame: form.last,
    }
}

fn show_export_progress(ctx: &egui::Context, shared: &mut SharedApp) {
    let Some(export) = &shared.export else {
        return;
    };
    let state = export.state();
    let mut dismiss = false;

    egui::Window::new("Export")
        .id(egui::Id::new("export_progress"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
        .show(ctx, |ui| {
            ui.set_width(280.0);
            match &state {
                ExportState::Running { done, total } => {
                    ui.label(format!("Rendering frame {} of {total}…", (*done + 1).min(*total)));
                    ui.add(egui::ProgressBar::new(*done as f32 / (*total).max(1) as f32).show_percentage());
                    if ui.button("Cancel").clicked() {
                        export.cancel();
                    }
                }
                ExportState::Finished { path, frames } => {
                    ui.label(RichText::new("Export finished").strong().color(theme::ACCENT));
                    ui.label(format!("{frames} frames written to"));
                    ui.label(RichText::new(path.display().to_string()).monospace().small());
                    if ui.button("Close").clicked() {
                        dismiss = true;
                    }
                }
                ExportState::Failed(e) => {
                    ui.label(RichText::new("Export failed").strong().color(egui::Color32::from_rgb(240, 100, 100)));
                    ui.label(e);
                    if ui.button("Close").clicked() {
                        dismiss = true;
                    }
                }
                ExportState::Cancelled => {
                    ui.label("Export cancelled.");
                    if ui.button("Close").clicked() {
                        dismiss = true;
                    }
                }
            }
        });

    if dismiss {
        shared.export = None;
    }
}
