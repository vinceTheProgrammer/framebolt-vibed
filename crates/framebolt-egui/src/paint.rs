//! Draws the document with egui's painter, so the canvas works with both the
//! wgpu and the OpenGL (glow) renderer.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape as EShape, Stroke, epaint::PathShape};
use framebolt_canvas::Camera2D;
use framebolt_document::{
    Document, Drawing, Editor, Geometry, Rgba, Shape, geometry, glam::Vec2,
};

/// Maps document coordinates to screen points for one canvas rect.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub camera: &'a Camera2D,
    pub rect: Rect,
}

impl View<'_> {
    pub fn viewport(&self) -> Vec2 {
        Vec2::new(self.rect.width(), self.rect.height())
    }

    pub fn to_screen(&self, p: Vec2) -> Pos2 {
        let s = self.camera.world_to_screen(p, self.viewport());
        self.rect.min + egui::vec2(s.x, s.y)
    }

    pub fn to_world(&self, p: Pos2) -> Vec2 {
        let local = p - self.rect.min;
        self.camera
            .screen_to_world(Vec2::new(local.x, local.y), self.viewport())
    }

    /// Screen points per document unit.
    pub fn scale(&self) -> f32 {
        self.camera.zoom
    }
}

pub fn color(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), c.a())
}

/// How a drawing is tinted (used for onion skins).
#[derive(Clone, Copy)]
pub enum Tint {
    None,
    /// Replace every colour with this one (alpha is multiplied).
    Solid(Color32),
}

impl Tint {
    fn apply(self, c: Color32, opacity: f32) -> Color32 {
        let c = match self {
            Tint::None => c,
            Tint::Solid(t) => {
                Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), c.a().min(t.a()))
            }
        };
        c.gamma_multiply(opacity)
    }
}

/// The paper behind the drawing, for when the GPU renderer did not draw it.
pub fn paint_paper(painter: &Painter, view: &View, doc: &Document) {
    let paper = doc.paper();
    let corners = [
        Vec2::new(paper.min.x, paper.min.y),
        Vec2::new(paper.max.x, paper.min.y),
        Vec2::new(paper.max.x, paper.max.y),
        Vec2::new(paper.min.x, paper.max.y),
    ]
    .map(|p| view.to_screen(p));
    painter.add(EShape::convex_polygon(
        corners.to_vec(),
        color(doc.background),
        Stroke::NONE,
    ));
}

/// A thin frame around the paper so its edge is visible on any background.
pub fn paint_paper_border(painter: &Painter, view: &View, doc: &Document) {
    let paper = doc.paper();
    let corners = [
        Vec2::new(paper.min.x, paper.min.y),
        Vec2::new(paper.max.x, paper.min.y),
        Vec2::new(paper.max.x, paper.max.y),
        Vec2::new(paper.min.x, paper.max.y),
    ]
    .map(|p| view.to_screen(p));
    painter.add(EShape::closed_line(
        corners.to_vec(),
        Stroke::new(1.0_f32, Color32::from_black_alpha(90)),
    ));
}

pub fn paint_drawing(painter: &Painter, view: &View, drawing: &Drawing, opacity: f32, tint: Tint) {
    for shape in &drawing.shapes {
        paint_shape(painter, view, shape, opacity, tint);
    }
}

pub fn paint_shape(painter: &Painter, view: &View, shape: &Shape, opacity: f32, tint: Tint) {
    let outline = shape.outline();
    if outline.is_empty() {
        return;
    }
    let screen: Vec<Pos2> = outline.iter().map(|p| view.to_screen(*p)).collect();

    if let Some(fill) = shape.fill.filter(|_| shape.is_closed()) {
        let fill = tint.apply(color(fill), opacity);
        match shape.geometry {
            // Affine images of rectangles and ellipses stay convex, so egui's
            // anti-aliased convex fill is exact.
            Geometry::Rect { .. } | Geometry::Ellipse { .. } => {
                painter.add(EShape::convex_polygon(screen.clone(), fill, Stroke::NONE));
            }
            Geometry::Path { .. } => {
                painter.add(filled_mesh(&outline, &screen, fill));
            }
        }
    }

    let Some(stroke) = shape.stroke else {
        return;
    };
    let width = (shape.stroke_width() * view.scale()).max(0.5);
    let stroke_color = tint.apply(color(stroke.color), opacity);

    // A tap with the brush leaves a dot.
    let is_dot = screen.len() == 1 || screen.iter().all(|p| p.distance(screen[0]) < 0.01);
    if is_dot {
        painter.circle_filled(screen[0], width * 0.5, stroke_color);
        return;
    }

    let path = if shape.is_closed() {
        PathShape::closed_line(screen.clone(), Stroke::new(width, stroke_color))
    } else {
        PathShape::line(screen.clone(), Stroke::new(width, stroke_color))
    };
    painter.add(path);

    // egui joins thick lines with plain miters; round caps and joins make
    // freehand strokes look like ink.
    if width > 2.5 && matches!(shape.geometry, Geometry::Path { .. }) {
        let r = width * 0.5;
        for p in &screen {
            painter.circle_filled(*p, r, stroke_color);
        }
    }
}

fn filled_mesh(outline: &[Vec2], screen: &[Pos2], fill: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    for p in screen {
        mesh.colored_vertex(*p, fill);
    }
    for [a, b, c] in geometry::triangulate(outline) {
        mesh.add_triangle(a, b, c);
    }
    mesh
}

/// Everything visible at the editor's current frame, onion skins included.
pub fn paint_frame(painter: &Painter, view: &View, editor: &Editor) {
    let doc = &editor.doc;
    let frame = editor.frame;

    for (index, layer) in doc.layers.iter().enumerate() {
        if !layer.visible {
            continue;
        }

        if editor.onion_skin && index == editor.layer && !editor.playing {
            paint_onion_skins(painter, view, editor, layer);
        }

        if let Some(drawing) = layer.drawing_at(frame) {
            paint_drawing(painter, view, drawing, layer.opacity, Tint::None);
        }
    }
}

fn paint_onion_skins(
    painter: &Painter,
    view: &View,
    editor: &Editor,
    layer: &framebolt_document::Layer,
) {
    let before = Color32::from_rgba_unmultiplied(230, 70, 70, 255);
    let after = Color32::from_rgba_unmultiplied(60, 170, 90, 255);

    let mut cursor = editor.frame;
    for step in 0..editor.onion_frames {
        let Some(prev) = layer.prev_key(cursor) else {
            break;
        };
        let alpha = 0.35 / (step as f32 + 1.0);
        paint_drawing(painter, view, &layer.keys[&prev], alpha, Tint::Solid(before));
        cursor = prev;
    }

    let mut cursor = editor.frame;
    for step in 0..editor.onion_frames {
        let Some(next) = layer.next_key(cursor) else {
            break;
        };
        if next >= editor.doc.frame_count {
            break;
        }
        let alpha = 0.35 / (step as f32 + 1.0);
        paint_drawing(painter, view, &layer.keys[&next], alpha, Tint::Solid(after));
        cursor = next;
    }
}

/// Dashed box and handles around the selected shapes.
pub fn paint_selection(painter: &Painter, view: &View, editor: &Editor, accent: Color32) {
    let Some(drawing) = editor.drawing() else {
        return;
    };
    if editor.selection.is_empty() {
        return;
    }

    for &i in &editor.selection {
        if let Some(shape) = drawing.shapes.get(i) {
            let outline: Vec<Pos2> = shape.outline().iter().map(|p| view.to_screen(*p)).collect();
            let stroke = Stroke::new(1.0_f32, accent.gamma_multiply(0.8));
            if shape.is_closed() {
                painter.add(EShape::closed_line(outline, stroke));
            } else {
                painter.add(EShape::line(outline, stroke));
            }
        }
    }

    let bounds = drawing.bounds_of(&editor.selection);
    if bounds.is_empty() {
        return;
    }
    let corners = [
        Vec2::new(bounds.min.x, bounds.min.y),
        Vec2::new(bounds.max.x, bounds.min.y),
        Vec2::new(bounds.max.x, bounds.max.y),
        Vec2::new(bounds.min.x, bounds.max.y),
    ]
    .map(|p| view.to_screen(p));

    let mut closed = corners.to_vec();
    closed.push(corners[0]);
    painter.add(EShape::dashed_line(
        &closed,
        Stroke::new(1.5_f32, accent),
        6.0,
        4.0,
    ));
    for c in corners {
        painter.rect_filled(Rect::from_center_size(c, egui::vec2(8.0, 8.0)), 1.0, accent);
        painter.rect_stroke(
            Rect::from_center_size(c, egui::vec2(8.0, 8.0)),
            1.0,
            Stroke::new(1.0_f32, Color32::BLACK),
            egui::StrokeKind::Inside,
        );
    }
    let center = view.to_screen(bounds.center());
    painter.circle_stroke(center, 4.0, Stroke::new(1.5_f32, accent));
}
