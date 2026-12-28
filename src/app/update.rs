use super::{LuminaApp, Message};
use crate::media::ScreenCaptureEngine;
use cosmic::app::Task;
use cosmic::dialog::file_chooser::{self, FileFilter};
use cosmic::iced::keyboard::{Key, key::Named};
use cosmic::iced::window;
use cosmic::iced::{Point, Size};

impl LuminaApp {
    pub(super) fn handle_message(&mut self, message: Message) -> Task<Message> {
        match message {
            // ================================================================
            // UI Mode & Resource Drawer Filters
            // ================================================================
            Message::SetTopMode(mode) => {
                self.top_mode = mode;
            }

            Message::SetLibraryFilter(filter) => {
                self.library_filter = filter;
            }

            // ================================================================
            // Multi-Window Lifecycle
            // ================================================================
            Message::ToggleProjectorWindow => {
                if let Some(proj_id) = self.projector_window_id.take() {
                    return window::close(proj_id).map(cosmic::Action::App);
                } else {
                    let settings = window::Settings {
                        size: Size::new(1920.0, 1080.0),
                        position: window::Position::Specific(Point::new(
                            self.config.projector_x_offset,
                            self.config.projector_y_offset,
                        )),
                        decorations: false,
                        resizable: true,
                        ..Default::default()
                    };

                    let (id, open_task) = window::open(settings);
                    self.projector_window_id = Some(id);

                    return Task::batch([
                        open_task.map(|id| cosmic::Action::App(Message::ProjectorWindowOpened(id))),
                        window::set_mode(id, window::Mode::Fullscreen),
                    ]);
                }
            }

            Message::ProjectorWindowOpened(id) => {
                self.projector_window_id = Some(id);
            }

            Message::WindowClosed(id) => {
                if Some(id) == self.projector_window_id {
                    self.projector_window_id = None;
                } else if Some(id) == self.operator_window_id {
                    self.capture_engine.stop();
                    if let Some(ref vp) = self.video_player {
                        vp.stop();
                    }
                    return cosmic::iced::exit();
                }
            }

            Message::WindowOpened(id) => {
                if !self.did_initial_maximize && Some(id) != self.projector_window_id {
                    self.did_initial_maximize = true;
                    self.operator_window_id = Some(id);
                    let title_task = cosmic::command::set_title(id, "Lumina".to_string());
                    let size_task = window::monitor_size(id).map(move |size| {
                        cosmic::Action::App(Message::MonitorSizeFetched(id, size))
                    });
                    return Task::batch([title_task, size_task]);
                }
            }

            Message::MonitorSizeFetched(id, Some(monitor_size)) => {
                let seventy_percent =
                    Size::new(monitor_size.width * 0.70, monitor_size.height * 0.70);
                return Task::batch([
                    window::resize(id, seventy_percent),
                    cosmic::command::maximize(id, true),
                ]);
            }

            Message::MonitorSizeFetched(id, None) => {
                return cosmic::command::maximize(id, true);
            }

            // ================================================================
            // Database, Search & File Import
            // ================================================================
            Message::DatabaseReady(Ok(db)) => {
                self.db = Some(db);
            }

            Message::DatabaseReady(Err(err)) => {
                self.status_banner = Some(err);
            }

            Message::SearchQueryChanged(query) => {
                self.search_query = query.clone();
                if let Some(db) = self.db.clone() {
                    let translation = self.config.default_bible_translation.clone();
                    return Task::perform(
                        async move {
                            db.search_all(&query, &translation, 30)
                                .await
                                .unwrap_or_default()
                        },
                        |hits| cosmic::Action::App(Message::SearchResultsReady(hits)),
                    );
                }
            }

            Message::SearchResultsReady(hits) => {
                self.search_results = hits;
            }

            Message::AddSearchHitToService(hit) => {
                let slide = hit.into_slide();
                self.slides.push(slide);
                self.current_index = self.slides.len() - 1;
                self.is_blackout = false;
                self.is_text_cleared = false;
                self.sync_remote_state();
            }

            Message::ImportContentClicked => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                let translation = self.config.default_bible_translation.clone();
                return Task::perform(
                    async move {
                        let filter = FileFilter::new("Songs, Bibles & Sermons")
                            .glob("*.xml")
                            .glob("*.md")
                            .glob("*.markdown");
                        let response = file_chooser::open::Dialog::new()
                            .title(
                                "Import Song (OpenLyrics XML), Bible (OSIS/USFX), or Sermon (.md)",
                            )
                            .filter(filter)
                            .open_file()
                            .await
                            .map_err(|e| e.to_string())?;
                        let path = response
                            .url()
                            .to_file_path()
                            .map_err(|_| "Invalid file path".to_string())?;
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        if ext == "md" || ext == "markdown" {
                            let summary = db
                                .import_markdown_sermon(&path)
                                .await
                                .map_err(|e| e.to_string())?;
                            Ok(format!("Imported {} sermon", summary.sermons_imported))
                        } else if ext == "xml" {
                            match db.import_openlyrics_file(&path).await {
                                Ok(summary) => {
                                    Ok(format!("Imported {} song", summary.songs_imported))
                                }
                                Err(_) => {
                                    let summary = db
                                        .import_bible_xml(&path, &translation)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    Ok(format!(
                                        "Imported {} Bible verses ({})",
                                        summary.verses_imported, translation
                                    ))
                                }
                            }
                        } else {
                            Err("Unsupported file type. Use .xml or .md".into())
                        }
                    },
                    |res| cosmic::Action::App(Message::ImportCompleted(res)),
                );
            }

            Message::ImportCompleted(Ok(msg)) => {
                self.status_banner = Some(msg);
                if !self.search_query.is_empty() {
                    let q = self.search_query.clone();
                    return self.handle_message(Message::SearchQueryChanged(q));
                }
            }

            Message::ImportCompleted(Err(err)) => {
                self.status_banner = Some(err);
            }

            // ================================================================
            // Service Order Management & Live Slide Controls
            // ================================================================
            Message::SelectSlide(idx) => {
                if idx < self.slides.len() {
                    self.current_index = idx;
                    self.is_blackout = false;
                    self.is_text_cleared = false;
                    self.sync_remote_state();
                }
            }

            Message::RemoveSlide(idx) => {
                if idx < self.slides.len() && self.slides.len() > 1 {
                    self.slides.remove(idx);
                    if self.current_index >= self.slides.len() {
                        self.current_index = self.slides.len() - 1;
                    }
                    self.sync_remote_state();
                }
            }

            Message::MoveSlideUp(idx) => {
                if idx > 0 && idx < self.slides.len() {
                    self.slides.swap(idx, idx - 1);
                    if self.current_index == idx {
                        self.current_index -= 1;
                    } else if self.current_index == idx - 1 {
                        self.current_index += 1;
                    }
                    self.sync_remote_state();
                }
            }

            Message::MoveSlideDown(idx) => {
                if idx + 1 < self.slides.len() {
                    self.slides.swap(idx, idx + 1);
                    if self.current_index == idx {
                        self.current_index += 1;
                    } else if self.current_index == idx + 1 {
                        self.current_index -= 1;
                    }
                    self.sync_remote_state();
                }
            }
            Message::NextSlide => {
                if self.current_index + 1 < self.slides.len() {
                    self.current_index += 1;
                    self.is_blackout = false;
                    self.is_text_cleared = false;
                    self.sync_remote_state();
                }
            }
            Message::PreviousSlide => {
                if self.current_index > 0 {
                    self.current_index -= 1;
                    self.is_blackout = false;
                    self.is_text_cleared = false;
                    self.sync_remote_state();
                }
            }
            Message::ToggleBlackout => {
                self.is_blackout = !self.is_blackout;
                self.sync_remote_state();
            }
            Message::ToggleClearText => {
                self.is_text_cleared = !self.is_text_cleared;
                self.sync_remote_state();
            }
            // ================================================================
            // Video Playback & Screen Capture
            // ================================================================
            Message::MediaFrameTick => {}
            Message::OpenVideoBackgroundClicked => {
                return Task::perform(
                    async move {
                        let filter = FileFilter::new("Video Files")
                            .glob(".mp4")
                            .glob(".mkv")
                            .glob("*.webm");
                        file_chooser::open::Dialog::new()
                            .title("Select Background Video (MP4, MKV, WebM)")
                            .filter(filter)
                            .open_file()
                            .await
                            .ok()
                            .and_then(|response| response.url().to_file_path().ok())
                    },
                    |path| cosmic::Action::App(Message::VideoSelected(path)),
                );
            }
            Message::VideoSelected(Some(path)) => {
                self.capture_engine.stop();
                if let Some(ref vp) = self.video_player {
                    match vp.load_and_play(path, self.config.loop_background_videos) {
                        Ok(()) => {
                            self.media_active = true;
                            self.is_blackout = false;
                        }
                        Err(err) => self.status_banner = Some(err),
                    }
                }
            }
            Message::VideoSelected(None) => {}
            Message::RefreshCaptureSources => {
                self.capture_sources = ScreenCaptureEngine::list_sources();
            }
            Message::StartScreenCapture(source) => {
                if let Some(ref vp) = self.video_player {
                    vp.stop();
                }
                self.capture_engine.start(source);
                self.media_active = true;
                self.is_blackout = false;
            }
            Message::StopBackgroundMedia => {
                self.capture_engine.stop();
                if let Some(ref vp) = self.video_player {
                    vp.stop();
                }
                self.media_active = false;
            }
            // ================================================================
            // Persistent Configuration Updates
            // ================================================================
            Message::ConfigUpdated(new_config) => {
                self.config = new_config;
            }
            Message::SetProjectorFontSize(size) => {
                let clamped = size.clamp(24, 120);
                if let Some(ref handler) = self.config_handler {
                    let _ = self.config.set_projector_main_font_size(handler, clamped);
                } else {
                    self.config.projector_main_font_size = clamped;
                }
            }
            Message::SetDefaultTranslation(translation) => {
                if let Some(ref handler) = self.config_handler {
                    let _ = self
                        .config
                        .set_default_bible_translation(handler, translation);
                } else {
                    self.config.default_bible_translation = translation;
                }
            }
            Message::ToggleLoopVideos(loop_enabled) => {
                if let Some(ref handler) = self.config_handler {
                    let _ = self
                        .config
                        .set_loop_background_videos(handler, loop_enabled);
                } else {
                    self.config.loop_background_videos = loop_enabled;
                }
            }
            // ================================================================
            // Global Presentation Keyboard Shortcuts
            // ================================================================
            Message::KeyPressed(key) => match key.as_ref() {
                Key::Named(Named::ArrowRight) => {
                    return self.handle_message(Message::NextSlide);
                }
                Key::Character(c) if c == " " => {
                    return self.handle_message(Message::NextSlide);
                }
                Key::Named(Named::ArrowLeft) => {
                    return self.handle_message(Message::PreviousSlide);
                }
                Key::Character("b") | Key::Character("B") => {
                    return self.handle_message(Message::ToggleBlackout);
                }
                Key::Character("c") | Key::Character("C") => {
                    return self.handle_message(Message::ToggleClearText);
                }
                Key::Named(Named::Escape) => {
                    if self.projector_window_id.is_some() {
                        return self.handle_message(Message::ToggleProjectorWindow);
                    }
                }
                _ => {}
            },
        }
        Task::none()
    }
}
