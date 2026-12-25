//! The animation document: a stack of layers, each with keyframed drawings.
//!
//! Animation is frame-by-frame: a keyframe holds a drawing, and that drawing
//! stays on screen ("is exposed") until the layer's next keyframe.

use std::collections::BTreeMap;

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::geometry::{self, Bounds};
use crate::shape::{Geometry, Rgba, Shape};

/// File format version written by [`Document::to_json`].
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
}

impl Drawing {
    /// Index of the topmost shape hit at `p`.
    pub fn hit(&self, p: Vec2, tolerance: f32) -> Option<usize> {
        self.shapes.iter().rposition(|s| s.hit(p, tolerance))
    }

    /// Index of the topmost closed shape whose outline encloses `p`.
    pub fn enclosing(&self, p: Vec2) -> Option<usize> {
        self.shapes.iter().rposition(|s| s.encloses(p))
    }

    pub fn bounds_of(&self, indices: &[usize]) -> Bounds {
        indices
            .iter()
            .filter_map(|&i| self.shapes.get(i))
            .fold(Bounds::EMPTY, |b, s| b.union(s.bounds()))
    }

    /// Erase everything within `radius` of `center`. Open strokes are cut;
    /// closed shapes that are touched are removed whole. Returns whether
    /// anything changed.
    pub fn erase(&mut self, center: Vec2, radius: f32) -> bool {
        let mut changed = false;
        let mut result = Vec::with_capacity(self.shapes.len());

        for mut shape in self.shapes.drain(..) {
            if !shape.bounds().expand(radius).contains(center) {
                result.push(shape);
                continue;
            }

            let is_open_path = matches!(shape.geometry, Geometry::Path { closed: false, .. });
            if !is_open_path {
                if shape.hit(center, radius) {
                    changed = true;
                } else {
                    result.push(shape);
                }
                continue;
            }

            shape.bake_path();
            let Geometry::Path { points, .. } = &shape.geometry else {
                unreachable!()
            };
            let reach = radius + shape.stroke_width() * 0.5;
            let dense = densify(points, (radius * 0.5).max(0.5));
            if !dense.iter().any(|p| p.distance(center) <= reach) {
                result.push(shape);
                continue;
            }

            changed = true;
            let mut piece: Vec<Vec2> = Vec::new();
            let mut pieces = Vec::new();
            for p in dense {
                if p.distance(center) <= reach {
                    if piece.len() >= 2 {
                        pieces.push(std::mem::take(&mut piece));
                    }
                    piece.clear();
                } else {
                    piece.push(p);
                }
            }
            if piece.len() >= 2 {
                pieces.push(piece);
            }
            for points in pieces {
                let mut part = shape.clone();
                part.geometry = Geometry::Path {
                    points,
                    closed: false,
                };
                result.push(part);
            }
        }

        self.shapes = result;
        changed
    }
}

/// Insert points so no segment is longer than `spacing`.
fn densify(points: &[Vec2], spacing: f32) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(points.len());
    for (i, &p) in points.iter().enumerate() {
        if i > 0 {
            let prev = points[i - 1];
            let steps = (prev.distance(p) / spacing).ceil() as usize;
            for s in 1..steps {
                out.push(prev.lerp(p, s as f32 / steps as f32));
            }
        }
        out.push(p);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    /// Keyframes by frame index.
    pub keys: BTreeMap<usize, Drawing>,
}

impl Layer {
    pub fn new(id: u64, name: impl Into<String>) -> Layer {
        Layer {
            id,
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 1.0,
            keys: BTreeMap::new(),
        }
    }

    /// The keyframe exposed at `frame`: the last key at or before it.
    pub fn key_at(&self, frame: usize) -> Option<usize> {
        self.keys.range(..=frame).next_back().map(|(k, _)| *k)
    }

    pub fn is_key(&self, frame: usize) -> bool {
        self.keys.contains_key(&frame)
    }

    pub fn drawing_at(&self, frame: usize) -> Option<&Drawing> {
        self.key_at(frame).and_then(|k| self.keys.get(&k))
    }

    /// The drawing to edit at `frame`: the exposed key, or a new key at
    /// `frame` if nothing is exposed yet.
    pub fn drawing_for_edit(&mut self, frame: usize) -> &mut Drawing {
        let key = self.key_at(frame).unwrap_or(frame);
        self.keys.entry(key).or_default()
    }

    /// The previous and next keyframes around `frame` (for onion skinning
    /// and keyframe navigation).
    pub fn prev_key(&self, frame: usize) -> Option<usize> {
        let current = self.key_at(frame)?;
        self.keys.range(..current).next_back().map(|(k, _)| *k)
    }

    pub fn next_key(&self, frame: usize) -> Option<usize> {
        self.keys.range(frame + 1..).next().map(|(k, _)| *k)
    }

    /// Last frame the key at `key` stays exposed for, clamped to `frame_count`.
    pub fn exposure_end(&self, key: usize, frame_count: usize) -> usize {
        self.keys
            .range(key + 1..)
            .next()
            .map_or(frame_count, |(k, _)| *k)
            .min(frame_count)
            .saturating_sub(1)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub format_version: u32,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frame_count: usize,
    pub background: Rgba,
    /// Bottom-to-top drawing order.
    pub layers: Vec<Layer>,
    next_layer_id: u64,
}

impl Default for Document {
    fn default() -> Self {
        Document::new(1920, 1080, 24)
    }
}

impl Document {
    pub fn new(width: u32, height: u32, fps: u32) -> Document {
        let mut doc = Document {
            format_version: FORMAT_VERSION,
            width,
            height,
            fps,
            frame_count: 24,
            background: Rgba::WHITE,
            layers: Vec::new(),
            next_layer_id: 1,
        };
        doc.add_layer("Layer 1");
        doc
    }

    /// The paper rectangle in document coordinates (origin at the centre,
    /// y pointing up).
    pub fn paper(&self) -> Bounds {
        let half = Vec2::new(self.width as f32, self.height as f32) * 0.5;
        Bounds {
            min: -half,
            max: half,
        }
    }

    pub fn duration_secs(&self) -> f32 {
        self.frame_count as f32 / self.fps.max(1) as f32
    }

    /// Adds a layer on top and returns its index.
    pub fn add_layer(&mut self, name: impl Into<String>) -> usize {
        let id = self.next_layer_id;
        self.next_layer_id += 1;
        self.layers.push(Layer::new(id, name));
        self.layers.len() - 1
    }

    /// A layer name not used yet ("Layer N").
    pub fn fresh_layer_name(&self) -> String {
        (1..)
            .map(|n| format!("Layer {n}"))
            .find(|name| self.layers.iter().all(|l| &l.name != name))
            .unwrap()
    }

    pub fn duplicate_layer(&mut self, index: usize) -> Option<usize> {
        let mut copy = self.layers.get(index)?.clone();
        copy.id = self.next_layer_id;
        self.next_layer_id += 1;
        copy.name = format!("{} copy", copy.name);
        self.layers.insert(index + 1, copy);
        Some(index + 1)
    }

    /// Removes a layer, keeping at least one.
    pub fn remove_layer(&mut self, index: usize) -> bool {
        if self.layers.len() <= 1 || index >= self.layers.len() {
            return false;
        }
        self.layers.remove(index);
        true
    }

    /// Moves a layer up (+1, towards the top) or down (-1).
    pub fn move_layer(&mut self, index: usize, up: bool) -> Option<usize> {
        let target = if up {
            index.checked_add(1).filter(|t| *t < self.layers.len())?
        } else {
            index.checked_sub(1)?
        };
        self.layers.swap(index, target);
        Some(target)
    }

    /// Inserts `count` empty frames before `at`, shifting later keys.
    pub fn insert_frames(&mut self, at: usize, count: usize) {
        for layer in &mut self.layers {
            let moved: Vec<_> = layer.keys.split_off(&at).into_iter().collect();
            for (k, d) in moved {
                layer.keys.insert(k + count, d);
            }
        }
        self.frame_count += count;
    }

    /// Removes frame `at` from every layer, shifting later keys back. A key
    /// on the removed frame is dropped. Keeps at least one frame.
    pub fn delete_frame(&mut self, at: usize) -> bool {
        if self.frame_count <= 1 || at >= self.frame_count {
            return false;
        }
        for layer in &mut self.layers {
            let mut later = layer.keys.split_off(&at);
            later.remove(&at);
            for (k, d) in later {
                layer.keys.entry(k - 1).or_insert(d);
            }
        }
        self.frame_count -= 1;
        true
    }

    /// Sets the frame count; keys past the end are kept but not exported.
    pub fn set_frame_count(&mut self, count: usize) {
        self.frame_count = count.max(1);
    }

    /// Visible layers' drawings exposed at `frame`, bottom to top, with the
    /// layer opacity.
    pub fn visible_drawings(&self, frame: usize) -> impl Iterator<Item = (&Drawing, f32)> {
        self.layers
            .iter()
            .filter(|l| l.visible)
            .filter_map(move |l| l.drawing_at(frame).map(|d| (d, l.opacity)))
    }

    /// Colour under `p` at `frame`: the topmost filled/stroked shape hit, or
    /// the background.
    pub fn pick_color(&self, frame: usize, p: Vec2) -> Rgba {
        for layer in self.layers.iter().rev().filter(|l| l.visible) {
            if let Some(drawing) = layer.drawing_at(frame) {
                for shape in drawing.shapes.iter().rev() {
                    let outline = shape.outline();
                    let reach = shape.stroke_width() * 0.5;
                    if let Some(stroke) = shape.stroke
                        && geometry::distance_to_polyline(p, &outline, shape.is_closed()) <= reach
                    {
                        return stroke.color;
                    }
                    if let Some(fill) = shape.fill
                        && shape.encloses(p)
                    {
                        return fill;
                    }
                }
            }
        }
        self.background
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("document serialises")
    }

    pub fn from_json(json: &str) -> Result<Document, String> {
        let doc: Document = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if doc.format_version > FORMAT_VERSION {
            return Err(format!(
                "this project was saved by a newer Framebolt (format {}, supported {})",
                doc.format_version, FORMAT_VERSION
            ));
        }
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::StrokeStyle;
    use glam::vec2;

    fn line(a: Vec2, b: Vec2) -> Shape {
        Shape::path(
            vec![a, b],
            false,
            StrokeStyle {
                color: Rgba::BLACK,
                width: 2.0,
            },
        )
    }

    #[test]
    fn keys_are_held_until_next_key() {
        let mut doc = Document::default();
        let layer = &mut doc.layers[0];
        layer.keys.insert(0, Drawing::default());
        layer.keys.insert(5, Drawing::default());
        assert_eq!(layer.key_at(3), Some(0));
        assert_eq!(layer.key_at(5), Some(5));
        assert_eq!(layer.key_at(20), Some(5));
        assert_eq!(layer.exposure_end(0, 24), 4);
        assert_eq!(layer.exposure_end(5, 24), 23);
        assert_eq!(layer.next_key(0), Some(5));
        assert_eq!(layer.prev_key(7), Some(0));
    }

    #[test]
    fn drawing_before_first_key_creates_one() {
        let mut doc = Document::default();
        doc.layers[0].keys.insert(4, Drawing::default());
        doc.layers[0].drawing_for_edit(2);
        assert!(doc.layers[0].is_key(2));
        doc.layers[0].drawing_for_edit(6);
        assert!(!doc.layers[0].is_key(6), "frame 6 edits the key at 4");
    }

    #[test]
    fn insert_and_delete_frames_shift_keys() {
        let mut doc = Document::default();
        doc.layers[0].keys.insert(0, Drawing::default());
        doc.layers[0].keys.insert(3, Drawing::default());
        doc.insert_frames(2, 2);
        assert!(doc.layers[0].is_key(5));
        assert_eq!(doc.frame_count, 26);
        assert!(doc.delete_frame(1));
        assert!(doc.layers[0].is_key(4));
        assert!(doc.layers[0].is_key(0));
        assert_eq!(doc.frame_count, 25);
    }

    #[test]
    fn eraser_splits_strokes() {
        let mut drawing = Drawing {
            shapes: vec![line(vec2(0.0, 0.0), vec2(100.0, 0.0))],
        };
        assert!(drawing.erase(vec2(50.0, 0.0), 5.0));
        assert_eq!(drawing.shapes.len(), 2);
        assert!(!drawing.erase(vec2(50.0, 50.0), 5.0));
    }

    #[test]
    fn json_round_trip() {
        let mut doc = Document::default();
        doc.layers[0]
            .drawing_for_edit(0)
            .shapes
            .push(line(vec2(0.0, 0.0), vec2(1.0, 1.0)));
        let back = Document::from_json(&doc.to_json()).unwrap();
        assert_eq!(doc, back);
    }

    #[test]
    fn layer_ops() {
        let mut doc = Document::default();
        doc.add_layer("B");
        assert_eq!(doc.move_layer(0, true), Some(1));
        assert_eq!(doc.layers[1].name, "Layer 1");
        assert_eq!(doc.move_layer(1, true), None);
        assert_eq!(doc.fresh_layer_name(), "Layer 2");
        assert!(doc.remove_layer(0));
        assert!(!doc.remove_layer(0));
    }
}
