use crate::config::LuminaConfig;
use crate::db::{LuminaDb, SearchHit};
use crate::media::CaptureSource;
use cosmic::iced::keyboard::Key;
use cosmic::iced::window::Id as WindowId;
use cosmic::iced::{Color, Size};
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

/// Tabs inside the dedicated Content Creator window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CreatorTab {
    #[default]
    Song,
    Preaching,
    Timer,
    Background,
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
            title: "No Slide Selected".into(),
            body: String::new(),
            footer: String::new(),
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
    ToggleCreatorWindow,
    CreatorWindowOpened(WindowId),
    WindowClosed(WindowId),
    WindowOpened(WindowId),
    MonitorSizeFetched(WindowId, Option<Size>),

    // Content Creator Window Inputs & Actions
    SetCreatorTab(CreatorTab),
    CreatorSongTitleChanged(String),
    CreatorSongAuthorChanged(String),
    CreatorSongCcliChanged(String),
    CreatorSongLyricsChanged(String),
    SaveCreatedSong,
    CreatorSermonTitleChanged(String),
    CreatorSermonSpeakerChanged(String),
    CreatorSermonBodyChanged(String),
    SaveCreatedSermon,
    ContentCreated(Result<(String, Vec<SlideContent>), String>),

    // Countdown Timer Controls
    CreatorTimerLabelChanged(String),
    CreatorTimerMinutesChanged(String),
    CreatorTimerSecondsChanged(String),
    StartCountdownTimer,
    StopCountdownTimer,
    TimerTick,

    // Solid Background Creator Controls
    SetSolidBackground(Option<Color>),
    CreatorBgRedChanged(u8),
    CreatorBgGreenChanged(u8),
    CreatorBgBlueChanged(u8),
    ApplyCustomSolidBackground,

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
