//! Cutout: the interface is made of cut paper, like a stop-motion set.
//!
//! Nothing is perfectly square: each piece has its own scissor cuts and sits
//! at its own slight angle, throws a hard shadow, and lifts when touched.
//! Panels are held down with tape.

use egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, emath::Rot2, pos2, vec2};

use super::{Exposure, Fonts, Metrics, Palette, Role, Skin, State, display_font, draw::*};
use crate::panels::PanelId;

pub struct Cutout;

const C: Palette = Palette {
    bg: Color32::from_rgb(24, 20, 19),
    panel: Color32::from_rgb(50, 43, 41),
    raised: Color32::from_rgb(78, 67, 62),
    hover: Color32::from_rgb(98, 84, 77),
    line: Color32::from_rgb(98, 85, 78),
    text: Color32::from_rgb(243, 232, 214),
    weak: Color32::from_rgb(184, 167, 150),
    accent: Color32::from_rgb(238, 134, 52),
    accent_dim: Color32::from_rgb(133, 66, 36),
    on_accent: Color32::from_rgb(38, 18, 8),
};
const TAPE: Color32 = Color32::from_rgb(222, 203, 168);

fn tilt(points: Vec<Pos2>, around: Pos2, angle: f32) -> Vec<Pos2> {
    let r = Rot2::from_angle(angle);
    points.into_iter().map(|p| around + r * (p - around)).collect()
}

/// A piece of paper with grain, a lit top edge and a hard shadow.
fn paper(p: &Painter, points: &[Pos2], color: Color32, lift: f32) -> Shape {
    let t = textures(p);
    let mut s = vec![
        fill(shift(points, vec2(lift * 1.3, lift * 2.2)), black(36)),
        fill(shift(points, vec2(lift * 0.7, lift)), black(115)),
        fill(points.to_vec(), color),
        textured(points, &t.grain, Vec2::splat(190.0), white(20)),
    ];
    s.push(outline(points.to_vec(), 0.8, white(20)));
    Shape::Vec(s)
}

fn blob(center: Pos2, radius: f32, seed: u64) -> Vec<Pos2> {
    (0..9)
        .map(|i| {
            let a = (i as f32 + 0.3 * rnd(seed, i)) / 9.0 * std::f32::consts::TAU;
            center + vec2(a.cos(), a.sin()) * radius * (0.93 + 0.1 * rnd(seed, 40 + i))
        })
        .collect()
}

/// A crayon line: two passes that do not quite agree.
fn crayon(a: Pos2, b: Pos2, width: f32, color: Color32, seed: u64) -> Shape {
    let n = ((b - a).length() / 14.0).ceil().max(1.0) as u64;
    let normal = (b - a).normalized().rot90();
    let pass = |k: u64| {
        let points = (0..=n)
            .map(|i| a.lerp(b, i as f32 / n as f32) + normal * (rnd(seed + k, i) - 0.5) * 2.2)
            .collect();
        Shape::line(points, Stroke::new(width * 0.75, color.gamma_multiply(0.85)))
    };
    Shape::Vec(vec![pass(0), pass(31)])
}

/// Masking tape with torn ends.
fn tape(p: &Painter, rect: Rect, color: Color32, angle: f32, seed: u64) {
    let teeth = 5;
    let mut mesh = Mesh::default();
    let c = rect.center();
    let rot = Rot2::from_angle(angle);
    let at = |q: Pos2| c + rot * (q - c);
    let mut column = |x: f32, dir: f32, k: u64| -> Vec<u32> {
        (0..=teeth * 2)
            .map(|i| {
                let y = rect.top() + rect.height() * i as f32 / (teeth * 2) as f32;
                let bite = if i % 2 == 0 { 0.0 } else { 2.0 + 3.0 * rnd(seed + k, i) };
                mesh.colored_vertex(at(pos2(x + dir * bite, y)), color);
                mesh.vertices.len() as u32 - 1
            })
            .collect()
    };
    let (l, r) = (column(rect.left(), -1.0, 0), column(rect.right(), 1.0, 50));
    for i in 0..l.len() - 1 {
        mesh.add_triangle(l[i], r[i], r[i + 1]);
        mesh.add_triangle(l[i], r[i + 1], l[i + 1]);
    }
    let mut shadow = mesh.clone();
    for v in &mut shadow.vertices {
        v.color = black(90);
        v.pos += vec2(1.5, 2.5);
    }
    p.add(Shape::mesh(shadow));
    p.add(Shape::mesh(mesh));
    let body = tilt(vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()], c, angle);
    p.add(textured(&body, &textures(p).grain, vec2(420.0, 60.0), black(60)));
}

fn swing(seed: u64, amount: f32) -> f32 {
    (rnd(seed, 77) - 0.5) * 2.0 * amount
}

impl Skin for Cutout {
    fn palette(&self) -> &'static Palette {
        &C
    }

    fn metrics(&self) -> Metrics {
        Metrics {
            gap: 11.0,
            tab_h: 32.0,
            tab_w: 116.0,
            margin: 14,
            tool: 38.0,
            tool_gap: 6.0,
            button: 29.0,
            button_gap: 5.0,
            ruler_h: 26.0,
            row_h: 30.0,
            cell_w: 20.0,
            bar_h: 26.0,
        }
    }

    fn fonts(&self) -> Fonts {
        Fonts {
            body: include_bytes!("../../assets/fonts/BalsamiqSans-Regular.ttf"),
            display: include_bytes!("../../assets/fonts/LondrinaSolid-Regular.ttf"),
            mono: include_bytes!("../../assets/fonts/BalsamiqSans-Regular.ttf"),
            icons: egui_phosphor::Variant::Fill,
            body_size: 13.5,
            display_size: 19.0,
        }
    }

    fn radius(&self) -> u8 {
        3
    }

    fn backdrop(&self, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0.0, C.bg);
        let r = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
        p.add(textured(&r, &textures(p).grain, Vec2::splat(256.0), white(14)));
    }

    fn bar(&self, p: &Painter, rect: Rect, _top: bool) {
        self.backdrop(p, rect);
    }

    fn panel(&self, p: &Painter, rect: Rect, _inner: Rect, id: PanelId, _scroll: egui::Vec2) {
        // Each panel is a different sheet from the same pad.
        let (color, seed) = match id {
            PanelId::Tools => (rgb(0x3B3330), 21),
            PanelId::Canvas => (rgb(0x2B2523), 5),
            PanelId::Properties => (rgb(0x3D3239), 13),
            PanelId::Timeline => (rgb(0x33343A), 8),
        };
        let mut r = rect.shrink(3.0);
        r.min.y += 12.0;
        // An offcut peeking out from underneath.
        let under = cut(r.translate(vec2(-2.0, 3.0)), seed + 1, 7.0);
        p.add(paper(p, &under, mix(color, C.bg, 0.45), 3.0));
        p.add(paper(p, &cut(r, seed, 6.0), color, 3.5));
    }

    fn tab(&self, p: &Painter, rect: Rect, title: &str, active: bool, hover: bool) {
        let seed = seed_of(title);
        let r = Rect::from_min_max(rect.min + vec2(16.0, 4.0), rect.max + vec2(4.0, -4.0));
        let color = match (active, hover) {
            (true, _) => TAPE,
            (_, true) => rgb(0xA8987C),
            _ => rgb(0x8A7C66),
        };
        let angle = swing(seed, 0.035);
        tape(p, r, color, angle, seed);
        let galley = p.layout_no_wrap(title.to_owned(), display_font(19.0), rgb(0x2B1B10));
        let pos = r.center() - Rot2::from_angle(angle) * (galley.size() * 0.5);
        p.add(egui::epaint::TextShape::new(pos, galley, rgb(0x2B1B10)).with_angle(angle));
    }

    fn plate(&self, p: &Painter, rect: Rect, st: State, role: Role, seed: u64) -> Shape {
        let swinging = match role {
            Role::Tool => 0.07,
            Role::Icon => 0.09,
            Role::Button | Role::Primary => 0.022,
            _ => 0.0,
        };
        let lift = match (st.down, st.hover) {
            (true, _) => 0.8,
            (_, true) => 4.5,
            _ => 2.2,
        };
        let wobble = if role == Role::Tool { 4.0 } else { 3.0 };
        let raise = vec2(0.0, if st.hover && !st.down { -1.5 } else { 0.0 });
        let points = tilt(cut(rect.translate(raise), seed, wobble), rect.center(), swing(seed, swinging));
        if st.on || role == Role::Primary {
            return paper(p, &points, C.accent, lift + 0.6);
        }
        match role {
            // A hole cut in the sheet: the shadow falls inside.
            Role::Field => Shape::Vec(vec![
                fill(points.clone(), rgb(0x171211)),
                fill(shift(&cut(rect.shrink2(vec2(1.5, 1.5)), seed, 2.0), vec2(1.0, 1.5)), rgb(0x261F1D)),
                outline(points, 1.0, if st.hover { C.accent } else { white(22) }),
            ]),
            Role::Hud => paper(p, &points, rgb(0x453B37), 2.5),
            Role::Menu => paper(p, &points, C.raised, 2.0),
            _ => paper(p, &points, if st.hover { C.hover } else { C.raised }, lift),
        }
    }

    fn icon_offset(&self, st: State) -> Vec2 {
        vec2(0.0, if st.hover && !st.down { -1.5 } else { 0.0 })
    }

    fn separator(&self, p: &Painter, rect: Rect, vertical: bool) {
        let c = rect.center();
        // Running stitch.
        let (a, b) = if vertical {
            (pos2(c.x, rect.top() + 2.0), pos2(c.x, rect.bottom() - 2.0))
        } else {
            (pos2(rect.left(), c.y), pos2(rect.right(), c.y))
        };
        let dir = (b - a).normalized();
        let mut d = 0.0;
        while d + 7.0 <= (b - a).length() {
            p.line_segment([a + dir * d + vec2(0.7, 1.2), a + dir * (d + 7.0) + vec2(0.7, 1.2)], Stroke::new(2.0_f32, black(80)));
            p.line_segment([a + dir * d, a + dir * (d + 7.0)], Stroke::new(1.8_f32, TAPE.gamma_multiply(0.55)));
            d += 12.0;
        }
    }

    fn heading(&self, p: &Painter, rect: Rect, text: &str) {
        let r = p.text(rect.left_center() + vec2(1.0, -1.0), Align2::LEFT_CENTER, text, display_font(19.0), C.text);
        let y = r.bottom() - 0.5;
        p.add(crayon(pos2(r.left(), y), pos2(r.right() + 6.0, y - 1.0), 2.4, C.accent, seed_of(text)));
    }

    fn slider(&self, p: &Painter, rail: Rect, x: f32, st: State) {
        let y = rail.center().y;
        p.add(crayon(rail.left_center(), rail.right_center(), 2.5, white(60), 4));
        p.add(crayon(rail.left_center(), pos2(x, y), 5.5, C.accent, 9));
        // A paper disc on a brass fastener.
        let disc = blob(pos2(x, y), if st.hover { 9.5 } else { 8.5 }, 3);
        p.add(paper(p, &disc, C.text, if st.down { 1.0 } else { 2.2 }));
        p.circle_filled(pos2(x, y), 3.0, rgb(0xA8712E));
        p.circle_filled(pos2(x - 0.8, y - 0.9), 1.2, rgb(0xF1CB84));
    }

    fn check(&self, p: &Painter, rect: Rect, on: bool, st: State) {
        let points = cut(rect.shrink(0.5), 17, 3.0);
        p.add(fill(points.clone(), rgb(0x1C1614)));
        p.add(outline(points, 1.2, if st.hover { C.text } else { C.line }));
        if on {
            let c = rect.center();
            let tick = vec![c + vec2(-6.0, -1.0), c + vec2(-1.5, 5.0), c + vec2(9.0, -9.0)];
            p.add(Shape::line(shift(&tick, vec2(1.0, 1.8)), Stroke::new(3.6_f32, black(120))));
            p.add(Shape::line(tick, Stroke::new(3.4_f32, C.accent)));
        }
    }

    fn swatch(&self, rect: Rect, seed: u64) -> Vec<Pos2> {
        tilt(cut(rect.shrink(0.5), seed, 3.2), rect.center(), swing(seed, if rect.width() < 40.0 { 0.1 } else { 0.03 }))
    }

    fn swatch_frame(&self, p: &Painter, points: &[Pos2], selected: bool, hover: bool) {
        p.add(textured(points, &textures(p).grain, Vec2::splat(190.0), white(26)));
        if selected || hover {
            p.add(outline(points.to_vec(), 2.4, if selected { C.accent } else { C.text }));
        } else {
            p.add(outline(points.to_vec(), 0.8, white(40)));
        }
    }

    fn canvas(&self, p: &Painter, rect: Rect, sheet: &[Pos2; 4]) {
        p.rect_filled(rect, 0.0, rgb(0x1F1A19));
        let r = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
        p.add(textured(&r, &textures(p).grain, Vec2::splat(256.0), white(16)));
        // Two spare sheets under the one being drawn on.
        let c = sheet[0].lerp(sheet[2], 0.5);
        for (angle, color) in [(0.012, rgb(0x8F8370)), (-0.008, rgb(0xB9AC95))] {
            let s = tilt(sheet.to_vec(), c, angle);
            p.add(fill(shift(&s, vec2(3.0, 5.0)), black(110)));
            p.add(fill(s, color));
        }
        p.add(fill(shift(sheet, vec2(2.0, 3.0)), black(80)));
    }

    fn timeline_bg(&self, p: &Painter, rect: Rect, _ruler: Rect, headers: Rect) {
        let r = Rect::from_min_max(pos2(headers.right() - 2.0, headers.top()), rect.max);
        p.rect_filled(r, 0.0, rgb(0x212126));
    }

    fn ruler_tick(&self, p: &Painter, ruler: Rect, x: f32, major: Option<usize>) {
        let jitter = rnd(x as u64, 1) * 2.0;
        let h = if major.is_some() { 8.0 } else { 3.5 } + jitter;
        p.line_segment(
            [pos2(x + jitter * 0.4, ruler.bottom() - h), pos2(x, ruler.bottom() - 1.0)],
            Stroke::new(1.5_f32, if major.is_some() { C.weak } else { C.line }),
        );
        if let Some(n) = major {
            p.text(pos2(x + 4.0, ruler.top() + 1.0), Align2::LEFT_TOP, n, display_font(14.0), C.weak);
        }
    }

    fn row(&self, p: &Painter, rect: Rect, current: bool) {
        p.rect_filled(rect, 0.0, if current { rgb(0x35353D) } else { rgb(0x26262B) });
        let mut x = rect.left() + 3.0;
        while x < rect.right() {
            p.line_segment([pos2(x, rect.bottom()), pos2(x + 5.0, rect.bottom())], Stroke::new(1.0_f32, white(22)));
            x += 10.0;
        }
    }

    fn exposure(&self, p: &Painter, e: &Exposure) {
        let seed = (e.rect.width() * 7.0) as u64 ^ ((e.empty as u64) << 9);
        let r = e.rect.shrink2(vec2(1.5, 6.0));
        let color = if e.current { rgb(0xB9622F) } else { rgb(0x6E6A72) };
        let color = if e.hidden { mix(color, rgb(0x26262B), 0.65) } else { color };
        p.add(paper(p, &tilt(cut(r, seed, 3.0), r.center(), swing(seed, 1.2 / r.width().max(20.0))), color, 1.8));
        // The key is a hole-punch dot stuck on top.
        let c = pos2(e.rect.left() + e.cell_w * 0.5 + 1.0, r.center().y);
        let dot = if e.hidden { C.weak.gamma_multiply(0.6) } else { C.text };
        if e.empty {
            p.add(fill(blob(c, 5.5, seed), rgb(0x212126)));
            p.add(outline(blob(c, 5.5, seed), 1.4, dot));
        } else {
            p.add(paper(p, &blob(c, 5.8, seed), dot, 1.2));
        }
    }

    fn cell_cursor(&self, p: &Painter, cell: Rect) {
        let r = cell.shrink2(vec2(0.0, 2.0));
        p.add(outline(cut(r, 5, 3.0), 2.2, C.text));
        p.add(outline(cut(r.expand(0.6), 6, 3.0), 1.0, C.text));
    }

    fn playhead(&self, p: &Painter, x: f32, ruler: Rect, bottom: f32, frame: usize) {
        // Thread hanging from a paper tag.
        let line = |dx: f32| vec![pos2(x + dx, ruler.center().y), pos2(x + dx + 0.8, (ruler.bottom() + bottom) * 0.5), pos2(x + dx, bottom)];
        p.add(Shape::line(line(2.0), Stroke::new(2.0_f32, black(90))));
        p.add(Shape::line(line(0.0), Stroke::new(2.2_f32, C.accent)));
        let r = Rect::from_center_size(pos2(x, ruler.center().y - 0.5), vec2(29.0, ruler.height() - 5.0));
        p.add(paper(p, &tilt(cut(r, 14, 3.0), r.center(), -0.05), C.accent, 2.0));
        p.text(r.center(), Align2::CENTER_CENTER, frame, display_font(16.0), C.on_accent);
    }

    fn layer_header(&self, p: &Painter, rect: Rect, current: bool) {
        let seed = 60 + (rect.top() as i64).unsigned_abs() % 7;
        let r = Rect::from_min_max(rect.min + vec2(1.0, 3.0), rect.max - vec2(7.0, 3.0));
        let color = if current { rgb(0x6A4632) } else { rgb(0x44444C) };
        p.add(paper(p, &cut(r, if current { 61 } else { seed }, 3.5), color, if current { 2.4 } else { 1.4 }));
    }
}
