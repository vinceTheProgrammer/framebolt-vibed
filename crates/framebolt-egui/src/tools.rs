//! What each drawing tool does with a pointer gesture on the canvas. Input
//! arrives in document coordinates, so this works the same for mouse, pen
//! and touch.

use egui::{Color32, Painter, Stroke};
use framebolt_document::{
    Editor, Shape, StrokeStyle, Tool, geometry,
    glam::{Affine2, Vec2},
};

use crate::paint::{self, Tint, View};

/// Pointer modifiers relevant to tools.
#[derive(Clone, Copy, Default)]
pub struct Mods {
    /// Constrain (square/circle, 15° rotation steps) or add to selection.
    pub shift: bool,
}

pub enum PointerEvent {
    Press(Vec2),
    Drag(Vec2),
    Release(Vec2),
    /// The gesture turned into something else (e.g. a second finger landed).
    Cancel,
}

#[derive(Default)]
pub struct ToolState {
    gesture: Gesture,
    /// Last pointer position over the canvas, for cursor previews.
    pub hover: Option<Vec2>,
}

#[derive(Default)]
enum Gesture {
    #[default]
    Idle,
    Stroke(Vec<Vec2>),
    Box {
        start: Vec2,
        current: Vec2,
    },
    Lasso(Vec<Vec2>),
    Erase,
    Transform {
        start: Vec2,
        pivot: Vec2,
        originals: Vec<(usize, Affine2)>,
    },
}

impl ToolState {
    pub fn is_active(&self) -> bool {
        !matches!(self.gesture, Gesture::Idle)
    }

    /// Handle one pointer event. `scale` is screen points per document unit,
    /// used to keep hit tolerances constant on screen.
    pub fn handle(&mut self, editor: &mut Editor, event: PointerEvent, mods: Mods, scale: f32) {
        let tolerance = 6.0 / scale;
        match event {
            PointerEvent::Press(p) => self.press(editor, p, mods, tolerance),
            PointerEvent::Drag(p) => self.drag(editor, p, mods, scale),
            PointerEvent::Release(p) => {
                self.drag(editor, p, mods, scale);
                self.release(editor, mods, scale, tolerance);
            }
            PointerEvent::Cancel => self.cancel(editor),
        }
    }

    fn press(&mut self, editor: &mut Editor, p: Vec2, mods: Mods, tolerance: f32) {
        editor.clamp();
        let editable = editor.layer_editable();

        let needs_editable = !matches!(editor.tool, Tool::Eyedropper | Tool::Lasso);
        if needs_editable && !editable {
            editor.status = if editor.current_layer().locked {
                "The current layer is locked".into()
            } else {
                "The current layer is hidden".into()
            };
            return;
        }

        self.gesture = match editor.tool {
            Tool::Brush => Gesture::Stroke(vec![p]),
            Tool::Rectangle | Tool::Ellipse => Gesture::Box {
                start: p,
                current: p,
            },
            Tool::Lasso => Gesture::Lasso(vec![p]),
            Tool::Eraser => {
                editor.checkpoint();
                let radius = editor.eraser_radius;
                if let Some(d) = editor.drawing_mut() {
                    d.erase(p, radius);
                }
                Gesture::Erase
            }
            Tool::Fill => {
                fill_at(editor, p, tolerance);
                Gesture::Idle
            }
            Tool::Eyedropper => {
                let c = editor.doc.pick_color(editor.frame, p);
                if mods.shift {
                    editor.fill_color = c;
                    editor.status = "Picked fill colour".into();
                } else {
                    editor.stroke_color = c;
                    editor.status = "Picked stroke colour".into();
                }
                Gesture::Idle
            }
            Tool::Move | Tool::Rotate | Tool::Scale => {
                self.begin_transform(editor, p, mods, tolerance)
            }
        };
    }

    fn begin_transform(
        &mut self,
        editor: &mut Editor,
        p: Vec2,
        mods: Mods,
        tolerance: f32,
    ) -> Gesture {
        let Some(drawing) = editor.drawing() else {
            return Gesture::Idle;
        };
        let hit = drawing.hit(p, tolerance);
        let bounds = drawing.bounds_of(&editor.selection);
        let inside_selection = !bounds.is_empty() && bounds.expand(tolerance).contains(p);

        // Rotate/scale act on the existing selection wherever you drag;
        // move needs you to grab the selection or a shape.
        let keep_selection =
            !editor.selection.is_empty() && (editor.tool != Tool::Move || inside_selection);
        if !keep_selection {
            match hit {
                Some(i) if mods.shift => {
                    if !editor.selection.contains(&i) {
                        editor.selection.push(i);
                    }
                }
                Some(i) => editor.selection = vec![i],
                None => {
                    editor.selection.clear();
                    return Gesture::Idle;
                }
            }
        }

        let drawing = editor.drawing().expect("checked above");
        let pivot = drawing.bounds_of(&editor.selection).center();
        let originals = editor
            .selection
            .iter()
            .filter_map(|&i| drawing.shapes.get(i).map(|s| (i, s.transform)))
            .collect();
        editor.checkpoint();
        Gesture::Transform {
            start: p,
            pivot,
            originals,
        }
    }

    fn drag(&mut self, editor: &mut Editor, p: Vec2, mods: Mods, scale: f32) {
        let tool = editor.tool;
        match &mut self.gesture {
            Gesture::Idle => {}
            Gesture::Stroke(points) | Gesture::Lasso(points) => {
                // Skip sub-pixel moves to keep paths light.
                if points.last().is_none_or(|last| last.distance(p) * scale > 1.5) {
                    points.push(p);
                }
            }
            Gesture::Box { current, .. } => *current = p,
            Gesture::Erase => {
                let radius = editor.eraser_radius;
                if let Some(d) = editor.drawing_mut() {
                    d.erase(p, radius);
                }
            }
            Gesture::Transform {
                start,
                pivot,
                originals,
            } => {
                let t = transform_for(tool, *start, p, *pivot, mods);
                let originals = originals.clone();
                if let Some(d) = editor.drawing_mut() {
                    for (i, original) in originals {
                        if let Some(s) = d.shapes.get_mut(i) {
                            s.transform = t * original;
                        }
                    }
                }
            }
        }
    }

    fn release(&mut self, editor: &mut Editor, mods: Mods, scale: f32, tolerance: f32) {
        match std::mem::take(&mut self.gesture) {
            Gesture::Idle | Gesture::Erase | Gesture::Transform { .. } => {}
            Gesture::Stroke(points) => commit_stroke(editor, points, scale),
            Gesture::Box { start, current } => {
                let (a, b) = constrained_box(start, current, mods.shift);
                if (b - a).abs().min_element() * scale < 2.0 {
                    return;
                }
                let stroke = editor.shape_stroke.then_some(StrokeStyle {
                    color: editor.stroke_color,
                    width: editor.brush_width,
                });
                let fill = editor.shape_fill.then_some(editor.fill_color);
                if stroke.is_none() && fill.is_none() {
                    editor.status = "Turn on outline or fill to draw shapes".into();
                    return;
                }
                let shape = if editor.tool == Tool::Ellipse {
                    Shape::ellipse(a, b, stroke, fill)
                } else {
                    Shape::rect(a, b, stroke, fill)
                };
                editor.checkpoint();
                if let Some(d) = editor.drawing_mut() {
                    d.shapes.push(shape);
                    editor.selection.clear();
                }
                editor.clamp();
            }
            Gesture::Lasso(points) => lasso_select(editor, &points, mods, tolerance),
        }
    }

    fn cancel(&mut self, editor: &mut Editor) {
        if let Gesture::Transform { originals, .. } = std::mem::take(&mut self.gesture)
            && let Some(d) = editor.drawing_mut()
        {
            for (i, original) in originals {
                if let Some(s) = d.shapes.get_mut(i) {
                    s.transform = original;
                }
            }
        }
    }

    /// In-progress strokes, boxes and lassos, plus the brush/eraser cursor.
    pub fn paint_preview(&self, painter: &Painter, view: &View, editor: &Editor, accent: Color32) {
        match &self.gesture {
            Gesture::Stroke(points) => {
                let shape = Shape::path(
                    points.clone(),
                    false,
                    StrokeStyle {
                        color: editor.stroke_color,
                        width: editor.brush_width,
                    },
                );
                paint::paint_shape(painter, view, &shape, 1.0, Tint::None);
            }
            Gesture::Box { start, current } => {
                let (a, b) = constrained_box(*start, *current, false);
                let stroke = editor.shape_stroke.then_some(StrokeStyle {
                    color: editor.stroke_color,
                    width: editor.brush_width,
                });
                let fill = editor.shape_fill.then_some(editor.fill_color);
                let shape = if editor.tool == Tool::Ellipse {
                    Shape::ellipse(a, b, stroke, fill)
                } else {
                    Shape::rect(a, b, stroke, fill)
                };
                paint::paint_shape(painter, view, &shape, 0.8, Tint::None);
            }
            Gesture::Lasso(points) => {
                let screen: Vec<_> = points.iter().map(|p| view.to_screen(*p)).collect();
                let mut closed = screen.clone();
                if let Some(first) = screen.first() {
                    closed.push(*first);
                }
                painter.add(egui::Shape::dashed_line(
                    &closed,
                    Stroke::new(1.5_f32, accent),
                    5.0,
                    4.0,
                ));
            }
            _ => {}
        }

        if let Some(hover) = self.hover {
            let center = view.to_screen(hover);
            let radius = match editor.tool {
                Tool::Brush => Some(editor.brush_width * 0.5),
                Tool::Eraser => Some(editor.eraser_radius),
                _ => None,
            };
            if let Some(r) = radius {
                let r = (r * view.scale()).max(1.5);
                painter.circle_stroke(center, r + 1.0, Stroke::new(1.0_f32, Color32::BLACK));
                painter.circle_stroke(center, r, Stroke::new(1.0_f32, Color32::WHITE));
            }
        }
    }
}

fn commit_stroke(editor: &mut Editor, points: Vec<Vec2>, scale: f32) {
    if points.is_empty() {
        return;
    }
    let mut points = geometry::simplify(&points, 0.6 / scale);
    if points.len() == 1 {
        points.push(points[0]);
    }

    // A stroke that ends where it started becomes a closed, fillable loop.
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let gap = points[0].distance(*points.last().unwrap());
    let closed = points.len() > 3 && length * scale > 60.0 && gap * scale < 12.0;
    if closed {
        points.pop();
    }

    let shape = Shape::path(
        points,
        closed,
        StrokeStyle {
            color: editor.stroke_color,
            width: editor.brush_width,
        },
    );
    editor.checkpoint();
    if let Some(d) = editor.drawing_mut() {
        d.shapes.push(shape);
    }
    editor.clamp();
}

fn fill_at(editor: &mut Editor, p: Vec2, tolerance: f32) {
    let fill = editor.fill_color;
    let stroke_color = editor.stroke_color;
    let Some(drawing) = editor.drawing() else {
        // Nothing drawn on this frame yet: fill the paper.
        fill_background(editor, fill);
        return;
    };

    if let Some(i) = drawing.enclosing(p) {
        editor.checkpoint();
        if let Some(d) = editor.drawing_mut() {
            d.shapes[i].fill = Some(fill);
        }
        editor.status = "Filled shape".into();
    } else if let Some(i) = drawing.hit(p, tolerance) {
        editor.checkpoint();
        if let Some(d) = editor.drawing_mut()
            && let Some(stroke) = &mut d.shapes[i].stroke
        {
            stroke.color = stroke_color;
        }
        editor.status = "Recoloured stroke".into();
    } else {
        fill_background(editor, fill);
    }
}

fn fill_background(editor: &mut Editor, fill: framebolt_document::Rgba) {
    editor.checkpoint();
    editor.doc.background = fill.faded(1.0);
    editor.doc.background.0[3] = 255;
    editor.status = "Filled the background (all frames)".into();
}

fn lasso_select(editor: &mut Editor, points: &[Vec2], mods: Mods, tolerance: f32) {
    let Some(drawing) = editor.drawing() else {
        editor.selection.clear();
        return;
    };

    let picked: Vec<usize> = if points.len() < 3
        || geometry::signed_area(points).abs() < tolerance * tolerance * 4.0
    {
        // A tap: select what is under it.
        points
            .first()
            .and_then(|p| drawing.hit(*p, tolerance))
            .into_iter()
            .collect()
    } else {
        drawing
            .shapes
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let outline = s.outline();
                let inside = outline
                    .iter()
                    .filter(|p| geometry::point_in_polygon(**p, points))
                    .count();
                geometry::point_in_polygon(s.bounds().center(), points)
                    || inside * 2 > outline.len()
            })
            .map(|(i, _)| i)
            .collect()
    };

    if mods.shift {
        for i in picked {
            if !editor.selection.contains(&i) {
                editor.selection.push(i);
            }
        }
    } else {
        editor.selection = picked;
    }
    let n = editor.selection.len();
    editor.status = match n {
        0 => "Nothing selected".into(),
        1 => "1 shape selected".into(),
        n => format!("{n} shapes selected"),
    };
}

fn constrained_box(start: Vec2, current: Vec2, square: bool) -> (Vec2, Vec2) {
    if !square {
        return (start, current);
    }
    let d = current - start;
    let side = d.x.abs().max(d.y.abs());
    (start, start + Vec2::new(side * d.x.signum(), side * d.y.signum()))
}

fn transform_for(tool: Tool, start: Vec2, p: Vec2, pivot: Vec2, mods: Mods) -> Affine2 {
    match tool {
        Tool::Move => {
            let mut d = p - start;
            if mods.shift {
                // Constrain to the dominant axis.
                if d.x.abs() > d.y.abs() {
                    d.y = 0.0;
                } else {
                    d.x = 0.0;
                }
            }
            Affine2::from_translation(d)
        }
        Tool::Rotate => {
            let a0 = (start - pivot).to_angle();
            let a1 = (p - pivot).to_angle();
            let mut angle = a1 - a0;
            if mods.shift {
                let step = 15f32.to_radians();
                angle = (angle / step).round() * step;
            }
            Affine2::from_translation(pivot)
                * Affine2::from_angle(angle)
                * Affine2::from_translation(-pivot)
        }
        Tool::Scale => {
            let d0 = (start - pivot).length().max(1e-3);
            let factor = ((p - pivot).length() / d0).max(0.01);
            Affine2::from_translation(pivot)
                * Affine2::from_scale(Vec2::splat(factor))
                * Affine2::from_translation(-pivot)
        }
        _ => Affine2::IDENTITY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use framebolt_document::glam::vec2;

    fn run(editor: &mut Editor, state: &mut ToolState, points: &[Vec2]) {
        let mods = Mods::default();
        state.handle(editor, PointerEvent::Press(points[0]), mods, 1.0);
        for p in &points[1..] {
            state.handle(editor, PointerEvent::Drag(*p), mods, 1.0);
        }
        state.handle(editor, PointerEvent::Release(*points.last().unwrap()), mods, 1.0);
    }

    #[test]
    fn brush_adds_a_stroke_and_undo_removes_it() {
        let mut editor = Editor::default();
        let mut state = ToolState::default();
        run(&mut editor, &mut state, &[vec2(0.0, 0.0), vec2(50.0, 10.0), vec2(100.0, 0.0)]);
        assert_eq!(editor.drawing().unwrap().shapes.len(), 1);
        editor.undo();
        assert!(editor.drawing().is_none_or(|d| d.shapes.is_empty()));
    }

    #[test]
    fn rectangle_then_move() {
        let mut editor = Editor::default();
        let mut state = ToolState::default();
        editor.tool = Tool::Rectangle;
        run(&mut editor, &mut state, &[vec2(0.0, 0.0), vec2(100.0, 50.0)]);
        editor.tool = Tool::Move;
        run(&mut editor, &mut state, &[vec2(50.0, 25.0), vec2(150.0, 25.0)]);
        let b = editor.drawing().unwrap().shapes[0].bounds();
        assert!((b.center().x - 150.0).abs() < 1e-3, "{b:?}");
    }

    #[test]
    fn lasso_selects_enclosed_shapes() {
        let mut editor = Editor::default();
        let mut state = ToolState::default();
        editor.tool = Tool::Ellipse;
        run(&mut editor, &mut state, &[vec2(0.0, 0.0), vec2(10.0, 10.0)]);
        run(&mut editor, &mut state, &[vec2(100.0, 100.0), vec2(110.0, 110.0)]);
        editor.tool = Tool::Lasso;
        run(
            &mut editor,
            &mut state,
            &[vec2(-5.0, -5.0), vec2(20.0, -5.0), vec2(20.0, 20.0), vec2(-5.0, 20.0)],
        );
        assert_eq!(editor.selection, vec![0]);
    }

    #[test]
    fn fill_fills_enclosing_shape() {
        let mut editor = Editor::default();
        let mut state = ToolState::default();
        editor.tool = Tool::Rectangle;
        editor.shape_fill = false;
        run(&mut editor, &mut state, &[vec2(0.0, 0.0), vec2(100.0, 100.0)]);
        editor.tool = Tool::Fill;
        run(&mut editor, &mut state, &[vec2(50.0, 50.0)]);
        assert_eq!(editor.drawing().unwrap().shapes[0].fill, Some(editor.fill_color));
    }
}
