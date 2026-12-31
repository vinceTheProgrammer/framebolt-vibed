//! The timeline as an exposure sheet, for a panel taller than it is wide.
//!
//! Frames run down the page, as on an animator's exposure sheet (X-sheet),
//! and each layer is a column, the top layer on the left. Frame numbers run
//! down the left edge and the layer headers sit along the top. As in the
//! grid, a dot marks a keyframe (hollow when its drawing is empty) and the
//! bar below it shows how long that drawing stays on screen.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use egui_phosphor::regular as icon;
use framebolt_document::Editor;

use super::{Metrics, TimelinePanel, cell_menu, scroll_indicators};
use crate::{panels::Platform, skin, theme};

/// Sizes of the exposure sheet.
struct Sheet {
    /// Height of one frame.
    frame_h: f32,
    /// Width of one layer's column.
    col_w: f32,
    /// Height of the layer headers along the top.
    header_h: f32,
    /// Width of the frame numbers down the left.
    numbers_w: f32,
}

impl Sheet {
    fn new(m: &Metrics, platform: Platform, width: f32, layers: usize) -> Sheet {
        let touch = platform == Platform::Mobile;
        let numbers_w = if touch { 40.0 } else { 34.0 };
        let (min_col, max_col) = if touch { (66.0, 132.0) } else { (58.0, 120.0) };
        // Share the width out between the layers, within reason; more
        // layers than fit scroll sideways.
        let col_w = ((width - numbers_w) / layers.max(1) as f32).clamp(min_col, max_col);
        Sheet {
            frame_h: if touch { 28.0 } else { m.cell_w.max(18.0) },
            col_w,
            header_h: if touch { 56.0 } else { 46.0 },
            numbers_w,
        }
    }
}

impl TimelinePanel {
    pub(super) fn sheet(&mut self, ui: &mut egui::Ui, editor: &mut Editor, m: &Metrics, rect: Rect, platform: Platform) {
        let layers = editor.doc.layers.len();
        let frames = editor.doc.frame_count;
        let s = Sheet::new(m, platform, rect.width(), layers);

        let headers = Rect::from_min_max(pos2(rect.left() + s.numbers_w, rect.top()), pos2(rect.right(), rect.top() + s.header_h));
        let numbers = Rect::from_min_max(pos2(rect.left(), rect.top() + s.header_h), pos2(rect.left() + s.numbers_w, rect.bottom()));
        let cells = Rect::from_min_max(pos2(rect.left() + s.numbers_w, rect.top() + s.header_h), rect.max);

        // ----- scrolling --------------------------------------------------
        let content = vec2(layers as f32 * s.col_w, frames as f32 * s.frame_h + 40.0);
        let max_scroll = (content - cells.size()).max(Vec2::ZERO);
        if ui.rect_contains_pointer(rect) {
            let (delta, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
            if shift {
                self.sheet_scroll.x -= delta.y + delta.x;
            } else {
                self.sheet_scroll -= delta;
            }
        }
        // Follow the playhead when it moves (playback, shortcuts).
        if editor.frame != self.sheet_frame {
            let y = editor.frame as f32 * s.frame_h;
            if y < self.sheet_scroll.y {
                self.sheet_scroll.y = y;
            } else if y + s.frame_h > self.sheet_scroll.y + cells.height() {
                self.sheet_scroll.y = y + s.frame_h - cells.height();
            }
            self.sheet_frame = editor.frame;
        }
        self.sheet_scroll = self.sheet_scroll.clamp(Vec2::ZERO, max_scroll);

        let frame_at = |y: f32, scroll: f32| ((y - cells.top() + scroll) / s.frame_h).floor().max(0.0) as usize;
        let col_at = |x: f32, scroll: f32| ((x - cells.left() + scroll) / s.col_w).floor().max(0.0) as usize;
        let col_layer = |col: usize| layers - 1 - col;

        // ----- input: frame numbers scrub ---------------------------------
        let numbers_resp = ui.interact(numbers, ui.id().with("sheet_numbers"), Sense::click_and_drag());
        if (numbers_resp.clicked() || numbers_resp.dragged())
            && let Some(p) = numbers_resp.interact_pointer_pos()
        {
            editor.playing = false;
            editor.set_frame(frame_at(p.y, self.sheet_scroll.y).min(frames - 1));
        }

        // ----- input: cells -----------------------------------------------
        let cells_resp = ui.interact(cells, ui.id().with("sheet_cells"), Sense::click_and_drag());
        let pick = |editor: &mut Editor, p: Pos2, scroll: Vec2, set_layer: bool| {
            let col = col_at(p.x, scroll.x);
            if set_layer && col < layers {
                editor.set_layer(col_layer(col));
            }
            editor.playing = false;
            editor.set_frame(frame_at(p.y, scroll.y).min(frames - 1));
        };
        if cells_resp.clicked() || cells_resp.secondary_clicked() {
            if let Some(p) = cells_resp.interact_pointer_pos() {
                pick(editor, p, self.sheet_scroll, true);
            }
        } else if cells_resp.dragged() {
            if platform == Platform::Mobile {
                // On touch screens dragging the sheet scrolls it.
                self.sheet_scroll -= cells_resp.drag_delta();
                self.sheet_scroll = self.sheet_scroll.clamp(Vec2::ZERO, max_scroll);
            } else if let Some(p) = cells_resp.interact_pointer_pos() {
                pick(editor, p, self.sheet_scroll, cells_resp.drag_started());
            }
        }
        cells_resp.context_menu(|ui| cell_menu(ui, editor));

        if let Some(dragged) = scroll_indicators(ui, cells, content, self.sheet_scroll, platform) {
            self.sheet_scroll = dragged.clamp(Vec2::ZERO, max_scroll);
        }

        // ----- painting ----------------------------------------------------
        let scroll = self.sheet_scroll;
        let x_of = |col: usize| cells.left() + col as f32 * s.col_w - scroll.x;
        let y_of = |f: usize| cells.top() + f as f32 * s.frame_h - scroll.y;
        let first = (scroll.y / s.frame_h).floor() as usize;
        let last = (((scroll.y + cells.height()) / s.frame_h).ceil() as usize + 1).min(frames);
        let skinned = skin::current();
        let painter = ui.painter_at(rect);
        let cell_painter = painter.with_clip_rect(cells);

        let bed = match skinned {
            Some(sk) => sk.palette().bg,
            None => ui.visuals().extreme_bg_color,
        };
        painter.rect_filled(cells, 0.0, bed);
        let end_y = y_of(frames).min(cells.bottom());

        // Columns, with their exposures.
        let mut cursor = None;
        for col in 0..layers {
            let li = col_layer(col);
            let layer = &editor.doc.layers[li];
            let x = x_of(col);
            if x > cells.right() || x + s.col_w < cells.left() {
                continue;
            }
            let current = li == editor.layer;
            if current {
                cursor = Some(col);
            }
            let column = Rect::from_min_max(pos2(x + 1.0, cells.top()), pos2(x + s.col_w - 1.0, end_y));
            match skinned {
                Some(sk) => sk.row(&cell_painter, column, current),
                None => {
                    let bg = if current { Color32::from_rgb(34, 36, 42) } else { Color32::from_rgb(25, 26, 30) };
                    cell_painter.rect_filled(column, 0.0, bg);
                }
            }
            for (&key, drawing) in layer.keys.range(..frames) {
                let end = layer.exposure_end(key, frames);
                let (y0, y1) = (y_of(key), y_of(end + 1));
                if y1 < cells.top() || y0 > cells.bottom() {
                    continue;
                }
                let e = skin::Exposure {
                    rect: Rect::from_min_max(pos2(x, y0), pos2(x + s.col_w, y1)),
                    cell_w: s.frame_h,
                    current,
                    hidden: !layer.visible,
                    empty: drawing.shapes.is_empty(),
                };
                match skinned {
                    Some(sk) => sk.exposure_vertical(&cell_painter, &e),
                    None => classic_exposure(&cell_painter, &e),
                }
            }
        }

        // Every frame gets a faint rule and every fifth a band, as on paper.
        let rule = Stroke::new(1.0_f32, Color32::from_white_alpha(10));
        let right = x_of(layers).min(cells.right());
        for f in first..last {
            let y = y_of(f);
            if (f + 1) % 5 == 0 {
                cell_painter.rect_filled(Rect::from_min_max(pos2(cells.left(), y), pos2(right, y + s.frame_h)), 0.0, Color32::from_white_alpha(7));
            }
            cell_painter.hline(cells.left()..=right, y + s.frame_h, rule);
        }

        // Selected cell.
        if let Some(col) = cursor {
            let cell = Rect::from_min_size(pos2(x_of(col), y_of(editor.frame)), vec2(s.col_w, s.frame_h));
            match skinned {
                Some(sk) => sk.cell_cursor(&cell_painter, cell.shrink2(vec2(1.0, 0.0))),
                None => {
                    cell_painter.rect_stroke(cell.shrink(0.5), 2.0, Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Inside);
                }
            }
        }

        // Frame numbers.
        let numbers_painter = painter.with_clip_rect(numbers);
        let ink = match skinned {
            Some(sk) => sk.frame_column(&numbers_painter, numbers),
            None => {
                numbers_painter.rect_filled(numbers, 0.0, ui.visuals().panel_fill);
                Color32::from_gray(150)
            }
        };
        for f in first..last {
            let y = y_of(f);
            let number = f + 1;
            let major = number % 5 == 0 || number == 1;
            let color = if major { ink } else { ink.gamma_multiply(0.6) };
            let font = FontId::monospace(if major { 11.5 } else { 10.0 });
            numbers_painter.text(pos2(numbers.right() - 7.0, y + s.frame_h * 0.5), Align2::RIGHT_CENTER, number, font, color);
            let tick = if major { 5.0 } else { 3.0 };
            numbers_painter.hline((numbers.right() - tick)..=numbers.right(), y + s.frame_h, Stroke::new(1.0_f32, ink.gamma_multiply(0.5)));
        }

        // The playhead: a line across the sheet and the frame in the margin.
        let (accent, on_accent) = match skinned {
            Some(sk) => (sk.palette().accent, sk.palette().on_accent),
            None => (theme::ACCENT, Color32::BLACK),
        };
        let py = y_of(editor.frame) + s.frame_h * 0.5;
        if py >= cells.top() && py <= cells.bottom() {
            cell_painter.hline(cells.left()..=right, py + 1.5, Stroke::new(2.0_f32, Color32::from_black_alpha(120)));
            cell_painter.hline(cells.left()..=right, py, Stroke::new(2.0_f32, accent));
            let badge = Rect::from_min_max(pos2(numbers.left() + 3.0, py - s.frame_h * 0.5 + 2.0), pos2(numbers.right() - 2.0, py + s.frame_h * 0.5 - 2.0));
            numbers_painter.rect_filled(badge, 3.0, accent);
            numbers_painter.text(badge.center(), Align2::CENTER_CENTER, editor.frame + 1, FontId::monospace(12.0), on_accent);
        }

        // The corner above the numbers.
        let corner = Rect::from_min_max(rect.min, pos2(numbers.right(), headers.bottom()));
        let weak = skinned.map_or(Color32::from_gray(140), |sk| sk.palette().weak);
        painter.text(corner.center(), Align2::CENTER_CENTER, format!("{frames}\nfr"), FontId::proportional(11.0), weak);

        self.sheet_headers(ui, editor, &s, headers, &x_of);
    }

    /// Layer headers along the top: show/hide and lock above the name. Tap a
    /// name to pick the layer, double-tap to rename it.
    fn sheet_headers(&mut self, ui: &mut egui::Ui, editor: &mut Editor, s: &Sheet, area: Rect, x_of: &dyn Fn(usize) -> f32) {
        let layers = editor.doc.layers.len();
        let painter = ui.painter_at(area);
        let skinned = skin::current();
        if skinned.is_none() {
            painter.rect_filled(area, 0.0, ui.visuals().panel_fill);
        }
        for col in 0..layers {
            let li = layers - 1 - col;
            let x = x_of(col);
            let rect = Rect::from_min_size(pos2(x, area.top()), vec2(s.col_w, s.header_h));
            if !area.intersects(rect) {
                continue;
            }
            let current = li == editor.layer;
            let plate = rect.shrink2(vec2(2.0, 3.0));
            match skinned {
                Some(sk) => sk.layer_header(&painter, plate, current),
                None if current => {
                    painter.rect_filled(plate, 3.0, Color32::from_rgb(44, 46, 54));
                    painter.rect_filled(Rect::from_min_size(pos2(plate.left(), plate.bottom() - 3.0), vec2(plate.width(), 3.0)), 0.0, theme::ACCENT);
                }
                None => {}
            }

            // Skins put a lamp or similar at the right; keep clear of it.
            let room = if skinned.is_some() { 18.0 } else { 4.0 };
            let half = plate.height() * 0.5;
            let eye_rect = Rect::from_min_size(pos2(plate.left() + 4.0, plate.top()), vec2(24.0, half));
            let lock_rect = eye_rect.translate(vec2(24.0, 0.0));
            let name_rect = Rect::from_min_max(pos2(plate.left() + 7.0, plate.top() + half), pos2(plate.right() - room, plate.bottom()));

            let layer_id = editor.doc.layers[li].id;
            let id = ui.id().with(("sheet_header", layer_id));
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
                Some(sk) => (sk.palette().weak.gamma_multiply(0.75), sk.palette().text),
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
                let edit = ui.put(name_rect.shrink2(vec2(0.0, 2.0)), egui::TextEdit::singleline(text).font(egui::TextStyle::Body));
                edit.request_focus();
                if edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let (_, text) = self.rename.take().unwrap();
                    let text = text.trim().to_string();
                    if !text.is_empty() && text != editor.doc.layers[li].name {
                        editor.checkpoint();
                        editor.doc.layers[li].name = text;
                    }
                }
            } else {
                let color = if current { Color32::WHITE } else if layer.visible { on } else { dim };
                painter.with_clip_rect(name_rect.intersect(area)).text(
                    pos2(name_rect.left(), name_rect.center().y),
                    Align2::LEFT_CENTER,
                    &layer.name,
                    FontId::proportional(12.5),
                    color,
                );
            }
        }
    }
}

/// An exposure on the classic (unskinned) sheet.
fn classic_exposure(p: &egui::Painter, e: &skin::Exposure) {
    let inset = ((e.rect.width() - 26.0) * 0.5).max(5.0);
    let bar = Rect::from_min_max(e.rect.min + vec2(inset, 1.0), e.rect.max - vec2(inset, 1.0));
    let color = if e.current { theme::ACCENT_DIM } else { Color32::from_rgb(64, 67, 76) };
    p.rect_filled(bar, 4.0, if e.hidden { color.gamma_multiply(0.4) } else { color });
    let c = pos2(e.rect.center().x, e.rect.top() + e.cell_w * 0.5);
    let r = (e.cell_w.min(bar.width()) * 0.3).max(3.0);
    let marker = if e.current { theme::ACCENT } else { Color32::from_gray(200) };
    if e.empty {
        p.circle_stroke(c, r, Stroke::new(1.5_f32, marker));
    } else {
        p.circle_filled(c, r, marker);
    }
}
