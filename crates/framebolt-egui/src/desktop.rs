use egui_dock::{DockArea, DockState, NodeIndex};
use egui_phosphor::regular as icon;
use framebolt_core::dependency_report;
use wgpu::Queue;

use crate::{
    app::SharedApp,
    chrome,
    dialogs::{self, Dialog},
    panels::{Body, Home, PanelContext, PanelId, PanelLocation, PanelRegistry, PanelSpec, Platform},
    shortcuts, skin,
};

#[derive(Clone)]
pub struct DockTab {
    pub panel: PanelId,
}

pub fn create_dock_state() -> DockState<DockTab> {
    let mut dock_state = DockState::new(vec![DockTab {
        panel: PanelId::CANVAS,
    }]);
    let surface = dock_state.main_surface_mut();

    let [canvas, _timeline] = surface.split_below(
        NodeIndex::root(),
        0.70,
        vec![DockTab {
            panel: PanelId::TIMELINE,
        }],
    );
    // For left/above splits the fraction belongs to the new (left) node.
    let [canvas, _tools] = surface.split_left(
        canvas,
        0.08,
        vec![DockTab {
            panel: PanelId::TOOLS,
        }],
    );
    surface.split_right(
        canvas,
        0.80,
        vec![DockTab {
            panel: PanelId::PROPERTIES,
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

    show_menu_bar(ctx, shared, panels, dock_state);
    show_status_bar(ctx, shared);

    let look = chrome::Look::current();
    let skinned = skin::current();
    let mut style = egui_dock::Style::from_egui(ctx.style().as_ref());
    dock_style(&mut style, &look, skinned);
    keep_minimum_sizes(ctx, dock_state, panels, &look, style.separator.width);
    let (groups, tabs) = plan_headers(ctx, dock_state, panels, &look);

    let frame = match skinned {
        Some(_) => egui::Frame::NONE,
        None => egui::Frame::central_panel(&ctx.style()).inner_margin(0.0),
    };
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        if let Some(s) = skinned {
            // Drawn before the dock area, from where it put the panels last frame.
            s.backdrop(ui.painter(), ui.max_rect());
            for g in groups.iter().filter(|g| g.main) {
                let r = g.rect;
                skin::set_panel_closable(g.header.close.is_some());
                s.panel(ui.painter(), r, faceplate_inner(r, look.tab_h), g.active, skin::panel_scroll(ctx, g.active));
            }
            skin::set_panel_closable(true);
            skin::clear_panel_texture();
            // Panels popped out into floating windows draw their own faceplate
            // (see `TabViewer::ui`), so the window itself is left bare.
            let visuals = &mut ui.style_mut().visuals;
            visuals.window_fill = egui::Color32::TRANSPARENT;
            visuals.window_stroke = egui::Stroke::NONE;
            visuals.window_shadow = egui::Shadow::NONE;
            ui.style_mut().spacing.window_margin = egui::Margin::ZERO;
        }
        let floating = dock_state
            .iter_leaves()
            .filter(|(surface, _)| !surface.is_main())
            .flat_map(|(_, leaf)| leaf.tabs.iter().map(|t| t.panel))
            .collect();
        let mut viewer = TabViewer {
            shared,
            queue,
            panels,
            look,
            groups: &groups,
            plans: &tabs,
            floating,
            drawn: Vec::new(),
            close: Vec::new(),
            activate: Vec::new(),
        };
        dock_area(dock_state, style).show_inside(ui, &mut viewer);
        let (close, activate) = (viewer.close, viewer.activate);
        for panel in activate {
            if let Some(at) = dock_state.find_tab_from(|t| t.panel == panel) {
                dock_state.set_active_tab(at);
            }
        }
        for panel in close {
            close_panel(dock_state, panel);
        }
    });
    dialogs::show(ctx, shared);
}

/// A tab group's header as planned from where the dock put it last frame.
struct Group {
    rect: egui::Rect,
    main: bool,
    active: PanelId,
    tabs: Vec<PanelId>,
    header: chrome::Header,
}

/// One tab's place in its group's header.
struct TabPlan {
    group: usize,
    index: usize,
}

/// What the chrome knows about a panel: its spec, or a stand-in for a tab
/// whose panel is not registered (a plugin that went away).
fn spec_or_default(panels: &PanelRegistry, id: PanelId) -> PanelSpec {
    panels.spec(id).cloned().unwrap_or_else(|| PanelSpec::new(id, id.key(), crate::panels::FALLBACK_ICON))
}

/// Lay out every tab group's header (see [`chrome`]) and scroll the dock's
/// tabs to match.
fn plan_headers(
    ctx: &egui::Context,
    dock_state: &mut DockState<DockTab>,
    panels: &PanelRegistry,
    look: &chrome::Look,
) -> (Vec<Group>, Vec<(PanelId, TabPlan)>) {
    let measure = chrome::measure(ctx);
    let mut groups = Vec::new();
    let mut plans = Vec::new();
    for (surface, leaf) in dock_state.iter_leaves_mut() {
        if leaf.tabs.is_empty() || leaf.rect.width() < 1.0 {
            continue;
        }
        let specs: Vec<PanelSpec> = leaf.tabs.iter().map(|t| spec_or_default(panels, t.panel)).collect();
        let titles: Vec<&str> = specs.iter().map(|s| s.title.as_str()).collect();
        let active = leaf.active.0.min(leaf.tabs.len() - 1);
        let header = chrome::layout(leaf.rect.width(), &titles, active, specs[active].closable, look, &measure);
        leaf.scroll = header.scroll;
        let g = groups.len();
        for (index, t) in leaf.tabs.iter().enumerate() {
            plans.push((t.panel, TabPlan { group: g, index }));
        }
        groups.push(Group {
            rect: leaf.rect,
            main: surface.is_main(),
            active: leaf.tabs[active].panel,
            tabs: leaf.tabs.iter().map(|t| t.panel).collect(),
            header,
        });
    }
    (groups, plans)
}

/// The plate inside a docked panel's faceplate, `r` being its tab group.
fn faceplate_inner(r: egui::Rect, tab_h: f32) -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(r.left() + 7.0, r.top() + tab_h + 1.0), egui::pos2(r.right() - 7.0, r.bottom() - 5.0))
}

/// Take a panel out of the dock; View > Panels brings it back.
fn close_panel(dock_state: &mut DockState<DockTab>, panel: PanelId) {
    if let Some(at) = dock_state.find_tab_from(|t| t.panel == panel) {
        dock_state.remove_tab(at);
    }
}

/// Put a closed panel back, on the side it calls home.
fn open_panel(dock_state: &mut DockState<DockTab>, panel: PanelId, home: Home) {
    let tab = DockTab { panel };
    let tree = dock_state.main_surface_mut();
    if tree.is_empty() {
        *tree = egui_dock::Tree::new(vec![tab]);
        return;
    }
    let root = NodeIndex::root();
    match home {
        Home::Left => drop(tree.split_left(root, 0.12, vec![tab])),
        Home::Right => drop(tree.split_right(root, 0.80, vec![tab])),
        Home::Bottom => drop(tree.split_below(root, 0.70, vec![tab])),
        Home::Center => tree.push_to_first_leaf(tab),
    }
}

fn body_rect_id(panel: PanelId) -> egui::Id {
    egui::Id::new(("panel_body", panel))
}

/// The least width (or height, when `vertical`) of a tab group.
fn least_size(ctx: &egui::Context, panels: &PanelRegistry, look: &chrome::Look, leaf: &egui_dock::LeafNode<DockTab>, vertical: bool) -> f32 {
    let Some(tab) = leaf.tabs.get(leaf.active.0) else { return 0.0 };
    let spec = spec_or_default(panels, tab.panel);
    let least = look.least_group_size(&spec, crate::panels::reported_least_size(ctx, tab.panel), leaf.tabs.len());
    if vertical { least.y } else { least.x }
}

/// The least size of the dock subtree at `node`, along x or y.
fn subtree_least(
    ctx: &egui::Context,
    panels: &PanelRegistry,
    look: &chrome::Look,
    tree: &egui_dock::Tree<DockTab>,
    node: NodeIndex,
    vertical: bool,
    sep: f32,
) -> f32 {
    if node.0 >= tree.len() {
        return 0.0;
    }
    let both = |tree| {
        (
            subtree_least(ctx, panels, look, tree, node.left(), vertical, sep),
            subtree_least(ctx, panels, look, tree, node.right(), vertical, sep),
        )
    };
    match &tree[node] {
        egui_dock::Node::Leaf(leaf) => least_size(ctx, panels, look, leaf, vertical),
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
/// tab group keeps its own (see [`chrome::Look::least_group_size`]).
fn keep_minimum_sizes(ctx: &egui::Context, dock_state: &mut DockState<DockTab>, panels: &PanelRegistry, look: &chrome::Look, sep: f32) {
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
        let a = subtree_least(ctx, panels, look, tree, node.left(), vertical, sep) + sep * 0.5;
        let b = subtree_least(ctx, panels, look, tree, node.right(), vertical, sep) + sep * 0.5;
        let (lo, hi) = (a / range, 1.0 - b / range);
        // When both sides can't have their least, they share the shortfall.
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
        // The chrome draws and handles the close buttons.
        .show_close_buttons(false)
        .show_leaf_close_all_buttons(false)
        .show_leaf_collapse_buttons(false)
}

/// The dock area lays out and handles tabs (clicks, dragging to re-dock);
/// the chrome draws them, so the dock paints none of its own.
fn dock_style(style: &mut egui_dock::Style, look: &chrome::Look, skinned: Option<&dyn skin::Skin>) {
    let clear = egui::Color32::TRANSPARENT;
    style.separator.extra = 1.0;
    style.tab_bar.fill_tab_bar = false;
    style.tab_bar.height = look.tab_h;
    style.tab_bar.hline_color = clear;
    // The chrome fits every tab in its header; no scroll bar under it.
    style.tab_bar.show_scroll_bar_on_overflow = false;
    style.tab.spacing = look.gap;
    style.tab.minimum_width = Some(look.comfort_w.max(look.icon_w));
    style.tab.hline_below_active_tab_name = false;
    style.tab.tab_body.inner_margin = look.egui_margin(Body::Padded);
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
    let Some(s) = skinned else { return };
    let m = s.metrics();
    style.dock_area_padding = Some(egui::Margin::symmetric((m.gap * 0.5) as i8 + 2, 0));
    style.main_surface_border_stroke = egui::Stroke::NONE;
    style.separator.width = m.gap;
    style.separator.color_idle = clear;
    style.separator.color_hovered = s.palette().accent.gamma_multiply(0.5);
    style.separator.color_dragged = s.palette().accent;
    style.tab_bar.bg_fill = clear;
    style.tab.tab_body.bg_fill = clear;
    style.tab.tab_body.stroke = egui::Stroke::NONE;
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

fn show_menu_bar(ctx: &egui::Context, shared: &mut SharedApp, panels: &PanelRegistry, dock_state: &mut DockState<DockTab>) {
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
                    for spec in panels.specs() {
                        let mut open = dock_state.find_tab_from(|t| t.panel == spec.id).is_some();
                        let label = format!("{}  {}", chrome::drawable_icon(ui.ctx(), spec.icon), spec.title);
                        // A panel that can't be closed can still be brought back.
                        let enabled = spec.closable || !open;
                        if ui.add_enabled(enabled, egui::Checkbox::new(&mut open, label)).changed() {
                            if open {
                                open_panel(dock_state, spec.id, spec.home);
                            } else {
                                close_panel(dock_state, spec.id);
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
    look: chrome::Look,
    groups: &'a [Group],
    plans: &'a [(PanelId, TabPlan)],
    /// Panels in floating windows.
    floating: Vec<PanelId>,
    /// The tabs drawn so far this frame, to place a close button inside one
    /// and to draw them again on top of a floating panel's faceplate.
    drawn: Vec<DrawnTab>,
    /// Panels to close after the dock has drawn.
    close: Vec<PanelId>,
    /// Panels to bring to the front of their group after the dock has drawn.
    activate: Vec<PanelId>,
}

struct DrawnTab {
    panel: PanelId,
    rect: egui::Rect,
    text: String,
    icon: bool,
    active: bool,
    hovered: bool,
    /// The close slot inside the tab (Modern), and whether it is hot.
    close: Option<(egui::Rect, bool)>,
}

impl TabViewer<'_> {
    fn plan(&self, panel: PanelId) -> Option<(&Group, &chrome::Slot)> {
        let (_, p) = self.plans.iter().find(|(id, _)| *id == panel)?;
        let g = &self.groups[p.group];
        Some((g, &g.header.tabs[p.index]))
    }

    /// Paint the faceplate of a panel in a floating window, behind its
    /// content, and its tabs again on top. On the main surface the faceplates
    /// are painted before the dock area; a window would cover them.
    fn floating_faceplate(&self, ui: &mut egui::Ui, s: &dyn skin::Skin, panel: PanelId, group: egui::Rect, closable: bool) {
        let r = group;
        let inner = faceplate_inner(r, self.look.tab_h);
        // Ignore the body's clip so the faceplate reaches under the tabs.
        let p = egui::Painter::new(ui.ctx().clone(), ui.layer_id(), r.expand(4.0));
        // The app's backdrop first: some skins' panels are see-through.
        // Textures pinned to the window, so they move with it.
        skin::draw::set_texture_origin(r.min.to_vec2());
        s.backdrop(&p, r);
        skin::set_panel_closable(closable);
        s.panel(&p, r, inner, panel, skin::panel_scroll(ui.ctx(), panel));
        skin::set_panel_closable(true);
        skin::clear_panel_texture();
        for t in &self.drawn {
            if r.contains(t.rect.center()) {
                let p = p.with_clip_rect(chrome::header_rect(r, &self.look).expand2(egui::vec2(0.0, 4.0)));
                chrome::paint_tab(&p, t.rect, &t.text, t.icon, t.active, t.hovered, t.close);
            }
        }
    }

    /// The close and overflow buttons of `group`'s header, laid over the
    /// header `bar` of this frame. Called after the tabs, so they win.
    fn header_buttons(&mut self, ui: &mut egui::Ui, g: &Group, bar: egui::Rect, group: egui::Rect) {
        let spec = spec_or_default(self.panels, g.active);
        if let Some(slot) = g.header.close {
            let hit = match self.look.close {
                // The look's own close button (Tactile's bolt) or the slot.
                chrome::CloseSlot::Trailing(_) => skin::current()
                    .and_then(|s| s.close_button(group, faceplate_inner(group, self.look.tab_h)))
                    .map(|(c, r)| egui::Rect::from_center_size(c, egui::Vec2::splat(2.0 * r + 8.0)))
                    .unwrap_or_else(|| chrome::slot_rect(bar, slot)),
                chrome::CloseSlot::InTab(_) => self
                    .drawn
                    .iter()
                    .find(|t| t.panel == g.active)
                    .and_then(|t| t.close)
                    .map_or_else(|| chrome::slot_rect(bar, slot), |(r, _)| r),
            };
            let resp = header_button(ui, hit, ("close_panel", g.active))
                .on_hover_text(format!("Close {}", spec.title))
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                self.close.push(g.active);
            }
        }
        if let Some(slot) = g.header.overflow {
            let rect = chrome::slot_rect(bar, slot);
            let resp = header_button(ui, rect, ("panel_overflow", g.active)).on_hover_text("All panels here");
            let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
            chrome::paint_overflow(&ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(rect), rect, resp.hovered(), open);
            egui::Popup::menu(&resp).show(|ui| {
                for &id in &g.tabs {
                    let s = spec_or_default(self.panels, id);
                    let label = format!("{}  {}", chrome::drawable_icon(ui.ctx(), s.icon), s.title);
                    if ui.selectable_label(id == g.active, label).clicked() {
                        self.activate.push(id);
                    }
                }
                if spec.closable {
                    ui.separator();
                    if ui.button(format!("Close {}", spec.title)).clicked() {
                        self.close.push(g.active);
                    }
                }
            });
        }
    }
}

/// A click target on a header, outside the clip of the panel's content.
fn header_button(ui: &mut egui::Ui, rect: egui::Rect, id: impl std::hash::Hash) -> egui::Response {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect);
    child.interact(rect, egui::Id::new(id), egui::Sense::click())
}

impl<'a> egui_dock::TabViewer for TabViewer<'a> {
    type Tab = DockTab;

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut DockTab) {
        let spec = spec_or_default(self.panels, tab.panel);
        let body = ui.max_rect();
        ui.ctx().data_mut(|d| d.insert_temp(body_rect_id(tab.panel), body));
        let group = chrome::group_from_body(body, &self.look, spec.body);
        let bar = chrome::header_rect(group, &self.look);
        let plan = self.plans.iter().find(|(id, _)| *id == tab.panel).map(|(_, p)| p.group);
        let floating = self.floating.contains(&tab.panel);
        if let Some(s) = skin::current()
            && floating
        {
            let closable = plan.is_some_and(|g| self.groups[g].header.close.is_some());
            self.floating_faceplate(ui, s, tab.panel, group, closable);
        }
        // Panel content keeps the real window look for its own popups.
        let base = ui.ctx().style();
        ui.style_mut().visuals.window_fill = base.visuals.window_fill;
        ui.style_mut().visuals.window_stroke = base.visuals.window_stroke;
        ui.style_mut().visuals.window_shadow = base.visuals.window_shadow;
        ui.style_mut().spacing.window_margin = base.spacing.window_margin;
        // A body with no room at all is not drawn into.
        if body.width() >= 1.0
            && body.height() >= 1.0
            && let Some(panel) = self.panels.panel_mut(tab.panel)
        {
            let mut panel_ctx = PanelContext {
                platform: Platform::Desktop,
                shared: self.shared,
                panel_location: if floating { PanelLocation::Floating } else { PanelLocation::Docked },
                queue: self.queue,
            };
            ui.scope(|ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(body));
                panel.ui(ui, &mut panel_ctx);
            });
        }
        if floating {
            // `floating_faceplate` pinned textures to the window.
            skin::draw::set_texture_origin(egui::Vec2::ZERO);
        }
        if let Some(g) = plan {
            let groups = self.groups;
            self.header_buttons(ui, &groups[g], bar, group);
        }
    }

    fn tab_style_override(&self, tab: &DockTab, style: &egui_dock::TabStyle) -> Option<egui_dock::TabStyle> {
        let mut style = style.clone();
        let kind = self.panels.spec(tab.panel).map_or(Body::Padded, |s| s.body);
        style.tab_body.inner_margin = self.look.egui_margin(kind);
        if let Some((_, slot)) = self.plan(tab.panel) {
            style.minimum_width = Some(slot.dock_w);
        }
        Some(style)
    }

    fn on_tab_button(&mut self, tab: &mut DockTab, response: &egui::Response) {
        let spec = spec_or_default(self.panels, tab.panel);
        let plan = self.plan(tab.panel).map(|(g, slot)| (g.active == tab.panel, slot.clone(), g.rect, g.header.clone()));
        if response.middle_clicked() && spec.closable {
            self.close.push(tab.panel);
        }
        let (active, slot, group, header) = match plan {
            Some(p) => p,
            // Not planned yet (its first frame): the full name where the dock put it.
            None => {
                let slot = chrome::Slot { label: chrome::Label::Full, x: 0.0, w: response.rect.width(), dock_w: 0.0 };
                (false, slot, response.rect, chrome::Header { tabs: Vec::new(), overflow: None, close: None, scroll: 0.0 })
            }
        };
        let (text, icon) = match &slot.label {
            chrome::Label::Hidden => return,
            chrome::Label::Full => (spec.title.clone(), false),
            chrome::Label::Short(s) => (s.clone(), false),
            chrome::Label::Icon => (chrome::drawable_icon(&response.ctx, spec.icon).to_string(), true),
        };
        if slot.label != chrome::Label::Full {
            response.clone().on_hover_text(&spec.title);
        }
        let rect = egui::Rect::from_min_size(response.rect.min, egui::vec2(slot.w, response.rect.height()));
        let close = match self.look.close {
            chrome::CloseSlot::InTab(w) if active && header.close.is_some() => {
                let c = egui::Rect::from_min_max(egui::pos2(rect.right() - w, rect.top()), rect.max);
                Some((c, response.ctx.pointer_hover_pos().is_some_and(|p| c.contains(p))))
            }
            _ => None,
        };
        // Clipped to the header, short of the overflow and trailing close
        // buttons; a tab being dragged goes where the pointer takes it.
        let dragged = response.layer_id.order == egui::Order::Tooltip;
        let clip = if dragged {
            rect.expand(24.0)
        } else {
            let bar = chrome::header_rect(group, &self.look);
            let mut right = bar.right();
            if let Some((x, _)) = header.overflow {
                right = right.min(bar.left() + x);
            }
            if let (Some((x, _)), chrome::CloseSlot::Trailing(_)) = (header.close, self.look.close) {
                right = right.min(bar.left() + x);
            }
            egui::Rect::from_min_max(egui::pos2(bar.left(), bar.top() - 4.0), egui::pos2(right + 2.0, bar.bottom() + 4.0))
        };
        let p = response.ctx.layer_painter(response.layer_id).with_clip_rect(clip);
        chrome::paint_tab(&p, rect, &text, icon, active, response.hovered(), close);
        self.drawn.push(DrawnTab { panel: tab.panel, rect, text, icon, active, hovered: response.hovered(), close });
    }

    fn id(&mut self, tab: &mut DockTab) -> egui::Id {
        // Keyed by the panel, not its title: two panels may share a name.
        egui::Id::new(("dock_tab", tab.panel))
    }

    fn title(&mut self, _tab: &mut DockTab) -> egui::WidgetText {
        // The chrome draws the tabs; the dock lays out an empty one, as wide
        // as `tab_style_override` asks.
        "".into()
    }

    fn is_closeable(&self, tab: &DockTab) -> bool {
        // For the dock's right-click menu on a tab.
        self.panels.spec(tab.panel).is_none_or(|s| s.closable)
    }

    fn scroll_bars(&self, _tab: &DockTab) -> [bool; 2] {
        // Every panel handles its own scrolling.
        [false, false]
    }
}
