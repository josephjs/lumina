use crate::config::LuminaConfig;
use crate::db::sword::SwordModuleInfo;
use crate::db::{BibleVerse, LuminaDb, SearchHit};
use crate::media::{BackgroundAnimation, BackgroundStyle, CaptureSource, ProceduralBackground};
use cosmic::iced::Size;
use cosmic::iced::keyboard::Key;
use cosmic::iced::window::Id as WindowId;
use cosmic::widget::text_editor;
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
    Bible,
}

/// Tabs inside the dedicated Content Creator window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CreatorTab {
    #[default]
    Song,
    Preaching,
    BibleVerse,
    Timer,
    Background,
}

/// A single slide inside the presentation-style Song Creator.
#[derive(Debug)]
pub struct SongDraftSlide {
    pub label: String,
    pub content: text_editor::Content,
}

impl SongDraftSlide {
    pub fn new(label: impl Into<String>, initial_text: &str) -> Self {
        Self {
            label: label.into(),
            content: text_editor::Content::with_text(initial_text),
        }
    }
}

/// A single slide inside the presentation-style Preaching Creator.
#[derive(Debug)]
pub struct SermonDraftSlide {
    pub heading: String,
    pub content: text_editor::Content,
}

impl SermonDraftSlide {
    pub fn new(heading: impl Into<String>, initial_text: &str) -> Self {
        Self {
            heading: heading.into(),
            content: text_editor::Content::with_text(initial_text),
        }
    }
}

/// Represents the active content sent to the projector output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideContent {
    pub title: String,
    pub body: String,
    pub footer: String,
    pub source_key: Option<String>,
}

impl Default for SlideContent {
    fn default() -> Self {
        Self {
            title: "No Slide Selected".into(),
            body: String::new(),
            footer: String::new(),
            source_key: None,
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

    // Presentation-Style Song Creator Actions
    SetCreatorTab(CreatorTab),
    CreatorSongTitleChanged(String),
    CreatorSongAuthorChanged(String),
    CreatorSongCcliChanged(String),
    SelectSongDraftSlide(usize),
    AddSongDraftSlide(String),
    DuplicateSongDraftSlide(usize),
    RemoveSongDraftSlide(usize),
    MoveSongDraftSlideUp(usize),
    MoveSongDraftSlideDown(usize),
    SongDraftLabelChanged(String),
    SongDraftEditorAction(text_editor::Action),
    SaveCreatedSong,

    // Presentation-Style Preaching Creator Actions
    CreatorSermonTitleChanged(String),
    CreatorSermonSpeakerChanged(String),
    SelectSermonDraftSlide(usize),
    AddSermonDraftSlide,
    DuplicateSermonDraftSlide(usize),
    RemoveSermonDraftSlide(usize),
    MoveSermonDraftSlideUp(usize),
    MoveSermonDraftSlideDown(usize),
    SermonDraftHeadingChanged(String),
    SermonDraftEditorAction(text_editor::Action),
    SaveCreatedSermon,
    CaptureSourcesReady(Vec<CaptureSource>),

    ContentCreated(Result<(String, Vec<SlideContent>), String>),

    // Countdown Timer Controls
    CreatorTimerLabelChanged(String),
    CreatorTimerMinutesChanged(String),
    CreatorTimerSecondsChanged(String),
    StartCountdownTimer,
    StopCountdownTimer,
    TimerTick,

    // Quick Access Shortcuts for Backgrounds & Timers
    OpenCreatorOnTab(CreatorTab),
    StartQuickTimer(u64), // duration in seconds (e.g., 300 = 5m, 600 = 10m)
    ApplyQuickBgPreset(ProceduralBackground),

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
    VideoSelected(Result<PathBuf, String>),
    StopBackgroundMedia,
    RefreshCaptureSources,
    StartScreenCapture(CaptureSource),
    TogglePauseVideo,
    ClearAll,

    // Config & Settings
    ConfigUpdated(LuminaConfig),
    SetProjectorFontSize(u16),
    SetDefaultTranslation(String),
    ToggleLoopVideos(bool),

    // Global Keyboard Shortcuts
    KeyPressed(Key),

    // Professional Motion & Gradient Background Designer
    SetBgStyle(BackgroundStyle),
    SetBgAnimation(BackgroundAnimation),
    SetBgActiveStop(usize), // 0 = Primary, 1 = Secondary, 2 = Accent
    SetBgStopRed(u8),
    SetBgStopGreen(u8),
    SetBgStopBlueChanged(u8),
    SetBgAngle(f32),
    SetBgSpeed(f32),
    SetBgVignette(f32),
    LoadBgPreset(ProceduralBackground),
    ApplyProceduralBackground,
    BackgroundAnimationTick,

    // Edit & Update Existing Library Items (Songs, Sermons, Bible Verses)
    EditSongRequested(i64),
    SongLoadedForEdit(Result<(i64, String, String, String, Vec<(String, String)>), String>),
    CancelSongEdit,

    EditSermonRequested(i64),
    SermonLoadedForEdit(Result<(i64, String, String, Vec<(String, String)>), String>),
    CancelSermonEdit,

    CreatorVerseEditorAction(text_editor::Action),
    SaveUpdatedBibleVerse,
    CancelBibleVerseEdit,

    ContentUpdated(Result<(String, String, Vec<SlideContent>), String>),

    SplitBibleVerseIntoTwo,

    FullSongLoadedForService(Result<Vec<SlideContent>, String>),

    // Service Playlist & Live Presentation Controls
    ClearServiceDeck,
    ProceduralFrameReady(Option<cosmic::widget::image::Handle>),

    // Settings Library Import & Export
    ExportLibraryClicked,
    ExportLibraryCompleted(Result<String, String>),

    // Bottom Drawer Bible Browser & BibleTime SWORD Integration
    BibleMetadataLoaded(Result<(Vec<String>, Vec<String>), String>),
    SelectBibleBook(String),
    SelectBibleChapter(i64),
    BibleChapterLoaded(Result<(Vec<i64>, Vec<BibleVerse>), String>),
    PresentVerseImmediately(BibleVerse),
    SelectSwordTranslation(SwordModuleInfo),
    SwordTranslationReady(Result<String, String>),
}
