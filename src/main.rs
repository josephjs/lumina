mod app;
mod config;
mod db;
mod media;
mod remote;
mod ui;

use std::sync::OnceLock;

pub static TOKIO_HANDLE: OnceLock<tokio::runtime::Handle> = OnceLock::new();

fn main() -> cosmic::iced::Result {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    let _ = TOKIO_HANDLE.set(rt.handle().clone());
    let _guard = rt.enter();

    let settings = cosmic::app::Settings::default();
    cosmic::app::run::<app::LuminaApp>(settings, ())
}
