//! Geometry helpers shared by the skins: polygons, gradients, glows, textures.

use egui::{
    Color32, ColorImage, Context, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle,
    TextureOptions, Vec2, epaint::RectShape, pos2, vec2,
};

/// Horizontal run per unit of height of the diagonal that splits the logo.
pub const LOGO_SLOPE: f32 = 0.385;

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn black(alpha: u8) -> Color32 {
    Color32::from_black_alpha(alpha)
}

pub fn white(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

/// Cheap deterministic noise in 0..1.
pub fn rnd(seed: u64, i: u64) -> f32 {
    let mut z = seed.wrapping_add((i + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) & 0xFFFF) as f32 / 65535.0
}

pub fn seed_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

pub fn poly(points: Vec<Pos2>, fill: Color32, stroke: Stroke) -> Shape {
    Shape::convex_polygon(points, fill, stroke)
}

pub fn fill(points: Vec<Pos2>, color: Color32) -> Shape {
    poly(points, color, Stroke::NONE)
}

pub fn outline(points: Vec<Pos2>, width: f32, color: Color32) -> Shape {
    Shape::closed_line(points, Stroke::new(width, color))
}

pub fn shift(points: &[Pos2], by: Vec2) -> Vec<Pos2> {
    points.iter().map(|p| *p + by).collect()
}

/// An anti-aliased convex polygon coloured per point.
pub fn shaded(points: &[Pos2], color: impl Fn(Pos2) -> Color32) -> Shape {
    let n = points.len();
    let mut mesh = Mesh::default();
    if n < 3 {
        return Shape::Noop;
    }
    let center = (points.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / n as f32).to_pos2();
    let outward = |a: Pos2, b: Pos2| {
        let normal = (b - a).rot90().normalized();
        if normal.dot(a - center) < 0.0 { -normal } else { normal }
    };
    mesh.colored_vertex(center, color(center));
    for i in 0..n {
        let (prev, p, next) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let (a, b) = (outward(prev, p), outward(p, next));
        let miter = (a + b) / (1.0 + a.dot(b)).max(0.35);
        let c = color(p);
        mesh.colored_vertex(p - miter * 0.3, c);
        mesh.colored_vertex(p + miter * 0.3, Color32::TRANSPARENT);
    }
    for i in 0..n as u32 {
        let j = (i + 1) % n as u32;
        let (a, b) = (1 + 2 * i, 1 + 2 * j);
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
    Shape::mesh(mesh)
}

/// A vertical gradient over a convex polygon.
pub fn vgrad(points: &[Pos2], top: Color32, bottom: Color32) -> Shape {
    let r = Rect::from_points(points);
    shaded(points, |p| mix(top, bottom, (p.y - r.top()) / r.height().max(1.0)))
}

/// A horizontal gradient over a plain rectangle.
pub fn hgrad(rect: Rect, left: Color32, right: Color32) -> Shape {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    Shape::mesh(mesh)
}

pub fn round_points(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let mut out = Vec::with_capacity(28);
    let centers = [
        (rect.right() - r, rect.top() + r, -0.25),
        (rect.right() - r, rect.bottom() - r, 0.0),
        (rect.left() + r, rect.bottom() - r, 0.25),
        (rect.left() + r, rect.top() + r, 0.5),
    ];
    for (cx, cy, start) in centers {
        for i in 0..=6 {
            let a = (start + 0.25 * i as f32 / 6.0) * std::f32::consts::TAU;
            out.push(pos2(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    out
}

/// A soft blob of light or shadow around a rounded rectangle.
pub fn glow(rect: Rect, radius: f32, color: Color32, blur: f32) -> Shape {
    let r = radius.min(rect.height() * 0.5).min(127.0) as u8;
    RectShape::filled(rect, CornerRadius::same(r), color).with_blur_width(blur).into()
}

/// `poly` (convex) moved outward by `d` along each corner's mitre.
pub fn offset_polygon(poly: &[Pos2], d: f32) -> Vec<Pos2> {
    let n = poly.len();
    let c = poly.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / n as f32;
    let outward = |a: Pos2, b: Pos2| {
        let e = (b - a).normalized();
        let n = vec2(e.y, -e.x);
        if n.dot(a.lerp(b, 0.5) - c.to_pos2()) < 0.0 { -n } else { n }
    };
    (0..n)
        .map(|i| {
            let (prev, v, next) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            let (n1, n2) = (outward(prev, v), outward(v, next));
            v + (n1 + n2) / (1.0 + n1.dot(n2)).max(0.2) * d
        })
        .collect()
}

/// A soft shadow (or glow) shaped like the convex polygon `poly` grown by
/// `grow`, fading out over `blur`. Unlike [`glow`] it follows a rotated shape
/// instead of filling its bounding box.
pub fn soft_shadow(poly: &[Pos2], grow: f32, color: Color32, blur: f32) -> Shape {
    let n = poly.len() as u32;
    // Don't shrink a small shape inside out.
    let c = poly.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / n as f32;
    let reach = poly.iter().map(|p| (p.to_vec2() - c).length()).fold(f32::MAX, f32::min);
    let inner = (grow - blur * 0.5).max(-reach * 0.5);
    let steps = 6u32;
    let mut mesh = Mesh::default();
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let ring = offset_polygon(poly, inner + (grow + blur * 0.5 - inner) * t);
        let s = 1.0 - t;
        let a = s * s * (3.0 - 2.0 * s);
        for p in ring {
            mesh.colored_vertex(p, color.gamma_multiply(a));
        }
    }
    for i in 1..n - 1 {
        mesh.add_triangle(0, i, i + 1);
    }
    for k in 0..steps {
        let (a, b) = (k * n, (k + 1) * n);
        for i in 0..n {
            let j = (i + 1) % n;
            mesh.add_triangle(a + i, b + i, b + j);
            mesh.add_triangle(a + i, b + j, a + j);
        }
    }
    Shape::mesh(mesh)
}

/// A radial falloff, brightest in the middle.
pub fn pool(center: Pos2, radius: Vec2, color: Color32) -> Shape {
    let mut mesh = Mesh::default();
    let (rings, spokes) = (20u32, 48u32);
    mesh.colored_vertex(center, color);
    for ring in 1..=rings {
        let t = ring as f32 / rings as f32;
        let c = color.gamma_multiply((1.0 - t) * (1.0 - t));
        for s in 0..spokes {
            let a = s as f32 / spokes as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + vec2(a.cos() * radius.x, a.sin() * radius.y) * t, c);
        }
    }
    for s in 0..spokes {
        let n = (s + 1) % spokes;
        mesh.add_triangle(0, 1 + s, 1 + n);
        for ring in 0..rings - 1 {
            let (a, b) = (1 + ring * spokes, 1 + (ring + 1) * spokes);
            mesh.add_triangle(a + s, b + s, b + n);
            mesh.add_triangle(a + s, b + n, a + n);
        }
    }
    Shape::mesh(mesh)
}

/// A parallelogram leaning like the logo. It overhangs `rect` by half its lean
/// on each side, so neighbours stay parallel and evenly spaced.
pub fn slanted(rect: Rect, slope: f32) -> Vec<Pos2> {
    let d = rect.height() * slope * 0.5;
    vec![
        pos2(rect.left() + d, rect.top()),
        pos2(rect.right() + d, rect.top()),
        pos2(rect.right() - d, rect.bottom()),
        pos2(rect.left() - d, rect.bottom()),
    ]
}

/// The logo's flat-topped hexagon.
pub fn hexagon(center: Pos2, radius: f32) -> Vec<Pos2> {
    (0..6)
        .map(|i| {
            let a = i as f32 / 6.0 * std::f32::consts::TAU;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// A hexagon stretched to fill `rect`, keeping its 60 degree points.
pub fn hex_bar(rect: Rect) -> Vec<Pos2> {
    let d = (rect.height() * 0.2887).min(rect.width() * 0.5);
    vec![
        pos2(rect.left() + d, rect.top()),
        pos2(rect.right() - d, rect.top()),
        rect.right_center(),
        pos2(rect.right() - d, rect.bottom()),
        pos2(rect.left() + d, rect.bottom()),
        rect.left_center(),
    ]
}

/// A rectangle with 60 degree corner cuts: top-left, top-right, bottom-right, bottom-left.
pub fn chamfered(r: Rect, c: [f32; 4]) -> Vec<Pos2> {
    let k = 0.577;
    let mut out = Vec::with_capacity(8);
    let mut push = |a: Pos2, b: Pos2| {
        out.push(a);
        if a.distance(b) > 0.1 {
            out.push(b);
        }
    };
    push(pos2(r.left(), r.top() + c[0]), pos2(r.left() + c[0] * k, r.top()));
    push(pos2(r.right() - c[1] * k, r.top()), pos2(r.right(), r.top() + c[1]));
    push(pos2(r.right(), r.bottom() - c[2]), pos2(r.right() - c[2] * k, r.bottom()));
    push(pos2(r.left() + c[3] * k, r.bottom()), pos2(r.left(), r.bottom() - c[3]));
    out
}

/// A rectangle cut out with scissors: corners land a little off and each long
/// side is two cuts instead of one. Always convex.
pub fn cut(rect: Rect, seed: u64, wobble: f32) -> Vec<Pos2> {
    let w = |i: u64| rnd(seed, i) * wobble;
    let mid = |i: u64| 0.3 + 0.4 * rnd(seed, i);
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    vec![
        pos2(l + w(0), t + w(1)),
        pos2(l + rect.width() * mid(2), t - wobble * 0.25),
        pos2(r - w(3), t + w(4)),
        pos2(r + wobble * 0.2, t + rect.height() * mid(5)),
        pos2(r - w(6), b - w(7)),
        pos2(l + rect.width() * mid(8), b + wobble * 0.25),
        pos2(l + w(9), b - w(10)),
        pos2(l - wobble * 0.2, t + rect.height() * mid(11)),
    ]
}

/// The lightning bolt from the logo, fitted to a square around `center`.
pub fn bolt(center: Pos2, size: f32, color: Color32) -> Shape {
    let points = [(667.0, 20.0), (558.0, 395.0), (764.0, 366.0), (286.0, 1003.0), (441.0, 561.0), (260.0, 592.0)]
        .map(|(x, y): (f32, f32)| center + vec2(x - 512.0, y - 512.0) / 1024.0 * size);
    let mut mesh = Mesh::default();
    for p in points {
        mesh.colored_vertex(p, color);
    }
    for [a, b, c] in [[0, 1, 5], [1, 4, 5], [1, 2, 4], [2, 3, 4]] {
        mesh.add_triangle(a, b, c);
    }
    Shape::Vec(vec![Shape::mesh(mesh), outline(points.to_vec(), 0.6, color)])
}

/// Overlay a repeating texture on a convex polygon.
pub fn textured(points: &[Pos2], texture: &TextureHandle, tile: Vec2, tint: Color32) -> Shape {
    textured_scrolled(points, texture, tile, tint, Vec2::ZERO)
}

thread_local! {
    static TEXTURE_ORIGIN: std::cell::Cell<Vec2> = const { std::cell::Cell::new(Vec2::ZERO) };
}

/// Pin textures painted from now on to `origin` rather than to the screen,
/// so they move with something that moves (a floating window). Set it back
/// to zero afterwards.
pub fn set_texture_origin(origin: Vec2) {
    TEXTURE_ORIGIN.set(origin);
}

/// Where textures are pinned (see [`set_texture_origin`]).
pub fn texture_origin() -> Vec2 {
    TEXTURE_ORIGIN.get()
}

/// [`textured`], with the texture moved up and left by `scroll`.
pub fn textured_scrolled(points: &[Pos2], texture: &TextureHandle, tile: Vec2, tint: Color32, scroll: Vec2) -> Shape {
    let scroll = scroll - TEXTURE_ORIGIN.get();
    let mut mesh = Mesh::with_texture(texture.id());
    for p in points {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *p,
            uv: pos2((p.x + scroll.x) / tile.x, (p.y + scroll.y) / tile.y),
            color: tint,
        });
    }
    for i in 1..points.len() as u32 - 1 {
        mesh.add_triangle(0, i, i + 1);
    }
    Shape::mesh(mesh)
}

/// Tile size of [`hex_grid`] in points.
pub const HEX_TILE: Vec2 = Vec2::new(66.0, 38.105);

#[derive(Clone)]
pub struct Textures {
    /// Fine white paper/paint grain.
    pub grain: TextureHandle,
    /// Lumpy grey relief, like crackle-finish paint.
    pub crinkle: TextureHandle,
    /// Hexagon mesh lines.
    pub hex_grid: TextureHandle,
}

pub fn textures(painter: &Painter) -> Textures {
    let ctx = painter.ctx();
    let id = egui::Id::new("framebolt_skin_textures");
    if let Some(t) = ctx.data(|d| d.get_temp::<Textures>(id)) {
        return t;
    }
    let t = Textures {
        grain: load(ctx, "grain", grain()),
        crinkle: load(ctx, "crinkle", crinkle()),
        hex_grid: load(ctx, "hex_grid", hex_grid()),
    };
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

fn load(ctx: &Context, name: &str, image: ColorImage) -> TextureHandle {
    ctx.load_texture(name, image, TextureOptions::LINEAR_REPEAT)
}

fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> Color32) -> ColorImage {
    let pixels = (0..w * h).map(|i| f(i % w, i / w)).collect();
    ColorImage::new([w, h], pixels)
}

fn grain() -> ColorImage {
    const N: usize = 256;
    // Speckle plus short fibres.
    let mut a = vec![0.0_f32; N * N];
    for (i, v) in a.iter_mut().enumerate() {
        *v = rnd(7, i as u64).powi(3) * 0.55;
    }
    for f in 0..260 {
        let (mut x, mut y) = (rnd(11, f * 3) * N as f32, rnd(11, f * 3 + 1) * N as f32);
        let mut dir = rnd(11, f * 3 + 2) * std::f32::consts::TAU;
        for s in 0..14 {
            let i = (y as usize % N) * N + x as usize % N;
            a[i] = (a[i] + 0.45).min(1.0);
            dir += (rnd(f + 99, s) - 0.5) * 0.7;
            x = (x + dir.cos()).rem_euclid(N as f32);
            y = (y + dir.sin()).rem_euclid(N as f32);
        }
    }
    image(N, N, |x, y| Color32::from_white_alpha((a[y * N + x] * 255.0) as u8))
}

fn crinkle() -> ColorImage {
    const N: usize = 256;
    let lattice = |x: i64, y: i64, cells: i64, seed: u64| {
        rnd(seed, (y.rem_euclid(cells) * cells + x.rem_euclid(cells)) as u64)
    };
    let noise = |x: f32, y: f32, cells: i64, seed: u64| {
        let (u, v) = (x / N as f32 * cells as f32, y / N as f32 * cells as f32);
        let (i, j) = (u.floor() as i64, v.floor() as i64);
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        let (fu, fv) = (s(u.fract()), s(v.fract()));
        let top = lattice(i, j, cells, seed) * (1.0 - fu) + lattice(i + 1, j, cells, seed) * fu;
        let bottom = lattice(i, j + 1, cells, seed) * (1.0 - fu) + lattice(i + 1, j + 1, cells, seed) * fu;
        top * (1.0 - fv) + bottom * fv
    };
    let height = |x: usize, y: usize| {
        let (x, y) = ((x % N) as f32, (y % N) as f32);
        // Ridged noise gives the wrinkled look.
        (2.0 * noise(x, y, 52, 3) - 1.0).abs() + 0.5 * (2.0 * noise(x, y, 96, 5) - 1.0).abs()
    };
    image(N, N, |x, y| {
        let slope = height(x + 1, y + 1) - height(x, y);
        let a = (slope.abs() * 420.0).min(255.0) as u8;
        if slope > 0.0 { white(a / 2) } else { black(a) }
    })
}

fn hex_grid() -> ColorImage {
    // One tile holds two hexagons of radius `r`.
    let r = HEX_TILE.x / 3.0;
    let scale = 4.0;
    let (w, h) = ((HEX_TILE.x * scale) as usize, (HEX_TILE.y * scale).round() as usize);
    let apothem = r * 0.866;
    let edge = |p: Vec2| {
        // Distance from the hexagon's edge, positive inside.
        let q = p.abs();
        apothem - q.y.max(q.x * 0.866 + q.y * 0.5)
    };
    image(w, h, |x, y| {
        let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / vec2(w as f32, h as f32) * HEX_TILE;
        let mut inside = f32::MIN;
        for cx in -1..=3 {
            for cy in -1..=2 {
                let offset = if cx % 2 == 0 { 0.0 } else { apothem };
                inside = inside.max(edge(p - vec2(cx as f32 * 1.5 * r, cy as f32 * 2.0 * apothem + offset)));
            }
        }
        let a = 1.0 - (inside.abs() / 0.75).min(1.0);
        Color32::from_white_alpha((a * 255.0) as u8)
    })
}
