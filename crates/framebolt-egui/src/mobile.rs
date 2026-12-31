//! Touch layout: a top bar with file actions and panel toggles, tools on the
//! left, properties on the right, the timeline at the bottom and the canvas
//! filling the rest. In portrait and on small phones the timeline spans the
//! whole width; on a narrow screen Properties opens over the canvas.

use egui_phosphor::regular as icon;
use wgpu::Queue;

use crate::{
    app::SharedApp,
    dialogs::{self, Dialog},
    chrome,
    panels::{Home, PanelContext, PanelId, PanelLocation, PanelRegistry, Platform},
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

/// The panels that live in `home`, in the order registered.
fn slot_panels(panels: &PanelRegistry, home: Home) -> Vec<PanelId> {
    panels.specs().filter(|s| s.home == home).map(|s| s.id).collect()
}

fn slot_choice_id(home: Home) -> egui::Id {
    egui::Id::new(("framebolt_touch_slot", home as u8))
}

/// The panel in front in `home`'s slot.
fn slot_choice(ctx: &egui::Context, panels: &PanelRegistry, home: Home) -> Option<PanelId> {
    let ids = slot_panels(panels, home);
    let chosen = ctx.data(|d| d.get_temp::<PanelId>(slot_choice_id(home)));
    chosen.filter(|c| ids.contains(c)).or(ids.first().copied())
}

/// Show the slot for `home`: its panel, or, when several panels live
/// there, the one in front under a header to switch between them (the same
/// header rules as on desktop, without a close button).
fn show_slot(
    ui: &mut egui::Ui,
    panels: &mut PanelRegistry,
    home: Home,
    shared: &mut SharedApp,
    queue: Option<&Queue>,
    location: PanelLocation,
) {
    let ids = slot_panels(panels, home);
    if let Some(id) = slot_choice(ui.ctx(), panels, home) {
        show_panel(ui, panels, id, shared, queue, location, (home, &ids));
    }
}

/// A header across the top of `bar` with a tab for each of `ids`; picking
/// one puts it in front of `home`'s slot.
fn slot_header(ui: &mut egui::Ui, panels: &PanelRegistry, home: Home, ids: &[PanelId], chosen: PanelId, bar: egui::Rect) {
    let look = chrome::Look::current();
    let specs: Vec<_> = ids.iter().filter_map(|id| panels.spec(*id)).collect();
    let titles: Vec<&str> = specs.iter().map(|s| s.title.as_str()).collect();
    let active = ids.iter().position(|id| *id == chosen).unwrap_or(0);
    let header = chrome::layout(bar.width(), &titles, active, false, &look, &chrome::measure(ui.ctx()));
    let painter = ui.painter_at(bar.expand2(egui::vec2(0.0, 4.0)));
    let pick = |ui: &egui::Ui, id: PanelId| ui.ctx().data_mut(|d| d.insert_temp(slot_choice_id(home), id));
    for (i, (slot, spec)) in header.tabs.iter().zip(&specs).enumerate() {
        let (text, icon) = match &slot.label {
            chrome::Label::Hidden => continue,
            chrome::Label::Full => (spec.title.clone(), false),
            chrome::Label::Short(t) => (t.clone(), false),
            chrome::Label::Icon => (chrome::drawable_icon(ui.ctx(), spec.icon).to_string(), true),
        };
        let rect = chrome::slot_rect(bar, (slot.x, slot.w));
        let mut resp = ui.interact(rect, egui::Id::new(("slot_tab", spec.id)), egui::Sense::click());
        if slot.label != chrome::Label::Full {
            resp = resp.on_hover_text(&spec.title);
        }
        chrome::paint_tab(&painter, rect, &text, icon, i == active, resp.hovered(), None);
        if resp.clicked() {
            pick(ui, spec.id);
        }
    }
    if let Some(slot) = header.overflow {
        let rect = chrome::slot_rect(bar, slot);
        let resp = ui.interact(rect, egui::Id::new(("slot_overflow", home as u8)), egui::Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        chrome::paint_overflow(&painter, rect, resp.hovered(), open);
        egui::Popup::menu(&resp).show(|ui| {
            for spec in &specs {
                let label = format!("{}  {}", chrome::drawable_icon(ui.ctx(), spec.icon), spec.title);
                if ui.selectable_label(spec.id == chosen, label).clicked() {
                    pick(ui, spec.id);
                }
            }
        });
    }
}

fn show_panel(
    ui: &mut egui::Ui,
    panels: &mut PanelRegistry,
    id: PanelId,
    shared: &mut SharedApp,
    queue: Option<&Queue>,
    location: PanelLocation,
    (home, slot): (Home, &[PanelId]),
) {
    let flush = panels.spec(id).is_some_and(|s| s.body == crate::panels::Body::Flush);
    let mut content = ui.max_rect();
    if slot.len() > 1 {
        // The header sits at the top of the slot; the content below it.
        let h = chrome::Look::current().tab_h.max(28.0);
        let bar = egui::Rect::from_min_size(content.min, egui::vec2(content.width(), h));
        skin::clear_panel_texture();
        if !flush && let Some(s) = skin::current() {
            skin::set_panel_closable(false);
            s.panel(ui.painter(), content.expand(INSET), content.expand(PLATE_PAD), id, skin::panel_scroll(ui.ctx(), id));
            skin::set_panel_closable(true);
        }
        slot_header(ui, panels, home, slot, id, bar);
        content.min.y = (bar.bottom() + 6.0).min(content.max.y);
        if content.height() < 1.0 || content.width() < 1.0 {
            return;
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(content.expand(PLATE_PAD)));
            show_panel(ui, panels, id, shared, queue, location, (home, &[]));
        });
        if !flush && skin::current().is_some() {
            skin::rescroll_panel(ui.painter(), skin::panel_scroll(ui.ctx(), id));
        }
        return;
    }
    if content.height() < 1.0 || content.width() < 1.0 {
        return;
    }
    let plated = slot.is_empty();
    if let Some(panel) = panels.panel_mut(id) {
        let skinned = skin::current().filter(|_| !flush && !plated);
        skin::clear_panel_texture();
        if let Some(s) = skinned {
            let scroll = skin::panel_scroll(ui.ctx(), id);
            let content = ui.max_rect();
            // The top bar's buttons show and hide panels: no close button.
            skin::set_panel_closable(false);
            s.panel(ui.painter(), content.expand(INSET), content.expand(PLATE_PAD), id, scroll);
            skin::set_panel_closable(true);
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
        if std::env::var("FRAMEBOLT_UI").as_deref() == Ok("single") {
            set_single_panel(ctx, true);
        }
    }
    if single_panel(ctx) {
        show_single(ctx, queue, shared, panels, compact);
        dialogs::show(ctx, shared);
        return;
    }
    // A short screen (a small phone in landscape) gets slimmer bars too.
    let short = h < 420.0;
    let bar = top_bar_button(w, compact).min(if short { 36.0 } else { BUTTON });
    let mut top = egui::TopBottomPanel::top("mobile_top_bar").exact_height(bar + 12.0);
    if skinned.is_some() {
        top = top.frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false);
    }
    // A toggle for each side that has panels, showing the one in front.
    let toggles: Vec<Toggle> = [Home::Left, Home::Bottom, Home::Right]
        .into_iter()
        .filter_map(|home| {
            let spec = panels.spec(slot_choice(ctx, panels, home)?)?;
            let names: Vec<String> = slot_panels(panels, home).iter().filter_map(|id| panels.spec(*id)).map(|s| s.title.clone()).collect();
            Some(Toggle { home, icon: chrome::drawable_icon(ctx, spec.icon), tip: names.join(", ") })
        })
        .collect();
    let top_rect = top
        .show(ctx, |ui| {
            if let Some(s) = skin::current() {
                s.bar(ui.painter(), ui.max_rect().expand2(egui::vec2(8.0, 0.0)), true);
            }
            top_bar(ui, shared, Some((shown, &toggles)), bar, compact)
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
            .show(ctx, |ui| show_slot(ui, panels, Home::Bottom, shared, queue, PanelLocation::Bottom))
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
            .show(ctx, |ui| show_slot(ui, panels, Home::Left, shared, queue, PanelLocation::Left))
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
        panel.show(ctx, |ui| show_slot(ui, panels, Home::Right, shared, queue, PanelLocation::Right));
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
        .show(ctx, |ui| show_slot(ui, panels, Home::Center, shared, queue, PanelLocation::Center));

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
                    show_slot(ui, panels, Home::Right, shared, queue, PanelLocation::Right)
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

/// File actions, undo and panel toggles (with `shown`; the single-panel
/// arrangement has none). A `compact` bar moves delete, onion skin and the
/// frame counter into the menu.
/// A top-bar button that shows or hides one side's slot.
struct Toggle {
    home: Home,
    icon: &'static str,
    tip: String,
}

fn top_bar(ui: &mut egui::Ui, shared: &mut SharedApp, shown: Option<(&mut ShownPanels, &[Toggle])>, button: f32, compact: bool) {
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
            ui.menu_button(format!("{}  Layout", icon::LAYOUT), |ui| {
                let single = single_panel(ui.ctx());
                if ui.radio(!single, "All panels").clicked() {
                    set_single_panel(ui.ctx(), false);
                    ui.close();
                }
                if ui.radio(single, "One panel (experimental)").clicked() {
                    set_single_panel(ui.ctx(), true);
                    ui.close();
                }
            });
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

        if let Some((shown, toggles)) = shown {
            crate::skin::separator(ui);
            for t in toggles {
                let on = match t.home {
                    Home::Left => &mut shown.left,
                    Home::Right => &mut shown.right,
                    _ => &mut shown.bottom,
                };
                if widgets::icon_button(ui, t.icon, &t.tip, *on, button).clicked() {
                    *on = !*on;
                }
            }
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

// ----- One panel ------------------------------------------------------------
//
// An experimental arrangement for tiny screens: the canvas gets the screen,
// and one section (below it in portrait, beside it in landscape) shows a
// single panel at a time, picked from a switcher. Picking the open panel
// again folds the section down to just the switcher.

fn single_id() -> egui::Id {
    egui::Id::new("framebolt_touch_single")
}

/// Whether the touch layout shows one panel at a time beside the canvas.
pub fn single_panel(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(single_id()).unwrap_or(false))
}

pub fn set_single_panel(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(single_id(), on));
}

fn section_id() -> egui::Id {
    egui::Id::new("framebolt_touch_section")
}

/// The panel open in the single section, or `None` while it is folded.
pub fn section_panel(ctx: &egui::Context) -> Option<PanelId> {
    ctx.data(|d| d.get_temp::<Option<PanelId>>(section_id())).unwrap_or(Some(PanelId::TOOLS))
}

pub fn set_section_panel(ctx: &egui::Context, panel: Option<PanelId>) {
    ctx.data_mut(|d| d.insert_temp(section_id(), panel));
}

fn show_single(ctx: &egui::Context, queue: Option<&Queue>, shared: &mut SharedApp, panels: &mut PanelRegistry, compact: bool) {
    let skinned = skin::current();
    let screen = ctx.content_rect();
    let (w, h) = (screen.width(), screen.height());
    let short = h < 420.0;
    let bar = top_bar_button(w, compact).min(if short { 36.0 } else { BUTTON });
    let mut top = egui::TopBottomPanel::top("mobile_top_bar").exact_height(bar + 12.0);
    if skinned.is_some() {
        top = top.frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0))).show_separator_line(false);
    }
    top.show(ctx, |ui| {
        if let Some(s) = skin::current() {
            s.bar(ui.painter(), ui.max_rect().expand2(egui::vec2(8.0, 0.0)), true);
        }
        top_bar(ui, shared, None, bar, compact)
    });

    let portrait = h >= w;
    let open = section_panel(ctx);
    let extra = if skinned.is_some() { 2.0 * (GAP + INSET) } else { 16.0 };
    let switch = bar;
    let frame = panel_frame().unwrap_or_else(|| {
        egui::Frame::NONE.fill(ctx.style().visuals.panel_fill).inner_margin(egui::Margin::same(8))
    });
    let body = |ui: &mut egui::Ui, panels: &mut PanelRegistry, shared: &mut SharedApp| {
        section(ui, panels, shared, queue, open, switch, portrait);
    };
    if portrait {
        // Below the canvas, at least as tall as the switcher.
        let folded = switch + extra;
        let mut panel = egui::TopBottomPanel::bottom("single_section").frame(frame).show_separator_line(false);
        panel = match open {
            Some(_) => panel
                .resizable(true)
                .default_height((h * 0.4).clamp(200.0, 380.0))
                .min_height(folded + 90.0)
                .max_height(h * 0.6),
            None => panel.resizable(false).exact_height(folded),
        };
        panel.show(ctx, |ui| body(ui, panels, shared));
    } else {
        // Beside the canvas. Folded, the switcher stands upright.
        let folded = switch + extra;
        let mut panel = egui::SidePanel::right("single_section").frame(frame).show_separator_line(false);
        panel = match open {
            Some(_) => panel
                .resizable(true)
                .default_width((w * 0.4).clamp(220.0, 380.0))
                .min_width(200.0)
                .max_width(w * 0.55),
            None => panel.resizable(false).exact_width(folded),
        };
        panel.show(ctx, |ui| body(ui, panels, shared));
    }

    let mut frame = egui::Frame::NONE;
    if let Some(s) = skinned {
        frame = frame.fill(s.palette().bg).inner_margin(egui::Margin::same(GAP as i8));
    }
    egui::CentralPanel::default()
        .frame(frame)
        .show(ctx, |ui| show_slot(ui, panels, Home::Center, shared, queue, PanelLocation::Center));
}

/// The single section: the switcher along the top of its faceplate (or down
/// it, when folded beside the canvas), and the open panel below.
fn section(
    ui: &mut egui::Ui,
    panels: &mut PanelRegistry,
    shared: &mut SharedApp,
    queue: Option<&Queue>,
    open: Option<PanelId>,
    switch: f32,
    portrait: bool,
) {
    let full = ui.max_rect();
    let upright = open.is_none() && !portrait;
    let content = open.map(|_| egui::Rect::from_min_max(egui::pos2(full.left(), full.top() + switch + 8.0), full.max));
    // Open, the frame's bolt sits at the right end of the switcher's row.
    let bolt_room = if open.is_some() { 10.0 } else { 0.0 };
    let strip = if upright {
        full
    } else {
        egui::Rect::from_min_size(full.min, egui::vec2(full.width() - bolt_room, switch))
    };
    let id = open.unwrap_or(PanelId::TOOLS);
    skin::clear_panel_texture();
    if let Some(s) = skin::current() {
        // Folded, the switcher sits on the plate; open, it sits on the frame.
        let inner = content.unwrap_or(strip);
        let scroll = if open.is_some() { skin::panel_scroll(ui.ctx(), id) } else { egui::Vec2::ZERO };
        // Panels here are switched, not closed: no close button.
        skin::set_panel_closable(false);
        s.panel(ui.painter(), full.expand(INSET), inner.expand(PLATE_PAD), id, scroll);
        skin::set_panel_closable(true);
    }

    // The switcher.
    let layout = if upright {
        egui::Layout::top_down(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(strip).layout(layout), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        // Every panel but the canvas, in the order registered.
        let list: Vec<(PanelId, &'static str, String)> = panels
            .specs()
            .filter(|s| s.home != Home::Center)
            .map(|s| (s.id, chrome::drawable_icon(ui.ctx(), s.icon), s.title.clone()))
            .collect();
        let n = list.len().max(1) as f32;
        let length = if upright { strip.height() } else { strip.width() };
        // Labels too, when there is room for them.
        let labelled = !upright && length >= 100.0 * n;
        // As many buttons as fit; the rest (never the open one) in a menu.
        let fit = (((length + 6.0) / (switch + 6.0)).floor() as usize).max(1);
        let mut shown: Vec<usize> = (0..list.len()).collect();
        if list.len() > fit {
            shown.truncate(fit - 1);
            if let Some(open_at) = list.iter().position(|(id, ..)| Some(*id) == open)
                && !shown.contains(&open_at)
                && let Some(last) = shown.last_mut()
            {
                *last = open_at;
            }
        }
        for &i in &shown {
            let (panel, glyph, name) = &list[i];
            let selected = open == Some(*panel);
            let clicked = if labelled {
                let width = (strip.width() - 6.0 * (n - 1.0)) / n;
                widgets::labelled_button(ui, glyph, name, selected, egui::vec2(width, switch)).clicked()
            } else {
                widgets::icon_button(ui, glyph, name, selected, switch).clicked()
            };
            if clicked {
                set_section_panel(ui.ctx(), if selected { None } else { Some(*panel) });
            }
        }
        if shown.len() < list.len() {
            let more = widgets::icon_button(ui, icon::CARET_DOWN, "More panels", false, switch);
            egui::Popup::menu(&more).show(|ui| {
                for (i, (panel, glyph, name)) in list.iter().enumerate() {
                    if !shown.contains(&i) && ui.selectable_label(open == Some(*panel), format!("{glyph}  {name}")).clicked() {
                        set_section_panel(ui.ctx(), Some(*panel));
                    }
                }
            });
        }
    });

    if let (Some(panel_id), Some(content)) = (open, content)
        && let Some(panel) = panels.panel_mut(panel_id)
    {
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            ui.set_clip_rect(content.expand(INSET).intersect(ui.clip_rect()));
            let mut panel_ctx = PanelContext {
                platform: Platform::Mobile,
                shared,
                panel_location: if portrait { PanelLocation::Bottom } else { PanelLocation::Right },
                queue,
            };
            panel.ui(ui, &mut panel_ctx);
        });
        if skin::current().is_some() {
            skin::rescroll_panel(ui.painter(), skin::panel_scroll(ui.ctx(), panel_id));
        }
    }
}
