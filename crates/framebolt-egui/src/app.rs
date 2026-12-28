use framebolt_document::Editor;
use framebolt_media::ExportHandle;

use crate::{dialogs::Dialog, renderer::SharedRenderer};

/// State shared by every panel.
#[derive(Default)]
pub struct SharedApp {
    pub renderer: Option<SharedRenderer>,
    pub editor: Editor,
    /// The modal dialog currently open, if any.
    pub dialog: Option<Dialog>,
    /// The export in progress (or the last one, until dismissed).
    pub export: Option<ExportHandle>,
    /// Set by "View > Fit" and similar; consumed by the canvas panel.
    pub fit_request: bool,
}

impl SharedApp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn configure_egui(ctx: &egui::Context) {
        crate::skin::select(ctx, crate::skin::index_from_env());
    }

    /// Per-frame work that is not tied to a panel: playback and export
    /// progress.
    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        crate::skin::finish_switch();
        let dt = ctx.input(|i| i.stable_dt);
        self.editor.tick_playback(dt);
        if self.editor.playing {
            ctx.request_repaint();
        }
        if self.export.as_ref().is_some_and(|e| e.is_running()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
