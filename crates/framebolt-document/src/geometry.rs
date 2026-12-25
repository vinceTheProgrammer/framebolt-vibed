//! Small geometry helpers shared by hit testing, rendering and export.

use glam::Vec2;

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Vec2,
    pub max: Vec2,
}

impl Bounds {
    pub const EMPTY: Bounds = Bounds {
        min: Vec2::splat(f32::INFINITY),
        max: Vec2::splat(f32::NEG_INFINITY),
    };

    pub fn from_points(points: impl IntoIterator<Item = Vec2>) -> Bounds {
        points.into_iter().fold(Bounds::EMPTY, |b, p| b.include(p))
    }

    pub fn include(self, p: Vec2) -> Bounds {
        Bounds {
            min: self.min.min(p),
            max: self.max.max(p),
        }
    }

    pub fn union(self, other: Bounds) -> Bounds {
        Bounds {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    pub fn expand(self, amount: f32) -> Bounds {
        Bounds {
            min: self.min - Vec2::splat(amount),
            max: self.max + Vec2::splat(amount),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x || self.min.y > self.max.y
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

/// Distance from `p` to the segment `a`-`b`.
pub fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Distance from `p` to an open or closed polyline.
pub fn distance_to_polyline(p: Vec2, points: &[Vec2], closed: bool) -> f32 {
    match points.len() {
        0 => f32::INFINITY,
        1 => p.distance(points[0]),
        _ => {
            let mut best = f32::INFINITY;
            for w in points.windows(2) {
                best = best.min(distance_to_segment(p, w[0], w[1]));
            }
            if closed {
                best = best.min(distance_to_segment(p, points[points.len() - 1], points[0]));
            }
            best
        }
    }
}

/// Even-odd point-in-polygon test.
pub fn point_in_polygon(p: Vec2, polygon: &[Vec2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let (a, b) = (polygon[i], polygon[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Signed area (positive = counter-clockwise in a y-up coordinate system).
pub fn signed_area(polygon: &[Vec2]) -> f32 {
    let mut area = 0.0;
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[(i + 1) % polygon.len()];
        area += a.perp_dot(b);
    }
    area * 0.5
}

/// Ramer–Douglas–Peucker polyline simplification.
pub fn simplify(points: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0usize, points.len() - 1)];
    while let Some((start, end)) = stack.pop() {
        let mut max_dist = 0.0;
        let mut index = start;
        for i in start + 1..end {
            let d = distance_to_segment(points[i], points[start], points[end]);
            if d > max_dist {
                max_dist = d;
                index = i;
            }
        }
        if max_dist > tolerance {
            keep[index] = true;
            stack.push((start, index));
            stack.push((index, end));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

/// Ear-clipping triangulation of a simple polygon (concave allowed). Returns
/// index triples into `polygon`. Self-intersecting input degrades gracefully:
/// whatever cannot be clipped is fanned so that something is still drawn.
pub fn triangulate(polygon: &[Vec2]) -> Vec<[u32; 3]> {
    let n = polygon.len();
    if n < 3 {
        return Vec::new();
    }
    let ccw = signed_area(polygon) >= 0.0;
    let mut indices: Vec<u32> = if ccw {
        (0..n as u32).collect()
    } else {
        (0..n as u32).rev().collect()
    };
    let mut triangles = Vec::with_capacity(n - 2);

    let is_convex = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - b) > 0.0;
    let in_triangle = |p: Vec2, a: Vec2, b: Vec2, c: Vec2| {
        let d1 = (b - a).perp_dot(p - a);
        let d2 = (c - b).perp_dot(p - b);
        let d3 = (a - c).perp_dot(p - c);
        d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
    };

    let mut guard = 0;
    while indices.len() > 3 && guard < n * n {
        guard += 1;
        let m = indices.len();
        let mut clipped = false;
        for i in 0..m {
            let ia = indices[(i + m - 1) % m];
            let ib = indices[i];
            let ic = indices[(i + 1) % m];
            let (a, b, c) = (
                polygon[ia as usize],
                polygon[ib as usize],
                polygon[ic as usize],
            );
            if !is_convex(a, b, c) {
                continue;
            }
            let blocked = indices.iter().any(|&j| {
                j != ia && j != ib && j != ic && in_triangle(polygon[j as usize], a, b, c)
            });
            if blocked {
                continue;
            }
            triangles.push([ia, ib, ic]);
            indices.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    // Fan whatever is left (3 vertices normally, more for degenerate input).
    for i in 1..indices.len().saturating_sub(1) {
        triangles.push([indices[0], indices[i], indices[i + 1]]);
    }
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    #[test]
    fn triangulates_concave_polygon() {
        // An "L" shape: 6 vertices -> 4 triangles.
        let l = [
            vec2(0.0, 0.0),
            vec2(2.0, 0.0),
            vec2(2.0, 1.0),
            vec2(1.0, 1.0),
            vec2(1.0, 2.0),
            vec2(0.0, 2.0),
        ];
        let tris = triangulate(&l);
        assert_eq!(tris.len(), 4);
        let area: f32 = tris
            .iter()
            .map(|t| {
                signed_area(&[l[t[0] as usize], l[t[1] as usize], l[t[2] as usize]]).abs()
            })
            .sum();
        assert!((area - 3.0).abs() < 1e-4);
    }

    #[test]
    fn clockwise_input_is_handled() {
        let square = [
            vec2(0.0, 0.0),
            vec2(0.0, 1.0),
            vec2(1.0, 1.0),
            vec2(1.0, 0.0),
        ];
        assert_eq!(triangulate(&square).len(), 2);
    }

    #[test]
    fn point_in_polygon_works() {
        let square = [
            vec2(0.0, 0.0),
            vec2(1.0, 0.0),
            vec2(1.0, 1.0),
            vec2(0.0, 1.0),
        ];
        assert!(point_in_polygon(vec2(0.5, 0.5), &square));
        assert!(!point_in_polygon(vec2(1.5, 0.5), &square));
    }

    #[test]
    fn simplify_drops_collinear_points() {
        let line: Vec<Vec2> = (0..10).map(|i| vec2(i as f32, 0.0)).collect();
        assert_eq!(simplify(&line, 0.1).len(), 2);
    }
}
