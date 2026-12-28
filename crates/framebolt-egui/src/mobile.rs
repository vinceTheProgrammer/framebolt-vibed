//! Touch layout: a top bar with file actions and panel toggles, tools on the
//! left, properties on the right, the timeline at the bottom and the canvas
//! filling the rest.

use egui_phosphor::regular as icon;
use wgpu::Queue;

use crate::{
    app::SharedApp,
    dialogs::{self, Dialog},
    panels::{PanelContext, PanelId, PanelLocation, PanelRegistry, Platform},
    theme, widgets,
};

#[derive(Debug, Clone, Copy)]
pub struct ShownPanels {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

const BUTTON: f32 = 44.0;

fn show_panel(
    ui: &mut egui::Ui,
    panels: &mut PanelRegistry,
    id: PanelId,
    shared: &mut SharedApp,
    queue: Option<&Queue>,
    location: PanelLocation,
) {
    if let Some(panel) = panels.panel_mut(id) {
        let mut panel_ctx = PanelContext {
            platform: Platform::Mobile,
            shared,
            panel_location: location,
            queue,
        };
        panel.ui(ui, &mut panel_ctx);
    }
}

pub fn show(
    ctx: &egui::Context,
    queue: Option<&Queue>,
    shared: &mut SharedApp,
    panels: &mut PanelRegistry,
    shown: &mut ShownPanels,
) {
    let styled = egui::Id::new("framebolt_touch_style");
    if !ctx.data(|d| d.get_temp::<bool>(styled).unwrap_or(false)) {
        theme::apply_touch_spacing(ctx);
        ctx.data_mut(|d| d.insert_temp(styled, true));
    }

    shared.begin_frame(ctx);

    egui::TopBottomPanel::top("mobile_top_bar")
        .exact_height(BUTTON + 12.0)
        .show(ctx, |ui| top_bar(ui, shared, shown));

    if shown.left {
        egui::SidePanel::left("tools_panel")
            .resizable(false)
            .exact_width(BUTTON + 24.0)
            .show(ctx, |ui| show_panel(ui, panels, PanelId::Tools, shared, queue, PanelLocation::Left));
    }

    if shown.right {
        egui::SidePanel::right("properties_panel")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                show_panel(ui, panels, PanelId::Properties, shared, queue, PanelLocation::Right)
            });
    }

    if shown.bottom {
        egui::TopBottomPanel::bottom("timeline_panel")
            .resizable(true)
            .default_height(200.0)
            .min_height(130.0)
            .max_height(ctx.content_rect().height() * 0.5)
            .show(ctx, |ui| {
                show_panel(ui, panels, PanelId::Timeline, shared, queue, PanelLocation::Bottom)
            });
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| show_panel(ui, panels, PanelId::Canvas, shared, queue, PanelLocation::Center));

    dialogs::show(ctx, shared);
}

fn top_bar(ui: &mut egui::Ui, shared: &mut SharedApp, shown: &mut ShownPanels) {
    ui.horizontal_centered(|ui| {
        let menu = widgets::action_button(ui, icon::LIST, "Menu", BUTTON);
        egui::Popup::menu(&menu).show(|ui| {
            ui.set_min_width(200.0);
            if ui.button(format!("{}  New project", icon::FILE_PLUS)).clicked() {
                shared.dialog = Some(Dialog::new_project(&shared.editor.doc));
            }
            if ui.button(format!("{}  Open…", icon::FOLDER_OPEN)).clicked() {
                shared.dialog = Some(Dialog::open(shared));
            }
            if ui.button(format!("{}  Save", icon::FLOPPY_DISK)).clicked() {
                dialogs::save(shared);
            }
            if ui.button(format!("{}  Save as…", icon::FLOPPY_DISK)).clicked() {
                shared.dialog = Some(Dialog::save_as(shared));
            }
            ui.separator();
            if ui.button(format!("{}  Export animation…", icon::EXPORT)).clicked() {
                shared.dialog = Some(Dialog::export(shared));
            }
        });

        let editor = &mut shared.editor;
        if widgets::action_button_enabled(ui, editor.history.can_undo(), icon::ARROW_COUNTER_CLOCKWISE, "Undo", BUTTON).clicked() {
            editor.undo();
        }
        if widgets::action_button_enabled(ui, editor.history.can_redo(), icon::ARROW_CLOCKWISE, "Redo", BUTTON).clicked() {
            editor.redo();
        }
        let has_selection = !editor.selection.is_empty();
        if widgets::action_button_enabled(ui, has_selection, icon::TRASH, "Delete selection", BUTTON).clicked() {
            editor.delete_selection();
        }

        crate::skin::separator(ui);
        if widgets::icon_button(ui, icon::TOOLBOX, "Tools", shown.left, BUTTON).clicked() {
            shown.left = !shown.left;
        }
        if widgets::icon_button(ui, icon::FILM_STRIP, "Timeline", shown.bottom, BUTTON).clicked() {
            shown.bottom = !shown.bottom;
        }
        if widgets::icon_button(ui, icon::SLIDERS, "Properties", shown.right, BUTTON).clicked() {
            shown.right = !shown.right;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let editor = &mut shared.editor;
            let play = if editor.playing { icon::PAUSE } else { icon::PLAY };
            if widgets::icon_button(ui, play, "Play / pause", editor.playing, BUTTON).clicked() {
                editor.toggle_playback();
            }
            ui.label(
                egui::RichText::new(format!("{} / {}", editor.frame + 1, editor.doc.frame_count))
                    .monospace(),
            );
            if widgets::icon_button(ui, icon::GHOST, "Onion skin", editor.onion_skin, BUTTON).clicked() {
                editor.onion_skin = !editor.onion_skin;
            }
        });
    });
}
