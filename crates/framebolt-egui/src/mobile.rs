use wgpu::Queue;

use crate::{app::SharedApp, panels::{PanelContext, PanelId, PanelLocation, PanelRegistry, Platform}};

#[derive(Debug, Clone, Copy)]
pub struct ShownPanels {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

pub fn show(
    ctx: &egui::Context,
    queue: Option<&Queue>,
    shared: &mut SharedApp,
    panels: &mut PanelRegistry,
    shown_panels: ShownPanels,
) {
    let default_width = 70.0;
    let default_height = 160.0;

    if shown_panels.left {
        egui::SidePanel::left("tools_panel")
            .resizable(false)
            .default_width(default_width)
            .show(ctx, |ui| {
                if let Some(panel) = panels.panel_mut(PanelId::Tools) {
                    let mut panel_ctx = PanelContext {
                        platform: Platform::Mobile,
                        shared,
                        panel_location: PanelLocation::Left,
                        queue,
                    };

                    panel.ui(ui, &mut panel_ctx);
                }
            });
    }

    if shown_panels.bottom {
        egui::TopBottomPanel::bottom("timeline_panel")
            .resizable(false)
            .default_height(default_height)
            .min_height(default_height * 0.75)
            .max_height(default_height * 1.5)
            .show(ctx, |ui| {
                if let Some(panel) = panels.panel_mut(PanelId::Timeline) {
                    let mut panel_ctx = PanelContext {
                        platform: Platform::Mobile,
                        shared,
                        panel_location: PanelLocation::Bottom,
                        queue,
                    };

                    panel.ui(ui, &mut panel_ctx);
                }
            });
    }

    egui::CentralPanel::default().show(ctx, |ui| {
        if let Some(panel) = panels.panel_mut(PanelId::Canvas) {
            let mut panel_ctx = PanelContext {
                platform: Platform::Mobile,
                shared,
                panel_location: PanelLocation::Center,
                queue,
            };

            panel.ui(ui, &mut panel_ctx);
        }
    });
}
