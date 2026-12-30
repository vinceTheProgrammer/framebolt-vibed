//! Strike: speed lines and hard light.
//!
//! Every edge that can lean, leans at the exact angle of the split in the
//! logo. There are no outlines and no rounded corners; depth comes from flat
//! slabs of tone, and anything live is filled with the logo's hot gradient.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::{Exposure, Fonts, Metrics, Palette, Role, Skin, State, display_font, draw::*};
use crate::panels::PanelId;

pub struct Strike;

const C: Palette = Palette {
    bg: Color32::from_rgb(11, 10, 13),
    panel: Color32::from_rgb(25, 23, 29),
    raised: Color32::from_rgb(43, 40, 49),
    hover: Color32::from_rgb(66, 61, 74),
    line: Color32::from_rgb(62, 57, 69),
    text: Color32::from_rgb(232, 228, 224),
    weak: Color32::from_rgb(157, 149, 158),
    accent: Color32::from_rgb(240, 138, 44),
    accent_dim: Color32::from_rgb(122, 58, 30),
    on_accent: Color32::from_rgb(24, 12, 6),
};
/// Bottom of the logo's orange gradient.
const EMBER: Color32 = Color32::from_rgb(214, 88, 42);
const K: f32 = LOGO_SLOPE;

fn hot(points: &[Pos2]) -> Shape {
    vgrad(points, rgb(0xF79A34), EMBER)
}

impl Skin for Strike {
    fn palette(&self) -> &'static Palette {
        &C
    }

    fn metrics(&self) -> Metrics {
        Metrics {
            gap: 5.0,
            tab_h: 28.0,
            tab_w: 120.0,
            margin: 10,
            tool: 38.0,
            tool_gap: 5.0,
            button: 28.0,
            button_gap: 3.0,
            ruler_h: 24.0,
            row_h: 32.0,
            cell_w: 19.0,
            bar_h: 24.0,
        }
    }

    fn fonts(&self) -> Fonts {
        Fonts {
            body: include_bytes!("../../assets/fonts/BarlowSemiCondensed-Medium.ttf"),
            display: include_bytes!("../../assets/fonts/BarlowCondensed-ExtraBoldItalic.ttf"),
            mono: include_bytes!("../../assets/fonts/ShareTechMono-Regular.ttf"),
            icons: egui_phosphor::Variant::Fill,
            body_size: 14.5,
            display_size: 19.0,
        }
    }

    fn radius(&self) -> u8 {
        0
    }

    fn backdrop(&self, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0.0, C.bg);
    }

    fn bar(&self, p: &Painter, rect: Rect, top: bool) {
        p.rect_filled(rect, 0.0, C.bg);
        if top {
            // Three speed lines trailing off the right edge.
            for (i, (w, a)) in [(150.0, 1.0), (26.0, 0.55), (10.0, 0.3)].into_iter().enumerate() {
                let right = rect.right() - [-12.0, 146.0, 180.0][i];
                let r = Rect::from_min_max(pos2(right - w, rect.top()), pos2(right, rect.bottom()));
                p.add(shaded(&slanted(r, K), |q| {
                    mix(C.accent, EMBER, (q.y - r.top()) / r.height()).gamma_multiply(a)
                }));
            }
        }
    }

    fn panel(&self, p: &Painter, rect: Rect, _inner: Rect, id: PanelId, _scroll: egui::Vec2) {
        let cut = if id == PanelId::Canvas { 0.0 } else { 22.0 };
        // Opposite corners sliced off along the logo's diagonal.
        let points = vec![
            rect.left_top(),
            pos2(rect.right() - cut * K, rect.top()),
            pos2(rect.right(), rect.top()),
            pos2(rect.right(), rect.bottom() - cut),
            pos2(rect.right() - cut * K, rect.bottom()),
            rect.left_bottom(),
        ];
        p.add(fill(points, C.panel));
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), 28.0));
        p.rect_filled(head, 0.0, C.bg);
        p.rect_filled(Rect::from_min_size(pos2(rect.left(), head.bottom() - 2.0), vec2(rect.width(), 2.0)), 0.0, C.raised);
    }

    fn tab(&self, p: &Painter, rect: Rect, title: &str, active: bool, hover: bool) {
        // Flush with the panel's left edge, slashed on the right.
        let lean = rect.height() * K;
        let body = vec![
            rect.left_top(),
            pos2(rect.right() - 6.0, rect.top()),
            pos2(rect.right() - 6.0 - lean, rect.bottom()),
            rect.left_bottom(),
        ];
        if active {
            p.add(hot(&body));
            let sliver = Rect::from_min_max(pos2(rect.right() - 2.0 - lean * 0.5, rect.top()), pos2(rect.right() + 2.0 - lean * 0.5, rect.bottom()));
            p.add(fill(slanted(sliver, K), C.accent.gamma_multiply(0.6)));
        } else {
            p.add(fill(body, if hover { C.hover } else { C.raised }));
        }
        p.text(
            rect.left_center() + vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            title.to_uppercase(),
            display_font(19.0),
            if active { C.on_accent } else { C.weak },
        );
    }

    fn plate(&self, _p: &Painter, rect: Rect, st: State, role: Role, _seed: u64) -> Shape {
        let points = slanted(rect, K);
        if st.on || role == Role::Primary {
            return hot(&points);
        }
        match role {
            Role::Menu => fill(points, C.raised),
            Role::Hud => fill(points, Color32::from_rgba_unmultiplied(11, 10, 13, 225)),
            Role::Field => Shape::Vec(vec![
                fill(points.clone(), C.bg),
                // A blade of light on the leading edge.
                fill(
                    slanted(Rect::from_min_size(rect.min, vec2(2.5, rect.height())), K),
                    if st.hover { C.accent } else { C.line },
                ),
            ]),
            _ if st.down => fill(points, C.accent_dim),
            _ if st.hover => fill(points, C.hover),
            _ => fill(points, C.raised),
        }
    }

    fn separator(&self, p: &Painter, rect: Rect, vertical: bool) {
        if vertical {
            let r = Rect::from_center_size(rect.center(), vec2(2.0, rect.height()));
            p.add(fill(slanted(r, K), C.accent.gamma_multiply(0.7)));
        } else {
            // A wedge that tapers away.
            let y = rect.center().y;
            p.add(fill(
                vec![pos2(rect.left(), y - 1.0), pos2(rect.right(), y + 0.8), pos2(rect.right(), y + 1.0), pos2(rect.left(), y + 1.0)],
                C.line,
            ));
        }
    }

    fn heading(&self, p: &Painter, rect: Rect, text: &str) {
        let mark = Rect::from_min_size(rect.left_top() + vec2(3.0, 6.0), vec2(5.0, rect.height() - 11.0));
        p.add(hot(&slanted(mark, K)));
        p.text(rect.left_center() + vec2(15.0, 0.0), Align2::LEFT_CENTER, text.to_uppercase(), display_font(19.0), C.text);
    }

    fn slider(&self, p: &Painter, rail: Rect, x: f32, st: State) {
        // Leaning bars that grow towards the maximum, like a rev counter.
        let step = 6.0;
        let count = (rail.width() / step).floor().max(1.0) as usize;
        for i in 0..=count {
            let bx = rail.left() + i as f32 * step;
            let h = egui::lerp(5.0..=rail.height() - 5.0, i as f32 / count as f32);
            let r = Rect::from_min_max(pos2(bx - 1.6, rail.bottom() - 3.0 - h), pos2(bx + 1.6, rail.bottom() - 3.0));
            let color = if bx <= x { mix(EMBER, rgb(0xF79A34), i as f32 / count as f32) } else { C.raised };
            p.add(fill(slanted(r, K), color));
        }
        let r = Rect::from_center_size(pos2(x, rail.center().y), vec2(4.0, rail.height() - if st.hover { 0.0 } else { 3.0 }));
        p.add(outline(slanted(r.expand(1.0), K), 2.0, C.panel));
        p.add(fill(slanted(r, K), Color32::WHITE));
    }

    fn check(&self, p: &Painter, rect: Rect, on: bool, st: State) {
        let r = rect.shrink2(vec2(1.5, 1.0));
        if on {
            p.add(hot(&slanted(r, K)));
            p.add(bolt(r.center(), 15.0, Color32::WHITE));
        } else {
            p.add(fill(slanted(r, K), if st.hover { C.hover } else { C.raised }));
        }
    }

    fn swatch(&self, rect: Rect, _seed: u64) -> Vec<Pos2> {
        slanted(rect.shrink2(vec2(rect.height() * K * 0.25, 0.0)), K)
    }

    fn swatch_frame(&self, p: &Painter, points: &[Pos2], selected: bool, hover: bool) {
        if selected || hover {
            p.add(outline(points.to_vec(), 2.0, if selected { C.accent } else { Color32::WHITE }));
        } else {
            p.add(outline(points.to_vec(), 1.0, white(26)));
        }
    }

    fn canvas(&self, p: &Painter, rect: Rect, paper: &[Pos2; 4]) {
        p.rect_filled(rect, 0.0, rgb(0x141217));
        // The logo's split, room sized.
        let d = rect.height() * K * 0.5;
        let c = rect.center().x;
        p.add(fill(
            vec![pos2(c + d, rect.top()), rect.right_top(), rect.right_bottom(), pos2(c - d, rect.bottom())],
            rgb(0x1D1A21),
        ));
        for (off, w) in [(90.0, 26.0), (134.0, 8.0), (156.0, 3.0)] {
            let r = Rect::from_min_max(pos2(c + off, rect.top()), pos2(c + off + w, rect.bottom()));
            p.add(fill(slanted(r, K), rgb(0x252129)));
        }
        p.add(fill(shift(paper, vec2(-10.0, 10.0 / K * 0.6)), black(120)));
    }

    fn timeline_bg(&self, p: &Painter, rect: Rect, ruler: Rect, _headers: Rect) {
        p.rect_filled(rect, 0.0, rgb(0x131116));
        p.rect_filled(Rect::from_min_max(rect.min, ruler.max), 0.0, C.panel);
    }

    fn ruler_tick(&self, p: &Painter, ruler: Rect, x: f32, major: Option<usize>) {
        let h = if major.is_some() { 9.0 } else { 4.0 };
        let r = Rect::from_min_max(pos2(x - 0.7, ruler.bottom() - h), pos2(x + 0.7, ruler.bottom()));
        p.add(fill(slanted(r, K), if major.is_some() { C.weak } else { C.line }));
        if let Some(n) = major {
            p.text(pos2(x + 5.0, ruler.top() + 1.0), Align2::LEFT_TOP, n, display_font(14.0), C.weak);
        }
    }

    fn row(&self, p: &Painter, rect: Rect, current: bool) {
        p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 0.0, if current { rgb(0x2A2630) } else { rgb(0x1A181E) });
    }

    fn exposure(&self, p: &Painter, e: &Exposure) {
        let r = Rect::from_min_max(pos2(e.rect.left() + 1.5, e.rect.top() + 5.0), pos2(e.rect.right() - 1.5, e.rect.bottom() - 5.0));
        let dim = if e.hidden { 0.35 } else { 1.0 };
        let (body, key) = if e.current { (C.accent_dim, C.accent) } else { (C.hover, rgb(0xB9B1BC)) };
        p.add(fill(slanted(r, K), body.gamma_multiply(dim)));
        // The key is the bright leading slab.
        let k = Rect::from_min_size(r.min, vec2(e.cell_w - 7.0, r.height()));
        if e.empty {
            p.add(outline(slanted(k.shrink(1.0), K), 1.6, key.gamma_multiply(dim)));
        } else if e.current {
            p.add(hot(&slanted(k, K)));
        } else {
            p.add(fill(slanted(k, K), key.gamma_multiply(dim)));
        }
    }

    fn cell_cursor(&self, p: &Painter, cell: Rect) {
        p.add(outline(slanted(cell.shrink2(vec2(1.0, 3.0)), K), 2.0, Color32::WHITE));
    }

    fn playhead(&self, p: &Painter, x: f32, ruler: Rect, bottom: f32, frame: usize) {
        // A lightning strike down the frame's column.
        let mut points = vec![pos2(x + 2.0, ruler.bottom() - 3.0)];
        let mut y = ruler.bottom() - 3.0;
        while y < bottom {
            points.push(pos2(x - 3.5, y + 30.0));
            points.push(pos2(x + 3.5, y + 25.0));
            y += 32.0;
        }
        p.add(Shape::line(points.clone(), Stroke::new(7.0_f32, C.accent.gamma_multiply(0.4))));
        p.add(Shape::line(points, Stroke::new(2.4_f32, rgb(0xFFE3BE))));
        let head = Rect::from_center_size(pos2(x, ruler.center().y - 1.0), vec2(28.0, ruler.height() - 4.0));
        p.add(hot(&slanted(head, K)));
        p.text(head.center(), Align2::CENTER_CENTER, frame, display_font(16.0), C.on_accent);
    }

    fn layer_header(&self, p: &Painter, rect: Rect, current: bool) {
        let r = Rect::from_min_max(rect.min + vec2(0.0, 1.0), rect.max - vec2(8.0, 1.0));
        p.rect_filled(r, 0.0, if current { C.raised } else { C.panel });
        if current {
            p.add(hot(&[
                r.left_top(),
                pos2(r.left() + 5.0 + r.height() * K * 0.35, r.top()),
                pos2(r.left() + 1.5, r.bottom()),
                r.left_bottom(),
            ]));
        }
    }

    fn counter(&self, ui: &mut egui::Ui, frame: usize, total: usize) -> bool {
        let (rect, _) = ui.allocate_exact_size(vec2(84.0, ui.spacing().interact_size.y + 3.0), egui::Sense::hover());
        let p = ui.painter();
        let mid = rect.center() + vec2(6.0, 0.0);
        p.text(mid, Align2::RIGHT_CENTER, frame, display_font(27.0), C.accent);
        p.text(mid + vec2(5.0, 3.0), Align2::LEFT_CENTER, format!("/{total}"), FontId::new(17.0, display_font(1.0).family), C.weak);
        true
    }
}
