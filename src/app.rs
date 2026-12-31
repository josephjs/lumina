mod message;
mod update;

use cosmic::widget::text_editor::Content;
pub use message::{
    CreatorTab, LibraryFilter, Message, SermonDraftSlide, SlideContent, SongDraftSlide, TopMode,
};

use crate::config::{CONFIG_VERSION, LuminaConfig};
use crate::db::{BibleVerse, LuminaDb, SearchHit, SwordModuleInfo, discover_sword_modules};
use crate::media::{CaptureSource, ProceduralBackground, ScreenCaptureEngine, VideoPlayer};
use crate::remote::{RemoteCommand, RemoteServer, RemoteStateSnapshot};
use crate::ui::projector;

use cosmic::Element;
use cosmic::app::{Core, Task};
use cosmic::cosmic_config::{self, Config};
use cosmic::iced::futures::SinkExt;
use cosmic::iced::keyboard::{self};
use cosmic::iced::window::{self, Id as WindowId};
use cosmic::iced::{Color, Event, Subscription};
use cosmic::widget::{self, qr_code};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::mpsc;

pub struct LuminaApp {
    pub(crate) core: Core,
    pub(crate) operator_window_id: Option<WindowId>,
    pub(crate) projector_window_id: Option<WindowId>,
    pub(crate) creator_window_id: Option<WindowId>,
    pub(crate) did_initial_maximize: bool,

    // UI Mode & Drawer State
    pub(crate) top_mode: TopMode,
    pub(crate) library_filter: LibraryFilter,

    // Presentation-Style Content Creator State
    pub(crate) creator_tab: CreatorTab,
    pub(crate) creator_song_title: String,
    pub(crate) creator_song_author: String,
    pub(crate) creator_song_ccli: String,
    pub(crate) creator_song_slides: Vec<SongDraftSlide>,
    pub(crate) creator_song_active_idx: usize,

    pub(crate) creator_sermon_title: String,
    pub(crate) creator_sermon_speaker: String,
    pub(crate) creator_sermon_slides: Vec<SermonDraftSlide>,
    pub(crate) creator_sermon_active_idx: usize,

    // Countdown Timer State
    pub(crate) creator_timer_label: String,
    pub(crate) creator_timer_minutes: String,
    pub(crate) creator_timer_seconds: String,
    pub(crate) timer_remaining_secs: Option<u64>,
    pub(crate) timer_slide_index: Option<usize>,

    // Custom Solid Background State
    pub(crate) solid_background: Option<Color>,

    // Persistent Configuration
    pub(crate) config_handler: Option<Config>,
    pub(crate) config: LuminaConfig,

    // Database & Instant Search
    pub(crate) db: Option<LuminaDb>,
    pub(crate) search_query: String,
    pub(crate) search_results: Vec<SearchHit>,
    pub(crate) status_banner: Option<String>,

    // Active Service Deck
    pub(crate) slides: Vec<SlideContent>,
    pub(crate) current_index: usize,
    pub(crate) is_blackout: bool,
    pub(crate) is_text_cleared: bool,

    // Background Video & Screen Capture
    pub(crate) video_player: Option<VideoPlayer>,
    pub(crate) capture_engine: ScreenCaptureEngine,
    pub(crate) capture_sources: Vec<CaptureSource>,
    pub(crate) media_active: bool,
    pub(crate) is_video_paused: bool,
    pub(crate) bg_render_in_flight: bool,

    // Mobile Stage Remote
    pub(crate) remote_server: RemoteServer,
    pub(crate) remote_rx: Arc<Mutex<Option<mpsc::UnboundedReceiver<RemoteCommand>>>>,
    pub(crate) qr_data: Option<qr_code::Data>,

    // video player related
    pub(crate) cached_video_frame: Option<widget::image::Handle>,

    // Professional Procedural / Motion Background State
    pub(crate) draft_bg: ProceduralBackground,
    pub(crate) draft_bg_stop_index: usize,
    pub(crate) draft_bg_preview_frame: Option<cosmic::widget::image::Handle>,
    pub(crate) active_procedural_bg: Option<ProceduralBackground>,
    pub(crate) procedural_bg_frame: Option<cosmic::widget::image::Handle>,
    pub(crate) bg_anim_elapsed_secs: f32,

    // Active Edit Targets (None = Creating New, Some(id) = Updating Existing)
    pub(crate) editing_song_id: Option<i64>,
    pub(crate) editing_sermon_id: Option<i64>,
    pub(crate) editing_verse: Option<crate::db::BibleVerse>,
    pub(crate) creator_verse_content: cosmic::widget::text_editor::Content,

    // Bottom Drawer Bible Browser & BibleTime SWORD Modules
    pub(crate) sword_modules: Vec<SwordModuleInfo>,
    pub(crate) bible_translations: Vec<String>,
    pub(crate) bible_books: Vec<String>,
    pub(crate) selected_bible_book: String,
    pub(crate) bible_chapters: Vec<i64>,
    pub(crate) selected_bible_chapter: i64,
    pub(crate) bible_chapter_verses: Vec<BibleVerse>,
}

impl cosmic::Application for LuminaApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    // Lumina application ID
    const APP_ID: &'static str = "org.lumina.Presenter";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        vec![cosmic::widget::text::title4("Lumina").into()]
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let operator_window_id = core.main_window_id();

        let (config_handler, config) = LuminaConfig::load(Self::APP_ID);

        let (remote_server, remote_rx) = RemoteServer::start(config.remote_server_port);
        let qr_data = qr_code::Data::new(&remote_server.connect_url).ok();
        let remote_rx = Arc::new(Mutex::new(Some(remote_rx)));

        let video_player = VideoPlayer::new().ok();
        let capture_engine = ScreenCaptureEngine::new();
        let capture_sources = Vec::new();

        let db_task = Task::perform(
            async move {
                crate::TOKIO_HANDLE
                    .get()
                    .expect("Tokio runtime not initialized")
                    .spawn(async move {
                        let data_dir = dirs::data_local_dir()
                            .unwrap_or_else(|| PathBuf::from("."))
                            .join("lumina");
                        let _ = tokio::fs::create_dir_all(&data_dir).await;
                        let db_path = data_dir.join("lumina.db");

                        LuminaDb::connect(db_path)
                            .await
                            .map_err(|e| format!("Database error: {e}"))
                    })
                    .await
                    .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
            },
            |res| cosmic::Action::App(Message::DatabaseReady(res)),
        );

        let app = Self {
            core,
            operator_window_id,
            projector_window_id: None,
            creator_window_id: None,
            did_initial_maximize: false,
            top_mode: TopMode::Show,
            library_filter: LibraryFilter::All,
            creator_tab: CreatorTab::Song,
            creator_song_title: String::new(),
            creator_song_author: String::new(),
            creator_song_ccli: String::new(),
            creator_song_slides: vec![SongDraftSlide::new("Verse 1", "")],
            creator_song_active_idx: 0,
            creator_sermon_title: String::new(),
            creator_sermon_speaker: String::new(),
            creator_sermon_slides: vec![SermonDraftSlide::new("Point 1", "")],
            creator_sermon_active_idx: 0,
            creator_timer_label: "Service Starts In".into(),
            creator_timer_minutes: "5".into(),
            creator_timer_seconds: "00".into(),
            timer_remaining_secs: None,
            timer_slide_index: None,
            solid_background: None,
            config_handler,
            config,
            db: None,
            search_query: String::new(),
            search_results: Vec::new(),
            status_banner: None,
            slides: Vec::new(),
            current_index: 0,
            is_blackout: false,
            is_text_cleared: false,
            video_player,
            capture_engine,
            capture_sources,
            media_active: false,
            remote_server,
            remote_rx,
            qr_data,
            is_video_paused: false,
            cached_video_frame: None,
            draft_bg: ProceduralBackground::default(),
            draft_bg_stop_index: 0,
            draft_bg_preview_frame: None,
            active_procedural_bg: None,
            procedural_bg_frame: None,
            bg_anim_elapsed_secs: 0.0,
            editing_song_id: None,
            editing_sermon_id: None,
            creator_verse_content: Content::new(),
            editing_verse: None,
            bg_render_in_flight: false,
            sword_modules: discover_sword_modules(),
            bible_translations: Vec::new(),
            bible_books: Vec::new(),
            selected_bible_book: String::new(),
            bible_chapters: Vec::new(),
            selected_bible_chapter: 1,
            bible_chapter_verses: Vec::new(),
        };

        let maximize_task = if let Some(id) = operator_window_id {
            cosmic::command::maximize(id, true)
        } else {
            Task::none()
        };

        app.sync_remote_state();
        (app, Task::batch([db_task, maximize_task]))
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        self.handle_message(message)
    }

    fn view(&self) -> Element<'_, Self::Message> {
        self.view_operator()
    }

    fn view_window(&self, id: WindowId) -> Element<'_, Self::Message> {
        if Some(id) == self.projector_window_id {
            static EMPTY_SLIDE: OnceLock<SlideContent> = OnceLock::new();
            let active_slide = self
                .slides
                .get(self.current_index)
                .unwrap_or_else(|| EMPTY_SLIDE.get_or_init(SlideContent::default));

            projector::view(
                active_slide,
                self.current_background_frame(),
                self.solid_background,
                self.config.clone(),
                self.is_blackout,
                self.is_text_cleared,
            )
        } else if Some(id) == self.creator_window_id {
            self.view_creator_window()
        } else {
            self.view_operator()
        }
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        let window_events = window::close_events().map(Message::WindowClosed);
        let window_open_events = window::open_events().map(Message::WindowOpened);

        let key_events = cosmic::iced::event::listen_with(|event, _status, _id| match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                Some(Message::KeyPressed(key))
            }
            _ => None,
        });

        // 1. ~60 FPS repaint tick using iced's native window frame subscription
        let media_tick = if self.media_active && !self.is_video_paused {
            Subscription::run_with("lumina-media-playback", |_| {
                cosmic::iced::stream::channel(
                    150,
                    |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                        let handle = crate::TOKIO_HANDLE.get().unwrap().clone();
                        loop {
                            handle
                                .spawn(async move {
                                    tokio::time::sleep(Duration::from_millis(66)).await;
                                })
                                .await
                                .ok();
                            if output.send(Message::MediaFrameTick).await.is_err() {
                                break;
                            }
                        }
                    },
                )
            })
        } else {
            Subscription::none()
        };

        // 2. 1-second countdown timer tick using tokio::time::interval
        let timer_tick = if self.timer_remaining_secs.is_some() {
            Subscription::run_with("lumina-countdown-timer", |_| {
                cosmic::iced::stream::channel(
                    50,
                    |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                        let handle = crate::TOKIO_HANDLE.get().unwrap().clone();
                        loop {
                            handle
                                .spawn(async move {
                                    tokio::time::sleep(Duration::from_secs(1)).await;
                                })
                                .await
                                .ok();
                            if output.send(Message::TimerTick).await.is_err() {
                                break;
                            }
                        }
                    },
                )
            })
        } else {
            Subscription::none()
        };

        let is_bg_animating = self
            .active_procedural_bg
            .as_ref()
            .map(|bg| bg.is_animated())
            .unwrap_or(false);

        // In src/app.rs inside subscription(&self):
        let bg_anim_tick = if is_bg_animating {
            Subscription::run_with("lumina-bg-animation", |_| {
                cosmic::iced::stream::channel(
                    120,
                    |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                        let handle = crate::TOKIO_HANDLE.get().unwrap().clone();
                        loop {
                            handle
                                .spawn(async move {
                                    tokio::time::sleep(Duration::from_millis(100)).await;
                                })
                                .await
                                .ok();
                            if output.send(Message::BackgroundAnimationTick).await.is_err() {
                                break;
                            }
                        }
                    },
                )
            })
        } else {
            Subscription::none()
        };

        struct RemoteRxHandle(Arc<Mutex<Option<mpsc::UnboundedReceiver<RemoteCommand>>>>);

        impl std::hash::Hash for RemoteRxHandle {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                "lumina-remote-ws".hash(state);
            }
        }

        let rx_holder = RemoteRxHandle(Arc::clone(&self.remote_rx));
        let remote_sub = Subscription::run_with(rx_holder, |handle| {
            let rx_holder = Arc::clone(&handle.0);
            cosmic::iced::stream::channel(
                80,
                move |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                    let maybe_rx = rx_holder.lock().ok().and_then(|mut g| g.take());
                    if let Some(mut rx) = maybe_rx {
                        while let Some(cmd) = rx.recv().await {
                            let msg = match cmd {
                                RemoteCommand::NextSlide => Message::NextSlide,
                                RemoteCommand::PreviousSlide => Message::PreviousSlide,
                                RemoteCommand::ToggleBlackout => Message::ToggleBlackout,
                                RemoteCommand::ToggleClearText => Message::ToggleClearText,
                            };
                            let _ = output.send(msg).await;
                        }
                    }
                    std::future::pending::<()>().await;
                },
            )
        });

        let config_sub = cosmic_config::config_subscription::<_, LuminaConfig>(
            "lumina-config-watcher",
            Self::APP_ID.into(),
            CONFIG_VERSION,
        )
        .map(|update| Message::ConfigUpdated(update.config));
        Subscription::batch([
            cosmic::iced::window::close_events().map(Message::WindowClosed),
            cosmic::iced::window::open_events().map(Message::WindowOpened),
            window_events,
            window_open_events,
            key_events,
            media_tick,
            timer_tick,
            remote_sub,
            config_sub,
            bg_anim_tick,
        ])
    }
}
impl LuminaApp {
    pub(crate) fn current_background_frame(&self) -> Option<widget::image::Handle> {
        self.capture_engine
            .current_frame()
            .or_else(|| self.cached_video_frame.clone())
            .or_else(|| self.procedural_bg_frame.clone())
    }

    pub(crate) fn sync_remote_state(&self) {
        static EMPTY_SLIDE: OnceLock<SlideContent> = OnceLock::new();
        let slide = self
            .slides
            .get(self.current_index)
            .unwrap_or_else(|| EMPTY_SLIDE.get_or_init(SlideContent::default));
        self.remote_server.broadcast_state(&RemoteStateSnapshot {
            slide_title: slide.title.clone(),
            slide_body: slide.body.clone(),
            slide_index: self.current_index,
            total_slides: self.slides.len(),
            is_blackout: self.is_blackout,
            is_text_cleared: self.is_text_cleared,
        });
    }
}
