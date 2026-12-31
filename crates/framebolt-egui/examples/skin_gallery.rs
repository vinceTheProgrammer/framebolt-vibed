//! Renders the real editor UI with a demo animation to PNGs, one per skin.
//!
//! `cargo run -p framebolt-egui --example skin_gallery -- OUT_DIR [SKIN] [WIDTH HEIGHT]`
//!
//! `SKIN_GALLERY_MOBILE=1` renders the touch layout instead (try 844 390, an
//! iPhone in landscape).

use egui_dock::DockState;
use egui_kittest::Harness;
use framebolt_document::{Document, Drawing, Editor, Rgba, Shape, StrokeStyle, Tool, glam::Vec2};
use framebolt_egui::{
    app::SharedApp,
    desktop::{self, DockTab},
    dialogs::Dialog,
    mobile::{self, ShownPanels},
    panels::{
        Home, Panel, PanelContext, PanelId, PanelLocation, PanelRegistry, PanelSpec, Platform, canvas::CanvasPanel, properties::PropertiesPanel, timeline::TimelinePanel, tools::ToolsPanel,
    },
    skin,
};

/// A stand-in for a plugin's panel.
struct PluginPanel(PanelSpec);

impl Panel for PluginPanel {
    fn spec(&self) -> PanelSpec {
        self.0.clone()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _ctx: &mut PanelContext) {
        ui.label(format!("Content of {}", self.0.title));
        let _ = ui.button("A button");
    }
}

/// Plugin panels for SKIN_GALLERY_EXTRA, with awkward names and icons.
fn plugin_spec(i: usize) -> PanelSpec {
    use egui_phosphor::regular as icon;
    let (title, glyph) = [
        ("Layers", icon::STACK),
        ("Colour mixer with a very long name for a panel", icon::PALETTE),
        ("Brushes", ""),
        ("Reference", icon::IMAGE),
        ("Audio", icon::WAVEFORM),
    ][i % 5];
    PanelSpec::new(PanelId::from_string(format!("plugin.p{i}")), title, glyph).home(Home::Left)
}

struct App {
    shared: SharedApp,
    panels: PanelRegistry,
    dock: DockState<DockTab>,
}

const INK: Rgba = Rgba([34, 30, 40, 255]);
const ORANGE: Rgba = Rgba([240, 138, 44, 255]);
const BLUE: Rgba = Rgba([71, 174, 251, 255]);

fn stroke(color: Rgba, width: f32) -> StrokeStyle {
    StrokeStyle { color, width }
}

fn drawing(shapes: Vec<Shape>) -> Drawing {
    Drawing { shapes }
}

/// A little bolt character hopping across the page.
fn hopper(x: f32, y: f32, squash: f32, lean: f32) -> Drawing {
    let at = |px: f32, py: f32| Vec2::new(x + (px / squash) + py * lean, y + py * squash);
    let body = [(90.0, 300.0), (30.0, 70.0), (150.0, 88.0), (-130.0, -300.0), (-40.0, -30.0), (-150.0, -48.0)];
    let mut bolt = Shape::path(body.iter().map(|&(a, b)| at(a, b)).collect(), true, stroke(INK, 13.0));
    bolt.fill = Some(ORANGE);
    let mut shapes = vec![bolt];
    for ex in [-34.0, 30.0] {
        let c = at(ex, 62.0);
        let r = Vec2::new(17.0, 25.0 * squash);
        shapes.push(Shape::ellipse(c - r, c + r, Some(stroke(INK, 6.0)), Some(Rgba([255, 255, 255, 255]))));
        let q = c + Vec2::new(6.0, -2.0);
        shapes.push(Shape::ellipse(q - Vec2::splat(7.0), q + Vec2::splat(7.0), None, Some(INK)));
    }
    let smile = (0..12).map(|i| {
        let t = i as f32 / 11.0 * 2.0 - 1.0;
        at(t * 26.0, 14.0 + t * t * 14.0)
    });
    shapes.push(Shape::path(smile.collect(), false, stroke(INK, 7.0)));
    drawing(shapes)
}

fn demo() -> Editor {
    let mut doc = Document::new(1920, 1080, 24);
    doc.frame_count = 48;
    doc.background = Rgba([244, 238, 226, 255]);
    doc.layers[0].name = "Ground".into();
    for name in ["Sparks", "Bolt", "Timing notes"] {
        doc.add_layer(name);
    }

    let ground: Vec<_> = (0..40)
        .map(|i| Vec2::new(-880.0 + i as f32 * 45.0, -372.0 + (i as f32 * 0.9).sin() * 7.0))
        .collect();
    let hill: Vec<_> = (0..=40)
        .map(|i| {
            let t = i as f32 / 40.0 * std::f32::consts::PI;
            Vec2::new(520.0 - 420.0 * t.cos(), -366.0 + 190.0 * t.sin())
        })
        .collect();
    let mut hill = Shape::path(hill, true, stroke(INK, 9.0));
    hill.fill = Some(Rgba([190, 218, 236, 255]));
    doc.layers[0].keys.insert(0, drawing(vec![hill, Shape::path(ground, false, stroke(INK, 11.0))]));

    let spark = |x: f32, y: f32, s: f32| {
        (0..5)
            .map(|i| {
                let a = 0.35 + i as f32 * 0.6;
                let d = Vec2::new(a.cos(), a.sin());
                Shape::path(vec![Vec2::new(x, y) + d * 90.0 * s, Vec2::new(x, y) + d * 170.0 * s], false, stroke(BLUE, 13.0))
            })
            .collect::<Vec<_>>()
    };
    doc.layers[1].keys.insert(0, Drawing::default());
    doc.layers[1].keys.insert(8, drawing(spark(-640.0, -372.0, 1.0)));
    doc.layers[1].keys.insert(13, drawing(spark(-640.0, -372.0, 1.35)));
    doc.layers[1].keys.insert(17, Drawing::default());
    doc.layers[1].keys.insert(32, drawing(spark(420.0, -330.0, 1.0)));
    doc.layers[1].keys.insert(38, Drawing::default());

    for (frame, x, y, squash, lean) in [
        (0, -720.0, -110.0, 0.82, 0.0),
        (4, -600.0, 0.0, 1.12, 0.25),
        (8, -400.0, 130.0, 1.08, 0.12),
        (12, -120.0, 180.0, 1.0, 0.0),
        (18, 150.0, 100.0, 1.06, -0.12),
        (22, 380.0, 60.0, 0.9, 0.0),
        (30, 520.0, 110.0, 1.0, 0.0),
    ] {
        doc.layers[2].keys.insert(frame, hopper(x, y, squash, lean));
    }

    let arc: Vec<_> = (0..30)
        .map(|i| {
            let t = i as f32 / 29.0;
            Vec2::new(-740.0 + 1240.0 * t, 90.0 + 320.0 * (t * std::f32::consts::PI).sin())
        })
        .collect();
    doc.layers[3].keys.insert(0, drawing(vec![Shape::path(arc, false, stroke(Rgba([226, 92, 70, 255]), 5.0))]));
    doc.layers[3].keys.insert(24, Drawing::default());
    doc.layers[3].opacity = 0.6;
    doc.layers[3].locked = true;

    let mut editor = Editor::new(doc);
    editor.layer = 2;
    editor.frame = 13;
    editor.tool = Tool::Brush;
    editor.brush_width = 13.0;
    editor.stroke_color = ORANGE;
    editor.fill_color = BLUE;
    editor.status = "Saved hop.framebolt".into();
    editor.checkpoint();
    editor
}

/// The app's own renderer. The harness default swaps in a shader for stable
/// snapshots that cannot repeat textures.
fn renderer() -> egui_kittest::wgpu::WgpuTestRenderer {
    let state = egui_kittest::wgpu::create_render_state(egui_kittest::wgpu::default_wgpu_setup());
    *state.renderer.write() =
        egui_wgpu::Renderer::new(&state.device, state.target_format, egui_wgpu::RendererOptions::default());
    egui_kittest::wgpu::WgpuTestRenderer::from_render_state(state)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = std::path::PathBuf::from(args.first().expect("output directory"));
    let only = args.get(1).map(|s| s.to_lowercase()).filter(|s| s != "all");
    let number = |i: usize, default: f32| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(default);
    let size = egui::vec2(number(2, 1440.0), number(3, 900.0));
    std::fs::create_dir_all(&out).unwrap();

    for (index, name) in skin::NAMES.into_iter().enumerate() {
        if only.as_ref().is_some_and(|o| *o != name.to_lowercase()) {
            continue;
        }
        let mut panels = PanelRegistry::new();
        panels.register(Box::new(ToolsPanel)).expect("built-in panel");
        panels.register(Box::new(TimelinePanel::default())).expect("built-in panel");
        panels.register(Box::new(CanvasPanel::default())).expect("built-in panel");
        panels.register(Box::new(PropertiesPanel)).expect("built-in panel");
        let mut app = App {
            shared: SharedApp { editor: demo(), ..SharedApp::new() },
            panels,
            dock: desktop::create_dock_state(),
        };
        // SKIN_GALLERY_FLOAT=tools|timeline|properties pops that panel out
        // into a floating window.
        if let Ok(name) = std::env::var("SKIN_GALLERY_FLOAT") {
            let panel = match name.as_str() {
                "tools" => PanelId::TOOLS,
                "properties" => PanelId::PROPERTIES,
                _ => PanelId::TIMELINE,
            };
            let at = app.dock.find_tab_from(|t| t.panel == panel).unwrap();
            let tab = app.dock.remove_tab(at).unwrap();
            let window = app.dock.add_window(vec![tab]);
            let size = if panel == PanelId::TIMELINE { egui::vec2(560.0, 240.0) } else { egui::vec2(240.0, 380.0) };
            // SKIN_GALLERY_FLOAT_AT=X,Y places the window.
            let at = std::env::var("SKIN_GALLERY_FLOAT_AT").ok().and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some(egui::pos2(x.parse().ok()?, y.parse().ok()?))
            });
            app.dock.get_window_state_mut(window).unwrap().set_position(at.unwrap_or(egui::pos2(380.0, 200.0))).set_size(size);
        }
        // SKIN_GALLERY_SQUEEZE=left|top docks the tools panel there, squeezed
        // as small as it goes, to show the least size it keeps.
        if let Ok(side) = std::env::var("SKIN_GALLERY_SQUEEZE") {
            let at = app.dock.find_tab_from(|t| t.panel == PanelId::TOOLS).unwrap();
            let tab = app.dock.remove_tab(at).unwrap();
            let canvas = app.dock.find_tab_from(|t| t.panel == PanelId::CANVAS).unwrap().1;
            let surface = app.dock.main_surface_mut();
            if side == "top" {
                surface.split_above(canvas, 0.001, vec![tab]);
            } else {
                surface.split_left(canvas, 0.001, vec![tab]);
            }
        }
        // SKIN_GALLERY_EXTRA=N registers N plugin panels and docks them with
        // the tools; SKIN_GALLERY_ACTIVE=K puts the K-th tab of that group in
        // front.
        let extra: usize = std::env::var("SKIN_GALLERY_EXTRA").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        for i in 0..extra {
            let id = app.panels.register(Box::new(PluginPanel(plugin_spec(i)))).expect("plugin panel");
            let (surface, node, _) = app.dock.find_tab_from(|t| t.panel == PanelId::TOOLS).unwrap();
            if let egui_dock::Node::Leaf(leaf) = &mut app.dock[surface][node] {
                leaf.tabs.push(DockTab { panel: id });
            }
        }
        if let Some(k) = std::env::var("SKIN_GALLERY_ACTIVE").ok().and_then(|v| v.parse::<usize>().ok()) {
            let (surface, node, _) = app.dock.find_tab_from(|t| t.panel == PanelId::TOOLS).unwrap();
            app.dock.set_active_tab((surface, node, egui_dock::TabIndex(k)));
        }
        // SKIN_GALLERY_DIALOG=1 shows the selection tools and a dialog.
        let dialog = std::env::var_os("SKIN_GALLERY_DIALOG").is_some();
        let touch = std::env::var_os("SKIN_GALLERY_MOBILE").is_some();
        let mut shown = ShownPanels { top: true, bottom: true, left: true, right: true };
        if dialog {
            app.shared.editor.tool = Tool::Rectangle;
            app.shared.editor.select_all();
            app.shared.dialog = Some(Dialog::new_project(&app.shared.editor.doc));
        }
        // SKIN_GALLERY_ONLY=tools|timeline|properties|canvas renders just that
        // panel, filling the window, to see how it fits a size and shape.
        let only = std::env::var("SKIN_GALLERY_ONLY").ok().map(|p| match p.as_str() {
            "tools" => PanelId::TOOLS,
            "properties" => PanelId::PROPERTIES,
            "canvas" => PanelId::CANVAS,
            _ => PanelId::TIMELINE,
        });
        let mut ready = false;
        let mut harness = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(2.0)
            .with_max_steps(20)
            .renderer(renderer())
            .build(|ctx| {
                if !ready {
                    // Fonts installed now exist from the next frame.
                    skin::select(ctx, index);
                    // SKIN_GALLERY_PROPERTIES=1 keeps Properties open on a
                    // narrow touch screen (shown over the canvas).
                    if std::env::var_os("SKIN_GALLERY_PROPERTIES").is_some() {
                        mobile::keep_panels(ctx);
                    }
                    // SKIN_GALLERY_SINGLE=tools|timeline|properties|none shows the
                    // touch layout's one-panel arrangement with that panel open.
                    if let Ok(open) = std::env::var("SKIN_GALLERY_SINGLE") {
                        mobile::set_single_panel(ctx, true);
                        mobile::set_section_panel(ctx, match open.as_str() {
                            "timeline" => Some(PanelId::TIMELINE),
                            "properties" => Some(PanelId::PROPERTIES),
                            "none" => None,
                            _ => Some(PanelId::TOOLS),
                        });
                    }
                    // A squeezed panel stays squeezed: skip the starting layout.
                    if std::env::var_os("SKIN_GALLERY_SQUEEZE").is_some() {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("dock_laid_out"), true));
                    }
                    ready = true;
                    return;
                }
                if let Some(id) = only {
                    // One panel filling the window, on its faceplate.
                    app.shared.begin_frame(ctx);
                    if touch {
                        framebolt_egui::theme::apply_touch_spacing(ctx);
                    }
                    let fill = skin::current().map_or(ctx.style().visuals.panel_fill, |s| s.palette().bg);
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(fill).inner_margin(16))
                        .show(ctx, |ui| {
                            if let Some(s) = skin::current() {
                                let c = ui.max_rect();
                                s.panel(ui.painter(), c.expand(13.0), c.expand(3.0), id, egui::Vec2::ZERO);
                            }
                            let platform = if touch { Platform::Mobile } else { Platform::Desktop };
                            let panel = app.panels.panel_mut(id).unwrap();
                            panel.ui(ui, &mut PanelContext { platform, panel_location: PanelLocation::Center, shared: &mut app.shared, queue: None });
                        });
                } else if touch {
                    mobile::show(ctx, None, &mut app.shared, &mut app.panels, &mut shown);
                } else {
                    desktop::show(ctx, None, &mut app.shared, &mut app.panels, &mut app.dock);
                }
            });
        harness.run_steps(6);
        // SKIN_GALLERY_SCROLL=X,Y,DY scrolls whatever is under (X, Y) by DY
        // points first, to show scrolled panels.
        let scroll = std::env::var("SKIN_GALLERY_SCROLL").ok().and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            (n.len() == 3).then(|| (egui::pos2(n[0], n[1]), n[2]))
        });
        if let Some((at, dy)) = scroll {
            harness.event(egui::Event::PointerMoved(at));
            harness.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -dy),
                modifiers: egui::Modifiers::NONE,
            });
            harness.run_steps(12);
        }
        // SKIN_GALLERY_DRAG=l|r,X0,Y0,X1,Y1 drags with the left or right button
        // first (a right drag on the canvas rotates the view).
        let drag = std::env::var("SKIN_GALLERY_DRAG").ok().and_then(|v| {
            let mut parts = v.split(',');
            let button = match parts.next()? {
                "r" => egui::PointerButton::Secondary,
                _ => egui::PointerButton::Primary,
            };
            let n: Vec<f32> = parts.filter_map(|n| n.trim().parse().ok()).collect();
            (n.len() == 4).then(|| (button, egui::pos2(n[0], n[1]), egui::pos2(n[2], n[3])))
        });
        if let Some((button, a, b)) = drag {
            let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
            harness.event(egui::Event::PointerMoved(a));
            harness.event(press(a, true));
            harness.run_steps(2);
            for i in 1..=10 {
                harness.event(egui::Event::PointerMoved(a.lerp(b, i as f32 / 10.0)));
                harness.run_steps(1);
            }
            harness.event(press(b, false));
            harness.event(egui::Event::PointerGone);
            harness.run_steps(4);
        }
        // SKIN_GALLERY_CLICK=X,Y clicks there (pressed for one frame).
        if let Some(at) = std::env::var("SKIN_GALLERY_CLICK").ok().and_then(|v| {
            let (x, y) = v.split_once(',')?;
            Some(egui::pos2(x.trim().parse().ok()?, y.trim().parse().ok()?))
        }) {
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            harness.event(egui::Event::PointerMoved(at));
            harness.run_steps(1);
            harness.event(press(true));
            harness.run_steps(1);
            harness.event(press(false));
            harness.run_steps(4);
        }
        let suffix = format!(
            "{}{}{}",
            if touch { "-mobile" } else { "" },
            if dialog { "-dialog" } else { "" },
            if scroll.is_some() { "-scrolled" } else { "" }
        );
        let suffix = match &only {
            Some(_) => format!("{suffix}-only-{}x{}", size.x, size.y),
            None => suffix,
        };
        let path = out.join(format!("{index}-{}{suffix}.png", name.to_lowercase()));
        harness.render().expect("render").save(&path).unwrap();
        println!("{}", path.display());
    }
}
