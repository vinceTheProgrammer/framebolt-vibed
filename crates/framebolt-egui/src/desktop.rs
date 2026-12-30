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
    style.tab_bar.fill_tab_bar = false;
    style.tab.tab_body.inner_margin = egui::Margin::same(6);
    style.tab.active.text_color = theme::ACCENT;
    if let Some(s) = skin::current() {
        skin_dock(&mut style, s);
        // Drawn before the dock area, from where it put the panels last frame.
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            s.backdrop(ui.painter(), ui.max_rect());
            for node in dock_state.main_surface().iter() {
                if let egui_dock::Node::Leaf(leaf) = node
                    && let Some(tab) = leaf.tabs.get(leaf.active.0)
                {
                    // The content draws later, so this is last frame's offset.
                    let r = leaf.rect;
                    let tab_h = s.metrics().tab_h;
                    let inner = egui::Rect::from_min_max(
                        egui::pos2(r.left() + 7.0, r.top() + tab_h + 1.0),
                        egui::pos2(r.right() - 7.0, r.bottom() - 5.0),
                    );
                    s.panel(ui.painter(), r, inner, tab.panel, skin::panel_scroll(ctx, tab.panel));
                }
            }
            skin::clear_panel_texture();
            let active = dock_state
                .iter_leaves()
                .filter_map(|(_, leaf)| leaf.tabs.get(leaf.active.0).map(|t| t.panel))
                .collect();
            dock_area(dock_state, style).show_inside(ui, &mut TabViewer { shared, queue, panels, active });
        });
        dialogs::show(ctx, shared);
        return;
    }
    dock_area(dock_state, style)
        .show(
            ctx,
            &mut TabViewer {
                shared,
                queue,
                panels,
                active: Vec::new(),
            },
        );

    dialogs::show(ctx, shared);
}

fn dock_area(dock_state: &mut DockState<DockTab>, style: egui_dock::Style) -> DockArea<'_, DockTab> {
    DockArea::new(dock_state)
        .style(style)
        .show_close_buttons(false)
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
}

impl<'a> egui_dock::TabViewer for TabViewer<'a> {
    type Tab = DockTab;

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut DockTab) {
        if let Some(panel) = self.panels.panel_mut(tab.panel) {
            let mut panel_ctx = PanelContext {
                platform: Platform::Desktop,
                shared: self.shared,
                panel_location: PanelLocation::Docked,
                queue: self.queue,
            };

            panel.ui(ui, &mut panel_ctx);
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
            let clip = response.rect.expand2(egui::vec2(24.0, 4.0));
            let p = response.ctx.layer_painter(response.layer_id).with_clip_rect(clip);
            s.tab(&p, response.rect, title, active, response.hovered());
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
        false
    }

    fn scroll_bars(&self, _tab: &DockTab) -> [bool; 2] {
        // Every panel handles its own scrolling.
        [false, false]
    }
}
