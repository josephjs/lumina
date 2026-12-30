pub mod background;
pub mod capture;
pub mod video;

pub use background::{
    BackgroundAnimation, BackgroundStyle, ProceduralBackground, built_in_presets,
};
pub use capture::{CaptureSource, ScreenCaptureEngine};
pub use video::VideoPlayer;
