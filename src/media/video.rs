use cosmic::widget::image::Handle as ImageHandle;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

#[derive(Clone)]
pub struct VideoPlayer {
    pipeline: gst::Element,
    latest_frame: Arc<Mutex<Option<ImageHandle>>>,
    is_looping: Arc<AtomicBool>,
}

impl VideoPlayer {
    /// Initializes GStreamer and prepares a hardware-accelerated playback pipeline.
    pub fn new() -> Result<Self, String> {
        gst::init().map_err(|e| format!("Failed to initialize GStreamer: {e}"))?;

        let pipeline = gst::ElementFactory::make("playbin")
            .build()
            .map_err(|e| format!("Failed to create playbin: {e}"))?;

        // Build custom video sink bin: videoconvert -> RGBA caps -> appsink
        let sink_bin = gst::Bin::new();
        let convert = gst::ElementFactory::make("videoconvert")
            .build()
            .map_err(|e| e.to_string())?;
        let appsink = gst_app::AppSink::builder()
            .caps(
                &gst_video::VideoCapsBuilder::new()
                    .format(gst_video::VideoFormat::Rgba)
                    .build(),
            )
            .drop(true)
            .max_buffers(2)
            .build();

        sink_bin
            .add_many([&convert, appsink.upcast_ref()])
            .map_err(|e| e.to_string())?;
        convert.link(&appsink).map_err(|e| e.to_string())?;

        let sink_pad = convert.static_pad("sink").ok_or("Missing sink pad")?;
        let ghost_pad = gst::GhostPad::with_target(&sink_pad).map_err(|e| e.to_string())?;
        sink_bin.add_pad(&ghost_pad).map_err(|e| e.to_string())?;

        pipeline.set_property("video-sink", &sink_bin);

        let latest_frame = Arc::new(Mutex::new(None));
        let is_looping = Arc::new(AtomicBool::new(true));

        // Pull RGBA frames from appsink whenever GStreamer decodes a frame
        let frame_store = Arc::clone(&latest_frame);
        appsink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                    let caps = sample.caps().ok_or(gst::FlowError::Error)?;
                    let info =
                        gst_video::VideoInfo::from_caps(caps).map_err(|_| gst::FlowError::Error)?;

                    let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
                    let handle = ImageHandle::from_rgba(
                        info.width(),
                        info.height(),
                        map.as_slice().to_vec(),
                    );

                    if let Ok(mut guard) = frame_store.lock() {
                        *guard = Some(handle);
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );

        // Background bus watcher for seamless video looping (e.g., worship motion backgrounds)
        let bus = pipeline.bus().ok_or("Pipeline missing bus")?;
        let pipe_weak = pipeline.downgrade();
        let loop_flag = Arc::clone(&is_looping);
        std::thread::spawn(move || {
            for msg in bus.iter_timed(gst::ClockTime::NONE) {
                if let gst::MessageView::Eos(_) = msg.view() {
                    if loop_flag.load(Ordering::Relaxed) {
                        if let Some(pipe) = pipe_weak.upgrade() {
                            let _ = pipe.seek_simple(
                                gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                                gst::ClockTime::ZERO,
                            );
                        }
                    }
                }
            }
        });

        Ok(Self {
            pipeline,
            latest_frame,
            is_looping,
        })
    }

    pub fn load_and_play(&self, path: impl AsRef<Path>, loop_video: bool) -> Result<(), String> {
        self.stop();
        self.is_looping.store(loop_video, Ordering::Relaxed);

        let abs_path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        let uri = format!("file://{}", abs_path.to_string_lossy());
        self.pipeline.set_property("uri", &uri);
        self.play()
    }

    pub fn play(&self) -> Result<(), String> {
        self.pipeline
            .set_state(gst::State::Playing)
            .map(|_| ())
            .map_err(|e| format!("GStreamer Play error: {e:?}"))
    }

    pub fn pause(&self) {
        let _ = self.pipeline.set_state(gst::State::Paused);
    }

    pub fn stop(&self) {
        let _ = self.pipeline.set_state(gst::State::Null);
        if let Ok(mut guard) = self.latest_frame.lock() {
            *guard = None;
        }
    }

    /// Returns the most recent decoded RGBA frame for `projector::view`.
    pub fn current_frame(&self) -> Option<ImageHandle> {
        self.latest_frame.lock().ok().and_then(|g| g.clone())
    }

    pub fn frame_tick_interval() -> Duration {
        Duration::from_millis(16) // ~60 FPS UI refresh poll
    }
}
