mod app;
mod config;
mod db;
mod media;
mod remote;
mod ui;

#[tokio::main]
async fn main() -> cosmic::iced::Result {
    let settings = cosmic::app::Settings::default();

    cosmic::app::run::<app::LuminaApp>(settings, ())
}
