use cosmic::cosmic_config::{
    self, cosmic_config_derive::CosmicConfigEntry, Config, CosmicConfigEntry,
};
use serde::{Deserialize, Serialize};

pub const CONFIG_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, CosmicConfigEntry)]
#[version = 1]
pub struct LuminaConfig {
    /// Default Bible translation code used by the instant search bar (e.g., "ESV", "KJV", "ASND").
    pub default_bible_translation: String,

    /// Main lyric / scripture font size on the projector output (in logical pixels).
    pub projector_main_font_size: u16,

    /// Lower-third reference / CCLI footer font size on the projector output.
    pub projector_footer_font_size: u16,

    /// Opacity of the dark readability scrim over looping videos or screen captures (0.0 to 1.0).
    pub video_scrim_opacity: f32,

    /// Automatically loop background motion videos when they reach the end.
    pub loop_background_videos: bool,

    /// Target X/Y offset for the secondary projector window on X11 multi-monitor setups.
    pub projector_x_offset: f32,
    pub projector_y_offset: f32,

    /// Port used by the embedded mobile stage remote WebSocket server.
    pub remote_server_port: u16,
}

impl Default for LuminaConfig {
    fn default() -> Self {
        Self {
            default_bible_translation: "ESV".into(),
            projector_main_font_size: 48,
            projector_footer_font_size: 22,
            video_scrim_opacity: 0.35,
            loop_background_videos: true,
            projector_x_offset: 1920.0,
            projector_y_offset: 0.0,
            remote_server_port: 8484,
        }
    }
}

impl LuminaConfig {
    /// Loads the configuration from `~/.config/cosmic/org.lumina.Presenter/v1/`
    /// or falls back to defaults if this is the first launch.
    pub fn load(app_id: &str) -> (Option<Config>, Self) {
        match Config::new(app_id, CONFIG_VERSION) {
            Ok(config_handler) => {
                let config = match LuminaConfig::get_entry(&config_handler) {
                    Ok(entry) => entry,
                    Err((errors, partial_entry)) => {
                        for err in errors {
                            tracing::warn!("Config load warning (using fallback): {:?}", err);
                        }
                        partial_entry
                    }
                };
                (Some(config_handler), config)
            }
            Err(err) => {
                tracing::error!("Failed to initialize cosmic_config handler: {:?}", err);
                (None, Self::default())
            }
        }
    }
}
