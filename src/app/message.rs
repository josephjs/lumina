use crate::config::LuminaConfig;
use crate::db::{LuminaDb, SearchHit};
use crate::media::CaptureSource;
use cosmic::iced::Size;
use cosmic::iced::keyboard::Key;
use cosmic::iced::window::Id as WindowId;
use std::path::PathBuf;

/// Top navigation modes inspired by FreeShow's mode bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TopMode {
    #[default]
    Show,
    Settings,
}

/// Filter tabs inside the bottom Songs & Sermons resource drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Songs,
    Sermons,
}

/// Represents the active content sent to the projector output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideContent {
    pub title: String,
    pub body: String,
    pub footer: String,
}

impl Default for SlideContent {
    fn default() -> Self {
        Self {
            title: "Welcome to Lumina".into(),
            body: "Search for a song, scripture, or preaching slide to begin.".into(),
            footer: "Lumina v0.1.0".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    // UI Navigation & Drawer Filters
    SetTopMode(TopMode),
    SetLibraryFilter(LibraryFilter),

    // Multi-Window Lifecycle
    ToggleProjectorWindow,
    ProjectorWindowOpened(WindowId),
    WindowClosed(WindowId),
    WindowOpened(WindowId),
    MonitorSizeFetched(WindowId, Option<Size>),

    // Database & Search
    DatabaseReady(Result<LuminaDb, String>),
    SearchQueryChanged(String),
    SearchResultsReady(Vec<SearchHit>),
    AddSearchHitToService(SearchHit),
    ImportContentClicked,
    ImportCompleted(Result<String, String>),

    // Service Playlist & Live Presentation Controls
    SelectSlide(usize),
    RemoveSlide(usize),
    MoveSlideUp(usize),
    MoveSlideDown(usize),
    NextSlide,
    PreviousSlide,
    ToggleBlackout,
    ToggleClearText,

    // Video Playback & Screen Capture
    MediaFrameTick,
    OpenVideoBackgroundClicked,
    VideoSelected(Option<PathBuf>),
    StopBackgroundMedia,
    RefreshCaptureSources,
    StartScreenCapture(CaptureSource),

    // Config & Settings
    ConfigUpdated(LuminaConfig),
    SetProjectorFontSize(u16),
    SetDefaultTranslation(String),
    ToggleLoopVideos(bool),

    // Global Keyboard Shortcuts
    KeyPressed(Key),
}
