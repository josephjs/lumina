mod message;
mod update;

pub use message::{LibraryFilter, Message, SlideContent, TopMode};

use crate::config::{CONFIG_VERSION, LuminaConfig};
use crate::db::{LuminaDb, SearchHit};
use crate::media::{CaptureSource, ScreenCaptureEngine, VideoPlayer};
use crate::remote::{RemoteCommand, RemoteServer, RemoteStateSnapshot};
use crate::ui::projector;

use cosmic::Element;
use cosmic::app::{Core, Task};
use cosmic::cosmic_config::{self, Config};
use cosmic::iced::futures::SinkExt;
use cosmic::iced::keyboard::{self};
use cosmic::iced::window::{self, Id as WindowId};
use cosmic::iced::{Event, Subscription};
use cosmic::widget::{self, qr_code};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

pub struct LuminaApp {
    pub(crate) core: Core,
    pub(crate) operator_window_id: Option<WindowId>,
    pub(crate) projector_window_id: Option<WindowId>,
    pub(crate) did_initial_maximize: bool,

    // UI Mode & Drawer State
    pub(crate) top_mode: TopMode,
    pub(crate) library_filter: LibraryFilter,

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

    // Mobile Stage Remote
    pub(crate) remote_server: RemoteServer,
    pub(crate) remote_rx: Arc<Mutex<Option<mpsc::UnboundedReceiver<RemoteCommand>>>>,
    pub(crate) qr_data: Option<qr_code::Data>,
}

impl cosmic::Application for LuminaApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "org.lumina.Presenter";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn header_start(&self) -> Vec<Element<'_, self::Message>> {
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
        let capture_sources = ScreenCaptureEngine::list_sources();

        let sample_slides = vec![
            SlideContent::default(),
            SlideContent {
                title: "John 3:16".into(),
                body: "For God so loved the world, that he gave his only Son,\nthat whoever believes in him should not perish\nbut have eternal life.".into(),
                footer: format!("John 3:16 • {}", config.default_bible_translation),
            },
            SlideContent {
                title: "Amazing Grace (Verse 1)".into(),
                body: "Amazing grace! How sweet the sound\nThat saved a wretch like me!\nI once was lost, but now am found;\nWas blind, but now I see.".into(),
                footer: "Public Domain".into(),
            },
        ];

        let db_task = Task::perform(
            async move {
                let data_dir = dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("lumina");
                let _ = tokio::fs::create_dir_all(&data_dir).await;
                let db_path = data_dir.join("lumina.db");

                LuminaDb::connect(db_path)
                    .await
                    .map_err(|e| format!("Database error: {e}"))
            },
            |res| cosmic::Action::App(Message::DatabaseReady(res)),
        );

        let mut app = Self {
            core,
            operator_window_id,
            projector_window_id: None,
            did_initial_maximize: false,
            top_mode: TopMode::Show,
            library_filter: LibraryFilter::All,
            config_handler,
            config,
            db: None,
            search_query: String::new(),
            search_results: Vec::new(),
            status_banner: None,
            slides: sample_slides,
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
        };

        let title_task = if let Some(id) = operator_window_id {
            cosmic::command::set_title(id, "Lumina".to_string())
        } else {
            Task::none()
        };

        let maximize_task = if let Some(id) = operator_window_id {
            cosmic::command::maximize(id, true)
        } else {
            Task::none()
        };

        app.sync_remote_state();
        (app, Task::batch([db_task, title_task, maximize_task]))
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        self.handle_message(message)
    }

    fn view(&self) -> Element<'_, Self::Message> {
        self.view_operator()
    }

    fn view_window(&self, id: WindowId) -> Element<'_, Self::Message> {
        if Some(id) == self.projector_window_id {
            let active_slide = &self.slides[self.current_index];
            projector::view(
                active_slide,
                self.current_background_frame(),
                &self.config,
                self.is_blackout,
                self.is_text_cleared,
            )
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

        let media_tick = if self.media_active {
            cosmic::iced::time::every(Duration::from_millis(16)).map(|_| Message::MediaFrameTick)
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
                32,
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
            window_events,
            window_open_events,
            key_events,
            media_tick,
            remote_sub,
            config_sub,
        ])
    }
}

impl LuminaApp {
    pub(crate) fn current_background_frame(&self) -> Option<widget::image::Handle> {
        self.capture_engine
            .current_frame()
            .or_else(|| self.video_player.as_ref().and_then(|vp| vp.current_frame()))
    }

    pub(crate) fn sync_remote_state(&self) {
        let fallback = SlideContent::default();
        let slide = self.slides.get(self.current_index).unwrap_or(&fallback);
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
