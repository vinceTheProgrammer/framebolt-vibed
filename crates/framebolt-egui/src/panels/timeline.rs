//! The timeline: transport controls, keyframe/frame/layer actions and a
//! layer × frame grid.
//!
//! In the grid, a dot marks a keyframe (hollow when its drawing is empty)
//! and the bar after it shows how long that drawing stays on screen.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use egui_phosphor::regular as icon;
use framebolt_document::Editor;

use crate::{
    panels::{Home, Panel, PanelContext, PanelId, PanelSpec, Platform},
    skin, theme, widgets,
};

mod sheet;

#[derive(Default)]
pub struct TimelinePanel {
    /// Grid scroll offset in points (x = frames, y = layers).
    scroll: Vec2,
    /// Layer being renamed: (layer id, text).
    rename: Option<(u64, String)>,
    /// Frame the playhead was on last time we drew, to follow playback.
    last_frame: usize,
    /// Scroll offset of the exposure sheet (x = layers, y = frames).
    sheet_scroll: Vec2,
    /// Frame the exposure sheet last followed.
    sheet_frame: usize,
}

struct Metrics {
    header_w: f32,
    ruler_h: f32,
    row_h: f32,
    cell_w: f32,
    button: f32,
}

impl Metrics {
    fn for_platform(platform: Platform) -> Metrics {
        match platform {
            Platform::Desktop if skin::current().is_some() => {
                let s = skin::current().unwrap().metrics();
                Metrics { header_w: 184.0, ruler_h: s.ruler_h, row_h: s.row_h, cell_w: s.cell_w, button: s.button }
            }
            Platform::Desktop => Metrics {
                header_w: 180.0,
                ruler_h: 22.0,
                row_h: 28.0,
                cell_w: 16.0,
                button: 28.0,
            },
            Platform::Mobile => Metrics {
                // Skins put a lamp or similar on the header; keep names readable.
                header_w: if skin::current().is_some() { 168.0 } else { 128.0 },
                ruler_h: 26.0,
                row_h: 38.0,
                cell_w: 26.0,
                button: 40.0,
            },
        }
    }
}

impl Panel for TimelinePanel {
    fn spec(&self) -> PanelSpec {
        PanelSpec::new(PanelId::TIMELINE, "Timeline", egui_phosphor::regular::FILM_STRIP).home(Home::Bottom).min_size(egui::vec2(140.0, 90.0))
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext) {
        let mut m = Metrics::for_platform(ctx.platform);
        let editor = &mut ctx.shared.editor;
        editor.clamp();

        // A panel taller than wide shows the frames running down the page,
        // like an animator's exposure sheet.
        let size = ui.available_size();
        let vertical = size.y > size.x;

        toolbar(ui, editor, &m, ctx.platform, vertical);
        ui.add_space(2.0);

        let rect = ui.available_rect_before_wrap();
        if vertical {
            if rect.height() > 80.0 && rect.width() > 90.0 {
                ui.allocate_rect(rect, Sense::hover());
                self.sheet(ui, editor, &m, rect, ctx.platform);
            }
            return;
        }
        if ctx.platform == Platform::Mobile {
            // Narrow timelines give the grid most of the width; names clip.
            m.header_w = m.header_w.min((rect.width() * 0.34).max(108.0));
        }
        if rect.height() < m.ruler_h + 4.0 || rect.width() < m.header_w + 20.0 {
            return;
        }
        ui.allocate_rect(rect, Sense::hover());
        self.grid(ui, editor, &m, rect, ctx.platform);
    }
}

/// The toolbar's groups of controls, in order.
const GROUPS: usize = 3;

/// The timeline's controls in rows: as many whole groups to a row as fit,
/// wrapping to the next row between groups; a group wider than the panel
/// wraps within itself.
fn toolbar(ui: &mut egui::Ui, editor: &mut Editor, m: &Metrics, platform: Platform, vertical: bool) {
    let gap = skin::current().map_or(3.0, |s| s.metrics().button_gap);
    // Each group's width on one line, from when it last drew on one line.
    let id = ui.id().with("timeline_toolbar_widths");
    let mut widths = ui.ctx().data(|d| d.get_temp::<[f32; GROUPS]>(id)).unwrap_or_default();
    let available = ui.available_width();
    let sep = 12.0 + 2.0 * gap;
    // Skinned rows start a little in (see below).
    let lead = if skin::current().is_some() { 5.0 + gap } else { 0.0 };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap + 2.0);
        let mut g = 0;
        while g < GROUPS {
            let mut row = vec![g];
            let mut used = lead + widths[g];
            while g + 1 < GROUPS && used + sep + widths[g + 1] <= available {
                g += 1;
                used += sep + widths[g];
                row.push(g);
            }
            g += 1;
            ui.horizontal(|ui| {
                if skin::current().is_some() {
                    // Slanted and tilted buttons overhang their box a little.
                    ui.add_space(5.0);
                }
                for (k, &group) in row.iter().enumerate() {
                    if k > 0 {
                        skin::separator(ui);
                    }
                    if widths[group] > ui.available_width() {
                        ui.horizontal_wrapped(|ui| toolbar_group(ui, editor, m, platform, vertical, group));
                    } else {
                        let r = ui.horizontal(|ui| toolbar_group(ui, editor, m, platform, vertical, group));
                        widths[group] = r.response.rect.width();
                    }
                }
            });
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, widths));
}

/// One group of the toolbar: 0 playback, 1 keyframes, 2 layers.
fn toolbar_group(ui: &mut egui::Ui, editor: &mut Editor, m: &Metrics, platform: Platform, vertical: bool, group: usize) {
    let b = m.button;
    match group {
        0 => {
if widgets::action_button(ui, icon::SKIP_BACK, "First frame", b).clicked() {
                editor.playing = false;
                editor.set_frame(0);
            }
            if widgets::action_button(ui, icon::CARET_DOUBLE_LEFT, "Previous keyframe", b).clicked() {
                editor.playing = false;
                let prev = editor
                    .current_layer()
                    .keys
                    .range(..editor.frame)
                    .next_back()
                    .map(|(k, _)| *k);
                if let Some(k) = prev {
                    editor.set_frame(k);
                }
            }
            if widgets::action_button(ui, icon::CARET_LEFT, "Previous frame (,)", b).clicked() {
                editor.playing = false;
                editor.step_frame(false);
            }
            let play = if editor.playing { icon::PAUSE } else { icon::PLAY };
            if widgets::icon_button(ui, play, "Play / pause (Enter)", editor.playing, b).clicked() {
                editor.toggle_playback();
            }
            if widgets::action_button(ui, icon::CARET_RIGHT, "Next frame (.)", b).clicked() {
                editor.playing = false;
                editor.step_frame(true);
            }
            if widgets::action_button(ui, icon::CARET_DOUBLE_RIGHT, "Next keyframe", b).clicked() {
                editor.playing = false;
                if let Some(k) = editor.current_layer().next_key(editor.frame)
                    && k < editor.doc.frame_count
                {
                    editor.set_frame(k);
                }
            }
            if widgets::action_button(ui, icon::SKIP_FORWARD, "Last frame", b).clicked() {
                editor.playing = false;
                editor.set_frame(editor.doc.frame_count - 1);
            }
            if widgets::icon_button(ui, icon::REPEAT, "Loop playback", editor.looping, b).clicked() {
                editor.looping = !editor.looping;
            }
            
            if skin::current().is_some() {
                ui.add_space(6.0);
            }
            if !skin::current().is_some_and(|s| s.counter(ui, editor.frame + 1, editor.doc.frame_count)) {
                // One piece: it moves to the next row whole rather than splitting.
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{:>3} / {}", editor.frame + 1, editor.doc.frame_count)).monospace(),
                    )
                    .extend(),
                );
            }
            if platform == Platform::Desktop {
                let mut fps = editor.doc.fps;
                if skin::current().is_some() {
                    ui.add_space(6.0);
                }
                if skin::drag_value(ui, egui::DragValue::new(&mut fps).range(1..=120).suffix(" fps"))
                    .changed()
                {
                    editor.checkpoint();
                    editor.doc.fps = fps;
                }
            }
        }
        1 => {
let editable = editor.layer_editable();
            if widgets::action_button_enabled(ui, editable, icon::DIAMOND, "New blank keyframe (F6)", b).clicked() {
                editor.insert_blank_key();
            }
            if widgets::action_button_enabled(ui, editable, icon::COPY, "Duplicate keyframe (Shift+F6)", b).clicked() {
                editor.duplicate_key();
            }
            let is_key = editor.current_layer().is_key(editor.frame);
            if widgets::action_button_enabled(ui, editable && is_key, icon::X, "Clear keyframe", b).clicked() {
                editor.clear_key();
            }
            if widgets::action_button(ui, icon::PLUS_SQUARE, "Insert frame after this one (F5)", b).clicked() {
                editor.insert_frame();
            }
            if widgets::action_button_enabled(ui, editor.doc.frame_count > 1, icon::MINUS_SQUARE, "Delete this frame", b)
                .clicked()
            {
                editor.delete_frame();
            }
            if widgets::icon_button(ui, icon::GHOST, "Onion skin", editor.onion_skin, b).clicked() {
                editor.onion_skin = !editor.onion_skin;
            }
        }
        _ => {
if widgets::action_button(ui, icon::STACK_PLUS, "New layer", b).clicked() {
                editor.add_layer();
            }
            if platform == Platform::Desktop
                && widgets::action_button(ui, icon::STACK, "Duplicate layer", b).clicked()
            {
                editor.duplicate_layer();
            }
            // On the exposure sheet layers are columns, the top one on the left.
            let (up, down) = if vertical { (icon::ARROW_LEFT, icon::ARROW_RIGHT) } else { (icon::ARROW_UP, icon::ARROW_DOWN) };
            let top = editor.layer + 1 >= editor.doc.layers.len();
            if widgets::action_button_enabled(ui, !top, up, "Move layer up", b).clicked() {
                editor.move_layer(true);
            }
            if widgets::action_button_enabled(ui, editor.layer > 0, down, "Move layer down", b).clicked() {
                editor.move_layer(false);
            }
            let many = editor.doc.layers.len() > 1;
            if widgets::action_button_enabled(ui, many, icon::TRASH, "Delete layer", b).clicked() {
                editor.remove_layer(editor.layer);
            }
        }
    }
}

impl TimelinePanel {
    fn grid(&mut self, ui: &mut egui::Ui, editor: &mut Editor, m: &Metrics, rect: Rect, platform: Platform) {
        let layers = editor.doc.layers.len();
        let frames = editor.doc.frame_count;

        let ruler = Rect::from_min_max(pos2(rect.left() + m.header_w, rect.top()), pos2(rect.right(), rect.top() + m.ruler_h));
        let headers = Rect::from_min_max(pos2(rect.left(), rect.top() + m.ruler_h), pos2(rect.left() + m.header_w, rect.bottom()));
        let cells = Rect::from_min_max(pos2(rect.left() + m.header_w, rect.top() + m.ruler_h), rect.max);

        // ----- scrolling --------------------------------------------------
        let content = vec2(frames as f32 * m.cell_w + 40.0, layers as f32 * m.row_h);
        let max_scroll = (content - cells.size()).max(Vec2::ZERO);
        if ui.rect_contains_pointer(rect) {
            let (delta, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
            if shift {
                self.scroll.x -= delta.y + delta.x;
            } else {
                self.scroll.x -= delta.x;
                self.scroll.y -= delta.y;
            }
        }
        // Follow the playhead when it moves (playback, shortcuts).
        if editor.frame != self.last_frame {
            let x = editor.frame as f32 * m.cell_w;
            if x < self.scroll.x {
                self.scroll.x = x;
            } else if x + m.cell_w > self.scroll.x + cells.width() {
                self.scroll.x = x + m.cell_w - cells.width();
            }
            self.last_frame = editor.frame;
        }
        self.scroll = self.scroll.clamp(Vec2::ZERO, max_scroll);

        let frame_at = |x: f32, scroll: f32| ((x - cells.left() + scroll) / m.cell_w).floor().max(0.0) as usize;
        let row_layer = |row: usize| layers - 1 - row;
        let row_at = |y: f32, scroll: f32| ((y - cells.top() + scroll) / m.row_h).floor().max(0.0) as usize;

        // ----- input: ruler scrub ----------------------------------------
        let ruler_resp = ui.interact(ruler, ui.id().with("ruler"), Sense::click_and_drag());
        if (ruler_resp.clicked() || ruler_resp.dragged())
            && let Some(p) = ruler_resp.interact_pointer_pos()
        {
            editor.playing = false;
            editor.set_frame(frame_at(p.x, self.scroll.x).min(frames - 1));
        }

        // ----- input: cells -----------------------------------------------
        let cells_resp = ui.interact(cells, ui.id().with("cells"), Sense::click_and_drag());
        let pick = |editor: &mut Editor, p: Pos2, scroll: Vec2, set_layer: bool| {
            let row = row_at(p.y, scroll.y);
            if set_layer && row < layers {
                editor.set_layer(row_layer(row));
            }
            editor.playing = false;
            editor.set_frame(frame_at(p.x, scroll.x).min(frames - 1));
        };
        if cells_resp.clicked() || cells_resp.secondary_clicked() {
            if let Some(p) = cells_resp.interact_pointer_pos() {
                pick(editor, p, self.scroll, true);
            }
        } else if cells_resp.dragged() {
            if platform == Platform::Mobile {
                // On touch screens dragging the grid scrolls it.
                self.scroll -= cells_resp.drag_delta();
                self.scroll = self.scroll.clamp(Vec2::ZERO, max_scroll);
            } else if let Some(p) = cells_resp.interact_pointer_pos() {
                pick(editor, p, self.scroll, cells_resp.drag_started());
            }
        }
        cells_resp.context_menu(|ui| cell_menu(ui, editor));

        if let Some(skin) = skin::current() {
            if let Some(dragged) = scroll_indicators(ui, cells, content, self.scroll, platform) {
                self.scroll = dragged.clamp(Vec2::ZERO, max_scroll);
            }
            let x_of = |f: usize| cells.left() + f as f32 * m.cell_w - self.scroll.x;
            let scroll_y = self.scroll.y;
            let y_of = |row: usize| cells.top() + row as f32 * m.row_h - scroll_y;
            paint_skinned(ui, editor, m, skin, rect, ruler, headers, cells, &x_of, &y_of);
            self.headers(ui, editor, m, headers, &y_of);
            return;
        }

        // ----- painting ----------------------------------------------------
        let painter = ui.painter_at(rect);
        let visuals = ui.visuals();
        painter.rect_filled(rect, 0.0, visuals.extreme_bg_color);
        painter.rect_filled(ruler, 0.0, visuals.panel_fill);
        painter.rect_filled(
            Rect::from_min_max(rect.min, pos2(headers.right(), ruler.bottom())),
            0.0,
            visuals.panel_fill,
        );
        painter.text(
            pos2(rect.left() + 8.0, rect.top() + m.ruler_h * 0.5),
            Align2::LEFT_CENTER,
            format!("{layers} layer{}", if layers == 1 { "" } else { "s" }),
            FontId::proportional(11.0),
            Color32::from_gray(140),
        );

        let scroll = self.scroll;
        let first_visible = (scroll.x / m.cell_w).floor() as usize;
        let last_visible = (((scroll.x + cells.width()) / m.cell_w).ceil() as usize).min(frames);
        let x_of = |f: usize| cells.left() + f as f32 * m.cell_w - scroll.x;
        let y_of = |row: usize| cells.top() + row as f32 * m.row_h - scroll.y;

        // Ruler ticks and labels.
        let label_every = if m.cell_w >= 10.0 { 5 } else { 10 };
        let ruler_painter = painter.with_clip_rect(ruler);
        for f in first_visible..last_visible {
            let x = x_of(f);
            let number = f + 1;
            let major = number % label_every == 0 || number == 1;
            let h = if major { 8.0 } else { 4.0 };
            ruler_painter.line_segment(
                [pos2(x, ruler.bottom() - h), pos2(x, ruler.bottom())],
                Stroke::new(1.0_f32, Color32::from_gray(80)),
            );
            if major {
                ruler_painter.text(
                    pos2(x + 2.0, ruler.top() + 3.0),
                    Align2::LEFT_TOP,
                    number.to_string(),
                    FontId::monospace(10.0),
                    Color32::from_gray(150),
                );
            }
        }

        // Cells.
        let cell_painter = painter.with_clip_rect(cells);
        let end_x = x_of(frames);
        for row in 0..layers {
            let li = row_layer(row);
            let layer = &editor.doc.layers[li];
            let y = y_of(row);
            let row_rect = Rect::from_min_max(pos2(cells.left(), y), pos2(end_x.min(cells.right()), y + m.row_h));
            if !cell_painter.clip_rect().intersects(row_rect.expand(m.row_h)) {
                continue;
            }

            let current_row = li == editor.layer;
            let row_bg = if current_row { Color32::from_rgb(48, 50, 57) } else { Color32::from_rgb(37, 39, 44) };
            cell_painter.rect_filled(row_rect, 0.0, row_bg);

            // Every 5th frame gets a slightly lighter column.
            for f in first_visible..last_visible {
                if (f + 1) % 5 == 0 {
                    let r = Rect::from_min_size(pos2(x_of(f), y), vec2(m.cell_w, m.row_h));
                    cell_painter.rect_filled(r, 0.0, Color32::from_white_alpha(6));
                }
            }

            // Exposure bars and key markers.
            let dim = !layer.visible;
            let bar = if current_row { theme::ACCENT_DIM } else { Color32::from_rgb(78, 82, 92) };
            let bar = if dim { bar.gamma_multiply(0.4) } else { bar };
            for (&key, drawing) in &layer.keys {
                if key >= frames {
                    break;
                }
                let end = layer.exposure_end(key, frames);
                let x0 = x_of(key);
                let x1 = x_of(end + 1);
                if x1 < cells.left() || x0 > cells.right() {
                    continue;
                }
                let bar_rect = Rect::from_min_max(pos2(x0 + 1.0, y + 5.0), pos2(x1 - 1.0, y + m.row_h - 5.0));
                cell_painter.rect_filled(bar_rect, CornerRadius::same(4), bar);
                let c = pos2(x0 + m.cell_w * 0.5, y + m.row_h * 0.5);
                let r = (m.cell_w.min(m.row_h) * 0.28).max(3.0);
                let marker = if current_row { theme::ACCENT } else { Color32::from_gray(200) };
                if drawing.shapes.is_empty() {
                    cell_painter.circle_stroke(c, r, Stroke::new(1.5_f32, marker));
                } else {
                    cell_painter.circle_filled(c, r, marker);
                }
            }

            cell_painter.line_segment(
                [pos2(cells.left(), y + m.row_h), pos2(end_x, y + m.row_h)],
                Stroke::new(1.0_f32, Color32::from_rgb(28, 29, 33)),
            );
        }

        // Selected cell and playhead.
        if let Some(row) = (0..layers).find(|&r| row_layer(r) == editor.layer) {
            let r = Rect::from_min_size(pos2(x_of(editor.frame), y_of(row)), vec2(m.cell_w, m.row_h));
            cell_painter.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Inside);
        }
        let px = x_of(editor.frame) + m.cell_w * 0.5;
        if px >= ruler.left() && px <= ruler.right() {
            painter.line_segment([pos2(px, ruler.top()), pos2(px, rect.bottom())], Stroke::new(1.5_f32, theme::ACCENT));
            let head = Rect::from_center_size(pos2(px, ruler.top() + m.ruler_h * 0.5), vec2(m.cell_w.max(14.0), m.ruler_h - 4.0));
            painter.rect_filled(head, 3.0, theme::ACCENT);
            painter.text(
                head.center(),
                Align2::CENTER_CENTER,
                (editor.frame + 1).to_string(),
                FontId::monospace(10.0),
                Color32::BLACK,
            );
        }

        scroll_indicators(ui, cells, content, scroll, platform);

        // Layer headers.
        self.headers(ui, editor, m, headers, &y_of);
    }

    fn headers(&mut self, ui: &mut egui::Ui, editor: &mut Editor, m: &Metrics, area: Rect, y_of: &dyn Fn(usize) -> f32) {
        let layers = editor.doc.layers.len();
        let painter = ui.painter_at(area);
        let skinned = skin::current();
        if skinned.is_none() {
            painter.rect_filled(area, 0.0, ui.visuals().panel_fill);
        }

        let icon_w = m.row_h.min(30.0);
        for row in 0..layers {
            let li = layers - 1 - row;
            let y = y_of(row);
            let row_rect = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), m.row_h));
            if !area.intersects(row_rect) {
                continue;
            }
            let current = li == editor.layer;
            if let Some(s) = skinned {
                s.layer_header(&painter, row_rect, current);
            } else if current {
                painter.rect_filled(row_rect, 0.0, Color32::from_rgb(58, 61, 69));
                painter.rect_filled(
                    Rect::from_min_size(row_rect.min, vec2(3.0, m.row_h)),
                    0.0,
                    theme::ACCENT,
                );
            }

            let eye_rect = Rect::from_min_size(pos2(row_rect.left() + if skinned.is_some() { 9.0 } else { 4.0 }, y), vec2(if skinned.is_some() { 24.0 } else { icon_w }, m.row_h));
            let lock_rect = eye_rect.translate(vec2(eye_rect.width(), 0.0));
            let name_rect = Rect::from_min_max(pos2(lock_rect.right() + 4.0, y), row_rect.right_bottom());

            let layer_id = editor.doc.layers[li].id;
            let id = ui.id().with(("layer_header", layer_id));

            let eye = ui.interact(eye_rect.intersect(area), id.with("eye"), Sense::click()).on_hover_text("Show / hide");
            if eye.clicked() {
                editor.checkpoint();
                let l = &mut editor.doc.layers[li];
                l.visible = !l.visible;
            }
            let lock = ui.interact(lock_rect.intersect(area), id.with("lock"), Sense::click()).on_hover_text("Lock / unlock");
            if lock.clicked() {
                editor.checkpoint();
                let l = &mut editor.doc.layers[li];
                l.locked = !l.locked;
            }
            let name = ui.interact(name_rect.intersect(area), id.with("name"), Sense::click());
            if name.clicked() {
                editor.set_layer(li);
            }
            if name.double_clicked() {
                self.rename = Some((layer_id, editor.doc.layers[li].name.clone()));
            }

            let layer = &editor.doc.layers[li];
            let (dim, on) = match skinned {
                Some(s) => (s.palette().weak.gamma_multiply(0.75), s.palette().text),
                None => (Color32::from_gray(110), Color32::from_gray(210)),
            };
            painter.text(
                eye_rect.center(),
                Align2::CENTER_CENTER,
                if layer.visible { icon::EYE } else { icon::EYE_SLASH },
                FontId::proportional(15.0),
                if eye.hovered() { Color32::WHITE } else if layer.visible { on } else { dim },
            );
            painter.text(
                lock_rect.center(),
                Align2::CENTER_CENTER,
                if layer.locked { icon::LOCK } else { icon::LOCK_OPEN },
                FontId::proportional(15.0),
                if lock.hovered() { Color32::WHITE } else if layer.locked { skin::accent() } else { dim },
            );

            let renaming = self.rename.as_ref().is_some_and(|(id, _)| *id == layer_id);
            if renaming {
                let (_, text) = self.rename.as_mut().unwrap();
                let edit = ui.put(
                    name_rect.shrink2(vec2(0.0, 3.0)),
                    egui::TextEdit::singleline(text).font(egui::TextStyle::Body),
                );
                edit.request_focus();
                let done = edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter));
                if done {
                    let (_, text) = self.rename.take().unwrap();
                    let text = text.trim().to_string();
                    if !text.is_empty() && text != editor.doc.layers[li].name {
                        editor.checkpoint();
                        editor.doc.layers[li].name = text;
                    }
                }
            } else {
                let color = if current { Color32::WHITE } else if layer.visible { on } else { dim };
                painter.text(
                    pos2(name_rect.left(), name_rect.center().y),
                    Align2::LEFT_CENTER,
                    &layer.name,
                    FontId::proportional(13.0),
                    color,
                );
            }
            if skinned.is_some() {
                continue;
            }
            painter.line_segment(
                [pos2(area.left(), y + m.row_h), pos2(area.right(), y + m.row_h)],
                Stroke::new(1.0_f32, Color32::from_rgb(28, 29, 33)),
            );
        }
        if skinned.is_some() {
            return;
        }
        painter.line_segment([area.right_top(), area.right_bottom()], Stroke::new(1.0_f32, Color32::from_rgb(28, 29, 33)));
    }
}

/// The grid as drawn by a skin. Same geometry as the plain (Modern) grid above.
#[allow(clippy::too_many_arguments)]
fn paint_skinned(
    ui: &egui::Ui,
    editor: &Editor,
    m: &Metrics,
    skin: &dyn skin::Skin,
    rect: Rect,
    ruler: Rect,
    headers: Rect,
    cells: Rect,
    x_of: &dyn Fn(usize) -> f32,
    y_of: &dyn Fn(usize) -> f32,
) {
    let layers = editor.doc.layers.len();
    let frames = editor.doc.frame_count;
    let painter = ui.painter_at(rect);
    skin.timeline_bg(&painter, rect, ruler, headers);
    painter.text(
        pos2(rect.left() + 9.0, ruler.center().y),
        Align2::LEFT_CENTER,
        format!("{layers} layer{}", if layers == 1 { "" } else { "s" }),
        FontId::proportional(11.5),
        skin.palette().weak,
    );

    let visible = |f: usize| x_of(f + 1) >= cells.left() && x_of(f) <= cells.right();
    let ruler_painter = painter.with_clip_rect(ruler);
    for f in (0..frames).filter(|f| visible(*f)) {
        let number = f + 1;
        let major = number % 5 == 0 || number == 1;
        skin.ruler_tick(&ruler_painter, ruler, x_of(f), major.then_some(number));
    }

    // Leaning and pointed shapes may lean into the gutter beside the headers.
    let cell_painter = painter.with_clip_rect(Rect::from_min_max(cells.min - vec2(5.0, 0.0), cells.max));
    let end_x = x_of(frames).min(cells.right());
    let mut cursor_row = None;
    for row in 0..layers {
        let li = layers - 1 - row;
        let layer = &editor.doc.layers[li];
        let y = y_of(row);
        if y > cells.bottom() || y + m.row_h < cells.top() {
            continue;
        }
        let current = li == editor.layer;
        if current {
            cursor_row = Some(row);
        }
        skin.row(&cell_painter, Rect::from_min_max(pos2(cells.left(), y), pos2(end_x, y + m.row_h)), current);
        for (&key, drawing) in layer.keys.range(..frames) {
            let (x0, x1) = (x_of(key), x_of(layer.exposure_end(key, frames) + 1));
            if x1 < cells.left() || x0 > cells.right() {
                continue;
            }
            skin.exposure(
                &cell_painter,
                &skin::Exposure {
                    rect: Rect::from_min_max(pos2(x0, y), pos2(x1, y + m.row_h)),
                    cell_w: m.cell_w,
                    current,
                    hidden: !layer.visible,
                    empty: drawing.shapes.is_empty(),
                },
            );
        }
    }

    let px = x_of(editor.frame) + m.cell_w * 0.5;
    if px >= ruler.left() && px <= ruler.right() {
        skin.playhead(&painter, px, ruler, rect.bottom(), editor.frame + 1);
    }
    if let Some(row) = cursor_row {
        let cell = Rect::from_min_size(pos2(x_of(editor.frame), y_of(row)), vec2(m.cell_w, m.row_h));
        skin.cell_cursor(&cell_painter, cell);
    }
}

/// The grid scrolls itself, so it draws its own hints: slots in the frame on a
/// skinned touch layout, otherwise thin bars showing where the view is.
/// Returns the new scroll offset while a slot is being dragged.
fn scroll_indicators(ui: &egui::Ui, cells: Rect, content: Vec2, scroll: Vec2, platform: Platform) -> Option<Vec2> {
    let cue = widgets::ScrollCue::for_platform(platform);
    if cue == widgets::ScrollCue::Slot {
        // Slots in the faceplate frame, right of and below the grid.
        let id = ui.id().with("grid_slot");
        return widgets::show_scroll_cue(ui, id, cells, content, scroll, cue, false);
    }
    let max = (content - cells.size()).max(Vec2::ZERO);
    let painter = ui.painter_at(cells);
    let thickness = if platform == Platform::Mobile { 3.0 } else { 4.0 };
    let color = skin::current().map_or(Color32::from_gray(150), |s| s.palette().weak).gamma_multiply(0.8);
    let inset = 2.0;
    if max.x > 0.5 {
        let track = cells.x_range().shrink(inset);
        let len = (track.span() * cells.width() / content.x).max(24.0);
        let x = track.min + (track.span() - len) * (scroll.x / max.x);
        let bar = Rect::from_min_size(pos2(x, cells.bottom() - inset - thickness), vec2(len, thickness));
        painter.rect_filled(bar, thickness * 0.5, color);
    }
    if max.y > 0.5 {
        let track = cells.y_range().shrink(inset);
        let len = (track.span() * cells.height() / content.y).max(24.0);
        let y = track.min + (track.span() - len) * (scroll.y / max.y);
        let bar = Rect::from_min_size(pos2(cells.right() - inset - thickness, y), vec2(thickness, len));
        painter.rect_filled(bar, thickness * 0.5, color);
    }
    None
}

fn cell_menu(ui: &mut egui::Ui, editor: &mut Editor) {
    let editable = editor.layer_editable();
    let is_key = editor.current_layer().is_key(editor.frame);
    if ui.add_enabled(editable, egui::Button::new("New blank keyframe")).clicked() {
        editor.insert_blank_key();
        ui.close();
    }
    if ui.add_enabled(editable, egui::Button::new("Duplicate keyframe")).clicked() {
        editor.duplicate_key();
        ui.close();
    }
    if ui.add_enabled(editable && is_key, egui::Button::new("Clear keyframe")).clicked() {
        editor.clear_key();
        ui.close();
    }
    ui.separator();
    if ui.button("Insert frame").clicked() {
        editor.insert_frame();
        ui.close();
    }
    if ui.add_enabled(editor.doc.frame_count > 1, egui::Button::new("Delete frame")).clicked() {
        editor.delete_frame();
        ui.close();
    }
}
