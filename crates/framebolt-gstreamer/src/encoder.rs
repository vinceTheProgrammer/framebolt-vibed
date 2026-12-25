//! Encoding raw RGBA frames with a GStreamer pipeline:
//! `appsrc ! videoconvert ! <chain> ! filesink|multifilesink`.

use gstreamer as gst;
use gstreamer::prelude::*;

/// Elements every encoder pipeline needs besides its chain.
const BASE_ELEMENTS: [&str; 2] = ["appsrc", "videoconvert"];

/// Which of `elements` (plus the base elements) are not installed.
pub fn missing_elements(elements: &[&str]) -> Result<Vec<String>, String> {
    init()?;
    Ok(elements
        .iter()
        .chain(BASE_ELEMENTS.iter())
        .filter(|e| gst::ElementFactory::find(e).is_none())
        .map(|e| e.to_string())
        .collect())
}

fn init() -> Result<(), String> {
    gst::init().map_err(|e| format!("GStreamer could not start: {e}"))
}

pub struct EncoderConfig<'a> {
    /// Pipeline fragment between `videoconvert` and the sink, e.g.
    /// `"x264enc ! h264parse ! mp4mux"`.
    pub chain: &'a str,
    /// Write one file per buffer (`location` is then a printf pattern such
    /// as `frame_%04d.png`) instead of a single file.
    pub multifile: bool,
    pub location: &'a str,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

/// A running encoder. Push straight (non-premultiplied) RGBA frames, then
/// call [`RgbaEncoder::finish`].
pub struct RgbaEncoder {
    pipeline: gst::Pipeline,
    src: gst::Element,
    bus: gst::Bus,
    frame_duration: gst::ClockTime,
    frames: u64,
    frame_bytes: usize,
}

impl RgbaEncoder {
    pub fn start(config: &EncoderConfig) -> Result<RgbaEncoder, String> {
        init()?;
        let sink = if config.multifile { "multifilesink" } else { "filesink" };
        let description = format!(
            "appsrc name=src ! videoconvert ! {} ! {sink} name=sink",
            config.chain
        );
        let pipeline = gst::parse::launch(&description)
            .map_err(|e| format!("could not build the GStreamer pipeline: {e}"))?
            .downcast::<gst::Pipeline>()
            .map_err(|_| "GStreamer did not return a pipeline".to_string())?;

        let fps = config.fps.max(1);
        let src = pipeline.by_name("src").expect("named in description");
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "RGBA")
            .field("width", config.width as i32)
            .field("height", config.height as i32)
            .field("framerate", gst::Fraction::new(fps as i32, 1))
            .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
            .build();
        let frame_bytes = config.width as usize * config.height as usize * 4;
        src.set_property("caps", &caps);
        src.set_property_from_str("format", "time");
        // Block when the encoder falls behind, so memory stays bounded.
        src.set_property("block", true);
        src.set_property("max-bytes", (frame_bytes as u64 * 4).max(1));

        let sink = pipeline.by_name("sink").expect("named in description");
        sink.set_property("location", config.location);
        if config.multifile {
            // Number files from 1 rather than 0.
            sink.set_property("index", 1i32);
        }

        let bus = pipeline.bus().expect("pipelines have a bus");
        if pipeline.set_state(gst::State::Playing).is_err() {
            let err = bus_error(&bus).unwrap_or_else(|| "GStreamer could not start encoding".into());
            let _ = pipeline.set_state(gst::State::Null);
            return Err(err);
        }

        Ok(RgbaEncoder {
            pipeline,
            src,
            bus,
            frame_duration: gst::ClockTime::SECOND
                .mul_div_floor(1, fps as u64)
                .expect("fps > 0"),
            frames: 0,
            frame_bytes,
        })
    }

    pub fn push(&mut self, rgba: Vec<u8>) -> Result<(), String> {
        if rgba.len() != self.frame_bytes {
            return Err(format!(
                "frame has {} bytes, expected {}",
                rgba.len(),
                self.frame_bytes
            ));
        }
        if let Some(err) = bus_error(&self.bus) {
            return Err(err);
        }
        let mut buffer = gst::Buffer::from_mut_slice(rgba);
        {
            let buffer = buffer.get_mut().expect("new buffer is writable");
            buffer.set_pts(self.frame_duration * self.frames);
            buffer.set_duration(self.frame_duration);
        }
        let flow = self
            .src
            .emit_by_name::<gst::FlowReturn>("push-buffer", &[&buffer]);
        if flow != gst::FlowReturn::Ok {
            return Err(bus_error(&self.bus).unwrap_or_else(|| {
                format!("GStreamer refused frame {}: {flow:?}", self.frames + 1)
            }));
        }
        self.frames += 1;
        Ok(())
    }

    /// Signal the end of the stream and wait for the file to be written.
    pub fn finish(self) -> Result<(), String> {
        let _ = self.src.emit_by_name::<gst::FlowReturn>("end-of-stream", &[]);
        let result = match self.bus.timed_pop_filtered(
            gst::ClockTime::from_seconds(120),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        ) {
            Some(msg) => match msg.view() {
                gst::MessageView::Error(err) => Err(describe(err)),
                _ => Ok(()),
            },
            None => Err("timed out waiting for the encoder to finish".into()),
        };
        let _ = self.pipeline.set_state(gst::State::Null);
        result
    }
}

impl Drop for RgbaEncoder {
    fn drop(&mut self) {
        // Stops the pipeline when an export is abandoned (no-op after finish).
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn bus_error(bus: &gst::Bus) -> Option<String> {
    while let Some(msg) = bus.pop_filtered(&[gst::MessageType::Error]) {
        if let gst::MessageView::Error(err) = msg.view() {
            return Some(describe(err));
        }
    }
    None
}

fn describe(err: &gst::message::Error) -> String {
    let source = err
        .src()
        .map(|s| s.path_string().to_string())
        .unwrap_or_default();
    match err.debug() {
        Some(debug) => format!("{} ({source}): {debug}", err.error()),
        None => format!("{} ({source})", err.error()),
    }
}
