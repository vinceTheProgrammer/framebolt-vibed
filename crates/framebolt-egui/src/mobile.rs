//! Touch layout: a top bar with file actions and panel toggles, tools on the
//! left, properties on the right, the timeline at the bottom and the canvas
//! filling the rest. In portrait and on small phones the timeline spans the
//! whole width; on a narrow screen Properties opens over the canvas.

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
pub const INSET: f32 = 13.0;
/// From a panel's content to the edge of the plate under it; the faceplate's
/// frame is the rest of [`INSET`].
pub const PLATE_PAD: f32 = 3.0;

/// Frame for a side or bottom panel: the skin's backdrop, with the faceplate
/// drawn by [`show_panel`] inside it.
fn panel_frame() -> Option<egui::Frame> {
    let s = skin::current()?;
    Some(egui::Frame::NONE.fill(s.palette().bg).inner_margin(egui::Margin::same((GAP + INSET) as i8)))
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
            let content = ui.max_rect();
            s.panel(ui.painter(), content.expand(INSET), content.expand(PLATE_PAD), id, scroll);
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
    let screen = ctx.content_rect();
    let (w, h) = (screen.width(), screen.height());
    // A narrow screen gets a compact top bar, and Properties opens over the
    // canvas instead of squeezing it to a sliver.
    let compact = w < 600.0;
    // Start with Properties closed there, so the canvas shows.
    if !started(ctx) {
        keep_panels(ctx);
        if compact {
            shown.right = false;
        }
    }
    // A short screen (a small phone in landscape) gets slimmer bars too.
    let short = h < 420.0;
    let bar = top_bar_button(w, compact).min(if short { 36.0 } else { BUTTON });
    let mut top = egui::TopBottomPanel::top("mobile_top_bar").exact_height(bar + 12.0);
    if skinned.is_some() {
        top = top.frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false);
    }
    let top_rect = top
        .show(ctx, |ui| {
            if let Some(s) = skin::current() {
                s.bar(ui.painter(), ui.max_rect().expand2(egui::vec2(8.0, 0.0)), true);
            }
            top_bar(ui, shared, shown, bar, compact)
        })
        .response
        .rect;

    let extra = if skinned.is_some() { 2.0 * (GAP + INSET) } else { 0.0 };
    // In portrait, and on small landscape phones, the timeline runs the full
    // width of the screen so its grid shows more than a few frames.
    let portrait = h > w;
    let wide_timeline = portrait || w < 760.0;
    let mut timeline_top = screen.bottom();

    let show_timeline = |ctx: &egui::Context, panels: &mut PanelRegistry, shared: &mut SharedApp| {
        // Separate ids keep a size for each orientation.
        let (id, default) = if portrait {
            ("timeline_panel_portrait", (h * 0.3).clamp(150.0, 300.0))
        } else {
            ("timeline_panel", (h * 0.36).clamp(140.0, 220.0))
        };
        let max = h * if short { 0.45 } else { 0.5 };
        let mut panel = egui::TopBottomPanel::bottom(id)
            .resizable(true)
            .default_height((default + extra).min(max))
            .min_height((120.0 + extra).min(max))
            .max_height(max);
        if let Some(frame) = panel_frame() {
            panel = panel.frame(frame).show_separator_line(false);
        }
        panel
            .show(ctx, |ui| show_panel(ui, panels, PanelId::Timeline, shared, queue, PanelLocation::Bottom))
            .response
            .rect
            .top()
    };
    if shown.bottom && wide_timeline {
        timeline_top = show_timeline(ctx, panels, shared);
    }

    let mut tools_right = screen.left();
    if shown.left {
        // With a skin the scroll slot sits in the frame, so the content only
        // needs the buttons (46).
        let content = if skinned.is_some() { BUTTON + 2.0 } else { BUTTON + 24.0 };
        let mut panel = egui::SidePanel::left("tools_panel").resizable(false).exact_width(content + extra);
        if let Some(frame) = panel_frame() {
            panel = panel.frame(frame).show_separator_line(false);
        }
        tools_right = panel
            .show(ctx, |ui| show_panel(ui, panels, PanelId::Tools, shared, queue, PanelLocation::Left))
            .response
            .rect
            .right();
    }

    if shown.right && !compact {
        let mut panel = egui::SidePanel::right("properties_panel")
            .resizable(true)
            .default_width((w * 0.3).clamp(220.0, 300.0))
            .min_width(180.0)
            .max_width(w * 0.45);
        if let Some(frame) = panel_frame() {
            panel = panel.frame(frame).show_separator_line(false);
        }
        panel.show(ctx, |ui| show_panel(ui, panels, PanelId::Properties, shared, queue, PanelLocation::Right));
    }

    if shown.bottom && !wide_timeline {
        show_timeline(ctx, panels, shared);
    }

    let mut frame = egui::Frame::NONE;
    if let Some(s) = skinned {
        frame = frame.fill(s.palette().bg).inner_margin(egui::Margin::same(GAP as i8));
    }
    egui::CentralPanel::default()
        .frame(frame)
        .show(ctx, |ui| show_panel(ui, panels, PanelId::Canvas, shared, queue, PanelLocation::Center));

    if shown.right && compact {
        // Over the canvas, between the tools and the screen edge; over the
        // timeline too when the space above it is too short to be useful.
        let left = (screen.right() - 360.0).max(tools_right);
        let bottom = if timeline_top - top_rect.bottom() >= 260.0 { timeline_top } else { screen.bottom() };
        let rect = egui::Rect::from_min_max(egui::pos2(left, top_rect.bottom()), egui::pos2(screen.right(), bottom));
        egui::Area::new(egui::Id::new("properties_sheet"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                ui.allocate_rect(rect, egui::Sense::hover());
                let (fill, margin) = match skinned {
                    Some(s) => (s.palette().bg, GAP + INSET),
                    None => (ui.visuals().panel_fill, 8.0),
                };
                ui.painter().rect_filled(rect, 0.0, fill);
                if skinned.is_none() {
                    let edge = ui.visuals().widgets.noninteractive.bg_stroke;
                    ui.painter().vline(rect.left(), rect.y_range(), edge);
                }
                let content = rect.shrink(margin);
                ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                    ui.set_clip_rect(rect);
                    show_panel(ui, panels, PanelId::Properties, shared, queue, PanelLocation::Right)
                });
            });
    }

    dialogs::show(ctx, shared);
}

fn started_id() -> egui::Id {
    egui::Id::new("framebolt_touch_started")
}

fn started(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(started_id()).unwrap_or(false))
}

/// Show the panels as given from the first frame, instead of closing
/// Properties on a narrow screen.
pub fn keep_panels(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(started_id(), true));
}

/// Size of the top bar's buttons: smaller on a narrow screen, so they all fit.
fn top_bar_button(width: f32, compact: bool) -> f32 {
    if !compact {
        return BUTTON;
    }
    // Seven buttons, one separator, the bar's margins and gaps.
    ((width - 16.0 - 16.0 - 7.0 * 4.0) / 7.0).clamp(32.0, BUTTON)
}

/// File actions, undo and panel toggles. A `compact` bar moves delete,
/// onion skin and the frame counter into the menu.
fn top_bar(ui: &mut egui::Ui, shared: &mut SharedApp, shown: &mut ShownPanels, button: f32, compact: bool) {
    ui.horizontal_centered(|ui| {
        if compact {
            ui.spacing_mut().item_spacing.x = 4.0;
        }
        let menu = widgets::action_button(ui, icon::LIST, "Menu", button);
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
            if compact {
                ui.separator();
                let editor = &mut shared.editor;
                let selected = !editor.selection.is_empty();
                if ui.add_enabled(selected, egui::Button::new(format!("{}  Delete selection", icon::TRASH))).clicked() {
                    editor.delete_selection();
                }
                if ui.checkbox(&mut editor.onion_skin, "Onion skin").clicked() {
                    ui.close();
                }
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
        if widgets::action_button_enabled(ui, editor.history.can_undo(), icon::ARROW_COUNTER_CLOCKWISE, "Undo", button).clicked() {
            editor.undo();
        }
        if widgets::action_button_enabled(ui, editor.history.can_redo(), icon::ARROW_CLOCKWISE, "Redo", button).clicked() {
            editor.redo();
        }
        let has_selection = !editor.selection.is_empty();
        if !compact && widgets::action_button_enabled(ui, has_selection, icon::TRASH, "Delete selection", button).clicked() {
            editor.delete_selection();
        }

        crate::skin::separator(ui);
        if widgets::icon_button(ui, icon::TOOLBOX, "Tools", shown.left, button).clicked() {
            shown.left = !shown.left;
        }
        if widgets::icon_button(ui, icon::FILM_STRIP, "Timeline", shown.bottom, button).clicked() {
            shown.bottom = !shown.bottom;
        }
        if widgets::icon_button(ui, icon::SLIDERS, "Properties", shown.right, button).clicked() {
            shown.right = !shown.right;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let editor = &mut shared.editor;
            let play = if editor.playing { icon::PAUSE } else { icon::PLAY };
            if widgets::icon_button(ui, play, "Play / pause", editor.playing, button).clicked() {
                editor.toggle_playback();
            }
            if compact {
                return;
            }
            ui.label(
                egui::RichText::new(format!("{} / {}", editor.frame + 1, editor.doc.frame_count))
                    .monospace(),
            );
            if widgets::icon_button(ui, icon::GHOST, "Onion skin", editor.onion_skin, button).clicked() {
                editor.onion_skin = !editor.onion_skin;
            }
        });
    });
}
