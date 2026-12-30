//! Hive: the logo's hexagon as a construction system.
//!
//! Controls are cells. Tools and palettes tessellate, tabs and fields are
//! stretched hexagons, panels have 60 degree corners, and lit cells are split
//! into two facets like the logo's own shading.

use egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::{Exposure, Fonts, Metrics, Palette, Role, Skin, State, display_font, draw::*};
use crate::panels::PanelId;

pub struct Hive;

const C: Palette = Palette {
    bg: Color32::from_rgb(7, 13, 20),
    panel: Color32::from_rgb(14, 24, 35),
    raised: Color32::from_rgb(25, 42, 59),
    hover: Color32::from_rgb(38, 64, 89),
    line: Color32::from_rgb(45, 74, 102),
    text: Color32::from_rgb(214, 230, 244),
    weak: Color32::from_rgb(128, 156, 182),
    accent: Color32::from_rgb(71, 174, 251),
    accent_dim: Color32::from_rgb(27, 82, 124),
    on_accent: Color32::from_rgb(4, 18, 30),
};
const DEEP: Color32 = Color32::from_rgb(43, 130, 194);

/// Two facets meeting along the vertical axis, light on the left.
fn faceted(points: &[Pos2], light: Color32, dark: Color32) -> Shape {
    let r = Rect::from_points(points);
    let x = r.center().x;
    let clip = |left: bool| {
        let mut out = Vec::new();
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            let inside = |p: Pos2| if left { p.x <= x } else { p.x >= x };
            if inside(a) {
                out.push(a);
            }
            if inside(a) != inside(b) {
                out.push(pos2(x, a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)));
            }
        }
        out
    };
    Shape::Vec(vec![fill(points.to_vec(), dark), fill(clip(true), light), fill(clip(false), dark)])
}

impl Skin for Hive {
    fn palette(&self) -> &'static Palette {
        &C
    }

    fn metrics(&self) -> Metrics {
        Metrics {
            gap: 9.0,
            tab_h: 30.0,
            tab_w: 112.0,
            margin: 12,
            tool: 46.0,
            tool_gap: 4.0,
            button: 30.0,
            button_gap: 1.0,
            ruler_h: 26.0,
            row_h: 31.0,
            cell_w: 20.0,
            bar_h: 26.0,
        }
    }

    fn fonts(&self) -> Fonts {
        Fonts {
            body: include_bytes!("../../assets/fonts/ChakraPetch-Medium.ttf"),
            display: include_bytes!("../../assets/fonts/ChakraPetch-Bold.ttf"),
            mono: include_bytes!("../../assets/fonts/ShareTechMono-Regular.ttf"),
            icons: egui_phosphor::Variant::Regular,
            body_size: 13.5,
            display_size: 14.5,
        }
    }

    fn radius(&self) -> u8 {
        2
    }

    fn honeycomb(&self) -> bool {
        true
    }

    fn backdrop(&self, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0.0, C.bg);
    }

    fn bar(&self, p: &Painter, rect: Rect, _top: bool) {
        p.rect_filled(rect, 0.0, C.bg);
    }

    fn panel(&self, p: &Painter, rect: Rect, _inner: Rect, id: PanelId, _scroll: egui::Vec2) {
        // The top edge runs at tab mid-height so tabs sit astride it.
        let mut r = rect.shrink(1.0);
        r.min.y += 14.0;
        let cuts = if id == PanelId::Canvas { [16.0; 4] } else { [16.0, 16.0, 20.0, 20.0] };
        let points = chamfered(r, cuts);
        p.add(fill(points.clone(), C.panel));
        p.add(outline(points, 1.2, C.line));
        // Lit corner nodes.
        for q in [pos2(r.right() - 9.2, r.top()), pos2(r.right(), r.top() + 16.0)] {
            p.add(fill(hexagon(q, 2.6), C.accent));
        }
    }

    fn tab(&self, p: &Painter, rect: Rect, title: &str, active: bool, hover: bool) {
        let r = Rect::from_min_max(rect.min + vec2(14.0, 3.0), rect.max + vec2(10.0, -3.0));
        p.add(outline(hex_bar(r.expand(2.5)), 4.0, C.bg));
        if active {
            p.add(faceted(&hex_bar(r), C.accent, DEEP));
        } else {
            p.add(poly(hex_bar(r), if hover { C.hover } else { C.raised }, Stroke::new(1.0_f32, C.line)));
        }
        p.text(r.center(), Align2::CENTER_CENTER, title, display_font(14.5), if active { C.on_accent } else { C.weak });
    }

    fn plate(&self, _p: &Painter, rect: Rect, st: State, role: Role, _seed: u64) -> Shape {
        let points = match role {
            Role::Icon | Role::Tool => hexagon(rect.center(), rect.width() * 0.5 - 0.5),
            _ => hex_bar(rect),
        };
        if st.on || role == Role::Primary {
            return Shape::Vec(vec![
                faceted(&points, C.accent, DEEP),
                outline(points, 1.0, rgb(0x9BD4FF)),
            ]);
        }
        let stroke = |c| Stroke::new(1.2_f32, c);
        match role {
            Role::Field => poly(points, C.bg, stroke(if st.hover { C.accent } else { C.line })),
            Role::Hud => poly(points, Color32::from_rgba_unmultiplied(7, 13, 20, 225), stroke(C.line)),
            _ if st.down => poly(points, C.accent_dim, stroke(C.accent)),
            _ if st.hover => Shape::Vec(vec![faceted(&points, C.hover, C.raised), outline(points, 1.2, C.accent)]),
            Role::Icon => poly(points, C.raised.gamma_multiply(0.6), stroke(C.line.gamma_multiply(0.7))),
            _ => Shape::Vec(vec![faceted(&points, rgb(0x1E334A), rgb(0x172838)), outline(points, 1.0, C.line)]),
        }
    }

    fn separator(&self, p: &Painter, rect: Rect, vertical: bool) {
        let s = Stroke::new(1.0_f32, C.line);
        if vertical {
            let x = rect.center().x;
            for i in -1..=1 {
                p.add(fill(hexagon(pos2(x, rect.center().y + i as f32 * 7.0), 2.2), C.line));
            }
        } else {
            // Drops through one hexagon side.
            let (y, x) = (rect.center().y, rect.right() - 46.0);
            p.add(Shape::line(
                vec![pos2(rect.left(), y - 3.0), pos2(x, y - 3.0), pos2(x + 4.0, y + 4.0), pos2(rect.right(), y + 4.0)],
                s,
            ));
        }
    }

    fn heading(&self, p: &Painter, rect: Rect, text: &str) {
        let c = pos2(rect.left() + 6.0, rect.center().y);
        p.add(outline(hexagon(c, 5.5), 1.5, C.accent));
        p.add(fill(hexagon(c, 2.4), C.accent));
        p.text(c + vec2(13.0, 0.0), Align2::LEFT_CENTER, text, display_font(14.5), C.text);
    }

    fn slider(&self, p: &Painter, rail: Rect, x: f32, st: State) {
        let y = rail.center().y;
        // A chain of cells; lit ones run up to the handle.
        let step = 9.0;
        let n = (rail.width() / step).round().max(1.0) as usize;
        for i in 0..=n {
            let cx = rail.left() + rail.width() * i as f32 / n as f32;
            let lit = cx <= x;
            p.add(fill(hexagon(pos2(cx, y), if lit { 4.0 } else { 3.2 }), if lit { DEEP } else { C.raised }));
        }
        let h = hexagon(pos2(x, y), if st.hover { 10.0 } else { 9.0 });
        p.add(outline(h.clone(), 4.0, C.panel));
        p.add(faceted(&h, rgb(0xD6EEFF), C.accent));
    }

    fn check(&self, p: &Painter, rect: Rect, on: bool, st: State) {
        let c = rect.center();
        p.add(poly(hexagon(c, 9.0), C.bg, Stroke::new(1.3_f32, if on || st.hover { C.accent } else { C.line })));
        if on {
            p.add(faceted(&hexagon(c, 5.6), C.accent, DEEP));
        }
    }

    fn swatch(&self, rect: Rect, _seed: u64) -> Vec<Pos2> {
        if rect.width() < rect.height() * 1.3 {
            hexagon(rect.center(), rect.width() * 0.5)
        } else {
            hex_bar(rect)
        }
    }

    fn canvas(&self, p: &Painter, rect: Rect, paper: &[Pos2; 4]) {
        p.rect_filled(rect, 0.0, rgb(0x0A131D));
        let t = textures(p);
        let r = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
        p.add(textured(&r, &t.hex_grid, HEX_TILE, Color32::from_rgba_unmultiplied(71, 130, 180, 44)));
        // Brackets instead of a shadow: the paper is mounted, not floating.
        let b = Rect::from_points(paper).expand(7.0);
        for (c, sx, sy) in [
            (b.left_top(), 1.0, 1.0),
            (b.right_top(), -1.0, 1.0),
            (b.right_bottom(), -1.0, -1.0),
            (b.left_bottom(), 1.0, -1.0),
        ] {
            p.add(Shape::line(
                vec![
                    c + vec2(0.0, 30.0 * sy),
                    c + vec2(0.0, 9.0 * sy),
                    c + vec2(5.2 * sx, 0.0),
                    c + vec2(30.0 * sx, 0.0),
                ],
                Stroke::new(2.0_f32, C.accent),
            ));
        }
    }

    fn timeline_bg(&self, p: &Painter, rect: Rect, _ruler: Rect, _headers: Rect) {
        p.rect_filled(rect, 0.0, C.panel);
    }

    fn row(&self, p: &Painter, rect: Rect, current: bool) {
        let r = rect.shrink2(vec2(0.0, 1.5));
        p.rect_filled(r, 0.0, if current { rgb(0x16283A) } else { rgb(0x0B1620) });
    }

    fn exposure(&self, p: &Painter, e: &Exposure) {
        let r = e.rect.shrink2(vec2(0.5, 5.0));
        let dim = if e.hidden { 0.35 } else { 1.0 };
        let (body, edge) = if e.current { (C.accent_dim, DEEP) } else { (C.raised, C.line) };
        p.add(poly(hex_bar(r), body.gamma_multiply(dim), Stroke::new(1.0_f32, edge.gamma_multiply(dim))));
        let c = pos2(e.rect.left() + e.cell_w * 0.5, r.center().y);
        let key = hexagon(c, e.cell_w * 0.5 - 1.8);
        let tone = if e.current { C.accent } else { rgb(0x9FB9D0) };
        if e.empty {
            p.add(poly(key, C.bg, Stroke::new(1.6_f32, tone.gamma_multiply(dim))));
        } else {
            p.add(faceted(&key, tone.gamma_multiply(dim), mix(tone, C.bg, 0.3).gamma_multiply(dim)));
        }
    }

    fn cell_cursor(&self, p: &Painter, cell: Rect) {
        p.add(outline(hexagon(cell.center(), cell.width() * 0.5 + 2.0), 2.0, Color32::WHITE));
    }

    fn playhead(&self, p: &Painter, x: f32, ruler: Rect, bottom: f32, frame: usize) {
        p.line_segment([pos2(x, ruler.center().y), pos2(x, bottom)], Stroke::new(1.5_f32, C.accent));
        let h = hexagon(pos2(x, ruler.center().y), 13.0);
        p.add(outline(h.clone(), 4.0, C.panel));
        p.add(faceted(&h, C.accent, DEEP));
        p.text(pos2(x, ruler.center().y), Align2::CENTER_CENTER, frame, display_font(12.5), C.on_accent);
    }

    fn layer_header(&self, p: &Painter, rect: Rect, current: bool) {
        let r = Rect::from_min_max(rect.min + vec2(0.0, 1.5), rect.max - vec2(5.0, 1.5));
        let d = r.height() * 0.2887;
        let points = vec![
            r.left_top(),
            pos2(r.right() - d, r.top()),
            r.right_center(),
            pos2(r.right() - d, r.bottom()),
            r.left_bottom(),
        ];
        p.add(fill(points.clone(), if current { rgb(0x1D3B57) } else { rgb(0x111F2D) }));
        if current {
            p.add(Shape::line(points[1..4].to_vec(), Stroke::new(2.0_f32, C.accent)));
        }
    }
}
