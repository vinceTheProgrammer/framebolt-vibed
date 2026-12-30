//! Filament: a dark studio where the only light comes from the work.
//!
//! There are no panels, just pools of light. Controls are bare icons; what is
//! active is an energised glass tube. The paper is a light table and spills
//! onto everything around it.

use egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, epaint::RectShape, pos2, vec2};

use super::{Exposure, Fonts, Metrics, Palette, Role, Skin, State, display_font, draw::*};
use crate::panels::PanelId;

pub struct Filament;

const C: Palette = Palette {
    bg: Color32::from_rgb(4, 6, 10),
    panel: Color32::from_rgb(10, 14, 21),
    raised: Color32::from_rgb(22, 30, 42),
    hover: Color32::from_rgb(33, 46, 64),
    line: Color32::from_rgb(38, 52, 71),
    text: Color32::from_rgb(196, 212, 228),
    weak: Color32::from_rgb(120, 140, 162),
    accent: Color32::from_rgb(71, 174, 251),
    accent_dim: Color32::from_rgb(20, 62, 98),
    on_accent: Color32::from_rgb(236, 248, 255),
};
const CORE: Color32 = Color32::from_rgb(222, 243, 255);

fn halo(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(71, 174, 251, alpha)
}

/// A lit tube: wide halo, coloured glass, white-hot core.
fn tube(a: Pos2, b: Pos2, width: f32, power: f32) -> Shape {
    let r = Rect::from_two_pos(a, b).expand(width * 0.5);
    let core = Rect::from_two_pos(a, b).expand(width * 0.18);
    Shape::Vec(vec![
        glow(r.expand(width * 1.6), 60.0, halo((58.0 * power) as u8), width * 5.5),
        glow(r.expand(width * 0.4), 60.0, halo((120.0 * power) as u8), width * 1.6),
        glow(r, 60.0, C.accent.gamma_multiply(power), 0.8),
        glow(core, 60.0, CORE.gamma_multiply(power), 0.8),
    ])
}

fn ring(rect: Rect, radius: f32, width: f32, color: Color32) -> Shape {
    let r = radius.min(rect.height() * 0.5) as u8;
    RectShape::stroke(rect, CornerRadius::same(r), Stroke::new(width, color), StrokeKind::Inside).into()
}

impl Skin for Filament {
    fn palette(&self) -> &'static Palette {
        &C
    }

    fn metrics(&self) -> Metrics {
        Metrics {
            gap: 10.0,
            tab_h: 34.0,
            tab_w: 96.0,
            margin: 14,
            tool: 40.0,
            tool_gap: 4.0,
            button: 30.0,
            button_gap: 3.0,
            ruler_h: 26.0,
            row_h: 30.0,
            cell_w: 20.0,
            bar_h: 28.0,
        }
    }

    fn fonts(&self) -> Fonts {
        Fonts {
            body: include_bytes!("../../assets/fonts/VarelaRound-Regular.ttf"),
            display: include_bytes!("../../assets/fonts/VarelaRound-Regular.ttf"),
            mono: include_bytes!("../../assets/fonts/DMMono-Regular.ttf"),
            icons: egui_phosphor::Variant::Light,
            body_size: 13.0,
            display_size: 15.0,
        }
    }

    fn radius(&self) -> u8 {
        16
    }

    fn backdrop(&self, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0.0, C.bg);
    }

    fn bar(&self, p: &Painter, rect: Rect, _top: bool) {
        p.rect_filled(rect, 0.0, C.bg);
    }

    fn panel(&self, p: &Painter, rect: Rect, _inner: Rect, id: PanelId, _scroll: egui::Vec2) {
        if id == PanelId::Canvas {
            return;
        }
        // Light pools behind the controls and dies out before it finds an edge.
        p.add(pool(rect.center(), rect.size() * vec2(0.52, 0.54), Color32::from_rgba_unmultiplied(48, 98, 146, 120)));
    }

    fn tab(&self, p: &Painter, rect: Rect, title: &str, active: bool, hover: bool) {
        let pos = rect.left_center() + vec2(14.0, -2.0);
        let color = if active { CORE } else if hover { C.text } else { C.weak };
        let r = p.text(pos, Align2::LEFT_CENTER, title, display_font(15.0), color);
        if active {
            let y = r.bottom() + 5.0;
            p.add(tube(pos2(r.left() + 1.0, y), pos2(r.left() + 24.0, y), 3.0, 1.0));
        }
    }

    fn plate(&self, _p: &Painter, rect: Rect, st: State, role: Role, _seed: u64) -> Shape {
        let round = rect.height() * 0.5;
        if role == Role::Primary {
            return Shape::Vec(vec![
                glow(rect.expand(3.0), round, halo(110), 16.0),
                vgrad(&round_points(rect, round), rgb(0x2F8FD6), rgb(0x1B5F96)),
                ring(rect, round, 1.0, CORE.gamma_multiply(0.7)),
            ]);
        }
        if st.on {
            // Lit from below by its own filament.
            let y = rect.bottom() - 3.0;
            let w = rect.width() * 0.2;
            let c = rect.center();
            return Shape::Vec(vec![
                pool(pos2(c.x, rect.bottom() - 4.0), rect.size() * vec2(0.75, 0.95), halo(150)),
                tube(pos2(c.x - w, y), pos2(c.x + w, y), 3.0, 1.0),
            ]);
        }
        match role {
            Role::Icon | Role::Tool | Role::Menu if !st.hover => Shape::Noop,
            Role::Icon | Role::Tool | Role::Menu => {
                pool(rect.center(), rect.size() * 0.72, halo(if st.down { 130 } else { 70 }))
            }
            Role::Field => Shape::Vec(vec![
                glow(rect, round, rgb(0x05080D), 1.0),
                ring(rect, round, 1.0, if st.hover { C.accent } else { C.line }),
            ]),
            Role::Hud => Shape::Vec(vec![
                glow(rect.expand(4.0), round, black(130), 16.0),
                glow(rect, round, Color32::from_rgba_unmultiplied(6, 9, 15, 235), 1.0),
                ring(rect, round, 1.0, C.line),
            ]),
            _ => {
                let mut s = Vec::new();
                if st.hover {
                    s.push(glow(rect.expand(2.0), round, halo(if st.down { 120 } else { 60 }), 14.0));
                }
                s.push(vgrad(&round_points(rect, round), rgb(0x1C2736), rgb(0x0E141D)));
                s.push(ring(rect, round, 1.0, if st.hover { C.accent } else { C.line }));
                Shape::Vec(s)
            }
        }
    }

    fn icon_color(&self, st: State) -> Color32 {
        if st.on { CORE } else if st.hover { Color32::WHITE } else { rgb(0x93A9C0) }
    }

    fn separator(&self, p: &Painter, rect: Rect, vertical: bool) {
        if vertical {
            let r = Rect::from_center_size(rect.center(), vec2(2.0, rect.height() * 0.4));
            p.add(glow(r, 1.0, C.line, 0.8));
        } else {
            // A thread of light that fades out both ways.
            let r = Rect::from_center_size(rect.center(), vec2(rect.width(), 1.0));
            let (a, b) = r.split_left_right_at_fraction(0.3);
            p.add(hgrad(a, Color32::TRANSPARENT, C.line));
            p.add(hgrad(b, C.line, Color32::TRANSPARENT));
        }
    }

    fn heading(&self, p: &Painter, rect: Rect, text: &str) {
        p.text(rect.left_center(), Align2::LEFT_CENTER, text, display_font(15.0), rgb(0x9AD1F9));
    }

    fn slider(&self, p: &Painter, rail: Rect, x: f32, st: State) {
        let y = rail.center().y;
        let glass = Rect::from_center_size(rail.center(), vec2(rail.width() + 6.0, 6.0));
        p.add(glow(glass, 3.0, rgb(0x0A0F17), 1.0));
        p.add(ring(glass, 3.0, 1.0, C.line));
        p.add(tube(pos2(rail.left(), y), pos2(x, y), 3.0, 0.9));
        let r = if st.hover { 6.5 } else { 5.5 };
        p.add(glow(Rect::from_center_size(pos2(x, y), vec2(18.0, 18.0)), 9.0, halo(150), 12.0));
        p.circle_filled(pos2(x, y), r, CORE);
    }

    fn check(&self, p: &Painter, rect: Rect, on: bool, st: State) {
        let c = rect.center();
        let glass = Rect::from_center_size(c, vec2(16.0, 16.0));
        p.add(glow(glass, 5.0, rgb(0x070B11), 1.0));
        p.add(ring(glass, 5.0, 1.2, if on || st.hover { C.accent } else { C.line }));
        if on {
            p.add(glow(glass, 5.0, halo(170), 13.0));
            p.add(glow(glass.shrink(4.2), 2.5, CORE, 0.8));
        }
    }

    fn swatch(&self, rect: Rect, _seed: u64) -> Vec<Pos2> {
        round_points(rect.shrink(1.0), rect.height())
    }

    fn swatch_frame(&self, p: &Painter, points: &[Pos2], selected: bool, hover: bool) {
        p.add(outline(points.to_vec(), 1.0, white(38)));
        if selected || hover {
            let r = Rect::from_points(points).expand(2.5);
            p.add(ring(r, 99.0, 1.6, if selected { C.accent } else { C.text }));
        }
    }

    fn canvas(&self, p: &Painter, rect: Rect, paper: &[Pos2; 4]) {
        p.rect_filled(rect, 0.0, C.bg);
        // Spill from the light table.
        let r = Rect::from_points(paper);
        p.add(glow(r.expand(9.0), 20.0, halo(70), 44.0));
        p.add(glow(r.expand(2.0), 6.0, Color32::from_rgba_unmultiplied(170, 220, 255, 130), 16.0));
    }

    fn timeline_bg(&self, _p: &Painter, _rect: Rect, _ruler: Rect, _headers: Rect) {}

    fn ruler_tick(&self, p: &Painter, ruler: Rect, x: f32, major: Option<usize>) {
        // Dots rather than ticks.
        let c = pos2(x + 10.0, ruler.bottom() - 6.0);
        match major {
            Some(n) => {
                p.text(pos2(c.x, ruler.top() + 1.0), Align2::CENTER_TOP, n, egui::FontId::monospace(10.5), C.weak);
                p.circle_filled(c, 1.6, C.weak);
            }
            None => {
                p.circle_filled(c, 1.0, C.line);
            }
        }
    }

    fn row(&self, p: &Painter, rect: Rect, current: bool) {
        if current {
            let r = rect.shrink2(vec2(0.0, 3.0));
            p.add(hgrad(r, halo(30), halo(8)));
        }
    }

    fn exposure(&self, p: &Painter, e: &Exposure) {
        let y = e.rect.center().y;
        let start = pos2(e.rect.left() + e.cell_w * 0.5, y);
        let end = pos2((e.rect.right() - e.cell_w * 0.5).max(start.x), y);
        let power = if e.hidden { 0.25 } else { 1.0 };
        let glass = Rect::from_two_pos(start, end).expand2(vec2(8.0, 7.0));
        if e.current {
            p.add(glow(glass, 7.0, rgb(0x0B1A28), 1.0));
            p.add(ring(glass, 7.0, 1.0, halo((150.0 * power) as u8)));
            if end.x > start.x {
                p.add(tube(start, end, 3.0, 0.8 * power));
            }
        } else {
            // Unpowered glass.
            p.add(vgrad(&round_points(glass, 7.0), rgb(0x1B2634).gamma_multiply(power), rgb(0x0D131B).gamma_multiply(power)));
            p.add(ring(glass, 7.0, 1.0, C.line.gamma_multiply(power)));
            if end.x > start.x {
                p.add(glow(Rect::from_two_pos(start, end).expand(0.6), 1.0, rgb(0x4B6077).gamma_multiply(power), 0.8));
            }
        }
        let tone = if e.current { CORE } else { rgb(0x9DB2C7) }.gamma_multiply(power);
        if e.empty {
            p.circle(start, 4.0, C.bg, Stroke::new(1.5_f32, tone));
        } else {
            if e.current {
                p.add(glow(Rect::from_center_size(start, vec2(14.0, 14.0)), 7.0, halo((190.0 * power) as u8), 12.0));
            }
            p.circle_filled(start, 4.2, tone);
        }
    }

    fn cell_cursor(&self, p: &Painter, cell: Rect) {
        p.add(ring(cell.shrink2(vec2(0.0, 5.0)), 10.0, 1.6, Color32::WHITE));
    }

    fn playhead(&self, p: &Painter, x: f32, ruler: Rect, bottom: f32, frame: usize) {
        // A projector beam opening downwards.
        let top = ruler.center().y;
        let mut mesh = egui::Mesh::default();
        for (y, w, a) in [(top, 3.0, 90), (bottom, 34.0, 0)] {
            mesh.colored_vertex(pos2(x - w, y), Color32::TRANSPARENT);
            mesh.colored_vertex(pos2(x, y), halo(a.max(28)));
            mesh.colored_vertex(pos2(x + w, y), Color32::TRANSPARENT);
        }
        for [a, b, c] in [[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]] {
            mesh.add_triangle(a, b, c);
        }
        p.add(Shape::mesh(mesh));
        p.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(1.2_f32, halo(210)));
        let r = Rect::from_center_size(pos2(x, ruler.center().y - 2.0), vec2(28.0, 18.0));
        p.add(glow(r.expand(3.0), 12.0, halo(130), 14.0));
        p.add(glow(r, 9.0, CORE, 0.8));
        p.text(r.center(), Align2::CENTER_CENTER, frame, egui::FontId::monospace(11.5), rgb(0x06263E));
    }

    fn layer_header(&self, p: &Painter, rect: Rect, current: bool) {
        // Opaque, so frames scroll out of sight behind it.
        let r = rect.shrink2(vec2(0.0, 3.0));
        p.add(hgrad(r, if current { halo(8) } else { Color32::TRANSPARENT }, if current { halo(30) } else { Color32::TRANSPARENT }));
        if current {
            let x = rect.left() + 3.0;
            p.add(tube(pos2(x, rect.top() + 10.0), pos2(x, rect.bottom() - 10.0), 2.6, 1.0));
        }
    }
}
