pub mod platform_adapters;

use egui_dock::DockState;
use framebolt_egui::{
    app::SharedApp, desktop::{self, DockTab, create_dock_state}, mobile::{self, ShownPanels}, panels::{PanelRegistry, canvas::CanvasPanel, properties::PropertiesPanel, timeline::TimelinePanel, tools::ToolsPanel}, renderer::{RenderContext, prepare_renderer_then},
};

pub enum UiMode {
    Desktop,
    Mobile,
}

pub struct FrameboltApp {
    shared: SharedApp,
    panels: PanelRegistry,
    ui_mode: UiMode,

    // Desktop-specific state
    dock_state: DockState<DockTab>,

    pub shown_panels: ShownPanels,
}

impl Default for FrameboltApp {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameboltApp {
    pub fn new() -> Self {
        // FRAMEBOLT_UI=mobile|single|desktop overrides the platform default,
        // which makes it easy to try the touch layout on a desktop. `single`
        // is the touch layout showing one panel at a time.
        let ui_mode = match std::env::var("FRAMEBOLT_UI").as_deref() {
            Ok("mobile" | "single") => UiMode::Mobile,
            Ok("desktop") => UiMode::Desktop,
            _ if cfg!(any(target_os = "android", target_os = "ios")) => UiMode::Mobile,
            _ => UiMode::Desktop,
        };

        Self {
            shared: SharedApp::default(),
            panels: create_panels(),
            ui_mode,
            dock_state: create_dock_state(),

            shown_panels: ShownPanels {
                top: false,
                bottom: true,
                left: true,
                right: false,
            },
        }
    }

    pub fn set_ui_mode(&mut self, mode: UiMode) {
        self.ui_mode = mode;
    }

    pub fn configure_egui(&self, ctx: &egui::Context) { SharedApp::configure_egui(ctx) }
}

impl FrameboltApp {
    /// Draw one frame. `render` is `None` when eframe runs without wgpu (the
    /// OpenGL fallback); the UI still works, but the GPU canvas is unavailable.
    fn render(&mut self, ctx: &egui::Context, render: Option<&RenderContext<'_>>) {
        match render {
            Some(render) => {
                prepare_renderer_then(ctx, render, &mut self.shared, |queue, shared| {
                    Self::show_ui(
                        &self.ui_mode,
                        ctx,
                        Some(queue),
                        shared,
                        &mut self.panels,
                        &mut self.dock_state,
                        &mut self.shown_panels,
                    );
                });
            }

            None => {
                Self::show_ui(
                    &self.ui_mode,
                    ctx,
                    None,
                    &mut self.shared,
                    &mut self.panels,
                    &mut self.dock_state,
                    &mut self.shown_panels,
                );
            }
        }
    }

    fn show_ui(
        ui_mode: &UiMode,
        ctx: &egui::Context,
        queue: Option<&eframe::wgpu::Queue>,
        shared: &mut SharedApp,
        panels: &mut PanelRegistry,
        dock_state: &mut DockState<DockTab>,
        shown_panels: &mut ShownPanels,
    ) {
        match ui_mode {
            UiMode::Desktop => desktop::show(ctx, queue, shared, panels, dock_state),
            UiMode::Mobile => mobile::show(ctx, queue, shared, panels, shown_panels),
        }
    }
}

fn create_panels() -> PanelRegistry {
    let mut panels = PanelRegistry::new();

    panels.register(Box::new(ToolsPanel::default())).expect("built-in panel");
    panels.register(Box::new(TimelinePanel::default())).expect("built-in panel");
    panels.register(Box::new(CanvasPanel::default())).expect("built-in panel");
    panels.register(Box::new(PropertiesPanel)).expect("built-in panel");

    panels
}
