//! CPU rasterisation of a document frame, matching what the canvas shows.

use framebolt_document::{Document, Drawing, Geometry, Rgba, Shape, glam::Vec2};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};

/// Render `frame` of `doc` at `width` x `height` pixels (the document is
/// scaled to fit; the aspect ratio should match). Returns premultiplied RGBA.
pub fn render_frame(doc: &Document, frame: usize, width: u32, height: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("non-zero size");
    pixmap.fill(color(doc.background));

    let scale = width as f32 / doc.width as f32;
    let to_px = |p: Vec2| {
        tiny_skia::Point::from_xy(
            (p.x + doc.width as f32 * 0.5) * scale,
            (doc.height as f32 * 0.5 - p.y) * scale,
        )
    };

    for layer in doc.layers.iter().filter(|l| l.visible) {
        let Some(drawing) = layer.drawing_at(frame) else {
            continue;
        };
        if layer.opacity >= 0.999 {
            draw_drawing(&mut pixmap, drawing, scale, &to_px);
        } else if layer.opacity > 0.0 {
            // Draw the layer on its own so overlapping strokes inside it do
            // not double up, then composite it with the layer's opacity.
            let mut layer_pixmap = Pixmap::new(pixmap.width(), pixmap.height()).unwrap();
            draw_drawing(&mut layer_pixmap, drawing, scale, &to_px);
            pixmap.draw_pixmap(
                0,
                0,
                layer_pixmap.as_ref(),
                &PixmapPaint {
                    opacity: layer.opacity,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }
    }

    pixmap
}

fn draw_drawing(
    pixmap: &mut Pixmap,
    drawing: &Drawing,
    scale: f32,
    to_px: &impl Fn(Vec2) -> tiny_skia::Point,
) {
    for shape in &drawing.shapes {
        draw_shape(pixmap, shape, scale, to_px);
    }
}

fn draw_shape(
    pixmap: &mut Pixmap,
    shape: &Shape,
    scale: f32,
    to_px: &impl Fn(Vec2) -> tiny_skia::Point,
) {
    let outline: Vec<_> = shape.outline().into_iter().map(to_px).collect();
    if outline.is_empty() {
        return;
    }
    let closed = shape.is_closed();

    let mut pb = PathBuilder::new();
    pb.move_to(outline[0].x, outline[0].y);
    for p in &outline[1..] {
        pb.line_to(p.x, p.y);
    }
    if closed {
        pb.close();
    }
    let path = pb.finish();

    if let (Some(fill), true, Some(path)) = (shape.fill, closed, path.as_ref()) {
        pixmap.fill_path(
            path,
            &paint(fill),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let Some(stroke) = shape.stroke else {
        return;
    };
    let width = (shape.stroke_width() * scale).max(0.5);

    let is_dot = outline
        .iter()
        .all(|p| (p.x - outline[0].x).abs() < 0.01 && (p.y - outline[0].y).abs() < 0.01);
    if is_dot {
        if let Some(circle) =
            PathBuilder::from_circle(outline[0].x, outline[0].y, width * 0.5)
        {
            pixmap.fill_path(
                &circle,
                &paint(stroke.color),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        return;
    }

    let Some(path) = path else {
        return;
    };
    let round = matches!(shape.geometry, Geometry::Path { .. } | Geometry::Ellipse { .. });
    let style = Stroke {
        width,
        line_cap: if round { LineCap::Round } else { LineCap::Butt },
        line_join: if round { LineJoin::Round } else { LineJoin::Miter },
        ..Default::default()
    };
    pixmap.stroke_path(&path, &paint(stroke.color), &style, Transform::identity(), None);
}

fn color(c: Rgba) -> Color {
    Color::from_rgba8(c.r(), c.g(), c.b(), c.a())
}

fn paint(c: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color(c));
    paint.anti_alias = true;
    paint
}

/// Straight (non-premultiplied) RGBA bytes, as video encoders expect.
pub fn to_straight_rgba(pixmap: &Pixmap) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        let c = px.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use framebolt_document::{Shape, StrokeStyle, glam::vec2};

    #[test]
    fn renders_background_and_shapes() {
        let mut doc = Document::new(100, 50, 12);
        doc.background = Rgba([10, 20, 30, 255]);
        doc.layers[0].drawing_for_edit(0).shapes.push(Shape::rect(
            vec2(-10.0, -10.0),
            vec2(10.0, 10.0),
            None,
            Some(Rgba([255, 0, 0, 255])),
        ));
        let px = render_frame(&doc, 0, 100, 50);
        let corner = px.pixel(0, 0).unwrap();
        assert_eq!((corner.red(), corner.green(), corner.blue()), (10, 20, 30));
        let center = px.pixel(50, 25).unwrap();
        assert_eq!((center.red(), center.green(), center.blue()), (255, 0, 0));
    }

    #[test]
    fn y_axis_points_up() {
        let mut doc = Document::new(100, 100, 12);
        doc.layers[0].drawing_for_edit(0).shapes.push(Shape::path(
            vec![vec2(0.0, 40.0), vec2(0.0, 40.0)],
            false,
            StrokeStyle {
                color: Rgba([0, 0, 255, 255]),
                width: 6.0,
            },
        ));
        let px = render_frame(&doc, 0, 100, 100);
        // Document y = +40 is near the top of the image (row 10).
        let top = px.pixel(50, 10).unwrap();
        assert_eq!((top.red(), top.blue()), (0, 255), "the dot is near the top");
        let bottom = px.pixel(50, 90).unwrap();
        assert_eq!(bottom.red(), 255, "white background at the bottom");
    }

    #[test]
    fn scales_to_output_size() {
        let doc = Document::new(1920, 1080, 24);
        let px = render_frame(&doc, 0, 640, 360);
        assert_eq!((px.width(), px.height()), (640, 360));
    }
}
