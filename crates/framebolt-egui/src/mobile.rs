//! Touch layout: a top bar with file actions and panel toggles, tools on the
//! left, properties on the right, the timeline at the bottom and the canvas
//! filling the rest.

use egui_phosphor::regular as icon;
use wgpu::Queue;

use crate::{
    app::SharedApp,
    dialogs::{self, Dialog},
    panels::{PanelContext, PanelId, PanelLocation, PanelRegistry, Platform},
    skin, theme, widgets,
};

#[derive(Debug, Clone, Copy)]
pub struct ShownPanels {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

const BUTTON: f32 = 44.0;

/// Room between the screen edge or a neighbouring panel and a skin's faceplate.
const GAP: f32 = 3.0;
/// Room between a faceplate's edge and the controls on it. Smaller than on
/// desktop: a phone has no space to spare. Scroll slots sit in this margin.
pub const INSET: f32 = 9.0;
/// Extra faceplate above and below the narrow tools panel's content, so its
/// corner bolts stay clear of the buttons.
const BOLT_ROOM: f32 = 10.0;

/// Frame for a side or bottom panel: the skin's backdrop, with the faceplate
/// drawn by [`show_panel`] inside it.
fn panel_frame(id: PanelId) -> Option<egui::Frame> {
    let s = skin::current()?;
    let mut margin = egui::Margin::same((GAP + INSET) as i8);
    if id == PanelId::Tools {
        margin.top += BOLT_ROOM as i8;
        margin.bottom += BOLT_ROOM as i8;
    }
    Some(egui::Frame::NONE.fill(s.palette().bg).inner_margin(margin))
}

/// Where a panel's faceplate goes, around its content.
fn plate_rect(content: egui::Rect, id: PanelId) -> egui::Rect {
    let plate = content.expand(INSET);
    if id == PanelId::Tools { plate.expand2(egui::vec2(0.0, BOLT_ROOM)) } else { plate }
}

fn show_panel(
    ui: &mut egui::Ui,
    panels: &mut PanelRegistry,
    id: PanelId,
    shared: &mut SharedApp,
    queue: Option<&Queue>,
    location: PanelLocation,
) {
    if let Some(panel) = panels.panel_mut(id) {
        let skinned = skin::current().filter(|_| id != PanelId::Canvas);
        skin::clear_panel_texture();
        if let Some(s) = skinned {
            let scroll = skin::panel_scroll(ui.ctx(), id);
            s.panel(ui.painter(), plate_rect(ui.max_rect(), id), id, scroll);
        }
        let mut panel_ctx = PanelContext {
            platform: Platform::Mobile,
            shared,
            panel_location: location,
            queue,
        };
        panel.ui(ui, &mut panel_ctx);
        if skinned.is_some() {
            // The content has scrolled for this frame by now.
            skin::rescroll_panel(ui.painter(), skin::panel_scroll(ui.ctx(), id));
        }
    }
}

pub fn show(
    ctx: &egui::Context,
    queue: Option<&Queue>,
    shared: &mut SharedApp,
    panels: &mut PanelRegistry,
    shown: &mut ShownPanels,
) {
    shared.begin_frame(ctx);

    // Bigger hit targets, applied again whenever the style changes (a skin
    // installs its own spacing).
    let styled = egui::Id::new("framebolt_touch_style");
    let style = skin::index() + 1;
    if ctx.data(|d| d.get_temp::<usize>(styled)) != Some(style) {
        theme::apply_touch_spacing(ctx);
        ctx.data_mut(|d| d.insert_temp(styled, style));
    }

    let skinned = skin::current();
    let mut top = egui::TopBottomPanel::top("mobile_top_bar").exact_height(BUTTON + 12.0);
    if skinned.is_some() {
        top = top.frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false);
    }
    top.show(ctx, |ui| {
        if let Some(s) = skin::current() {
            s.bar(ui.painter(), ui.max_rect().expand2(egui::vec2(8.0, 0.0)), true);
        }
        top_bar(ui, shared, shown)
    });

    // On a phone in landscape the canvas needs most of the room.
    let screen = ctx.content_rect();
    let extra = if skinned.is_some() { 2.0 * (GAP + INSET) } else { 0.0 };

    if shown.left {
        // With a skin the scroll slot sits in the margin, so the content only
        // needs the buttons (46) plus room for their shadows.
        let content = if skinned.is_some() { BUTTON + 8.0 } else { BUTTON + 24.0 };
        let mut panel = egui::SidePanel::left("tools_panel").resizable(false).exact_width(content + extra);
        if let Some(frame) = panel_frame(PanelId::Tools) {
            panel = panel.frame(frame).show_separator_line(false);
        }
        panel.show(ctx, |ui| show_panel(ui, panels, PanelId::Tools, shared, queue, PanelLocation::Left));
    }

    if shown.right {
        let mut panel = egui::SidePanel::right("properties_panel")
            .resizable(true)
            .default_width((screen.width() * 0.3).clamp(220.0, 300.0))
            .min_width(180.0);
        if let Some(frame) = panel_frame(PanelId::Properties) {
            panel = panel.frame(frame).show_separator_line(false);
        }
        panel.show(ctx, |ui| show_panel(ui, panels, PanelId::Properties, shared, queue, PanelLocation::Right));
    }

    if shown.bottom {
        let mut panel = egui::TopBottomPanel::bottom("timeline_panel")
            .resizable(true)
            .default_height((screen.height() * 0.36).clamp(140.0, 220.0) + extra)
            .min_height(130.0 + extra)
            .max_height(screen.height() * 0.5);
        if let Some(frame) = panel_frame(PanelId::Timeline) {
            panel = panel.frame(frame).show_separator_line(false);
        }
        panel.show(ctx, |ui| show_panel(ui, panels, PanelId::Timeline, shared, queue, PanelLocation::Bottom));
    }

    let mut frame = egui::Frame::NONE;
    if let Some(s) = skinned {
        frame = frame.fill(s.palette().bg).inner_margin(egui::Margin::same(GAP as i8));
    }
    egui::CentralPanel::default()
        .frame(frame)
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
            ui.separator();
            ui.menu_button(format!("{}  Style", icon::PALETTE), |ui| {
                for (i, name) in skin::NAMES.into_iter().enumerate() {
                    if ui.radio(skin::index() == i, name).clicked() {
                        skin::switch(ui.ctx(), i);
                        ui.close();
                    }
                }
            });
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
