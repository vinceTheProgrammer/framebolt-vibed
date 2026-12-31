use egui_dock::{DockArea, DockState, NodeIndex};
use egui_phosphor::regular as icon;
use framebolt_core::dependency_report;
use wgpu::Queue;

use crate::{
    app::SharedApp,
    dialogs::{self, Dialog},
    panels::{PanelContext, PanelId, PanelLocation, PanelRegistry, Platform},
    shortcuts, skin, theme,
};

#[derive(Clone)]
pub struct DockTab {
    pub panel: PanelId,
}

pub fn create_dock_state() -> DockState<DockTab> {
    let mut dock_state = DockState::new(vec![DockTab {
        panel: PanelId::Canvas,
    }]);
    let surface = dock_state.main_surface_mut();

    let [canvas, _timeline] = surface.split_below(
        NodeIndex::root(),
        0.70,
        vec![DockTab {
            panel: PanelId::Timeline,
        }],
    );
    // For left/above splits the fraction belongs to the new (left) node.
    let [canvas, _tools] = surface.split_left(
        canvas,
        0.08,
        vec![DockTab {
            panel: PanelId::Tools,
        }],
    );
    surface.split_right(
        canvas,
        0.80,
        vec![DockTab {
            panel: PanelId::Properties,
        }],
    );

    dock_state
}

pub fn show(
    ctx: &egui::Context,
    queue: Option<&Queue>,
    shared: &mut SharedApp,
    panels: &mut PanelRegistry,
    dock_state: &mut DockState<DockTab>,
) {
    shared.begin_frame(ctx);
    shortcuts::handle(ctx, shared);
    update_title(ctx, shared);

    show_menu_bar(ctx, shared, dock_state);
    show_status_bar(ctx, shared);

    let mut style = egui_dock::Style::from_egui(ctx.style().as_ref());
    // Panels keep their own minimum sizes (see `keep_minimum_sizes`).
    style.separator.extra = 1.0;
    style.tab_bar.fill_tab_bar = false;
    style.tab.tab_body.inner_margin = egui::Margin::same(6);
    style.tab.active.text_color = theme::ACCENT;
    // A quiet ×, brighter under the pointer.
    style.buttons.close_tab_color = egui::Color32::from_gray(130);
    style.buttons.close_tab_active_color = egui::Color32::from_gray(235);
    if let Some(s) = skin::current() {
        skin_dock(&mut style, s);
        keep_minimum_sizes(ctx, dock_state, style.separator.width);
        // Drawn before the dock area, from where it put the panels last frame.
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            s.backdrop(ui.painter(), ui.max_rect());
            for node in dock_state.main_surface().iter() {
                if let egui_dock::Node::Leaf(leaf) = node
                    && let Some(tab) = leaf.tabs.get(leaf.active.0)
                {
                    // The content draws later, so this is last frame's offset.
                    let r = leaf.rect;
                    let inner = faceplate_inner(r, s.metrics().tab_h);
                    s.panel(ui.painter(), r, inner, tab.panel, skin::panel_scroll(ctx, tab.panel));
                }
            }
            skin::clear_panel_texture();
            let active = dock_state
                .iter_leaves()
                .filter_map(|(_, leaf)| leaf.tabs.get(leaf.active.0).map(|t| t.panel))
                .collect();
            // Panels popped out into floating windows draw their own faceplate
            // (see `TabViewer::ui`), so the window itself is left bare.
            let floating = dock_state
                .iter_leaves()
                .filter(|(surface, _)| !surface.is_main())
                .flat_map(|(_, leaf)| leaf.tabs.iter().map(|t| t.panel))
                .collect();
            let visuals = &mut ui.style_mut().visuals;
            visuals.window_fill = egui::Color32::TRANSPARENT;
            visuals.window_stroke = egui::Stroke::NONE;
            visuals.window_shadow = egui::Shadow::NONE;
            ui.style_mut().spacing.window_margin = egui::Margin::ZERO;
            let mut viewer = TabViewer { shared, queue, panels, active, floating, tabs: Vec::new(), close: Vec::new() };
            dock_area(dock_state, style).show_inside(ui, &mut viewer);
            // Close buttons on the docked faceplates, checked last so they
            // win over the dock's tab bar under them.
            let tab_h = s.metrics().tab_h;
            let mut close = viewer.close;
            for node in dock_state.main_surface().iter() {
                if let egui_dock::Node::Leaf(leaf) = node
                    && let Some(tab) = leaf.tabs.get(leaf.active.0)
                    && skin::close_button(ui, leaf.rect, faceplate_inner(leaf.rect, tab_h), tab.panel)
                {
                    close.push(tab.panel);
                }
            }
            for panel in close {
                close_panel(dock_state, panel);
            }
        });
        dialogs::show(ctx, shared);
        return;
    }
    keep_minimum_sizes(ctx, dock_state, style.separator.width);
    dock_area(dock_state, style)
        .show(
            ctx,
            &mut TabViewer {
                shared,
                queue,
                panels,
                active: Vec::new(),
                floating: Vec::new(),
                tabs: Vec::new(),
                close: Vec::new(),
            },
        );

    dialogs::show(ctx, shared);
}

/// The plate inside a docked panel's faceplate, `r` being its tab group.
fn faceplate_inner(r: egui::Rect, tab_h: f32) -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(r.left() + 7.0, r.top() + tab_h + 1.0), egui::pos2(r.right() - 7.0, r.bottom() - 5.0))
}

/// A docked panel's faceplate (its tab group's rect), from the rect its
/// content had: the dock's tab body margins and tab bar around it.
fn faceplate_from_body(s: &dyn skin::Skin, panel: PanelId, body: egui::Rect) -> egui::Rect {
    let m = s.metrics();
    let margin = if panel == PanelId::Canvas {
        egui::Margin { left: 6, right: 6, top: 4, bottom: 7 }
    } else {
        egui::Margin { left: m.margin, right: m.margin, top: m.margin - 5, bottom: m.margin - 5 }
    };
    egui::Rect::from_min_max(
        egui::pos2(body.left() - margin.leftf(), body.top() - margin.topf() - m.tab_h),
        egui::pos2(body.right() + margin.rightf(), body.bottom() + margin.bottomf()),
    )
}

/// Take a panel out of the dock; View > Panels brings it back.
fn close_panel(dock_state: &mut DockState<DockTab>, panel: PanelId) {
    if let Some(at) = dock_state.find_tab_from(|t| t.panel == panel) {
        dock_state.remove_tab(at);
    }
}

/// Put a closed panel back, along the side it starts on.
fn open_panel(dock_state: &mut DockState<DockTab>, panel: PanelId) {
    let tab = DockTab { panel };
    let tree = dock_state.main_surface_mut();
    if tree.is_empty() {
        *tree = egui_dock::Tree::new(vec![tab]);
        return;
    }
    let root = NodeIndex::root();
    match panel {
        PanelId::Tools => drop(tree.split_left(root, 0.12, vec![tab])),
        PanelId::Properties => drop(tree.split_right(root, 0.80, vec![tab])),
        PanelId::Timeline => drop(tree.split_below(root, 0.70, vec![tab])),
        PanelId::Canvas => tree.push_to_first_leaf(tab),
    }
}

/// The least width (or height, when `vertical`) a docked panel may be
/// dragged to, given its tab group's `rect`.
fn least_size(ctx: &egui::Context, panel: PanelId, rect: egui::Rect, vertical: bool) -> f32 {
    if panel != PanelId::Tools {
        return 150.0;
    }
    // One column or one row of tools, plus the panel's frame and tab: the
    // group's size less the room its body had, both from last frame.
    let least = ctx.data(|d| d.get_temp::<egui::Vec2>(crate::panels::tools::least_size_id()));
    let body = ctx.data(|d| d.get_temp::<egui::Rect>(body_rect_id(panel)));
    match (least, body) {
        (Some(least), Some(body)) => {
            let chrome = rect.size() - body.size();
            if vertical { least.y + chrome.y } else { least.x + chrome.x }
        }
        _ => 60.0,
    }
}

fn body_rect_id(panel: PanelId) -> egui::Id {
    egui::Id::new(("panel_body", panel))
}

/// The least size of the dock subtree at `node`, along x or y.
fn subtree_least(ctx: &egui::Context, tree: &egui_dock::Tree<DockTab>, node: NodeIndex, vertical: bool, sep: f32) -> f32 {
    if node.0 >= tree.len() {
        return 0.0;
    }
    let both = |tree| (subtree_least(ctx, tree, node.left(), vertical, sep), subtree_least(ctx, tree, node.right(), vertical, sep));
    match &tree[node] {
        egui_dock::Node::Leaf(leaf) => leaf.tabs.get(leaf.active.0).map_or(0.0, |t| least_size(ctx, t.panel, leaf.rect, vertical)),
        egui_dock::Node::Horizontal(_) => {
            let (a, b) = both(tree);
            if vertical { a.max(b) } else { a + b + sep }
        }
        egui_dock::Node::Vertical(_) => {
            let (a, b) = both(tree);
            if vertical { a + b + sep } else { a.max(b) }
        }
        egui_dock::Node::Empty => 0.0,
    }
}

/// egui_dock has one minimum size for every split; move the splits so each
/// panel keeps its own (the tools panel exactly one column or row).
fn keep_minimum_sizes(ctx: &egui::Context, dock_state: &mut DockState<DockTab>, sep: f32) {
    let tree = dock_state.main_surface_mut();
    let laid_out_id = egui::Id::new("dock_laid_out");
    let laid_out = ctx.data(|d| d.get_temp::<bool>(laid_out_id)).unwrap_or(false);
    let mut valid = false;
    for i in 0..tree.len() {
        let node = NodeIndex(i);
        let (vertical, rect, fraction) = match &tree[node] {
            egui_dock::Node::Horizontal(s) => (false, s.rect, s.fraction),
            egui_dock::Node::Vertical(s) => (true, s.rect, s.fraction),
            _ => continue,
        };
        let original = fraction;
        let range = if vertical { rect.height() } else { rect.width() };
        if range < 1.0 {
            continue;
        }
        valid = true;
        let mut fraction = fraction;
        if !laid_out {
            // The starting layout as egui_dock's own 175-point minimum left it.
            let least = (175.0 / range).min(0.5);
            fraction = fraction.clamp(least, 1.0 - least);
        }
        let a = subtree_least(ctx, tree, node.left(), vertical, sep) + sep * 0.5;
        let b = subtree_least(ctx, tree, node.right(), vertical, sep) + sep * 0.5;
        let (lo, hi) = (a / range, 1.0 - b / range);
        let wanted = if lo <= hi { fraction.clamp(lo, hi) } else { lo / (lo + 1.0 - hi) };
        if wanted != original
            && let egui_dock::Node::Horizontal(s) | egui_dock::Node::Vertical(s) = &mut tree[node]
        {
            s.fraction = wanted;
        }
    }
    if valid && !laid_out {
        ctx.data_mut(|d| d.insert_temp(laid_out_id, true));
    }
}

fn dock_area(dock_state: &mut DockState<DockTab>, style: egui_dock::Style) -> DockArea<'_, DockTab> {
    DockArea::new(dock_state)
        .style(style)
        // Modern closes panels with the dock's own × on each tab; Tactile
        // with the bolt on its faceplate.
        .show_close_buttons(skin::current().is_none())
        .show_leaf_close_all_buttons(false)
        .show_leaf_collapse_buttons(false)
}

/// Hide everything the dock area paints itself and use the skin's spacing.
fn skin_dock(style: &mut egui_dock::Style, s: &dyn skin::Skin) {
    let m = s.metrics();
    let clear = egui::Color32::TRANSPARENT;
    style.dock_area_padding = Some(egui::Margin::symmetric((m.gap * 0.5) as i8 + 2, 0));
    style.main_surface_border_stroke = egui::Stroke::NONE;
    style.separator.width = m.gap;
    style.separator.color_idle = clear;
    style.separator.color_hovered = s.palette().accent.gamma_multiply(0.5);
    style.separator.color_dragged = s.palette().accent;
    style.tab_bar.height = m.tab_h;
    style.tab_bar.bg_fill = clear;
    style.tab_bar.hline_color = clear;
    // A narrow panel's tab is drawn to fit it; no scroll bar under it.
    style.tab_bar.show_scroll_bar_on_overflow = false;
    style.tab.minimum_width = Some(m.tab_w);
    style.tab.hline_below_active_tab_name = false;
    for t in [
        &mut style.tab.active,
        &mut style.tab.inactive,
        &mut style.tab.focused,
        &mut style.tab.hovered,
        &mut style.tab.inactive_with_kb_focus,
        &mut style.tab.active_with_kb_focus,
        &mut style.tab.focused_with_kb_focus,
    ] {
        t.bg_fill = clear;
        t.outline_color = clear;
        t.text_color = clear;
    }
    style.tab.tab_body.bg_fill = clear;
    style.tab.tab_body.stroke = egui::Stroke::NONE;
    style.tab.tab_body.inner_margin = egui::Margin { left: m.margin, right: m.margin, top: m.margin - 5, bottom: m.margin - 5 };
    style.overlay.selection_color = s.palette().accent.gamma_multiply(0.35);
}

/// A bar frame whose background the skin paints.
fn bar_frame(margin: i8) -> egui::Frame {
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(margin, 3))
}

fn update_title(ctx: &egui::Context, shared: &SharedApp) {
    let name = shared
        .editor
        .path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into());
    let title = format!(
        "{}{name} — Framebolt",
        if shared.editor.dirty { "• " } else { "" }
    );
    let id = egui::Id::new("framebolt_window_title");
    let changed = ctx.data(|d| d.get_temp::<String>(id)).as_deref() != Some(title.as_str());
    if changed {
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
        ctx.data_mut(|d| d.insert_temp(id, title));
    }
}

fn show_status_bar(ctx: &egui::Context, shared: &SharedApp) {
    let mut panel = egui::TopBottomPanel::bottom("status_bar").exact_height(22.0);
    if let Some(s) = skin::current() {
        panel = panel.exact_height(s.metrics().bar_h).frame(bar_frame(14)).show_separator_line(false);
    }
    panel
        .show(ctx, |ui| {
            if let Some(s) = skin::current() {
                s.bar(ui.painter(), ui.max_rect().expand2(egui::vec2(14.0, 3.0)), false);
            }
            ui.horizontal_centered(|ui| {
                let editor = &shared.editor;
                ui.label(egui::RichText::new(&editor.status).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let doc = &editor.doc;
                    ui.label(
                        egui::RichText::new(format!(
                            "{} × {}  ·  {} fps  ·  {} frames  ·  {}",
                            doc.width,
                            doc.height,
                            doc.fps,
                            doc.frame_count,
                            editor.tool.name()
                        ))
                        .small()
                        .weak(),
                    );
                });
            });
        });
}

fn show_menu_bar(ctx: &egui::Context, shared: &mut SharedApp, dock_state: &mut DockState<DockTab>) {
    let fmt = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
    let mut panel = egui::TopBottomPanel::top("menu_panel");
    if let Some(s) = skin::current() {
        panel = panel.exact_height(s.metrics().bar_h + 10.0).frame(bar_frame(12)).show_separator_line(false);
    }
    panel.show(ctx, |ui| {
        if let Some(s) = skin::current() {
            s.bar(ui.painter(), ui.max_rect().expand2(egui::vec2(12.0, 3.0)), true);
        }
        egui::MenuBar::new().ui(ui, |ui| {
            ui.label(egui::RichText::new(icon::LIGHTNING).color(skin::accent()).size(16.0));

            skin::menu_button(ui, "File", |ui| {
                let width = [
                    menu_item_width(ui, "Save Project As...", &fmt(&shortcuts::SAVE_AS)),
                    menu_item_width(ui, "Export Animation...", &fmt(&shortcuts::EXPORT)),
                ]
                .into_iter()
                .fold(0.0, f32::max);
                ui.set_min_width(width);

                if menu_item_with_shortcut(ui, "New Project...", &fmt(&shortcuts::NEW)).clicked() {
                    shared.dialog = Some(Dialog::new_project(&shared.editor.doc));
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Open Project...", &fmt(&shortcuts::OPEN)).clicked() {
                    shared.dialog = Some(Dialog::open(shared));
                    ui.close();
                }
                ui.separator();
                if menu_item_with_shortcut(ui, "Save Project", &fmt(&shortcuts::SAVE)).clicked() {
                    dialogs::save(shared);
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Save Project As...", &fmt(&shortcuts::SAVE_AS)).clicked() {
                    shared.dialog = Some(Dialog::save_as(shared));
                    ui.close();
                }
                ui.separator();
                if menu_item_with_shortcut(ui, "Export Animation...", &fmt(&shortcuts::EXPORT)).clicked() {
                    shared.dialog = Some(Dialog::export(shared));
                    ui.close();
                }
                ui.separator();
                if menu_item_with_shortcut(ui, "Quit", "").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            skin::menu_button(ui, "Edit", |ui| {
                let editor = &mut shared.editor;
                ui.set_min_width(menu_item_width(ui, "Select All Shapes", &fmt(&shortcuts::SELECT_ALL)));
                if ui
                    .add_enabled_ui(editor.history.can_undo(), |ui| {
                        menu_item_with_shortcut(ui, "Undo", &fmt(&shortcuts::UNDO))
                    })
                    .inner
                    .clicked()
                {
                    editor.undo();
                    ui.close();
                }
                if ui
                    .add_enabled_ui(editor.history.can_redo(), |ui| {
                        menu_item_with_shortcut(ui, "Redo", &fmt(&shortcuts::REDO))
                    })
                    .inner
                    .clicked()
                {
                    editor.redo();
                    ui.close();
                }
                ui.separator();
                if menu_item_with_shortcut(ui, "Select All Shapes", &fmt(&shortcuts::SELECT_ALL)).clicked() {
                    editor.select_all();
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Deselect", "Esc").clicked() {
                    editor.selection.clear();
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Delete Selection", "Del").clicked() {
                    editor.delete_selection();
                    ui.close();
                }
            });

            skin::menu_button(ui, "Animation", |ui| {
                let editor = &mut shared.editor;
                ui.set_min_width(menu_item_width(ui, "Duplicate Keyframe", "Shift+F6"));
                let play = if editor.playing { "Pause" } else { "Play" };
                if menu_item_with_shortcut(ui, play, "Enter").clicked() {
                    editor.toggle_playback();
                    ui.close();
                }
                ui.checkbox(&mut editor.looping, "Loop");
                ui.checkbox(&mut editor.onion_skin, "Onion Skin");
                ui.separator();
                if menu_item_with_shortcut(ui, "New Blank Keyframe", "F6").clicked() {
                    editor.insert_blank_key();
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Duplicate Keyframe", "Shift+F6").clicked() {
                    editor.duplicate_key();
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Clear Keyframe", "").clicked() {
                    editor.clear_key();
                    ui.close();
                }
                ui.separator();
                if menu_item_with_shortcut(ui, "Insert Frame", "F5").clicked() {
                    editor.insert_frame();
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Delete Frame", "").clicked() {
                    editor.delete_frame();
                    ui.close();
                }
                ui.separator();
                if menu_item_with_shortcut(ui, "New Layer", "").clicked() {
                    editor.add_layer();
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Duplicate Layer", "").clicked() {
                    editor.duplicate_layer();
                    ui.close();
                }
            });

            skin::menu_button(ui, "View", |ui| {
                ui.set_min_width(menu_item_width(ui, "Reset Panel Layout", ""));
                if menu_item_with_shortcut(ui, "Fit Canvas", "0").clicked() {
                    shared.fit_request = true;
                    ui.close();
                }
                if menu_item_with_shortcut(ui, "Reset Panel Layout", "").clicked() {
                    *dock_state = create_dock_state();
                    ui.close();
                }
                ui.menu_button("Panels", |ui| {
                    for (panel, name) in [
                        (PanelId::Tools, "Tools"),
                        (PanelId::Canvas, "Canvas"),
                        (PanelId::Properties, "Properties"),
                        (PanelId::Timeline, "Timeline"),
                    ] {
                        let mut open = dock_state.find_tab_from(|t| t.panel == panel).is_some();
                        if ui.checkbox(&mut open, name).changed() {
                            if open {
                                open_panel(dock_state, panel);
                            } else {
                                close_panel(dock_state, panel);
                            }
                        }
                    }
                });
                ui.separator();
                ui.menu_button("Style", |ui| {
                    for (i, name) in skin::NAMES.into_iter().enumerate() {
                        if ui.radio(skin::index() == i, name).clicked() {
                            skin::switch(ui.ctx(), i);
                            ui.close();
                        }
                    }
                });
            });

            skin::menu_button(ui, "Help", |ui| {
                ui.label(egui::RichText::new("Canvas").strong());
                ui.label("Left drag: use tool · Middle drag or Space+drag: pan");
                ui.label("Wheel: zoom · Right drag: rotate view · [ ]: brush size");
                ui.separator();
                ui.menu_button("Dependency report", |ui| {
                    ui.label(dependency_report());
                });
            });
        });
    });
}

fn menu_item_with_shortcut(ui: &mut egui::Ui, label: &str, shortcut: &str) -> egui::Response {
    let font_id = egui::TextStyle::Button.resolve(ui.style());

    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        egui::Sense::click(),
    );

    if ui.is_rect_visible(rect) {
        let visuals = if response.hovered() {
            &ui.visuals().widgets.hovered
        } else {
            &ui.visuals().widgets.inactive
        };

        let bg_fill = if response.hovered() {
            visuals.bg_fill
        } else {
            egui::Color32::TRANSPARENT
        };

        ui.painter().rect(
            rect,
            visuals.corner_radius,
            bg_fill,
            egui::Stroke::NONE,
            egui::StrokeKind::Inside,
        );

        ui.painter().text(
            rect.left_center() + egui::vec2(2.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            font_id.clone(),
            visuals.text_color(),
        );

        if !shortcut.is_empty() {
            ui.painter().text(
                rect.right_center() - egui::vec2(2.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                shortcut,
                font_id,
                visuals.text_color().gamma_multiply(0.7),
            );
        }
    }

    response
}

fn menu_item_width(ui: &egui::Ui, label: &str, shortcut: &str) -> f32 {
    let font_id = egui::TextStyle::Button.resolve(ui.style());

    let label_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id.clone(), ui.visuals().text_color())
        .size()
        .x;

    let shortcut_width = if shortcut.is_empty() {
        0.0
    } else {
        ui.painter()
            .layout_no_wrap(shortcut.to_owned(), font_id, ui.visuals().text_color())
            .size()
            .x
    };

    let spacing = if shortcut.is_empty() { 0.0 } else { 24.0 };

    4.0 + label_width + spacing + shortcut_width + 4.0
}

struct TabViewer<'a> {
    shared: &'a mut SharedApp,
    queue: Option<&'a Queue>,
    panels: &'a mut PanelRegistry,
    /// Panels in front of their tab group (only filled in for skins).
    active: Vec<PanelId>,
    /// Panels in floating windows (only filled in for skins).
    floating: Vec<PanelId>,
    /// Panels whose close button was clicked this frame.
    close: Vec<PanelId>,
    /// The skin's tabs drawn so far this frame, to draw again on top of a
    /// floating panel's faceplate: (rect, label, active, hovered, icon).
    tabs: Vec<(egui::Rect, String, bool, bool, bool)>,
}

impl TabViewer<'_> {
    /// Paint the faceplate of a panel in a floating window, behind its
    /// content, and its tabs again on top. On the main surface the faceplates
    /// are painted before the dock area; a window would cover them.
    fn floating_faceplate(&self, ui: &mut egui::Ui, s: &dyn skin::Skin, panel: PanelId) -> (egui::Rect, egui::Rect) {
        let r = faceplate_from_body(s, panel, ui.max_rect());
        let inner = faceplate_inner(r, s.metrics().tab_h);
        // Ignore the body's clip so the faceplate reaches under the tabs.
        let p = egui::Painter::new(ui.ctx().clone(), ui.layer_id(), r.expand(4.0));
        // The app's backdrop first: some skins' panels are see-through.
        // Textures pinned to the window, so they move with it.
        skin::draw::set_texture_origin(r.min.to_vec2());
        s.backdrop(&p, r);
        s.panel(&p, r, inner, panel, skin::panel_scroll(ui.ctx(), panel));
        skin::clear_panel_texture();
        for (rect, label, active, hovered, iconic) in &self.tabs {
            if r.contains(rect.center()) {
                let p = p.with_clip_rect(rect.expand2(egui::vec2(24.0, 4.0)));
                if *iconic {
                    s.icon_tab(&p, *rect, label, *active, *hovered);
                } else {
                    s.tab(&p, *rect, label, *active, *hovered);
                }
            }
        }
        (r, inner)
    }
}

impl<'a> egui_dock::TabViewer for TabViewer<'a> {
    type Tab = DockTab;

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut DockTab) {
        let floating = skin::current().is_some() && self.floating.contains(&tab.panel);
        let mut faceplate = None;
        if let Some(s) = skin::current()
            && floating
        {
            faceplate = Some(self.floating_faceplate(ui, s, tab.panel));
        }
        let body = ui.max_rect();
        ui.ctx().data_mut(|d| d.insert_temp(body_rect_id(tab.panel), body));
        // Panel content keeps the real window look for its own popups.
        let base = ui.ctx().style();
        ui.style_mut().visuals.window_fill = base.visuals.window_fill;
        ui.style_mut().visuals.window_stroke = base.visuals.window_stroke;
        ui.style_mut().visuals.window_shadow = base.visuals.window_shadow;
        ui.style_mut().spacing.window_margin = base.spacing.window_margin;
        if let Some(panel) = self.panels.panel_mut(tab.panel) {
            let mut panel_ctx = PanelContext {
                platform: Platform::Desktop,
                shared: self.shared,
                panel_location: PanelLocation::Docked,
                queue: self.queue,
            };

            panel.ui(ui, &mut panel_ctx);
        }
        if floating {
            // `floating_faceplate` pinned textures to the window.
            skin::draw::set_texture_origin(egui::Vec2::ZERO);
        }
        if let Some((r, inner)) = faceplate
            && skin::close_button(ui, r, inner, tab.panel)
        {
            self.close.push(tab.panel);
        }
    }

    fn tab_style_override(&self, tab: &DockTab, style: &egui_dock::TabStyle) -> Option<egui_dock::TabStyle> {
        // The canvas gets all the room it can.
        (skin::current().is_some() && tab.panel == PanelId::Canvas).then(|| {
            let mut style = style.clone();
            style.tab_body.inner_margin = egui::Margin { left: 6, right: 6, top: 4, bottom: 7 };
            style
        })
    }

    fn on_tab_button(&mut self, tab: &mut DockTab, response: &egui::Response) {
        // The dock area has laid out an invisible title; draw the skin's tab.
        if let Some(s) = skin::current() {
            let Some(panel) = self.panels.panel_mut(tab.panel) else { return };
            let title = panel.title();
            let active = self.active.contains(&tab.panel);
            let mut rect = response.rect;
            let mut clip = rect.expand2(egui::vec2(24.0, 4.0));
            // A tab wider than its panel (a narrow tools column) stays
            // inside the panel, and ends before the close bolt.
            if let Some(body) = response.ctx.data(|d| d.get_temp::<egui::Rect>(body_rect_id(tab.panel))) {
                let plate = faceplate_from_body(s, tab.panel, body);
                let mut right = body.right() + s.metrics().margin as f32 - 4.0;
                if let Some((c, r)) = s.close_button(plate, faceplate_inner(plate, s.metrics().tab_h)) {
                    right = right.min(c.x - r - 6.0);
                }
                rect.max.x = rect.max.x.min(right).max(rect.min.x + 8.0);
                clip.max.x = clip.max.x.min(right + 2.0);
            }
            let p = response.ctx.layer_painter(response.layer_id).with_clip_rect(clip);
            // Too narrow for the name: the panel's icon instead.
            let label = if rect.width() >= s.tab_width(title) { title } else { tab.panel.icon() };
            let iconic = label != title;
            if iconic {
                s.icon_tab(&p, rect, label, active, response.hovered());
            } else {
                s.tab(&p, rect, label, active, response.hovered());
            }
            if self.floating.contains(&tab.panel) {
                self.tabs.push((rect, label.to_string(), active, response.hovered(), iconic));
            }
        }
    }

    fn title(&mut self, tab: &mut DockTab) -> egui::WidgetText {
        if skin::current().is_some() {
            let title = self.panels.panel_mut(tab.panel).map_or("Unknown", |p| p.title());
            return egui::RichText::new(title).color(egui::Color32::TRANSPARENT).into();
        }
        match self.panels.panel_mut(tab.panel) {
            Some(panel) => panel.title().into(),
            None => "Unknown".into(),
        }
    }

    fn is_closeable(&self, _tab: &DockTab) -> bool {
        // View > Panels brings a closed panel back.
        skin::current().is_none()
    }

    fn scroll_bars(&self, _tab: &DockTab) -> [bool; 2] {
        // Every panel handles its own scrolling.
        [false, false]
    }
}
