//! Framebolt's document model and editor state, independent of any UI.

pub mod document;
pub mod geometry;
pub mod shape;

use std::path::{Path, PathBuf};

pub use document::{Document, Drawing, Layer};
pub use geometry::Bounds;
pub use glam;
pub use shape::{Geometry, Rgba, Shape, StrokeStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Brush,
    Eraser,
    Fill,
    Eyedropper,
    Move,
    Rotate,
    Scale,
    Rectangle,
    Ellipse,
    Lasso,
}

impl Tool {
    pub const ALL: [Tool; 10] = [
        Tool::Brush,
        Tool::Eraser,
        Tool::Fill,
        Tool::Eyedropper,
        Tool::Lasso,
        Tool::Move,
        Tool::Rotate,
        Tool::Scale,
        Tool::Rectangle,
        Tool::Ellipse,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Brush => "Brush",
            Tool::Eraser => "Eraser",
            Tool::Fill => "Fill",
            Tool::Eyedropper => "Eyedropper",
            Tool::Move => "Move",
            Tool::Rotate => "Rotate",
            Tool::Scale => "Scale",
            Tool::Rectangle => "Rectangle",
            Tool::Ellipse => "Ellipse",
            Tool::Lasso => "Lasso select",
        }
    }

    /// Single-key desktop shortcut.
    pub fn shortcut(self) -> char {
        match self {
            Tool::Brush => 'B',
            Tool::Eraser => 'E',
            Tool::Fill => 'G',
            Tool::Eyedropper => 'I',
            Tool::Move => 'V',
            Tool::Rotate => 'R',
            Tool::Scale => 'S',
            Tool::Rectangle => 'U',
            Tool::Ellipse => 'O',
            Tool::Lasso => 'L',
        }
    }

    /// Tools that act on the current selection.
    pub fn uses_selection(self) -> bool {
        matches!(self, Tool::Move | Tool::Rotate | Tool::Scale | Tool::Lasso)
    }
}

/// Snapshot-based undo history. Documents are small vector data, so whole
/// copies keep this simple and impossible to get out of sync.
#[derive(Default)]
pub struct History {
    undo: Vec<Document>,
    redo: Vec<Document>,
}

const HISTORY_LIMIT: usize = 200;

impl History {
    pub fn checkpoint(&mut self, doc: &Document) {
        if self.undo.last() == Some(doc) {
            return;
        }
        self.undo.push(doc.clone());
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, doc: &mut Document) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(doc, prev));
        true
    }

    pub fn redo(&mut self, doc: &mut Document) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(doc, next));
        true
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

/// Everything the editor UI shares between panels.
pub struct Editor {
    pub doc: Document,
    pub frame: usize,
    pub layer: usize,

    pub tool: Tool,
    pub stroke_color: Rgba,
    pub fill_color: Rgba,
    pub brush_width: f32,
    pub eraser_radius: f32,
    /// Whether rectangle/ellipse tools draw an outline and/or a fill.
    pub shape_stroke: bool,
    pub shape_fill: bool,

    pub onion_skin: bool,
    pub onion_frames: usize,

    pub playing: bool,
    pub looping: bool,
    /// Seconds of playback not yet turned into whole frames.
    pub playback_accumulator: f32,

    /// Shape indices selected in the current layer's exposed drawing.
    pub selection: Vec<usize>,
    selection_owner: Option<(u64, usize)>,

    pub history: History,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// One-line message for the status bar.
    pub status: String,
}

impl Default for Editor {
    fn default() -> Self {
        Editor::new(Document::default())
    }
}

impl Editor {
    pub fn new(doc: Document) -> Editor {
        Editor {
            doc,
            frame: 0,
            layer: 0,
            tool: Tool::Brush,
            stroke_color: Rgba::BLACK,
            fill_color: Rgba([255, 196, 64, 255]),
            brush_width: 6.0,
            eraser_radius: 16.0,
            shape_stroke: true,
            shape_fill: true,
            onion_skin: true,
            onion_frames: 2,
            playing: false,
            looping: true,
            playback_accumulator: 0.0,
            selection: Vec::new(),
            selection_owner: None,
            history: History::default(),
            path: None,
            dirty: false,
            status: String::from("Ready"),
        }
    }

    pub fn current_layer(&self) -> &Layer {
        &self.doc.layers[self.layer]
    }

    /// Whether the current layer can be edited.
    pub fn layer_editable(&self) -> bool {
        let layer = self.current_layer();
        layer.visible && !layer.locked
    }

    /// The drawing exposed on the current layer and frame, if any.
    pub fn drawing(&self) -> Option<&Drawing> {
        self.current_layer().drawing_at(self.frame)
    }

    /// The drawing to edit, creating a key when nothing is exposed. `None`
    /// when the layer is locked or hidden.
    pub fn drawing_mut(&mut self) -> Option<&mut Drawing> {
        if !self.layer_editable() {
            return None;
        }
        let frame = self.frame;
        Some(self.doc.layers[self.layer].drawing_for_edit(frame))
    }

    /// Record an undo point before a change.
    pub fn checkpoint(&mut self) {
        self.history.checkpoint(&self.doc);
        self.dirty = true;
    }

    pub fn undo(&mut self) {
        if self.history.undo(&mut self.doc) {
            self.after_document_swap();
            self.status = "Undo".into();
        }
    }

    pub fn redo(&mut self) {
        if self.history.redo(&mut self.doc) {
            self.after_document_swap();
            self.status = "Redo".into();
        }
    }

    fn after_document_swap(&mut self) {
        self.dirty = true;
        self.selection.clear();
        self.clamp();
    }

    /// Keep frame, layer and selection valid after any change.
    pub fn clamp(&mut self) {
        self.layer = self.layer.min(self.doc.layers.len() - 1);
        self.frame = self.frame.min(self.doc.frame_count - 1);
        let owner = {
            let layer = self.current_layer();
            layer.key_at(self.frame).map(|k| (layer.id, k))
        };
        if owner != self.selection_owner {
            self.selection.clear();
            self.selection_owner = owner;
        }
        let count = self.drawing().map_or(0, |d| d.shapes.len());
        self.selection.retain(|&i| i < count);
    }

    pub fn set_frame(&mut self, frame: usize) {
        self.frame = frame.min(self.doc.frame_count - 1);
        self.clamp();
    }

    pub fn set_layer(&mut self, layer: usize) {
        self.layer = layer.min(self.doc.layers.len() - 1);
        self.clamp();
    }

    pub fn step_frame(&mut self, forward: bool) {
        let count = self.doc.frame_count;
        let frame = if forward {
            (self.frame + 1) % count
        } else {
            (self.frame + count - 1) % count
        };
        self.set_frame(frame);
    }

    /// Advance playback by `dt` seconds. Returns whether the frame changed.
    pub fn tick_playback(&mut self, dt: f32) -> bool {
        if !self.playing {
            self.playback_accumulator = 0.0;
            return false;
        }
        let frame_time = 1.0 / self.doc.fps.max(1) as f32;
        self.playback_accumulator += dt.min(0.25);
        let mut changed = false;
        while self.playback_accumulator >= frame_time {
            self.playback_accumulator -= frame_time;
            if self.frame + 1 >= self.doc.frame_count {
                if self.looping {
                    self.frame = 0;
                } else {
                    self.playing = false;
                    break;
                }
            } else {
                self.frame += 1;
            }
            changed = true;
        }
        if changed {
            self.clamp();
        }
        changed
    }

    pub fn toggle_playback(&mut self) {
        self.playing = !self.playing;
        if self.playing && self.frame + 1 >= self.doc.frame_count && !self.looping {
            self.frame = 0;
        }
    }

    pub fn select_all(&mut self) {
        self.clamp();
        self.selection = (0..self.drawing().map_or(0, |d| d.shapes.len())).collect();
    }

    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() || !self.layer_editable() {
            return;
        }
        self.checkpoint();
        let mut selection = std::mem::take(&mut self.selection);
        selection.sort_unstable();
        if let Some(drawing) = self.drawing_mut() {
            for i in selection.into_iter().rev() {
                if i < drawing.shapes.len() {
                    drawing.shapes.remove(i);
                }
            }
        }
        self.status = "Deleted selection".into();
    }

    // ----- keyframes -------------------------------------------------------

    /// Turn the current frame into an empty keyframe.
    pub fn insert_blank_key(&mut self) {
        if !self.layer_editable() {
            return;
        }
        self.checkpoint();
        let frame = self.frame;
        self.doc.layers[self.layer]
            .keys
            .insert(frame, Drawing::default());
        self.clamp();
    }

    /// Turn the current frame into a keyframe holding a copy of what is
    /// currently exposed.
    pub fn duplicate_key(&mut self) {
        if !self.layer_editable() {
            return;
        }
        self.checkpoint();
        let frame = self.frame;
        let layer = &mut self.doc.layers[self.layer];
        let copy = layer.drawing_at(frame).cloned().unwrap_or_default();
        layer.keys.insert(frame, copy);
        self.clamp();
    }

    /// Remove the keyframe on the current frame, if there is one.
    pub fn clear_key(&mut self) {
        if !self.layer_editable() || !self.current_layer().is_key(self.frame) {
            return;
        }
        self.checkpoint();
        let frame = self.frame;
        self.doc.layers[self.layer].keys.remove(&frame);
        self.clamp();
    }

    pub fn insert_frame(&mut self) {
        self.checkpoint();
        self.doc.insert_frames(self.frame + 1, 1);
        self.clamp();
    }

    pub fn delete_frame(&mut self) {
        self.checkpoint();
        self.doc.delete_frame(self.frame);
        self.clamp();
    }

    // ----- layers ----------------------------------------------------------

    pub fn add_layer(&mut self) {
        self.checkpoint();
        let name = self.doc.fresh_layer_name();
        let index = self.doc.add_layer(name);
        // New layers go just above the current one.
        let target = self.layer + 1;
        let layer = self.doc.layers.remove(index);
        self.doc.layers.insert(target, layer);
        self.set_layer(target);
    }

    pub fn duplicate_layer(&mut self) {
        self.checkpoint();
        if let Some(i) = self.doc.duplicate_layer(self.layer) {
            self.set_layer(i);
        }
    }

    pub fn remove_layer(&mut self, index: usize) {
        if self.doc.layers.len() <= 1 {
            return;
        }
        self.checkpoint();
        self.doc.remove_layer(index);
        if self.layer > index || self.layer >= self.doc.layers.len() {
            self.layer = self.layer.saturating_sub(1);
        }
        self.clamp();
    }

    pub fn move_layer(&mut self, up: bool) {
        self.checkpoint();
        if let Some(i) = self.doc.move_layer(self.layer, up) {
            self.set_layer(i);
        }
    }

    // ----- files -----------------------------------------------------------

    pub fn new_document(&mut self, doc: Document) {
        *self = Editor {
            tool: self.tool,
            stroke_color: self.stroke_color,
            fill_color: self.fill_color,
            brush_width: self.brush_width,
            eraser_radius: self.eraser_radius,
            shape_stroke: self.shape_stroke,
            shape_fill: self.shape_fill,
            onion_skin: self.onion_skin,
            ..Editor::new(doc)
        };
        self.status = "New project".into();
    }

    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        std::fs::write(path, self.doc.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        self.status = format!("Saved {}", path.display());
        Ok(())
    }

    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let json =
            std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc = Document::from_json(&json).map_err(|e| format!("{}: {e}", path.display()))?;
        self.new_document(doc);
        self.path = Some(path.to_path_buf());
        self.status = format!("Opened {}", path.display());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_round_trip() {
        let mut ed = Editor::default();
        ed.add_layer();
        assert_eq!(ed.doc.layers.len(), 2);
        ed.undo();
        assert_eq!(ed.doc.layers.len(), 1);
        ed.redo();
        assert_eq!(ed.doc.layers.len(), 2);
    }

    #[test]
    fn playback_loops() {
        let mut ed = Editor::default();
        ed.doc.fps = 10;
        ed.doc.frame_count = 3;
        ed.playing = true;
        ed.tick_playback(0.1);
        assert_eq!(ed.frame, 1);
        ed.tick_playback(0.2);
        assert_eq!(ed.frame, 0, "wrapped around");
        ed.looping = false;
        ed.tick_playback(0.25);
        ed.tick_playback(0.25);
        assert_eq!(ed.frame, 2);
        assert!(!ed.playing);
    }

    #[test]
    fn locked_layers_reject_edits() {
        let mut ed = Editor::default();
        ed.doc.layers[0].locked = true;
        assert!(ed.drawing_mut().is_none());
    }

    #[test]
    fn selection_clears_when_key_changes() {
        let mut ed = Editor::default();
        let stroke = StrokeStyle {
            color: Rgba::BLACK,
            width: 1.0,
        };
        ed.drawing_mut().unwrap().shapes.push(Shape::path(
            vec![glam::Vec2::ZERO, glam::Vec2::ONE],
            false,
            stroke,
        ));
        ed.select_all();
        assert_eq!(ed.selection, vec![0]);
        ed.set_frame(3);
        assert_eq!(ed.selection, vec![0], "same key still exposed");
        ed.insert_blank_key();
        assert!(ed.selection.is_empty());
    }
}
