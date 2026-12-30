use cosmic::widget::image::Handle as ImageHandle;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use xcap::{Monitor, Window};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureSource {
    Monitor { id: u32, name: String },
    Window { id: u32, title: String },
}

#[derive(Clone)]
pub struct ScreenCaptureEngine {
    latest_frame: Arc<Mutex<Option<ImageHandle>>>,
    running: Arc<AtomicBool>,
}

impl ScreenCaptureEngine {
    pub fn new() -> Self {
        Self {
            latest_frame: Arc::new(Mutex::new(None)),
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Lists all available monitors and non-minimized windows on Pop!_OS (Wayland/X11).
    pub fn list_sources() -> Vec<CaptureSource> {
        let mut sources = Vec::new();

        if let Ok(monitors) = Monitor::all() {
            for m in monitors {
                if let (Ok(id), Ok(name)) = (m.id(), m.name()) {
                    sources.push(CaptureSource::Monitor { id, name });
                }
            }
        }

        if let Ok(windows) = xcap::Window::all() {
            for win in windows {
                if win.is_minimized().unwrap_or(true) {
                    continue;
                }
                let title = win.title().unwrap_or_default();
                let app_name = win.app_name().unwrap_or_default();

                // Exclude Lumina's own windows from screen-share targets
                if title.is_empty()
                    || title.contains("Lumina")
                    || title.contains("Create Presentation Content")
                    || app_name.eq_ignore_ascii_case("lumina")
                {
                    continue;
                }

                sources.push(CaptureSource::Window {
                    id: win.id().unwrap_or(0),
                    title,
                });
            }
        }

        sources
    }

    /// Starts capturing the chosen monitor or window at ~30 FPS on an OS worker thread.
    pub fn start(&self, source: CaptureSource) {
        self.stop();

        let running = Arc::clone(&self.running);
        running.store(true, Ordering::SeqCst);
        let frame_store = Arc::clone(&self.latest_frame);
        let target_interval = Duration::from_millis(33); // ~30 FPS

        std::thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                let tick_start = Instant::now();

                let captured_rgba = match &source {
                    CaptureSource::Monitor { id, .. } => Monitor::all()
                        .ok()
                        .and_then(|list| list.into_iter().find(|m| m.id().ok() == Some(*id)))
                        .and_then(|m| m.capture_image().ok()),
                    CaptureSource::Window { id, .. } => Window::all()
                        .ok()
                        .and_then(|list| list.into_iter().find(|w| w.id().ok() == Some(*id)))
                        .and_then(|w| w.capture_image().ok()),
                };

                if let Some(rgba_img) = captured_rgba {
                    let (w, h) = rgba_img.dimensions();
                    let handle = ImageHandle::from_rgba(w, h, rgba_img.into_raw());
                    if let Ok(mut guard) = frame_store.lock() {
                        *guard = Some(handle);
                    }
                }

                let elapsed = tick_start.elapsed();
                if elapsed < target_interval {
                    std::thread::sleep(target_interval - elapsed);
                }
            }
        });
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.latest_frame.lock() {
            *guard = None;
        }
    }

    pub fn current_frame(&self) -> Option<ImageHandle> {
        self.latest_frame.lock().ok().and_then(|g| g.clone())
    }
}
