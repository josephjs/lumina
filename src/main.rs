mod app;
mod config;
mod db;
mod media;
mod remote;
mod ui;

use std::path::PathBuf;
use std::sync::OnceLock;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

pub static TOKIO_HANDLE: OnceLock<tokio::runtime::Handle> = OnceLock::new();

fn init_logging() -> tracing_appender::non_blocking::WorkerGuard {
    let log_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("lumina")
        .join("logs");

    let _ = std::fs::create_dir_all(&log_dir);

    let file_appender = tracing_appender::rolling::daily(&log_dir, "lumina.log");
    let (non_blocking_file, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("lumina=info,winit_wayland=error,iced_futures=error,calloop=error,warn")
    });

    tracing_subscriber::registry()
        .with(env_filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stdout)
                .with_target(true),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(non_blocking_file)
                .with_ansi(false)
                .with_target(true),
        )
        .init();

    tracing::info!("Lumina logging initialized in {}", log_dir.display());
    guard
}

fn main() -> cosmic::iced::Result {
    // Prefer native Wayland/EGL for GStreamer so it skips legacy X11 DRI2 probing on XWayland
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if std::env::var_os("GST_GL_WINDOW").is_none() {
            unsafe { std::env::set_var("GST_GL_WINDOW", "wayland") };
        }
        if std::env::var_os("GST_GL_PLATFORM").is_none() {
            unsafe { std::env::set_var("GST_GL_PLATFORM", "egl") };
        }
    }
    // initialize logging
    let _log_guard = init_logging();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    let _ = TOKIO_HANDLE.set(rt.handle().clone());
    let _guard = rt.enter();

    let settings = cosmic::app::Settings::default();
    cosmic::app::run::<app::LuminaApp>(settings, ())
}
