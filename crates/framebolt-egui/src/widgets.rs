//! Small reusable widgets.

use egui::{Color32, Response, RichText, Sense, Stroke, Ui, Vec2};
use framebolt_document::Rgba;

use crate::{paint, skin, theme};

/// A square icon button that can show a selected state.
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str, selected: bool, size: f32) -> Response {
    if let Some(s) = skin::current() {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        paint_icon(ui, s, rect, &response, icon, tooltip, selected);
        return response.on_hover_text(tooltip);
    }
    let text = RichText::new(icon).size(size * 0.55);
    let text = if selected { text.color(theme::ACCENT) } else { text };
    ui.add(
        egui::Button::new(text)
            .selected(selected)
            .min_size(Vec2::splat(size)),
    )
    .on_hover_text(tooltip)
}

/// An icon button at a fixed place, for layouts egui has no container for.
pub fn icon_button_at(ui: &mut Ui, rect: egui::Rect, icon: &str, tooltip: &str, selected: bool) -> Response {
    let response = ui.interact(rect, ui.id().with(("icon_at", icon)), Sense::click());
    if let Some(s) = skin::current() {
        paint_icon(ui, s, rect, &response, icon, tooltip, selected);
    }
    response.on_hover_text(tooltip)
}

fn paint_icon(
    ui: &Ui,
    s: &dyn skin::Skin,
    rect: egui::Rect,
    response: &Response,
    icon: &str,
    tooltip: &str,
    selected: bool,
) {
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, tooltip));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let state = skin::State { on: selected, ..skin::state(response) };
    let role = if rect.width() >= 36.0 { skin::Role::Tool } else { skin::Role::Icon };
    let p = ui.painter();
    p.add(s.plate(p, rect, state, role, skin::draw::seed_of(icon)));
    p.text(
        rect.center() + s.icon_offset(state),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(rect.width() * 0.52),
        s.icon_color(state),
    );
}

/// An icon button without selection state.
pub fn action_button(ui: &mut Ui, icon: &str, tooltip: &str, size: f32) -> Response {
    icon_button(ui, icon, tooltip, false, size)
}

/// Same as [`action_button`], but greyed out when `enabled` is false.
pub fn action_button_enabled(
    ui: &mut Ui,
    enabled: bool,
    icon: &str,
    tooltip: &str,
    size: f32,
) -> Response {
    ui.add_enabled_ui(enabled, |ui| action_button(ui, icon, tooltip, size))
        .inner
}

/// Draws a colour swatch with a checkerboard for transparency.
pub fn swatch(ui: &mut Ui, color: Rgba, size: Vec2, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    paint_swatch(ui, rect, &response, color, selected);
    response
}

fn paint_swatch(ui: &Ui, rect: egui::Rect, response: &Response, color: Rgba, selected: bool) {
    if let Some(s) = skin::current() {
        let p = ui.painter();
        let points = s.swatch(rect, u32::from_le_bytes(color.0) as u64);
        if color.a() < 255 {
            // Half light, half dark, split along the diagonal.
            p.add(skin::draw::fill(points.clone(), Color32::from_gray(205)));
            let clip = egui::Rect::from_min_max(rect.center_top(), rect.right_bottom());
            p.with_clip_rect(clip.intersect(p.clip_rect()))
                .add(skin::draw::fill(points.clone(), Color32::from_gray(120)));
        }
        p.add(skin::draw::fill(points.clone(), paint::color(color)));
        s.swatch_frame(p, &points, selected, response.hovered());
        return;
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if color.a() < 255 {
            let half = rect.size() / 2.0;
            for (i, (x, y)) in [(0.0, 0.0), (1.0, 1.0)].into_iter().enumerate() {
                let _ = i;
                let r = egui::Rect::from_min_size(rect.min + egui::vec2(x * half.x, y * half.y), half);
                painter.rect_filled(r, 0.0, Color32::from_gray(200));
            }
            for (x, y) in [(1.0, 0.0), (0.0, 1.0)] {
                let r = egui::Rect::from_min_size(rect.min + egui::vec2(x * half.x, y * half.y), half);
                painter.rect_filled(r, 0.0, Color32::from_gray(120));
            }
        }
        painter.rect_filled(rect, 4.0, paint::color(color));
        let stroke = if selected {
            Stroke::new(2.0_f32, theme::ACCENT)
        } else if response.hovered() {
            Stroke::new(1.0_f32, Color32::WHITE)
        } else {
            Stroke::new(1.0_f32, Color32::from_gray(70))
        };
        painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
    }
}

/// A swatch that opens a colour picker when clicked.
pub fn color_picker_swatch(ui: &mut Ui, color: &mut Rgba, size: Vec2, tooltip: &str) -> Response {
    let response = swatch(ui, *color, size, false).on_hover_text(tooltip);
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 200.0;
            let mut c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), color.a());
            if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::OnlyBlend) {
                *color = Rgba(c.to_srgba_unmultiplied());
            }
            ui.separator();
            palette(ui, color, 18.0);
        });
    response
}

pub const PALETTE: [Rgba; 18] = [
    Rgba([20, 20, 24, 255]),
    Rgba([88, 90, 98, 255]),
    Rgba([170, 172, 180, 255]),
    Rgba([255, 255, 255, 255]),
    Rgba([232, 72, 72, 255]),
    Rgba([255, 140, 60, 255]),
    Rgba([255, 196, 64, 255]),
    Rgba([250, 230, 120, 255]),
    Rgba([120, 200, 90, 255]),
    Rgba([40, 150, 110, 255]),
    Rgba([70, 190, 220, 255]),
    Rgba([60, 110, 220, 255]),
    Rgba([120, 80, 200, 255]),
    Rgba([220, 110, 200, 255]),
    Rgba([255, 205, 180, 255]),
    Rgba([200, 140, 100, 255]),
    Rgba([120, 80, 50, 255]),
    Rgba([0, 0, 0, 0]),
];

/// A grid of preset colours. Returns true when one was picked.
pub fn palette(ui: &mut Ui, color: &mut Rgba, size: f32) -> bool {
    if skin::current().is_some_and(|s| s.honeycomb()) {
        return honeycomb_palette(ui, color, size + 5.0);
    }
    let mut picked = false;
    let columns = ((ui.available_width() + 4.0) / (size + 4.0)).floor().max(1.0) as usize;
    egui::Grid::new(ui.next_auto_id())
        .spacing(egui::vec2(4.0, 4.0))
        .min_col_width(size)
        .min_row_height(size)
        .show(ui, |ui| {
            for (i, c) in PALETTE.iter().enumerate() {
                let tooltip = if c.a() == 0 { "Transparent" } else { "Preset colour" };
                if swatch(ui, *c, Vec2::splat(size), *c == *color)
                    .on_hover_text(tooltip)
                    .clicked()
                {
                    *color = *c;
                    picked = true;
                }
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
    picked
}

/// The preset colours as touching hexagons.
fn honeycomb_palette(ui: &mut Ui, color: &mut Rgba, size: f32) -> bool {
    let cells = honeycomb(ui, PALETTE.len(), size, 1.5, 9);
    let mut picked = false;
    for (i, (c, rect)) in PALETTE.iter().zip(cells).enumerate() {
        let tooltip = if c.a() == 0 { "Transparent" } else { "Preset colour" };
        let response = ui.interact(rect, ui.id().with(("palette", i)), Sense::click());
        paint_swatch(ui, rect, &response, *c, *c == *color);
        if response.on_hover_text(tooltip).clicked() {
            *color = *c;
            picked = true;
        }
    }
    picked
}

/// Reserve space for `count` flat-topped hexagons in staggered columns and
/// return the square around each. Reading order is left to right, then down.
pub fn honeycomb(ui: &mut Ui, count: usize, size: f32, gap: f32, max_columns: usize) -> Vec<egui::Rect> {
    let (dx, dy) = (size * 0.75 + gap * 0.866, size * 0.866 + gap);
    let columns = (((ui.available_width() - size) / dx).floor().max(0.0) as usize + 1).min(max_columns);
    let rows = count.div_ceil(columns);
    let stagger = if columns > 1 { dy * 0.5 } else { 0.0 };
    let total = egui::vec2(size + dx * (columns - 1) as f32, dy * rows as f32 + stagger);
    let (area, _) = ui.allocate_exact_size(total, Sense::hover());
    (0..count)
        .map(|i| {
            let (col, row) = (i % columns, i / columns);
            let y = row as f32 * dy + if col % 2 == 1 { stagger } else { 0.0 };
            let center = area.min + egui::vec2(size * 0.5 + col as f32 * dx, dy * 0.5 + y);
            egui::Rect::from_center_size(center, Vec2::splat(size))
        })
        .collect()
}

/// How a scrolling area shows that it scrolls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScrollCue {
    /// Shaded edges where content is hidden (desktop).
    Shadow,
    /// Softer shaded edges, for touch panels without a skin.
    SoftShadow,
    /// A slot with a slider in the margin beside the panel's content (touch
    /// panels with a skin, which draw that margin as part of their faceplate).
    Slot,
}

impl ScrollCue {
    pub fn for_platform(platform: crate::panels::Platform) -> ScrollCue {
        match platform {
            crate::panels::Platform::Desktop => ScrollCue::Shadow,
            crate::panels::Platform::Mobile if skin::current().is_some() => ScrollCue::Slot,
            crate::panels::Platform::Mobile => ScrollCue::SoftShadow,
        }
    }

    /// A slot replaces the scroll area's own bar.
    pub fn configure(self, area: egui::ScrollArea) -> egui::ScrollArea {
        if self == ScrollCue::Slot {
            area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        } else {
            area
        }
    }
}

/// Show that a scroll area scrolls (and which way). A horizontal slot goes
/// in the margin below the content, or above it with `slot_on_top`.
/// Dragging a slot scrolls the area.
pub fn scroll_hints<R>(ui: &Ui, out: &egui::scroll_area::ScrollAreaOutput<R>, cue: ScrollCue, slot_on_top: bool) {
    let view = out.inner_rect;
    let id = out.id.with("slot");
    if let Some(offset) = show_scroll_cue(ui, id, view, out.content_size, out.state.offset, cue, slot_on_top) {
        let mut state = out.state;
        state.offset = offset;
        state.store(ui.ctx(), out.id);
        ui.ctx().request_repaint();
    }
}

/// [`scroll_hints`] for an area that scrolls itself: `view` shows the part of
/// `content` (a size) starting at `offset`. Returns the new offset while a
/// slot is being dragged.
pub fn show_scroll_cue(
    ui: &Ui,
    id: egui::Id,
    view: egui::Rect,
    content: Vec2,
    offset: Vec2,
    cue: ScrollCue,
    slot_on_top: bool,
) -> Option<Vec2> {
    let max = (content - view.size()).max(Vec2::ZERO);
    match cue {
        ScrollCue::Shadow | ScrollCue::SoftShadow => {
            let more = |off: f32, max: f32| (off > 0.5, off < max - 0.5);
            let (up, down) = more(offset.y, max.y);
            let (left, right) = more(offset.x, max.x);
            edge_shadows(ui.painter(), view, [up, down, left, right], cue == ScrollCue::SoftShadow);
            None
        }
        ScrollCue::Slot => {
            let s = skin::current()?;
            let margin = crate::mobile::INSET;
            let thickness = 5.0;
            // Keep clear of the faceplate's corner bolts.
            let clear = 18.0;
            // The slot is thin, but a finger needs more than that to grab it.
            let reach = 8.0;
            let painter = ui.painter().with_clip_rect(view.expand(margin));
            let mut new = offset;
            let mut moved = false;
            // One slot along `axis` (0 = horizontal, 1 = vertical): the track
            // runs from `a` to `b` along it, centred on `across`.
            let mut slot = |axis: usize, a: f32, b: f32, across: f32| {
                let along = |p: f32, q: f32| if axis == 1 { egui::Rect::from_x_y_ranges((across - q)..=(across + q), p..=p) } else { egui::Rect::from_x_y_ranges(p..=p, (across - q)..=(across + q)) };
                let track = along(a, thickness * 0.5).union(along(b, thickness * 0.5));
                let span = b - a;
                let len = (span * view.size()[axis] / content[axis]).clamp(22.0, span);
                let travel = (span - len).max(1.0);
                let resp = ui.interact(
                    along(a, reach).union(along(b, reach)),
                    id.with(axis),
                    egui::Sense::click_and_drag(),
                );
                let mut off = offset[axis];
                if let Some(p) = resp.interact_pointer_pos() {
                    let start = a + travel * (off / max[axis]).clamp(0.0, 1.0);
                    let grabbed = (start..=start + len).contains(&p[axis]);
                    if (resp.drag_started() || resp.clicked()) && !grabbed {
                        // Pressed beside the slider: jump so it sits under the finger.
                        off = (p[axis] - len * 0.5 - a) / travel * max[axis];
                    } else if resp.dragged() {
                        off += resp.drag_delta()[axis] / travel * max[axis];
                    }
                    off = off.clamp(0.0, max[axis]);
                    if off != offset[axis] {
                        new[axis] = off;
                        moved = true;
                    }
                }
                let pos = a + travel * (off / max[axis]).clamp(0.0, 1.0);
                let handle = along(pos, thickness * 0.5).union(along(pos + len, thickness * 0.5));
                s.scroll_slot(&painter, track, handle, axis == 1);
            };
            if max.y > 0.5 {
                slot(1, view.top() + clear, view.bottom() - clear, view.right() + margin * 0.5);
            }
            if max.x > 0.5 {
                let y = if slot_on_top { view.top() - margin * 0.5 } else { view.bottom() + margin * 0.5 };
                slot(0, view.left() + clear, view.right() - clear, y);
            }
            moved.then_some(new)
        }
    }
}

/// A shadow inside `rect` along each edge flagged in `[top, bottom, left, right]`.
///
/// Hard shadows stop at `rect`, which suits the desktop, where the content
/// runs nearly to the edge of its panel. Soft ones (the touch layout, where
/// panels keep a margin around their content) taper off at both ends and fade
/// out a little past the edge, so they never show as a box.
pub fn edge_shadows(painter: &egui::Painter, rect: egui::Rect, edges: [bool; 4], soft: bool) {
    let peak: f32 = if soft { 170.0 } else { 200.0 };
    let depth = 28.0_f32.min(rect.height() * 0.3).min(rect.width() * 0.3);
    let outside = if soft { 7.0 } else { 0.0 };
    let painter = if soft {
        painter.clone()
    } else {
        painter.with_clip_rect(rect.intersect(painter.clip_rect()))
    };
    let [top, bottom, left, right] = edges;
    // Each edge as (start, end, inward normal).
    let sides = [
        (top, rect.left_top(), rect.right_top(), Vec2::Y),
        (bottom, rect.left_bottom(), rect.right_bottom(), -Vec2::Y),
        (left, rect.left_top(), rect.left_bottom(), Vec2::X),
        (right, rect.right_top(), rect.right_bottom(), -Vec2::X),
    ];
    for (shown, start, end, inward) in sides {
        if !shown {
            continue;
        }
        let length = (end - start).length();
        let along = (end - start) / length;
        let taper = if soft { (length * 0.3).min(36.0) } else { 0.0 };
        // Strength along the edge, and across it (outside the edge, at the edge,
        // `depth` inside it).
        let stops = [(0.0, 0.0), (taper, 1.0), (length - taper, 1.0), (length, 0.0)];
        let across = [(-outside, 0.0), (0.0, 1.0), (depth, 0.0)];
        let mut mesh = egui::Mesh::default();
        for &(t, a) in &stops {
            for &(d, b) in &across {
                let strength = if soft { a * b } else { b };
                let alpha = (peak * strength).round() as u8;
                mesh.colored_vertex(start + along * t + inward * d, Color32::from_black_alpha(alpha));
            }
        }
        let n = across.len() as u32;
        for i in 0..stops.len() as u32 - 1 {
            for j in 0..n - 1 {
                let k = i * n + j;
                mesh.add_triangle(k, k + 1, k + n + 1);
                mesh.add_triangle(k, k + n + 1, k + n);
            }
        }
        painter.add(mesh);
    }
}
