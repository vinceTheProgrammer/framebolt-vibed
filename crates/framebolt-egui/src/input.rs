//! Canvas input: camera navigation, and turning pointer/touch input into tool
//! gestures.
//!
//! Desktop: left button uses the tool; middle button, or Space + left, pans;
//! right button rotates; the wheel zooms (Ctrl + wheel also zooms, for
//! trackpads that scroll).
//! Mobile: one finger uses the tool; two fingers pan, pinch-zoom and rotate.

use framebolt_canvas::{Camera2D, CameraCommand};
use framebolt_document::{Editor, glam::Vec2};

use crate::{
    panels::Platform,
    paint::View,
    tools::{Mods, PointerEvent, ToolState},
};

#[derive(Default)]
pub struct CanvasInteractionState {
    pub rotation_pivot: Option<Vec2>,
    pub last_touch_center: Option<egui::Pos2>,
    /// A tool gesture is in progress with the primary button / one finger.
    tool_down: bool,
    /// A pan with Space + left is in progress.
    space_pan: bool,
}

pub fn handle_canvas_input(
    ui: &egui::Ui,
    camera: &mut Camera2D,
    interaction: &mut CanvasInteractionState,
    tools: &mut ToolState,
    editor: &mut Editor,
    platform: Platform,
    rect: egui::Rect,
    response: &egui::Response,
) {
    let viewport = Vec2::new(rect.width(), rect.height());

    // Hover position, for brush cursors.
    tools.hover = response
        .hover_pos()
        .map(|p| View { camera, rect }.to_world(p));

    let multi_touch = ui.input(|i| i.multi_touch());

    match platform {
        Platform::Desktop => desktop_navigation(ui, camera, interaction, rect, response),
        Platform::Mobile => {
            if let Some(touch) = multi_touch {
                touch_navigation(camera, interaction, rect, touch);
            } else {
                interaction.last_touch_center = None;
            }
        }
    }

    // Two fingers on the screen means navigation, never drawing.
    if multi_touch.is_some() {
        if interaction.tool_down {
            tools.handle(editor, PointerEvent::Cancel, Mods::default(), camera.zoom);
            interaction.tool_down = false;
        }
        return;
    }

    let space = ui.input(|i| i.key_down(egui::Key::Space));
    let mods = Mods {
        shift: ui.input(|i| i.modifiers.shift),
    };
    let view = View { camera, rect };
    let pointer_world = response.interact_pointer_pos().map(|p| view.to_world(p));
    let scale = camera.zoom;

    if response.drag_started_by(egui::PointerButton::Primary) && space {
        interaction.space_pan = true;
    }
    if interaction.space_pan {
        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = ui.input(|i| i.pointer.delta());
            pan(camera, delta, viewport);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            interaction.space_pan = false;
        }
        return;
    }

    let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
    let primary_down = ui.input(|i| i.pointer.primary_down());

    if !interaction.tool_down {
        // Only a press egui gave the canvas: not one on a widget over it, such
        // as a floating window's resize grip, which reaches past the window.
        let claimed = response.is_pointer_button_down_on() || response.clicked();
        let pressed_here = primary_pressed && claimed && !space;
        if pressed_here
            && let Some(p) = ui
                .input(|i| i.pointer.press_origin())
                .map(|p| view.to_world(p))
                .or(pointer_world)
        {
            tools.handle(editor, PointerEvent::Press(p), mods, scale);
            interaction.tool_down = true;
            // Taps can arrive as press + release in a single frame on touch
            // screens.
            if !primary_down {
                tools.handle(editor, PointerEvent::Release(p), mods, scale);
                interaction.tool_down = false;
            }
        }
        return;
    }

    let latest = ui
        .input(|i| i.pointer.latest_pos())
        .map(|p| view.to_world(p))
        .or(pointer_world);
    if primary_down {
        if let Some(p) = latest {
            tools.handle(editor, PointerEvent::Drag(p), mods, scale);
        }
    } else {
        if let Some(p) = latest {
            tools.handle(editor, PointerEvent::Release(p), mods, scale);
        } else {
            tools.handle(editor, PointerEvent::Cancel, mods, scale);
        }
        interaction.tool_down = false;
    }
}

fn pan(camera: &mut Camera2D, delta: egui::Vec2, viewport: Vec2) {
    camera.apply(
        CameraCommand {
            pan: Vec2::new(delta.x, -delta.y),
            ..Default::default()
        },
        viewport,
    );
}

fn desktop_navigation(
    ui: &egui::Ui,
    camera: &mut Camera2D,
    interaction: &mut CanvasInteractionState,
    rect: egui::Rect,
    response: &egui::Response,
) {
    let viewport = Vec2::new(rect.width(), rect.height());

    if response.hovered() {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        let factor = if (zoom - 1.0).abs() > 0.0001 {
            zoom
        } else {
            (scroll.y * 0.0025).exp()
        };
        if (factor - 1.0).abs() > 0.0001
            && let Some(pos) = response.hover_pos()
        {
            let local = pos - rect.min;
            camera.apply(
                CameraCommand {
                    zoom_factor: factor,
                    pivot: Vec2::new(local.x, local.y),
                    ..Default::default()
                },
                viewport,
            );
        }
    }

    if response.dragged_by(egui::PointerButton::Middle) {
        pan(camera, ui.input(|i| i.pointer.delta()), viewport);
    }

    if let Some(pos) = response.interact_pointer_pos() {
        let local = pos - rect.min;
        let local = Vec2::new(local.x, local.y);

        if interaction.rotation_pivot.is_none()
            && response.drag_started_by(egui::PointerButton::Secondary)
        {
            interaction.rotation_pivot = Some(local);
        }

        if response.dragged_by(egui::PointerButton::Secondary)
            && let Some(pivot) = interaction.rotation_pivot
        {
            let delta = ui.input(|i| i.pointer.delta());
            camera.apply(
                CameraCommand {
                    rotate_delta: delta.x * -0.005,
                    pivot,
                    ..Default::default()
                },
                viewport,
            );
        }
    }

    if response.drag_stopped_by(egui::PointerButton::Secondary) {
        interaction.rotation_pivot = None;
    }
}

fn touch_navigation(
    camera: &mut Camera2D,
    interaction: &mut CanvasInteractionState,
    rect: egui::Rect,
    touch: egui::MultiTouchInfo,
) {
    let viewport = Vec2::new(rect.width(), rect.height());
    let center = touch.center_pos;
    let local = center - rect.min;

    let mut cmd = CameraCommand {
        pivot: Vec2::new(local.x, local.y),
        zoom_factor: touch.zoom_delta,
        rotate_delta: touch.rotation_delta,
        ..Default::default()
    };

    if let Some(last) = interaction.last_touch_center {
        let delta = center - last;
        cmd.pan = Vec2::new(delta.x, -delta.y);
    }
    interaction.last_touch_center = Some(center);

    camera.apply(cmd, viewport);
}
