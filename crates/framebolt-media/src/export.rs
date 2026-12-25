//! Animation export: frames are rasterised on a worker thread and pushed into
//! a GStreamer pipeline through `appsrc`.

use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use framebolt_document::Document;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// H.264 in MP4 (x264, falling back to OpenH264).
    Mp4,
    /// VP9 in WebM (falling back to VP8).
    WebM,
    /// One PNG per frame: `name_0001.png`, `name_0002.png`, ...
    PngSequence,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 3] = [ExportFormat::Mp4, ExportFormat::WebM, ExportFormat::PngSequence];

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Mp4 => "MP4 video (H.264)",
            ExportFormat::WebM => "WebM video (VP9)",
            ExportFormat::PngSequence => "PNG image sequence",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Mp4 => "mp4",
            ExportFormat::WebM => "webm",
            ExportFormat::PngSequence => "png",
        }
    }

    /// Video encoders need even dimensions.
    fn needs_even_size(self) -> bool {
        !matches!(self, ExportFormat::PngSequence)
    }
}

#[derive(Debug, Clone)]
pub struct ExportSettings {
    pub path: PathBuf,
    pub format: ExportFormat,
    /// Output size relative to the document size (1.0 = full size).
    pub scale: f32,
    /// First and last frame to export, inclusive.
    pub first_frame: usize,
    pub last_frame: usize,
}

impl ExportSettings {
    /// Output size in pixels for `doc`.
    pub fn output_size(&self, doc: &Document) -> (u32, u32) {
        let mut w = ((doc.width as f32 * self.scale).round() as u32).max(2);
        let mut h = ((doc.height as f32 * self.scale).round() as u32).max(2);
        if self.format.needs_even_size() {
            w += w % 2;
            h += h % 2;
        }
        (w, h)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportState {
    Running { done: usize, total: usize },
    Finished { path: PathBuf, frames: usize },
    Failed(String),
    Cancelled,
}

/// A running (or finished) export. Poll [`ExportHandle::state`].
pub struct ExportHandle {
    state: Arc<Mutex<ExportState>>,
    cancel: Arc<AtomicBool>,
}

impl ExportHandle {
    /// Start exporting `doc` on a background thread.
    pub fn start(doc: Document, settings: ExportSettings) -> ExportHandle {
        let total = settings.last_frame.saturating_sub(settings.first_frame) + 1;
        let state = Arc::new(Mutex::new(ExportState::Running { done: 0, total }));
        let cancel = Arc::new(AtomicBool::new(false));

        let thread_state = state.clone();
        let thread_cancel = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("framebolt-export".into())
            .spawn(move || {
                let progress = |done| {
                    *thread_state.lock().unwrap() = ExportState::Running { done, total };
                };
                let result = run(&doc, &settings, &thread_cancel, progress);
                *thread_state.lock().unwrap() = match result {
                    Ok(()) if thread_cancel.load(Ordering::Relaxed) => ExportState::Cancelled,
                    Ok(()) => ExportState::Finished {
                        path: settings.path.clone(),
                        frames: total,
                    },
                    Err(e) => ExportState::Failed(e),
                };
            });
        if let Err(e) = spawned {
            *state.lock().unwrap() = ExportState::Failed(format!("could not start export: {e}"));
        }

        ExportHandle { state, cancel }
    }

    pub fn state(&self) -> ExportState {
        self.state.lock().unwrap().clone()
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state(), ExportState::Running { .. })
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Formats this build and the installed GStreamer plugins can produce.
pub fn available_formats() -> Vec<(ExportFormat, Result<(), String>)> {
    ExportFormat::ALL
        .into_iter()
        .map(|f| (f, gst_backend::check(f)))
        .collect()
}

/// For a PNG sequence, `name.png` becomes `name_%04d.png`.
#[cfg_attr(target_os = "ios", allow(dead_code))]
fn sequence_pattern(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "frame".into());
    let name = format!("{stem}_%04d.png");
    path.with_file_name(name).to_string_lossy().into_owned()
}

fn run(
    doc: &Document,
    settings: &ExportSettings,
    cancel: &AtomicBool,
    progress: impl Fn(usize),
) -> Result<(), String> {
    if settings.first_frame > settings.last_frame || settings.last_frame >= doc.frame_count {
        return Err("the frame range is outside the animation".into());
    }
    if let Some(dir) = settings.path.parent()
        && !dir.as_os_str().is_empty()
        && !dir.is_dir()
    {
        return Err(format!("the folder {} does not exist", dir.display()));
    }
    gst_backend::encode(doc, settings, cancel, progress)
}

#[cfg(not(target_os = "ios"))]
mod gst_backend {
    use super::*;
    use crate::raster::{render_frame, to_straight_rgba};
    use framebolt_gstreamer::{EncoderConfig, RgbaEncoder, missing_elements};

    /// Encoder chains to try, best first: (elements needed, pipeline tail).
    fn candidates(format: ExportFormat) -> Vec<(&'static [&'static str], &'static str)> {
        match format {
            ExportFormat::Mp4 => vec![
                (
                    &["x264enc", "h264parse", "mp4mux"],
                    "video/x-raw,format=I420 ! x264enc speed-preset=medium psy-tune=animation \
                     pass=quant quantizer=20 ! video/x-h264,profile=high ! h264parse ! mp4mux",
                ),
                (
                    &["openh264enc", "h264parse", "mp4mux"],
                    "video/x-raw,format=I420 ! openh264enc bitrate=8000000 complexity=high ! \
                     h264parse ! mp4mux",
                ),
            ],
            ExportFormat::WebM => vec![
                (
                    &["vp9enc", "webmmux"],
                    "video/x-raw,format=I420 ! vp9enc deadline=1 cpu-used=4 \
                     end-usage=cq cq-level=24 target-bitrate=0 ! webmmux",
                ),
                (
                    &["vp8enc", "webmmux"],
                    "video/x-raw,format=I420 ! vp8enc deadline=1 end-usage=cq cq-level=10 \
                     target-bitrate=8000000 ! webmmux",
                ),
            ],
            ExportFormat::PngSequence => vec![(&["pngenc", "multifilesink"], "pngenc")],
        }
    }

    /// The first chain whose elements are all installed.
    fn usable_chain(format: ExportFormat) -> Result<&'static str, String> {
        let mut all_missing = Vec::new();
        for (elements, chain) in candidates(format) {
            let missing = missing_elements(elements)?;
            if missing.is_empty() {
                return Ok(chain);
            }
            all_missing.extend(missing);
        }
        all_missing.sort();
        all_missing.dedup();
        Err(format!("missing GStreamer plugins: {}", all_missing.join(", ")))
    }

    pub fn check(format: ExportFormat) -> Result<(), String> {
        usable_chain(format).map(|_| ())
    }

    pub fn encode(
        doc: &Document,
        settings: &ExportSettings,
        cancel: &AtomicBool,
        progress: impl Fn(usize),
    ) -> Result<(), String> {
        let chain = usable_chain(settings.format)?;
        let (width, height) = settings.output_size(doc);
        let multifile = settings.format == ExportFormat::PngSequence;
        let location = if multifile {
            sequence_pattern(&settings.path)
        } else {
            settings.path.to_string_lossy().into_owned()
        };

        let result = (|| {
            let mut encoder = RgbaEncoder::start(&EncoderConfig {
                chain,
                multifile,
                location: &location,
                width,
                height,
                fps: doc.fps,
            })?;
            for (i, frame) in (settings.first_frame..=settings.last_frame).enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let pixmap = render_frame(doc, frame, width, height);
                encoder.push(to_straight_rgba(&pixmap))?;
                progress(i + 1);
            }
            encoder.finish()
        })();

        let cancelled = cancel.load(Ordering::Relaxed);
        if (result.is_err() || cancelled) && !multifile {
            // Don't leave a truncated video behind.
            let _ = std::fs::remove_file(&settings.path);
        }
        result
    }
}

#[cfg(target_os = "ios")]
mod gst_backend {
    use super::*;

    const UNAVAILABLE: &str = "export needs GStreamer, which isn't bundled on iOS yet";

    pub fn check(_format: ExportFormat) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }

    pub fn encode(
        _doc: &Document,
        _settings: &ExportSettings,
        _cancel: &AtomicBool,
        _progress: impl Fn(usize),
    ) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_sequence_pattern() {
        assert_eq!(
            sequence_pattern(Path::new("/tmp/walk.png")),
            "/tmp/walk_%04d.png"
        );
    }

    /// Encodes a short animation in every format the installed GStreamer
    /// supports (formats whose plugins are missing are skipped).
    #[test]
    fn exports_real_files() {
        use framebolt_document::{Rgba, Shape, glam::vec2};

        let mut doc = Document::new(160, 90, 12);
        doc.frame_count = 6;
        for f in 0..6 {
            let x = -60.0 + f as f32 * 20.0;
            doc.layers[0].keys.insert(f, Default::default());
            doc.layers[0].drawing_for_edit(f).shapes.push(Shape::ellipse(
                vec2(x - 10.0, -10.0),
                vec2(x + 10.0, 10.0),
                None,
                Some(Rgba([200, 40, 40, 255])),
            ));
        }

        let dir = std::env::temp_dir().join(format!("framebolt-export-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (format, available) in available_formats() {
            if let Err(e) = available {
                eprintln!("skipping {format:?}: {e}");
                continue;
            }
            let path = dir.join(format!("anim.{}", format.extension()));
            let handle = ExportHandle::start(
                doc.clone(),
                ExportSettings {
                    path: path.clone(),
                    format,
                    scale: 1.0,
                    first_frame: 0,
                    last_frame: 5,
                },
            );
            while handle.is_running() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(
                matches!(handle.state(), ExportState::Finished { frames: 6, .. }),
                "{format:?}: {:?}",
                handle.state()
            );
            if format == ExportFormat::PngSequence {
                for i in 1..=6 {
                    assert!(dir.join(format!("anim_{i:04}.png")).is_file(), "frame {i}");
                }
            } else {
                let len = std::fs::metadata(&path).unwrap().len();
                assert!(len > 500, "{format:?} file is only {len} bytes");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn even_sizes_for_video() {
        let doc = Document::new(101, 51, 12);
        let s = ExportSettings {
            path: "x.mp4".into(),
            format: ExportFormat::Mp4,
            scale: 1.0,
            first_frame: 0,
            last_frame: 0,
        };
        assert_eq!(s.output_size(&doc), (102, 52));
    }
}
