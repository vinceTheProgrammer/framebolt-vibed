//! Vector shapes. Every shape stores its geometry in local coordinates plus an
//! affine transform, so move/rotate/scale never lose precision or turn a
//! rectangle into a polygon.

use glam::{Affine2, Vec2};
use serde::{Deserialize, Serialize};

use crate::geometry::{self, Bounds};

/// Straight (non-premultiplied) 8-bit RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const BLACK: Rgba = Rgba([20, 20, 24, 255]);
    pub const WHITE: Rgba = Rgba([255, 255, 255, 255]);
    pub const TRANSPARENT: Rgba = Rgba([0, 0, 0, 0]);

    pub fn r(self) -> u8 {
        self.0[0]
    }
    pub fn g(self) -> u8 {
        self.0[1]
    }
    pub fn b(self) -> u8 {
        self.0[2]
    }
    pub fn a(self) -> u8 {
        self.0[3]
    }

    /// The same colour with its alpha multiplied by `factor` (0..=1).
    pub fn faded(self, factor: f32) -> Rgba {
        let [r, g, b, a] = self.0;
        Rgba([r, g, b, (a as f32 * factor.clamp(0.0, 1.0)).round() as u8])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    pub color: Rgba,
    /// Width in document units (pixels of the exported video).
    pub width: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Geometry {
    /// A freehand or polygonal path. Closed paths can be filled.
    Path { points: Vec<Vec2>, closed: bool },
    /// A rectangle centred on the local origin.
    Rect { half_size: Vec2 },
    /// An ellipse centred on the local origin.
    Ellipse { radii: Vec2 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub geometry: Geometry,
    pub transform: Affine2,
    pub stroke: Option<StrokeStyle>,
    pub fill: Option<Rgba>,
}

/// Segments used to flatten a full ellipse.
const ELLIPSE_SEGMENTS: usize = 72;

impl Shape {
    pub fn path(points: Vec<Vec2>, closed: bool, stroke: StrokeStyle) -> Shape {
        Shape {
            geometry: Geometry::Path { points, closed },
            transform: Affine2::IDENTITY,
            stroke: Some(stroke),
            fill: None,
        }
    }

    /// A rectangle spanning the two corners `a` and `b` (document space).
    pub fn rect(a: Vec2, b: Vec2, stroke: Option<StrokeStyle>, fill: Option<Rgba>) -> Shape {
        let center = (a + b) * 0.5;
        Shape {
            geometry: Geometry::Rect {
                half_size: ((b - a) * 0.5).abs(),
            },
            transform: Affine2::from_translation(center),
            stroke,
            fill,
        }
    }

    /// An ellipse inscribed in the box spanning `a` and `b` (document space).
    pub fn ellipse(a: Vec2, b: Vec2, stroke: Option<StrokeStyle>, fill: Option<Rgba>) -> Shape {
        let center = (a + b) * 0.5;
        Shape {
            geometry: Geometry::Ellipse {
                radii: ((b - a) * 0.5).abs(),
            },
            transform: Affine2::from_translation(center),
            stroke,
            fill,
        }
    }

    pub fn is_closed(&self) -> bool {
        match &self.geometry {
            Geometry::Path { closed, .. } => *closed,
            Geometry::Rect { .. } | Geometry::Ellipse { .. } => true,
        }
    }

    /// The outline in local coordinates.
    pub fn local_outline(&self) -> Vec<Vec2> {
        match &self.geometry {
            Geometry::Path { points, .. } => points.clone(),
            Geometry::Rect { half_size: h } => vec![
                Vec2::new(-h.x, -h.y),
                Vec2::new(h.x, -h.y),
                Vec2::new(h.x, h.y),
                Vec2::new(-h.x, h.y),
            ],
            Geometry::Ellipse { radii } => (0..ELLIPSE_SEGMENTS)
                .map(|i| {
                    let t = i as f32 / ELLIPSE_SEGMENTS as f32 * std::f32::consts::TAU;
                    Vec2::new(t.cos() * radii.x, t.sin() * radii.y)
                })
                .collect(),
        }
    }

    /// The outline in document coordinates.
    pub fn outline(&self) -> Vec<Vec2> {
        self.local_outline()
            .into_iter()
            .map(|p| self.transform.transform_point2(p))
            .collect()
    }

    /// Approximate uniform scale of the transform, used to scale stroke width.
    pub fn scale_factor(&self) -> f32 {
        self.transform.matrix2.determinant().abs().sqrt()
    }

    /// Stroke width in document units after the shape's transform.
    pub fn stroke_width(&self) -> f32 {
        self.stroke.map_or(0.0, |s| s.width * self.scale_factor())
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::from_points(self.outline()).expand(self.stroke_width() * 0.5)
    }

    /// Whether `p` (document space) touches the shape, with `tolerance` extra
    /// slack around the stroke.
    pub fn hit(&self, p: Vec2, tolerance: f32) -> bool {
        if !self.bounds().expand(tolerance).contains(p) {
            return false;
        }
        let outline = self.outline();
        if self.is_closed() && self.fill.is_some() && geometry::point_in_polygon(p, &outline) {
            return true;
        }
        let reach = self.stroke_width() * 0.5 + tolerance;
        geometry::distance_to_polyline(p, &outline, self.is_closed()) <= reach
    }

    /// Whether `p` is inside the closed outline (regardless of fill).
    pub fn encloses(&self, p: Vec2) -> bool {
        self.is_closed() && geometry::point_in_polygon(p, &self.outline())
    }

    /// Bake the transform into a path's points (no-op for other shapes).
    pub fn bake_path(&mut self) {
        if let Geometry::Path { points, .. } = &mut self.geometry {
            let scale = self.transform.matrix2.determinant().abs().sqrt();
            for p in points.iter_mut() {
                *p = self.transform.transform_point2(*p);
            }
            if let Some(stroke) = &mut self.stroke {
                stroke.width *= scale;
            }
            self.transform = Affine2::IDENTITY;
        }
    }

    /// Apply `t` (document space) on top of the current transform.
    pub fn apply_transform(&mut self, t: Affine2) {
        self.transform = t * self.transform;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    fn stroke() -> StrokeStyle {
        StrokeStyle {
            color: Rgba::BLACK,
            width: 4.0,
        }
    }

    #[test]
    fn rect_hit_testing() {
        let r = Shape::rect(vec2(0.0, 0.0), vec2(10.0, 10.0), Some(stroke()), None);
        assert!(r.hit(vec2(0.0, 5.0), 0.0), "on the edge");
        assert!(!r.hit(vec2(5.0, 5.0), 0.0), "unfilled interior is not a hit");
        let filled = Shape::rect(vec2(0.0, 0.0), vec2(10.0, 10.0), None, Some(Rgba::WHITE));
        assert!(filled.hit(vec2(5.0, 5.0), 0.0));
    }

    #[test]
    fn transformed_bounds() {
        let mut r = Shape::rect(vec2(-1.0, -1.0), vec2(1.0, 1.0), None, Some(Rgba::WHITE));
        r.apply_transform(Affine2::from_scale(Vec2::splat(3.0)));
        let b = r.bounds();
        assert!((b.max.x - 3.0).abs() < 1e-4);
    }
}
