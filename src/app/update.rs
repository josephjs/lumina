use std::path::PathBuf;

use super::{LuminaApp, Message, SlideContent};
use crate::db::SearchHit;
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
            // Multi-Window Lifecycle (Projector + Content Creator)
            // ================================================================
            Message::ToggleProjectorWindow => {
                tracing::info!("Toggled projector window");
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

            Message::ToggleCreatorWindow => {
                if let Some(creator_id) = self.creator_window_id.take() {
                    return window::close(creator_id).map(cosmic::Action::App);
                } else {
                    let settings = window::Settings {
                        size: Size::new(820.0, 620.0),
                        decorations: true,
                        resizable: true,
                        ..Default::default()
                    };

                    let (id, open_task) = window::open(settings);
                    self.creator_window_id = Some(id);
                    return open_task
                        .map(|id| cosmic::Action::App(Message::CreatorWindowOpened(id)));
                }
            }

            Message::CreatorWindowOpened(id) => {
                self.creator_window_id = Some(id);
            }

            Message::WindowClosed(id) => {
                if self.projector_window_id == Some(id) {
                    self.projector_window_id = None;
                }
                if self.creator_window_id == Some(id) {
                    self.creator_window_id = None;
                }
            }

            Message::WindowOpened(id) => {
                if !self.did_initial_maximize
                    && Some(id) != self.projector_window_id
                    && Some(id) != self.creator_window_id
                {
                    self.did_initial_maximize = true;
                    self.operator_window_id = Some(id);
                    return window::monitor_size(id).map(move |size| {
                        cosmic::Action::App(Message::MonitorSizeFetched(id, size))
                    });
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
            // Presentation-Style Song Creator Actions
            // ================================================================
            Message::SetCreatorTab(tab) => {
                self.creator_tab = tab;
            }

            Message::CreatorSongTitleChanged(val) => self.creator_song_title = val,
            Message::CreatorSongAuthorChanged(val) => self.creator_song_author = val,
            Message::CreatorSongCcliChanged(val) => self.creator_song_ccli = val,

            Message::SelectSongDraftSlide(idx) => {
                if idx < self.creator_song_slides.len() {
                    self.creator_song_active_idx = idx;
                }
            }

            Message::AddSongDraftSlide(preset) => {
                let label = if preset == "Verse" {
                    let verse_count = self
                        .creator_song_slides
                        .iter()
                        .filter(|s| s.label.to_lowercase().starts_with("verse"))
                        .count();
                    format!("Verse {}", verse_count + 1)
                } else {
                    preset
                };
                self.creator_song_slides
                    .push(super::SongDraftSlide::new(label, ""));
                self.creator_song_active_idx = self.creator_song_slides.len() - 1;
            }

            Message::DuplicateSongDraftSlide(idx) => {
                if let Some(existing) = self.creator_song_slides.get(idx) {
                    let cloned = super::SongDraftSlide::new(
                        format!("{} (Copy)", existing.label),
                        &existing.content.text(),
                    );
                    let insert_at = idx + 1;
                    self.creator_song_slides.insert(insert_at, cloned);
                    self.creator_song_active_idx = insert_at;
                }
            }

            Message::RemoveSongDraftSlide(idx) => {
                if idx < self.creator_song_slides.len() && self.creator_song_slides.len() > 1 {
                    self.creator_song_slides.remove(idx);
                    if self.creator_song_active_idx >= self.creator_song_slides.len() {
                        self.creator_song_active_idx = self.creator_song_slides.len() - 1;
                    }
                }
            }

            Message::MoveSongDraftSlideUp(idx) => {
                if idx > 0 && idx < self.creator_song_slides.len() {
                    self.creator_song_slides.swap(idx, idx - 1);
                    if self.creator_song_active_idx == idx {
                        self.creator_song_active_idx -= 1;
                    } else if self.creator_song_active_idx == idx - 1 {
                        self.creator_song_active_idx += 1;
                    }
                }
            }

            Message::MoveSongDraftSlideDown(idx) => {
                if idx + 1 < self.creator_song_slides.len() {
                    self.creator_song_slides.swap(idx, idx + 1);
                    if self.creator_song_active_idx == idx {
                        self.creator_song_active_idx += 1;
                    } else if self.creator_song_active_idx == idx + 1 {
                        self.creator_song_active_idx -= 1;
                    }
                }
            }

            Message::SongDraftLabelChanged(new_label) => {
                if let Some(slide) = self
                    .creator_song_slides
                    .get_mut(self.creator_song_active_idx)
                {
                    slide.label = new_label;
                }
            }

            Message::SongDraftEditorAction(action) => {
                if let Some(slide) = self
                    .creator_song_slides
                    .get_mut(self.creator_song_active_idx)
                {
                    slide.content.perform(action);
                }
            }

            Message::SaveCreatedSong => {
                let Some(db) = self.db.clone() else {
                    self.status_banner = Some("Database not ready yet".into());
                    return Task::none();
                };
                let title = self.creator_song_title.trim().to_string();
                let author = self.creator_song_author.trim().to_string();
                let ccli = self.creator_song_ccli.trim().to_string();

                // Collect slides and auto-split multi-stanza blocks (separated by blank lines)
                let mut sections: Vec<(String, String)> = Vec::new();
                for s in &self.creator_song_slides {
                    let raw = s.content.text();
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let base_label = if s.label.trim().is_empty() {
                        "Slide".to_string()
                    } else {
                        s.label.trim().to_string()
                    };

                    let stanzas: Vec<&str> = trimmed
                        .split("\n\n")
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .collect();

                    if stanzas.len() > 1 {
                        let total = stanzas.len();
                        for (idx, stanza) in stanzas.into_iter().enumerate() {
                            sections.push((
                                format!("{base_label} ({}/{})", idx + 1, total),
                                stanza.to_string(),
                            ));
                        }
                    } else {
                        sections.push((base_label, trimmed.to_string()));
                    }
                }

                if title.is_empty() || sections.is_empty() {
                    self.status_banner =
                        Some("Enter a song title and lyrics on at least one slide".into());
                    return Task::none();
                }

                let editing_id = self.editing_song_id.take();

                self.creator_song_title.clear();
                self.creator_song_author.clear();
                self.creator_song_ccli.clear();
                self.creator_song_slides = vec![super::SongDraftSlide::new("Verse 1", "")];
                self.creator_song_active_idx = 0;

                if let Some(song_id) = editing_id {
                    let source_key = format!("song:{song_id}");
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    let slides = db
                                        .update_song(song_id, &title, &author, &ccli, &sections)
                                        .await
                                        .map_err(|e| {
                                            tracing::error!("Failed to update song: {e}");
                                            format!("Failed to update song: {e}")
                                        })?;
                                    tracing::info!("Updated song '{title}' (id={song_id})");
                                    Ok((format!("Updated song '{title}'"), source_key, slides))
                                })
                                .await
                                .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                        },
                        |res| cosmic::Action::App(Message::ContentUpdated(res)),
                    );
                } else {
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    let slides = db
                                        .create_song(&title, &author, &ccli, &sections)
                                        .await
                                        .map_err(|e| {
                                            tracing::error!("Failed to save song: {e}");
                                            format!("Failed to save song: {e}")
                                        })?;
                                    tracing::info!(
                                        "Created song '{title}' ({} slides)",
                                        slides.len()
                                    );
                                    Ok((format!("Created song '{title}'"), slides))
                                })
                                .await
                                .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                        },
                        |res| cosmic::Action::App(Message::ContentCreated(res)),
                    );
                }
            }

            // ================================================================
            // Presentation-Style Preaching Creator Actions
            // ================================================================
            Message::CreatorSermonTitleChanged(val) => self.creator_sermon_title = val,
            Message::CreatorSermonSpeakerChanged(val) => self.creator_sermon_speaker = val,

            Message::SelectSermonDraftSlide(idx) => {
                if idx < self.creator_sermon_slides.len() {
                    self.creator_sermon_active_idx = idx;
                }
            }

            Message::AddSermonDraftSlide => {
                let next_num = self.creator_sermon_slides.len() + 1;
                self.creator_sermon_slides
                    .push(super::SermonDraftSlide::new(
                        format!("Point {next_num}"),
                        "",
                    ));
                self.creator_sermon_active_idx = self.creator_sermon_slides.len() - 1;
            }

            Message::DuplicateSermonDraftSlide(idx) => {
                if let Some(existing) = self.creator_sermon_slides.get(idx) {
                    let cloned = super::SermonDraftSlide::new(
                        format!("{} (Copy)", existing.heading),
                        &existing.content.text(),
                    );
                    let insert_at = idx + 1;
                    self.creator_sermon_slides.insert(insert_at, cloned);
                    self.creator_sermon_active_idx = insert_at;
                }
            }

            Message::RemoveSermonDraftSlide(idx) => {
                if idx < self.creator_sermon_slides.len() && self.creator_sermon_slides.len() > 1 {
                    self.creator_sermon_slides.remove(idx);
                    if self.creator_sermon_active_idx >= self.creator_sermon_slides.len() {
                        self.creator_sermon_active_idx = self.creator_sermon_slides.len() - 1;
                    }
                }
            }

            Message::MoveSermonDraftSlideUp(idx) => {
                if idx > 0 && idx < self.creator_sermon_slides.len() {
                    self.creator_sermon_slides.swap(idx, idx - 1);
                    if self.creator_sermon_active_idx == idx {
                        self.creator_sermon_active_idx -= 1;
                    } else if self.creator_sermon_active_idx == idx - 1 {
                        self.creator_sermon_active_idx += 1;
                    }
                }
            }

            Message::MoveSermonDraftSlideDown(idx) => {
                if idx + 1 < self.creator_sermon_slides.len() {
                    self.creator_sermon_slides.swap(idx, idx + 1);
                    if self.creator_sermon_active_idx == idx {
                        self.creator_sermon_active_idx += 1;
                    } else if self.creator_sermon_active_idx == idx + 1 {
                        self.creator_sermon_active_idx -= 1;
                    }
                }
            }

            Message::SermonDraftHeadingChanged(new_heading) => {
                if let Some(slide) = self
                    .creator_sermon_slides
                    .get_mut(self.creator_sermon_active_idx)
                {
                    slide.heading = new_heading;
                }
            }

            Message::SermonDraftEditorAction(action) => {
                if let Some(slide) = self
                    .creator_sermon_slides
                    .get_mut(self.creator_sermon_active_idx)
                {
                    slide.content.perform(action);
                }
            }
            Message::SaveCreatedSermon => {
                let Some(db) = self.db.clone() else {
                    self.status_banner = Some("Database not ready yet".into());
                    return Task::none();
                };
                let title = self.creator_sermon_title.trim().to_string();
                let speaker = self.creator_sermon_speaker.trim().to_string();

                let slides: Vec<(String, String)> = self
                    .creator_sermon_slides
                    .iter()
                    .filter_map(|s| {
                        let body = s.content.text().trim().to_string();
                        if body.is_empty() {
                            None
                        } else {
                            let heading = if s.heading.trim().is_empty() {
                                title.clone()
                            } else {
                                s.heading.trim().to_string()
                            };
                            Some((heading, body))
                        }
                    })
                    .collect();

                if title.is_empty() || slides.is_empty() {
                    self.status_banner =
                        Some("Enter a sermon title and text on at least one slide".into());
                    return Task::none();
                }

                let editing_id = self.editing_sermon_id.take();

                self.creator_sermon_title.clear();
                self.creator_sermon_speaker.clear();
                self.creator_sermon_slides = vec![super::SermonDraftSlide::new("Point 1", "")];
                self.creator_sermon_active_idx = 0;

                if let Some(sermon_id) = editing_id {
                    let source_key = format!("sermon:{sermon_id}");
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    let updated = db
                                        .update_sermon(sermon_id, &title, &speaker, &slides)
                                        .await
                                        .map_err(|e| {
                                            tracing::error!("Failed to update sermon: {e}");
                                            format!("Failed to update sermon: {e}")
                                        })?;
                                    tracing::info!("Updated sermon '{title}' (id={sermon_id})");
                                    Ok((format!("Updated sermon '{title}'"), source_key, updated))
                                })
                                .await
                                .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                        },
                        |res| cosmic::Action::App(Message::ContentUpdated(res)),
                    );
                } else {
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    let created = db
                                        .create_sermon(&title, &speaker, &slides)
                                        .await
                                        .map_err(|e| {
                                            tracing::error!("Failed to save sermon: {e}");
                                            format!("Failed to save sermon: {e}")
                                        })?;
                                    tracing::info!(
                                        "Created sermon '{title}' ({} slides)",
                                        created.len()
                                    );
                                    Ok((format!("Created sermon '{title}'"), created))
                                })
                                .await
                                .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                        },
                        |res| cosmic::Action::App(Message::ContentCreated(res)),
                    );
                }
            }

            Message::ContentCreated(Ok((banner, new_slides))) => {
                self.status_banner = Some(banner);
                if !new_slides.is_empty() {
                    let first_new_idx = self.slides.len();
                    self.slides.extend(new_slides);
                    self.current_index = first_new_idx;
                    self.is_blackout = false;
                    self.is_text_cleared = false;
                    self.sync_remote_state();
                }
                if !self.search_query.is_empty() {
                    let q = self.search_query.clone();
                    return self.handle_message(Message::SearchQueryChanged(q));
                }
            }

            Message::ContentCreated(Err(err)) => {
                self.status_banner = Some(err);
            }

            // ================================================================
            // Countdown Timer Controls
            // ================================================================
            Message::CreatorTimerLabelChanged(val) => self.creator_timer_label = val,
            Message::CreatorTimerMinutesChanged(val) => self.creator_timer_minutes = val,
            Message::CreatorTimerSecondsChanged(val) => self.creator_timer_seconds = val,

            Message::StartCountdownTimer => {
                let mins: u64 = self.creator_timer_minutes.trim().parse().unwrap_or(0);
                let secs: u64 = self.creator_timer_seconds.trim().parse().unwrap_or(0);
                let total = mins * 60 + secs;
                if total == 0 {
                    self.status_banner = Some("Enter a timer duration greater than 0".into());
                    return Task::none();
                }
                let label = if self.creator_timer_label.trim().is_empty() {
                    "Service Starts In".to_string()
                } else {
                    self.creator_timer_label.trim().to_string()
                };
                self.timer_remaining_secs = Some(total);
                let formatted = format!("{:02}:{:02}", total / 60, total % 60);
                let timer_slide = SlideContent {
                    title: format!("Timer: {label}"),
                    body: format!("{label}\n\n{formatted}"),
                    footer: "Countdown Timer".into(),
                    source_key: None,
                };
                if let Some(idx) = self.timer_slide_index.filter(|&i| i < self.slides.len()) {
                    self.slides[idx] = timer_slide;
                    self.current_index = idx;
                } else {
                    self.slides.push(timer_slide);
                    let idx = self.slides.len() - 1;
                    self.timer_slide_index = Some(idx);
                    self.current_index = idx;
                }
                self.is_blackout = false;
                self.is_text_cleared = false;
                self.sync_remote_state();
            }
            Message::StopCountdownTimer => {
                self.timer_remaining_secs = None;
            }
            Message::TimerTick => {
                if let Some(rem) = self.timer_remaining_secs {
                    let next = rem.saturating_sub(1);
                    let label = if self.creator_timer_label.trim().is_empty() {
                        "Service Starts In".to_string()
                    } else {
                        self.creator_timer_label.trim().to_string()
                    };
                    let formatted = format!("{:02}:{:02}", next / 60, next % 60);
                    if let Some(idx) = self.timer_slide_index.filter(|&i| i < self.slides.len()) {
                        self.slides[idx].body = format!("{label}\n\n{formatted}");
                        if self.current_index == idx {
                            self.sync_remote_state();
                        }
                    }
                    if next == 0 {
                        self.timer_remaining_secs = None;
                    } else {
                        self.timer_remaining_secs = Some(next);
                    }
                }
            }

            // ================================================================
            // Database, Search & File Import
            // ================================================================
            Message::DatabaseReady(Ok(db)) => {
                tracing::info!("SQLite database connected");
                self.db = Some(db);

                // 1. Load initial songs & sermons using the current search query
                let q = self.search_query.clone();
                let search_task = self.handle_message(Message::SearchQueryChanged(q));

                // 2. Auto-select the matching BibleTime SWORD module (or first installed one)
                let target_sword = self
                    .sword_modules
                    .iter()
                    .find(|m| {
                        m.code
                            .eq_ignore_ascii_case(&self.config.default_bible_translation)
                    })
                    .or_else(|| self.sword_modules.first())
                    .cloned();

                let bible_task = if let Some(module) = target_sword {
                    self.handle_message(Message::SelectSwordTranslation(module))
                } else if let Some(db_conn) = self.db.clone() {
                    let translation = self.config.default_bible_translation.clone();
                    Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    db_conn
                                        .list_bible_translations_and_books(&translation)
                                        .await
                                        .map_err(|e| e.to_string())
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()))
                        },
                        |res| cosmic::Action::App(Message::BibleMetadataLoaded(res)),
                    )
                } else {
                    Task::none()
                };

                return Task::batch([search_task, bible_task]);
            }

            Message::DatabaseReady(Err(err)) => {
                tracing::error!("Database connection failed: {err}");
                self.status_banner = Some(err);
            }
            Message::SearchQueryChanged(query) => {
                self.search_query = query.clone();
                if let Some(db) = self.db.clone() {
                    let translation = self.config.default_bible_translation.clone();
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    db.search_all(&query, &translation, 30)
                                        .await
                                        .unwrap_or_default()
                                })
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
                if idx < self.slides.len() {
                    self.slides.remove(idx);
                    if self.timer_slide_index == Some(idx) {
                        self.timer_slide_index = None;
                    }
                    if self.slides.is_empty() {
                        self.current_index = 0;
                    } else if self.current_index >= self.slides.len() {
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
                if !self.slides.is_empty() && self.current_index + 1 < self.slides.len() {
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
            Message::MediaFrameTick => {
                if !self.media_active || self.is_video_paused {
                    return Task::none();
                }
                if let Some(ref vp) = self.video_player {
                    if let Some(new_frame) = vp.take_new_frame() {
                        self.cached_video_frame = Some(new_frame);
                    }
                }
            }

            Message::RefreshCaptureSources => {
                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn_blocking(ScreenCaptureEngine::list_sources)
                            .await
                            .unwrap_or_default()
                    },
                    |sources| cosmic::Action::App(Message::CaptureSourcesReady(sources)),
                );
            }

            Message::CaptureSourcesReady(sources) => {
                self.capture_sources = sources;
                if let Some(first) = self.capture_sources.first().cloned() {
                    return self.handle_message(Message::StartScreenCapture(first));
                } else {
                    self.status_banner = Some("Screen sharing cancelled or unavailable".into());
                }
            }

            Message::StartScreenCapture(source) => {
                if let Some(ref vp) = self.video_player {
                    vp.stop();
                }
                self.capture_engine.start(source);
                self.media_active = true;
                self.is_blackout = false;
                self.cached_video_frame = None;
            }
            // stop BG Media
            Message::StopBackgroundMedia => {
                self.media_active = false;
                self.is_video_paused = false;
                self.cached_video_frame = None;
                self.solid_background = None;
                self.capture_engine.stop();
                if let Some(ref vp) = self.video_player {
                    vp.stop();
                }
                self.status_banner = Some("Background media unloaded".into());
            }

            Message::TogglePauseVideo => {
                if let Some(ref vp) = self.video_player {
                    if self.is_video_paused {
                        vp.resume();
                        self.is_video_paused = false;
                    } else {
                        vp.pause();
                        self.is_video_paused = true;
                    }
                }
            }

            Message::OpenVideoBackgroundClicked => {
                return Task::perform(
                    async move {
                        let media_filter = FileFilter::new("Video & Audio Files")
                            .glob("*.mp4")
                            .glob("*.MP4")
                            .glob("*.mkv")
                            .glob("*.MKV")
                            .glob("*.webm")
                            .glob("*.WEBM")
                            .glob("*.mov")
                            .glob("*.MOV")
                            .glob("*.avi")
                            .glob("*.AVI")
                            .glob("*.m4v")
                            .glob("*.M4V")
                            .glob("*.flac")
                            .glob("*.FLAC");
                        let all_filter = FileFilter::new("All Files").glob("*");

                        let response = file_chooser::open::Dialog::new()
                            .title("Select Background Video or Audio")
                            .filter(media_filter)
                            .filter(all_filter)
                            .open_file()
                            .await
                            .map_err(|e| format!("File dialog error: {e}"))?;

                        response
                            .url()
                            .to_file_path()
                            .map_err(|_| format!("Unsupported file URL: {}", response.url()))
                    },
                    |res| cosmic::Action::App(Message::VideoSelected(res)),
                );
            }

            Message::VideoSelected(Ok(path)) => {
                self.capture_engine.stop();
                self.is_video_paused = false;
                self.cached_video_frame = None;

                tracing::info!("Loaded background media: {}", path.display());

                // Keep solid_background if loading an audio-only file like .flac
                let is_audio_only = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("flac"))
                    .unwrap_or(false);

                if !is_audio_only {
                    self.solid_background = None;
                }

                if let Some(ref vp) = self.video_player {
                    match vp.load_and_play(path.clone(), self.config.loop_background_videos) {
                        Ok(()) => {
                            self.media_active = true;
                            self.is_blackout = false;
                            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                                self.status_banner = Some(format!("Playing media: {name}"));
                            }
                        }
                        Err(err) => self.status_banner = Some(err),
                    }
                } else {
                    self.status_banner =
                        Some("GStreamer media player failed to initialize at startup".into());
                }
            }

            Message::VideoSelected(Err(err)) => {
                if !err.to_lowercase().contains("cancel") {
                    self.status_banner = Some(err);
                }
            }

            // clear the video
            Message::ClearAll => {
                self.is_text_cleared = true;
                self.media_active = false;
                self.is_video_paused = false;
                self.cached_video_frame = None;
                self.solid_background = None;
                self.capture_engine.stop();
                if let Some(ref vp) = self.video_player {
                    vp.stop();
                }
                self.sync_remote_state();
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
            Message::KeyPressed(key) => {
                // Only trigger presentation shortcuts when operator window is focused
                // (prevents Space/B/C from firing while typing inside Creator window)
                if self.creator_window_id.is_some() {
                    return Task::none();
                }
                match key.as_ref() {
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
                }
            }

            // ================================================================
            // Professional Motion & Gradient Background Designer
            // ================================================================
            Message::SetBgStyle(style) => {
                self.draft_bg.style = style;
            }

            Message::SetBgAnimation(anim) => {
                self.draft_bg.animation = anim;
            }

            Message::SetBgActiveStop(stop_idx) => {
                self.draft_bg_stop_index = stop_idx.min(2);
            }

            Message::SetBgStopRed(r) => match self.draft_bg_stop_index {
                0 => self.draft_bg.color_primary.0 = r,
                1 => self.draft_bg.color_secondary.0 = r,
                _ => self.draft_bg.color_accent.0 = r,
            },

            Message::SetBgStopGreen(g) => match self.draft_bg_stop_index {
                0 => self.draft_bg.color_primary.1 = g,
                1 => self.draft_bg.color_secondary.1 = g,
                _ => self.draft_bg.color_accent.1 = g,
            },

            Message::SetBgStopBlueChanged(b) => match self.draft_bg_stop_index {
                0 => self.draft_bg.color_primary.2 = b,
                1 => self.draft_bg.color_secondary.2 = b,
                _ => self.draft_bg.color_accent.2 = b,
            },

            Message::SetBgAngle(angle) => {
                self.draft_bg.angle_degrees = angle;
            }

            Message::SetBgSpeed(speed) => {
                self.draft_bg.speed = speed;
            }

            Message::SetBgVignette(v) => {
                self.draft_bg.vignette = v;
            }

            Message::LoadBgPreset(preset) => {
                self.draft_bg = preset;
            }

            Message::ApplyProceduralBackground => {
                tracing::info!("Applied procedural background: {:?}", self.draft_bg.style);
                // Stop video/capture if active so the custom motion background takes center stage
                self.capture_engine.stop();
                if let Some(ref vp) = self.video_player {
                    vp.stop();
                }
                self.media_active = false;
                self.is_video_paused = false;
                self.cached_video_frame = None;
                self.solid_background = None;

                self.bg_anim_elapsed_secs = 0.0;
                self.procedural_bg_frame = Some(self.draft_bg.render_frame(0.0));
                self.active_procedural_bg = Some(self.draft_bg.clone());
                self.is_blackout = false;
                self.status_banner = Some(format!(
                    "Applied {} ({})",
                    self.draft_bg.style.label(),
                    self.draft_bg.animation.label()
                ));
            }

            Message::BackgroundAnimationTick => {
                if self.bg_render_in_flight {
                    return Task::none();
                }
                if let Some(bg) = self.active_procedural_bg.clone() {
                    if bg.is_animated() {
                        self.bg_anim_elapsed_secs += 0.08;
                        let t = self.bg_anim_elapsed_secs;
                        self.bg_render_in_flight = true;

                        return Task::perform(
                            async move {
                                crate::TOKIO_HANDLE
                                    .get()
                                    .expect("Tokio runtime not initialized")
                                    .spawn_blocking(move || bg.render_frame(t))
                                    .await
                                    .ok()
                            },
                            |frame| cosmic::Action::App(Message::ProceduralFrameReady(frame)),
                        );
                    }
                }
            }

            Message::ProceduralFrameReady(frame) => {
                self.bg_render_in_flight = false;
                if self.active_procedural_bg.is_some() {
                    if let Some(handle) = frame {
                        self.procedural_bg_frame = Some(handle);
                    }
                }
            }

            // ================================================================
            // Edit & Update Existing Songs, Sermons & Bible Verses
            // ================================================================
            Message::EditSongRequested(song_id) => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                let (title, author, ccli, sections) = db
                                    .load_song_for_edit(song_id)
                                    .await
                                    .map_err(|e| format!("Failed to load song: {e}"))?;
                                Ok((song_id, title, author, ccli, sections))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::SongLoadedForEdit(res)),
                );
            }

            Message::SongLoadedForEdit(Ok((song_id, title, author, ccli, sections))) => {
                self.editing_song_id = Some(song_id);
                self.creator_song_title = title;
                self.creator_song_author = author;
                self.creator_song_ccli = ccli;
                self.creator_song_slides = if sections.is_empty() {
                    vec![super::SongDraftSlide::new("Verse 1", "")]
                } else {
                    sections
                        .into_iter()
                        .map(|(label, lyrics)| super::SongDraftSlide::new(label, &lyrics))
                        .collect()
                };
                self.creator_song_active_idx = 0;
                self.creator_tab = super::CreatorTab::Song;

                if self.creator_window_id.is_none() {
                    return self.handle_message(Message::ToggleCreatorWindow);
                }
            }

            Message::SongLoadedForEdit(Err(err)) => {
                self.status_banner = Some(err);
            }

            Message::CancelSongEdit => {
                self.editing_song_id = None;
                self.creator_song_title.clear();
                self.creator_song_author.clear();
                self.creator_song_ccli.clear();
                self.creator_song_slides = vec![super::SongDraftSlide::new("Verse 1", "")];
                self.creator_song_active_idx = 0;
            }

            Message::EditSermonRequested(sermon_id) => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                let (title, speaker, slides) = db
                                    .load_sermon_for_edit(sermon_id)
                                    .await
                                    .map_err(|e| format!("Failed to load sermon: {e}"))?;
                                Ok((sermon_id, title, speaker, slides))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::SermonLoadedForEdit(res)),
                );
            }

            Message::SermonLoadedForEdit(Ok((sermon_id, title, speaker, slides))) => {
                self.editing_sermon_id = Some(sermon_id);
                self.creator_sermon_title = title;
                self.creator_sermon_speaker = speaker;
                self.creator_sermon_slides = if slides.is_empty() {
                    vec![super::SermonDraftSlide::new("Point 1", "")]
                } else {
                    slides
                        .into_iter()
                        .map(|(heading, body)| super::SermonDraftSlide::new(heading, &body))
                        .collect()
                };
                self.creator_sermon_active_idx = 0;
                self.creator_tab = super::CreatorTab::Preaching;

                if self.creator_window_id.is_none() {
                    return self.handle_message(Message::ToggleCreatorWindow);
                }
            }

            Message::SermonLoadedForEdit(Err(err)) => {
                self.status_banner = Some(err);
            }

            Message::CancelSermonEdit => {
                self.editing_sermon_id = None;
                self.creator_sermon_title.clear();
                self.creator_sermon_speaker.clear();
                self.creator_sermon_slides = vec![super::SermonDraftSlide::new("Point 1", "")];
                self.creator_sermon_active_idx = 0;
            }

            Message::CreatorVerseEditorAction(action) => {
                self.creator_verse_content.perform(action);
            }

            Message::SaveUpdatedBibleVerse => {
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                let Some(verse) = self.editing_verse.take() else {
                    return Task::none();
                };
                let new_text = self.creator_verse_content.text().trim().to_string();
                if new_text.is_empty() {
                    self.status_banner = Some("Verse text cannot be empty".into());
                    self.editing_verse = Some(verse);
                    return Task::none();
                }

                let verse_id = verse.id;
                let source_key = format!("bible:{verse_id}");
                let label = format!("{} {}:{}", verse.book, verse.chapter, verse.verse);

                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                let updated_slides = db
                                    .update_bible_verse(verse_id, &new_text)
                                    .await
                                    .map_err(|e| format!("Failed to update verse: {e}"))?;
                                Ok((format!("Updated {label}"), source_key, updated_slides))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::ContentUpdated(res)),
                );
            }

            Message::CancelBibleVerseEdit => {
                self.editing_verse = None;
                self.creator_verse_content = cosmic::widget::text_editor::Content::new();
            }

            Message::ContentUpdated(Ok((banner, source_key, replacement_slides))) => {
                self.status_banner = Some(banner);

                // Sync matching slides inside the active Service Order
                sync_service_order_slides(
                    &mut self.slides,
                    &mut self.current_index,
                    &source_key,
                    &replacement_slides,
                );
                self.sync_remote_state();

                if !self.search_query.is_empty() {
                    let q = self.search_query.clone();
                    return self.handle_message(Message::SearchQueryChanged(q));
                }
            }

            Message::ContentUpdated(Err(err)) => {
                self.status_banner = Some(err);
            }

            Message::SplitBibleVerseIntoTwo => {
                let current = self.creator_verse_content.text();
                let clean = current.replace("\n---\n", " ").replace("---", " ");
                let parts =
                    crate::db::split_verse_text(&clean, (clean.chars().count() / 2).max(40));
                let joined = parts.join("\n---\n");
                self.creator_verse_content =
                    cosmic::widget::text_editor::Content::with_text(&joined);
            }

            Message::AddSearchHitToService(hit) => match hit {
                SearchHit::Song(s) => {
                    let Some(db) = self.db.clone() else {
                        self.status_banner = Some("Database not ready".into());
                        return Task::none();
                    };
                    let song_id = s.song_id;
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    db.load_song_slides(song_id)
                                        .await
                                        .map_err(|e| format!("Failed to load song slides: {e}"))
                                })
                                .await
                                .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                        },
                        |res| cosmic::Action::App(Message::FullSongLoadedForService(res)),
                    );
                }

                SearchHit::Preaching(p) => {
                    let Some(db) = self.db.clone() else {
                        return Task::none();
                    };
                    let sermon_id = p.sermon_id;
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    db.load_sermon_slides(sermon_id)
                                        .await
                                        .map_err(|e| format!("Failed to load sermon slides: {e}"))
                                })
                                .await
                                .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                        },
                        |res| cosmic::Action::App(Message::FullSongLoadedForService(res)),
                    );
                }

                other => {
                    let new_slides = other.into_slides();
                    if !new_slides.is_empty() {
                        let first_new_idx = self.slides.len();
                        self.slides.extend(new_slides);
                        self.current_index = first_new_idx;
                        self.is_blackout = false;
                        self.is_text_cleared = false;
                        self.sync_remote_state();
                    }
                }
            },

            Message::FullSongLoadedForService(Ok(song_slides)) => {
                if let Some(first_slide) = song_slides.first() {
                    if let Some(ref key) = first_slide.source_key {
                        if let Some(existing_idx) = self
                            .slides
                            .iter()
                            .position(|s| s.source_key.as_deref() == Some(key.as_str()))
                        {
                            self.current_index = existing_idx;
                            self.is_blackout = false;
                            self.is_text_cleared = false;
                            self.status_banner =
                                Some("Already in deck — jumped to existing item".into());
                            self.sync_remote_state();
                            return Task::none();
                        }
                    }

                    let count = song_slides.len();
                    let first_new_idx = self.slides.len();
                    self.slides.extend(song_slides);
                    self.current_index = first_new_idx;
                    self.is_blackout = false;
                    self.is_text_cleared = false;
                    self.status_banner = Some(format!("Added {count} slides to Show"));
                    self.sync_remote_state();
                }
            }

            Message::ClearServiceDeck => {
                self.slides.clear();
                self.current_index = 0;
                self.status_banner = Some("Service deck cleared".into());
                self.sync_remote_state();
            }

            Message::FullSongLoadedForService(Err(err)) => {
                self.status_banner = Some(err);
            }

            /*
             * =======================================================================
             * Added feature so that access to timer and background is easier
             * =======================================================================
             */
            Message::OpenCreatorOnTab(tab) => {
                self.creator_tab = tab;
                if self.creator_window_id.is_none() {
                    return self.handle_message(Message::ToggleCreatorWindow);
                }
            }

            Message::StartQuickTimer(total_secs) => {
                let mins = total_secs / 60;
                let secs = total_secs % 60;
                self.creator_timer_minutes = mins.to_string();
                self.creator_timer_seconds = format!("{:02}", secs);
                return self.handle_message(Message::StartCountdownTimer);
            }

            Message::ApplyQuickBgPreset(preset) => {
                self.draft_bg = preset;
                self.draft_bg_preview_frame = Some(self.draft_bg.render_frame(0.0));
                return self.handle_message(Message::ApplyProceduralBackground);
            }

            // ===============================================================
            // Add feature to export and import data of luminaapp
            // ===============================================================
            Message::ImportContentClicked => {
                let Some(db) = self.db.clone() else {
                    self.status_banner = Some("Database not ready yet".into());
                    return Task::none();
                };
                let translation = self.config.default_bible_translation.clone();

                return Task::perform(
                    async move {
                        let filter = FileFilter::new("Songs, Sermons & Bibles (XML / MD)")
                            .glob("*.xml")
                            .glob("*.XML")
                            .glob("*.md")
                            .glob("*.MD")
                            .glob("*.markdown");

                        let response = file_chooser::open::Dialog::new()
                            .title("Import Songs, Sermons, or Bible XML")
                            .filter(filter)
                            .open_files()
                            .await
                            .map_err(|e| format!("Import cancelled or failed: {e}"))?;

                        let paths: Vec<PathBuf> = response
                            .urls()
                            .iter()
                            .filter_map(|u| u.to_file_path().ok())
                            .collect();

                        if paths.is_empty() {
                            return Err("No valid local files selected".into());
                        }

                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                let report = db.import_files(&paths, &translation).await?;
                                Ok(format!(
                                    "Imported {} songs, {} sermons, {} verses",
                                    report.songs_processed,
                                    report.sermons_processed,
                                    report.verses_processed
                                ))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::ImportCompleted(res)),
                );
            }

            Message::ExportLibraryClicked => {
                let Some(db) = self.db.clone() else {
                    self.status_banner = Some("Database not ready yet".into());
                    return Task::none();
                };

                return Task::perform(
                    async move {
                        let response = file_chooser::open::Dialog::new()
                            .title("Select Folder to Export Songs & Sermons")
                            .open_folder()
                            .await
                            .map_err(|e| format!("Export cancelled or failed: {e}"))?;

                        let dir_path = response
                            .url()
                            .to_file_path()
                            .map_err(|_| "Unsupported folder path".to_string())?;

                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                let report = db.export_library_to_dir(&dir_path).await?;
                                Ok(format!(
                                    "Exported {} songs (.xml) & {} sermons (.md) to {}",
                                    report.songs_processed,
                                    report.sermons_processed,
                                    dir_path.display()
                                ))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::ExportLibraryCompleted(res)),
                );
            }

            Message::ExportLibraryCompleted(Ok(summary)) => {
                tracing::info!("{summary}");
                self.status_banner = Some(summary);
            }

            Message::ExportLibraryCompleted(Err(err)) => {
                if !err.to_lowercase().contains("cancel") {
                    self.status_banner = Some(err);
                }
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

            // ============================================================================
            // Link to Bible Time
            // ===========================================================================
            Message::SelectSwordTranslation(module) => {
                self.config.default_bible_translation = module.code.clone();
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                self.status_banner = Some(format!("Loading BibleTime module {}…", module.code));

                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                db.ensure_sword_module_loaded(&module).await?;
                                Ok(module.code)
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::SwordTranslationReady(res)),
                );
            }

            Message::SwordTranslationReady(Ok(code)) => {
                self.status_banner = Some(format!("BibleTime translation active: {code}"));
                if let Some(db) = self.db.clone() {
                    return Task::perform(
                        async move {
                            crate::TOKIO_HANDLE
                                .get()
                                .expect("Tokio runtime not initialized")
                                .spawn(async move {
                                    db.list_bible_translations_and_books(&code)
                                        .await
                                        .map_err(|e| e.to_string())
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()))
                        },
                        |res| cosmic::Action::App(Message::BibleMetadataLoaded(res)),
                    );
                }
            }

            Message::SwordTranslationReady(Err(err)) => {
                self.status_banner = Some(format!("BibleTime load failed: {err}"));
            }

            Message::BibleMetadataLoaded(Ok((translations, books))) => {
                self.bible_translations = translations;
                self.bible_books = books;
                if self.selected_bible_book.is_empty()
                    || !self.bible_books.contains(&self.selected_bible_book)
                {
                    if let Some(first_book) = self.bible_books.first().cloned() {
                        return self.handle_message(Message::SelectBibleBook(first_book));
                    }
                }
            }

            Message::BibleMetadataLoaded(Err(err)) => {
                tracing::warn!("Bible metadata load error: {err}");
            }

            Message::SelectBibleBook(book) => {
                self.selected_bible_book = book.clone();
                self.selected_bible_chapter = 1;
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                let translation = self.config.default_bible_translation.clone();
                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                db.load_bible_chapter(&translation, &book, 1)
                                    .await
                                    .map_err(|e| format!("Failed to load chapter: {e}"))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::BibleChapterLoaded(res)),
                );
            }

            Message::SelectBibleChapter(chapter) => {
                self.selected_bible_chapter = chapter;
                let Some(db) = self.db.clone() else {
                    return Task::none();
                };
                let translation = self.config.default_bible_translation.clone();
                let book = self.selected_bible_book.clone();
                return Task::perform(
                    async move {
                        crate::TOKIO_HANDLE
                            .get()
                            .expect("Tokio runtime not initialized")
                            .spawn(async move {
                                db.load_bible_chapter(&translation, &book, chapter)
                                    .await
                                    .map_err(|e| format!("Failed to load chapter: {e}"))
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("Task join error: {e}")))
                    },
                    |res| cosmic::Action::App(Message::BibleChapterLoaded(res)),
                );
            }

            Message::BibleChapterLoaded(Ok((chapters, verses))) => {
                self.bible_chapters = chapters;
                if let Some(first_v) = verses.first() {
                    self.selected_bible_chapter = first_v.chapter;
                }
                self.bible_chapter_verses = verses;
            }

            Message::BibleChapterLoaded(Err(err)) => {
                self.status_banner = Some(err);
            }

            Message::PresentVerseImmediately(verse) => {
                let slides = SearchHit::Scripture(verse).into_slides();
                if let Some(first_slide) = slides.first() {
                    if let Some(ref key) = first_slide.source_key {
                        if let Some(existing_idx) = self
                            .slides
                            .iter()
                            .position(|s| s.source_key.as_deref() == Some(key.as_str()))
                        {
                            self.current_index = existing_idx;
                            self.is_blackout = false;
                            self.is_text_cleared = false;
                            self.sync_remote_state();
                            return Task::none();
                        }
                    }

                    let insert_idx = self.slides.len();
                    self.slides.extend(slides);
                    self.current_index = insert_idx;
                    self.is_blackout = false;
                    self.is_text_cleared = false;
                    self.sync_remote_state();
                }
            }
        }

        Task::none()
    }
}

fn sync_service_order_slides(
    slides: &mut Vec<SlideContent>,
    current_index: &mut usize,
    source_key: &str,
    replacement: &[SlideContent],
) {
    let mut i = 0;
    while i < slides.len() {
        if slides[i].source_key.as_deref() == Some(source_key) {
            let mut end = i + 1;
            while end < slides.len() && slides[end].source_key.as_deref() == Some(source_key) {
                end += 1;
            }
            slides.splice(i..end, replacement.iter().cloned());
            i += replacement.len();
        } else {
            i += 1;
        }
    }

    if slides.is_empty() {
        *current_index = 0;
    } else if *current_index >= slides.len() {
        *current_index = slides.len() - 1;
    }
}
