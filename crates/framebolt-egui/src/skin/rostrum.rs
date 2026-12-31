//! Rostrum: named after the rostrum camera, the machine animation was shot on.
//!
//! Crackle-painted steel faceplates held by hex bolts, sprung keycaps, a
//! mechanical frame counter, embossed label tape and a steel-rule timeline.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::{Exposure, Fonts, Metrics, Palette, Role, Skin, State, display_font, draw::*};
use crate::panels::PanelId;

pub struct Rostrum;

const C: Palette = Palette {
    bg: Color32::from_rgb(14, 14, 14),
    panel: Color32::from_rgb(44, 45, 45),
    raised: Color32::from_rgb(68, 69, 68),
    hover: Color32::from_rgb(84, 85, 83),
    line: Color32::from_rgb(88, 89, 87),
    text: Color32::from_rgb(230, 227, 218),
    weak: Color32::from_rgb(168, 165, 155),
    accent: Color32::from_rgb(255, 150, 54),
    accent_dim: Color32::from_rgb(122, 62, 20),
    on_accent: Color32::from_rgb(32, 15, 4),
};

fn engraved(p: &Painter, pos: Pos2, align: Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
    let text = text.to_string();
    p.text(pos - vec2(0.0, 1.0), align, &text, font.clone(), black(200));
    p.text(pos, align, &text, font, color)
}

fn hex_bolt(p: &Painter, c: Pos2, r: f32, turn: f32) {
    let hex = |r: f32| -> Vec<Pos2> {
        hexagon(Pos2::ZERO, r).into_iter().map(|q| c + egui::emath::Rot2::from_angle(turn) * q.to_vec2()).collect()
    };
    p.circle_filled(c + vec2(0.0, 1.2), r + 2.4, black(130));
    p.circle_filled(c, r + 1.8, rgb(0x353635));
    p.add(vgrad(&hex(r), rgb(0xA3A39E), rgb(0x545552)));
    p.add(outline(hex(r), 0.8, black(150)));
    p.add(vgrad(&hex(r * 0.55), rgb(0x6E6F6B), rgb(0x8D8E89)));
}

/// The cross slots of a screw head, set square to the screen so they read as
/// a faint ×: the panel's close button. Brighter under the pointer.
fn close_slots(p: &Painter, c: Pos2, r: f32) {
    let hover = p.ctx().pointer_hover_pos().is_some_and(|q| {
        q.distance(c) <= r + 4.0 && p.ctx().layer_id_at(q) == Some(p.layer_id())
    });
    let arm = r * 0.62;
    let width = (r * 0.2).max(0.8);
    for d in [vec2(arm, arm), vec2(arm, -arm)] {
        let d = d * std::f32::consts::FRAC_1_SQRT_2;
        // The slot's lit lower lip, then the slot itself.
        p.line_segment([c - d + vec2(0.0, 0.7), c + d + vec2(0.0, 0.7)], Stroke::new(width, white(if hover { 60 } else { 26 })));
        let slot = if hover { mix(C.accent, Color32::BLACK, 0.3) } else { black(115) };
        p.line_segment([c - d, c + d], Stroke::new(width, slot));
    }
}

/// Where the bolts go on a panel's frame: `rect` the faceplate, `inner` the
/// plate. The top-right bolt comes first.
fn bolt_spots(rect: Rect, inner: Rect) -> Vec<(Pos2, f32)> {
    let (left, right) = (inner.left() - rect.left(), rect.right() - inner.right());
    let (top, bottom) = (inner.top() - rect.top(), rect.bottom() - inner.bottom());
    if top > 20.0 {
        // Desktop: one bolt in the tab strip, clear of the label tape.
        vec![(pos2(rect.right() - 12.0, rect.top() + 15.0), 5.0)]
    } else {
        // Touch layout: a bolt in each corner of the frame.
        let r = (left.min(right).min(top).min(bottom) * 0.5 - 2.4).clamp(2.2, 5.0);
        vec![
            (pos2(rect.right() - right * 0.5, rect.top() + top * 0.5), r),
            (pos2(rect.left() + left * 0.5, rect.top() + top * 0.5), r),
            (pos2(rect.left() + left * 0.5, rect.bottom() - bottom * 0.5), r),
            (pos2(rect.right() - right * 0.5, rect.bottom() - bottom * 0.5), r),
        ]
    }
}

/// The embossed label tape of a tab; returns the tape's rect.
fn label_tape(p: &Painter, rect: Rect, active: bool, hover: bool) -> Rect {
    let r = Rect::from_min_max(rect.min + vec2(12.0, 7.0), rect.max + vec2(2.0, -7.0));
    p.rect_filled(r.translate(vec2(0.5, 1.8)), 1.5, black(150));
    let (a, b) = if active {
        (rgb(0xD9651C), rgb(0xC4540F))
    } else if hover {
        (rgb(0x4A4B4A), rgb(0x3B3C3B))
    } else {
        (rgb(0x2A2B2B), rgb(0x1E1F1F))
    };
    p.add(vgrad(&round_points(r, 1.5), a, b));
    p.line_segment([r.left_top() + vec2(1.0, 0.7), r.right_top() + vec2(-1.0, 0.7)], Stroke::new(0.8_f32, white(60)));
    r
}

/// A recess milled into the plate.
fn well(rect: Rect, radius: f32, base: Color32) -> Shape {
    let lip = round_points(rect.expand(1.0), radius + 1.0);
    Shape::Vec(vec![
        vgrad(&lip, black(210), white(46)),
        vgrad(&round_points(rect, radius), mix(base, Color32::BLACK, 0.55), base),
    ])
}

fn lamp(p: &Painter, c: Pos2, r: f32, on: bool) {
    p.circle_filled(c, r + 1.4, rgb(0x121212));
    if on {
        p.add(glow(Rect::from_center_size(c, Vec2::splat(r * 4.0)), r * 2.0, Color32::from_rgba_unmultiplied(255, 140, 40, 120), r * 4.0));
        p.circle_filled(c, r, C.accent);
        p.circle_filled(c - vec2(0.0, r * 0.25), r * 0.5, rgb(0xFFE7BF));
    } else {
        p.circle_filled(c, r, rgb(0x4A2E1B));
        p.circle_filled(c - vec2(r * 0.25, r * 0.3), r * 0.35, white(50));
    }
}

fn keycap(rect: Rect, st: State, orange: bool) -> Shape {
    let r = 4.0;
    let travel = if st.down { 2.0 } else if st.on { 1.2 } else { 0.0 };
    let skirt = 3.0 - travel;
    let base = Rect::from_min_max(rect.min + vec2(0.5, travel), rect.max - vec2(0.5, 0.0));
    let cap = Rect::from_min_max(base.min, base.max - vec2(0.0, skirt));
    let (top, bottom, side) = if orange {
        (rgb(0xFFB45E), rgb(0xE57A22), rgb(0x8A430F))
    } else if st.hover {
        (rgb(0x74756F), rgb(0x585955), rgb(0x2B2C2A))
    } else {
        (rgb(0x62635F), rgb(0x4A4B48), rgb(0x232422))
    };
    let mut s = vec![fill(round_points(Rect::from_min_max(rect.min, rect.max).expand(1.5), r + 1.5), rgb(0x171817))];
    if orange {
        s.push(glow(rect.expand(3.0), r + 3.0, Color32::from_rgba_unmultiplied(255, 140, 40, 90), 12.0));
    }
    s.push(fill(round_points(base, r), side));
    s.push(vgrad(&round_points(cap, r), top, bottom));
    // Dished top: a highlight along the upper edge.
    let hi = Rect::from_min_size(cap.min + vec2(3.0, 0.8), vec2(cap.width() - 6.0, 1.0));
    s.push(glow(hi, 0.5, white(if orange { 130 } else { 60 }), 0.6));
    Shape::Vec(s)
}

fn all_corners(r: Rect) -> [Pos2; 4] {
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

impl Skin for Rostrum {
    fn palette(&self) -> &'static Palette {
        &C
    }

    fn metrics(&self) -> Metrics {
        Metrics {
            gap: 5.0,
            tab_h: 32.0,
            tab_w: 118.0,
            margin: 14,
            tool: 38.0,
            tool_gap: 7.0,
            button: 29.0,
            button_gap: 5.0,
            ruler_h: 23.0,
            row_h: 32.0,
            cell_w: 20.0,
            bar_h: 26.0,
        }
    }

    fn fonts(&self) -> Fonts {
        Fonts {
            body: include_bytes!("../../assets/fonts/B612-Regular.ttf"),
            display: include_bytes!("../../assets/fonts/B612-Bold.ttf"),
            mono: include_bytes!("../../assets/fonts/B612Mono-Bold.ttf"),
            icons: egui_phosphor::Variant::Bold,
            body_size: 12.5,
            display_size: 12.0,
        }
    }

    fn radius(&self) -> u8 {
        4
    }

    fn backdrop(&self, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0.0, C.bg);
    }

    fn bar(&self, p: &Painter, rect: Rect, top: bool) {
        p.add(vgrad(&all_corners(rect), rgb(0x3A3B3A), rgb(0x262726)));
        let y = if top { rect.bottom() - 0.5 } else { rect.top() + 0.5 };
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0_f32, black(200)));
    }

    fn panel(&self, p: &Painter, rect: Rect, inner: Rect, id: PanelId, scroll: Vec2) {
        // A fixed gunmetal frame holds the bolts; the content sits on a
        // recessed plate of crackle paint that scrolls with it.
        p.add(vgrad(&round_points(rect, 8.0), rgb(0x7C7D79), rgb(0x111211)));
        let face = round_points(rect.shrink(1.0), 7.0);
        p.add(vgrad(&face, rgb(0x4B4C49), rgb(0x333432)));
        p.add(textured(&face, &textures(p).grain, Vec2::splat(190.0), white(16)));
        p.add(vgrad(&round_points(inner.expand(1.5), 5.5), black(210), white(40)));
        let plate = round_points(inner, 4.0);
        p.add(vgrad(&plate, rgb(0x393A3A), rgb(0x2D2E2E)));
        super::panel_texture(p, plate, &textures(p).crinkle, Vec2::splat(150.0), white(70), scroll);

        let seed = id as u64;
        let closable = super::panel_closable();
        for (k, (c, r)) in bolt_spots(rect, inner).into_iter().enumerate() {
            hex_bolt(p, c, r, rnd(seed, k as u64) * 1.05);
            if k == 0 && closable {
                close_slots(p, c, r);
            }
        }
    }

    fn close_button(&self, rect: Rect, inner: Rect) -> Option<(Pos2, f32)> {
        bolt_spots(rect, inner).first().copied()
    }

    fn tab(&self, p: &Painter, rect: Rect, title: &str, active: bool, hover: bool) {
        let r = label_tape(p, rect, active, hover);
        // Letters are spaced and slightly uneven, as if clicked out one by one.
        let text = title.to_uppercase();
        let step = 9.6;
        let x0 = r.center().x - step * (text.len() as f32 - 1.0) * 0.5;
        for (i, ch) in text.chars().enumerate() {
            let q = pos2(x0 + i as f32 * step, r.center().y + (rnd(9, i as u64) - 0.5) * 1.1);
            p.text(q + vec2(0.6, 0.9), Align2::CENTER_CENTER, ch, FontId::monospace(12.0), black(120));
            p.text(q, Align2::CENTER_CENTER, ch, FontId::monospace(12.0), if active { Color32::WHITE } else { C.weak });
        }
    }

    fn tab_width(&self, title: &str) -> f32 {
        // The tape starts 12 in and runs 2 past the end; letters 9.6 apart,
        // with room either side.
        9.6 * (title.chars().count() as f32 - 1.0) + 30.0
    }

    fn icon_tab(&self, p: &Painter, rect: Rect, icon: &str, active: bool, hover: bool) {
        let r = label_tape(p, rect, active, hover);
        let font = FontId::proportional(14.0);
        p.text(r.center() + vec2(0.6, 0.9), Align2::CENTER_CENTER, icon, font.clone(), black(120));
        p.text(r.center(), Align2::CENTER_CENTER, icon, font, if active { Color32::WHITE } else { C.weak });
    }

    fn plate(&self, _p: &Painter, rect: Rect, st: State, role: Role, _seed: u64) -> Shape {
        match role {
            Role::Primary => keycap(rect, st, true),
            Role::Field => Shape::Vec(vec![
                well(rect.shrink(1.0), 3.0, rgb(0x1B1510)),
                outline(round_points(rect.shrink(1.0), 3.0), 1.0, if st.hover { C.accent } else { Color32::TRANSPARENT }),
            ]),
            Role::Menu => fill(round_points(rect, 3.0), black(110)),
            Role::Hud => Shape::Vec(vec![
                fill(round_points(rect.translate(vec2(0.0, 2.0)), 5.0), black(120)),
                vgrad(&round_points(rect, 5.0), rgb(0x747571), rgb(0x1A1B1A)),
                vgrad(&round_points(rect.shrink(1.0), 4.0), rgb(0x3E3F3E), rgb(0x303130)),
            ]),
            _ => keycap(rect, st, st.on),
        }
    }

    fn icon_offset(&self, st: State) -> Vec2 {
        vec2(0.0, if st.down { 0.5 } else if st.on { -0.3 } else { -1.5 })
    }

    fn separator(&self, p: &Painter, rect: Rect, vertical: bool) {
        // A milled groove.
        let c = rect.center();
        if vertical {
            p.vline(c.x, rect.y_range().shrink(2.0), Stroke::new(1.2_f32, black(190)));
            p.vline(c.x + 1.2, rect.y_range().shrink(2.0), Stroke::new(1.0_f32, white(34)));
        } else {
            p.hline(rect.x_range(), c.y, Stroke::new(1.2_f32, black(190)));
            p.hline(rect.x_range(), c.y + 1.2, Stroke::new(1.0_f32, white(34)));
        }
    }

    fn heading(&self, p: &Painter, rect: Rect, text: &str) {
        engraved(p, rect.left_center() + vec2(0.0, 0.5), Align2::LEFT_CENTER, text.to_uppercase(), display_font(12.0), C.text);
    }

    fn slider(&self, p: &Painter, rail: Rect, x: f32, st: State) {
        let y = rail.center().y - 1.0;
        for i in 0..=10 {
            let tx = rail.left() + rail.width() * i as f32 / 10.0;
            let h = if i % 5 == 0 { 5.0 } else { 3.0 };
            p.vline(tx, (rail.bottom() - h)..=rail.bottom(), Stroke::new(1.0_f32, C.weak.gamma_multiply(0.8)));
        }
        let slot = Rect::from_center_size(pos2(rail.center().x, y), vec2(rail.width() + 6.0, 5.0));
        p.add(well(slot, 2.5, rgb(0x141414)));
        let lit = Rect::from_min_max(pos2(slot.left() + 1.0, y - 1.0), pos2(x, y + 1.0));
        p.add(glow(lit, 1.0, C.accent, 1.5));
        // Fader cap with a pointer line.
        let cap = Rect::from_center_size(pos2(x, y), vec2(13.0, 19.0));
        p.add(fill(round_points(cap.translate(vec2(0.0, 2.5)), 2.5), black(150)));
        p.add(vgrad(&round_points(cap, 2.5), rgb(0xA9AAA4), rgb(0x4B4C49)));
        for dx in [-3.8, 3.8] {
            p.vline(x + dx, cap.y_range().shrink(4.0), Stroke::new(1.0_f32, black(80)));
        }
        p.vline(x, cap.y_range().shrink(1.5), Stroke::new(2.0_f32, if st.hover { Color32::WHITE } else { C.accent }));
    }

    fn check(&self, p: &Painter, rect: Rect, on: bool, st: State) {
        // A square illuminated push-button in a chrome bezel.
        let r = Rect::from_center_size(rect.center(), Vec2::splat(17.0));
        p.add(vgrad(&round_points(r, 3.0), rgb(if st.hover { 0xD0D0CA } else { 0x9C9D97 }), rgb(0x3A3B39)));
        let lens = r.shrink(2.5);
        if on {
            p.add(glow(r, 3.0, Color32::from_rgba_unmultiplied(255, 140, 40, 100), 14.0));
            p.add(vgrad(&round_points(lens, 1.5), rgb(0xFFD08A), rgb(0xF07F22)));
        } else {
            p.add(vgrad(&round_points(lens, 1.5), rgb(0x2A1A10), rgb(0x4A2E1B)));
        }
    }

    fn swatch(&self, rect: Rect, _seed: u64) -> Vec<Pos2> {
        round_points(rect.shrink(1.5), 3.0)
    }

    fn swatch_frame(&self, p: &Painter, points: &[Pos2], selected: bool, hover: bool) {
        let r = Rect::from_points(points);
        // A paint chip under a bezel.
        p.add(outline(round_points(r.expand(0.8), 3.5), 1.6, rgb(0x141514)));
        p.line_segment([r.left_top() + vec2(3.0, 1.2), r.right_top() + vec2(-3.0, 1.2)], Stroke::new(1.0_f32, white(90)));
        if selected || hover {
            p.add(outline(round_points(r.expand(1.0), 3.5), 2.0, if selected { C.accent } else { Color32::WHITE }));
        }
    }

    fn canvas(&self, p: &Painter, rect: Rect, paper: &[Pos2; 4]) {
        // The animation stand's bed: matte black.
        p.add(vgrad(&all_corners(rect), rgb(0x1C1D1D), rgb(0x101111)));
        p.add(textured(&all_corners(rect), &textures(p).crinkle, Vec2::splat(200.0), white(26)));
        p.add(outline(all_corners(rect).to_vec(), 3.0, black(200)));
        let dropped: Vec<Pos2> = paper.iter().map(|q| *q + vec2(0.0, 6.0)).collect();
        p.add(soft_shadow(&dropped, 0.0, black(190), 18.0));
    }

    fn timeline_bg(&self, p: &Painter, rect: Rect, ruler: Rect, headers: Rect) {
        let bed = Rect::from_min_max(pos2(headers.right(), ruler.top()), rect.max);
        p.rect_filled(bed, 0.0, rgb(0x101010));
        // The ruler is a steel rule.
        p.add(vgrad(&all_corners(ruler), rgb(0xA6A7A1), rgb(0x73746F)));
    }

    fn ruler_tick(&self, p: &Painter, ruler: Rect, x: f32, major: Option<usize>) {
        let h = if major.is_some() { 10.0 } else { 5.0 };
        p.vline(x, (ruler.bottom() - h)..=ruler.bottom(), Stroke::new(1.0_f32, rgb(0x1A1A19)));
        if let Some(n) = major {
            p.text(pos2(x + 3.0, ruler.top() + 2.0), Align2::LEFT_TOP, n, FontId::monospace(10.5), rgb(0x161615));
        }
    }

    fn row(&self, p: &Painter, rect: Rect, current: bool) {
        p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 0.0, if current { rgb(0x262320) } else { rgb(0x191919) });
    }

    fn exposure(&self, p: &Painter, e: &Exposure) {
        // The classic shapes, for quick reading: a bar per exposure and a dot
        // on the keyframe (hollow when its drawing is empty).
        let dim = if e.hidden { 0.4 } else { 1.0 };
        let bar = Rect::from_min_max(e.rect.min + vec2(1.0, 5.0), e.rect.max - vec2(1.0, 5.0));
        let (top, bottom) = if e.current { (rgb(0x8E4C1C), rgb(0x733C14)) } else { (rgb(0x585955), rgb(0x464744)) };
        p.add(vgrad(&round_points(bar, 4.0), top.gamma_multiply(dim), bottom.gamma_multiply(dim)));
        let c = pos2(e.rect.left() + e.cell_w * 0.5, e.rect.center().y);
        let r = (e.cell_w.min(e.rect.height()) * 0.28).max(3.0);
        let marker = if e.current { C.accent } else { rgb(0xD8D5CC) }.gamma_multiply(dim);
        if e.empty {
            p.circle_stroke(c, r, Stroke::new(1.5_f32, marker));
        } else {
            p.circle_filled(c, r, marker);
        }
    }

    fn scroll_slot(&self, p: &Painter, track: Rect, handle: Rect, vertical: bool) {
        // A slot milled through the plate, with a steel slider riding in it.
        let r = track.width().min(track.height()) * 0.5;
        p.add(well(track, r, rgb(0x121212)));
        let cap = handle.expand(1.0);
        let cr = cap.width().min(cap.height()) * 0.5;
        p.add(fill(round_points(cap.translate(vec2(0.0, 1.2)), cr), black(150)));
        p.add(vgrad(&round_points(cap, cr), rgb(0xA9AAA4), rgb(0x5A5B57)));
        // Grip lines across the middle of the slider.
        let c = cap.center();
        for k in [-2.5_f32, 0.0, 2.5] {
            let (a, b) = if vertical {
                (pos2(cap.left() + 1.5, c.y + k), pos2(cap.right() - 1.5, c.y + k))
            } else {
                (pos2(c.x + k, cap.top() + 1.5), pos2(c.x + k, cap.bottom() - 1.5))
            };
            p.line_segment([a, b], Stroke::new(1.0_f32, black(110)));
        }
    }

    fn cell_cursor(&self, p: &Painter, cell: Rect) {
        p.add(outline(round_points(cell.shrink2(vec2(0.0, 1.0)), 2.0), 2.0, Color32::WHITE));
    }

    fn playhead(&self, p: &Painter, x: f32, ruler: Rect, bottom: f32, frame: usize) {
        // A painted steel needle on a sliding carriage.
        p.vline(x + 1.5, ruler.center().y..=bottom, Stroke::new(2.0_f32, black(150)));
        p.vline(x, ruler.center().y..=bottom, Stroke::new(2.0_f32, C.accent));
        let r = Rect::from_center_size(pos2(x, ruler.center().y), vec2(30.0, ruler.height() - 1.0));
        p.add(fill(round_points(r.translate(vec2(0.0, 2.0)), 3.0), black(150)));
        p.add(vgrad(&round_points(r, 3.0), rgb(0x6C6D69), rgb(0x343533)));
        let window = r.shrink2(vec2(4.0, 4.0));
        p.rect_filled(window, 1.5, rgb(0x140C06));
        p.text(window.center(), Align2::CENTER_CENTER, frame, FontId::monospace(12.0), C.accent);
    }

    fn exposure_vertical(&self, p: &Painter, e: &Exposure) {
        let dim = if e.hidden { 0.4 } else { 1.0 };
        let inset = ((e.rect.width() - 26.0) * 0.5).max(5.0);
        let bar = Rect::from_min_max(e.rect.min + vec2(inset, 1.0), e.rect.max - vec2(inset, 1.0));
        let (top, bottom) = if e.current { (rgb(0x8E4C1C), rgb(0x733C14)) } else { (rgb(0x585955), rgb(0x464744)) };
        p.add(vgrad(&round_points(bar, 4.0), top.gamma_multiply(dim), bottom.gamma_multiply(dim)));
        let c = pos2(e.rect.center().x, e.rect.top() + e.cell_w * 0.5);
        let r = (e.cell_w.min(bar.width()) * 0.3).max(3.0);
        let marker = if e.current { C.accent } else { rgb(0xD8D5CC) }.gamma_multiply(dim);
        if e.empty {
            p.circle_stroke(c, r, Stroke::new(1.5_f32, marker));
        } else {
            p.circle_filled(c, r, marker);
        }
    }

    fn frame_column(&self, p: &Painter, rect: Rect) -> Color32 {
        // The steel rule, standing up.
        p.add(hgrad(rect, rgb(0xA6A7A1), rgb(0x73746F)));
        rgb(0x2A2A28)
    }

    fn layer_header(&self, p: &Painter, rect: Rect, current: bool) {
        let r = Rect::from_min_max(rect.min + vec2(0.0, 1.5), rect.max - vec2(3.0, 1.5));
        p.add(vgrad(&round_points(r, 3.0), rgb(if current { 0x8A8B86 } else { 0x565755 }), rgb(0x1A1B1A)));
        let (a, b) = if current { (rgb(0x5E5F5C), rgb(0x4B4C49)) } else { (rgb(0x3D3E3D), rgb(0x343534)) };
        p.add(vgrad(&round_points(r.shrink(1.0), 2.5), a, b));
        lamp(p, pos2(r.right() - 11.0, r.center().y), 3.2, current);
    }

    fn counter(&self, ui: &mut egui::Ui, frame: usize, total: usize) -> bool {
        // Number wheels behind a slot, like a camera's footage counter.
        let digits: Vec<char> = format!("{frame:04}").chars().collect();
        let (w, h) = (15.0, 25.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w * digits.len() as f32 + 48.0, h + 4.0), egui::Sense::hover());
        let p = ui.painter();
        let slot = Rect::from_min_size(rect.min + vec2(4.0, 2.0), vec2(w * digits.len() as f32, h));
        p.add(well(slot.expand(1.5), 2.0, rgb(0x0C0C0C)));
        for (i, d) in digits.iter().enumerate() {
            let r = Rect::from_min_size(slot.min + vec2(i as f32 * w, 0.0), vec2(w - 1.0, h));
            let last = i + 1 == digits.len();
            let (edge, face) = if last { (rgb(0x6B3208), rgb(0xE8842C)) } else { (rgb(0x111111), rgb(0x4B4C4A)) };
            let (a, b) = r.split_top_bottom_at_fraction(0.45);
            p.add(vgrad(&all_corners(a), edge, face));
            p.add(vgrad(&all_corners(b), face, edge));
            p.text(r.center(), Align2::CENTER_CENTER, d, FontId::monospace(17.0), if last { rgb(0x1B0C02) } else { rgb(0xF4F1E6) });
        }
        engraved(p, pos2(slot.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, format!("/ {total}"), FontId::monospace(12.5), C.weak);
        true
    }
}
