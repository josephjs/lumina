use crate::app::{LibraryFilter, LuminaApp, Message, SlideContent, TopMode};
use crate::config::LuminaConfig;
use crate::db::SearchHit;
use crate::media::CaptureSource;
use crate::ui::projector;

use cosmic::iced::border::Radius;
use cosmic::iced::{Alignment, Background, Border, Color, Length};
use cosmic::widget::{
    self, Space, button, column, container, mouse_area, qr_code, row, slider, text, text_input,
    toggler,
};
use cosmic::{Element, Theme};

impl LuminaApp {
    pub(crate) fn view_operator(&self) -> Element<'_, Message> {
        let top_bar = self.view_top_bar();

        let body: Element<'_, Message> = match self.top_mode {
            TopMode::Show => self.view_show_workspace(),
            TopMode::Settings => self.view_settings_workspace(),
        };

        container(column::with_capacity(2).spacing(8).push(top_bar).push(body))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(8)
            .into()
    }

    // ========================================================================
    // 1. FreeShow-Style Top Mode & Live Output Bar
    // ========================================================================
    fn view_top_bar(&self) -> Element<'_, Message> {
        let projector_active = self.projector_window_id.is_some();

        let create_btn = if self.creator_window_id.is_some() {
            button::destructive("Close Creator").on_press(Message::ToggleCreatorWindow)
        } else {
            button::suggested("+ Create Content").on_press(Message::ToggleCreatorWindow)
        };

        let show_tab = if self.top_mode == TopMode::Show {
            button::suggested("Show").on_press(Message::SetTopMode(TopMode::Show))
        } else {
            button::standard("Show").on_press(Message::SetTopMode(TopMode::Show))
        };

        let settings_tab = if self.top_mode == TopMode::Settings {
            button::suggested("Settings").on_press(Message::SetTopMode(TopMode::Settings))
        } else {
            button::standard("Settings").on_press(Message::SetTopMode(TopMode::Settings))
        };

        let clear_btn = if self.is_text_cleared {
            button::destructive("Clear Text [C]").on_press(Message::ToggleClearText)
        } else {
            button::standard("Clear Text [C]").on_press(Message::ToggleClearText)
        };

        let blackout_btn = if self.is_blackout {
            button::destructive("Blackout [B]").on_press(Message::ToggleBlackout)
        } else {
            button::standard("Blackout [B]").on_press(Message::ToggleBlackout)
        };

        let projector_btn = if projector_active {
            button::destructive("Output: LIVE").on_press(Message::ToggleProjectorWindow)
        } else {
            button::suggested("Output: OFF").on_press(Message::ToggleProjectorWindow)
        };

        let timer_btn = if let Some(secs) = self.timer_remaining_secs {
            let mins = secs / 60;
            let rem = secs % 60;
            button::suggested(format!("⏱ {:02}:{:02}", mins, rem))
                .on_press(Message::OpenCreatorOnTab(crate::app::CreatorTab::Timer))
        } else {
            button::standard("⏱ Timer")
                .on_press(Message::OpenCreatorOnTab(crate::app::CreatorTab::Timer))
        };

        let bg_btn = button::standard("🎨 Backgrounds").on_press(Message::OpenCreatorOnTab(
            crate::app::CreatorTab::Background,
        ));

        let mut bar = row::with_capacity(11)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(show_tab)
            .push(settings_tab)
            .push(create_btn)
            .push(timer_btn)
            .push(bg_btn);

        if let Some(ref banner) = self.status_banner {
            bar = bar.push(text::caption(banner));
        }

        bar = bar
            .push(Space::new().width(Length::Fill))
            .push(clear_btn)
            .push(blackout_btn)
            .push(projector_btn);

        container(bar)
            .width(Length::Fill)
            .padding([6, 10])
            .class(cosmic::theme::Container::Card)
            .into()
    }

    // ========================================================================
    // 2. Main "Show" Workspace (3-Column Stage + Bottom Songs & Sermons Drawer)
    // ========================================================================
    fn view_show_workspace(&self) -> Element<'_, Message> {
        let upper_stage = row::with_capacity(3)
            .spacing(8)
            .height(Length::FillPortion(6))
            .push(self.view_project_sidebar())
            .push(self.view_slide_grid())
            .push(self.view_output_sidebar());

        let bottom_drawer = self.view_bottom_drawer();

        column::with_capacity(2)
            .spacing(8)
            .height(Length::Fill)
            .push(upper_stage)
            .push(bottom_drawer)
            .into()
    }

    // ------------------------------------------------------------------------
    // Left Sidebar: Project / Service Order Playlist
    // ------------------------------------------------------------------------
    fn view_project_sidebar(&self) -> Element<'_, Message> {
        let mut service_list = column::with_capacity(self.slides.len()).spacing(4);

        for (idx, slide) in self.slides.iter().enumerate() {
            let is_active = idx == self.current_index;
            let label = format!("{}. {}", idx + 1, slide.title);

            let select_btn = if is_active {
                button::suggested(label)
                    .width(Length::Fill)
                    .on_press(Message::SelectSlide(idx))
            } else {
                button::standard(label)
                    .width(Length::Fill)
                    .on_press(Message::SelectSlide(idx))
            };

            let item_row = row::with_capacity(4)
                .spacing(2)
                .align_y(Alignment::Center)
                .push(select_btn)
                .push(button::text("↑").on_press(Message::MoveSlideUp(idx)))
                .push(button::text("↓").on_press(Message::MoveSlideDown(idx)))
                .push(button::text("×").on_press(Message::RemoveSlide(idx)));

            service_list = service_list.push(item_row);
        }

        let mut header_row = row::with_capacity(3)
            .align_y(Alignment::Center)
            .push(text::heading("Project / Service"))
            .push(Space::new().width(Length::Fill));

        if !self.slides.is_empty() {
            header_row = header_row
                .push(button::destructive("Clear Deck").on_press(Message::ClearServiceDeck));
        }

        container(
            column::with_capacity(3)
                .spacing(8)
                .push(header_row)
                .push(text::caption(format!(
                    "{} items in deck",
                    self.slides.len()
                )))
                .push(widget::scrollable(service_list).height(Length::Fill)),
        )
        .width(Length::FillPortion(2))
        .height(Length::Fill)
        .padding(10)
        .class(cosmic::theme::Container::Card)
        .into()
    }

    // ------------------------------------------------------------------------
    // Center Stage: 4-Column FreeShow Visual Slide Thumbnail Grid
    // ------------------------------------------------------------------------
    fn view_slide_grid(&self) -> Element<'_, Message> {
        const COLS: usize = 4;
        let row_count = self.slides.len().div_ceil(COLS);
        let mut grid_rows = column::with_capacity(row_count).spacing(10);

        for chunk_idx in 0..row_count {
            let start = chunk_idx * COLS;
            let end = (start + COLS).min(self.slides.len());
            let mut row_items = row::with_capacity(COLS).spacing(10);

            for idx in start..end {
                let slide = &self.slides[idx];
                row_items = row_items.push(self.view_slide_thumbnail_card(idx, slide));
            }

            // Fill remaining slots in incomplete rows so cards keep uniform 4-column width
            for _ in end..(start + COLS) {
                row_items = row_items.push(Space::new().width(Length::FillPortion(1)));
            }

            grid_rows = grid_rows.push(row_items);
        }

        if self.slides.is_empty() {
            return container(
                column::with_capacity(3)
                    .spacing(12)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .push(Space::new().height(Length::Fill))
                    .push(text::heading("Your Service Deck is Empty"))
                    .push(
                        button::suggested("+ Create Song, Preaching, Timer, or Background")
                            .on_press(Message::ToggleCreatorWindow),
                    )
                    .push(Space::new().height(Length::Fill)),
            )
            .width(Length::FillPortion(5))
            .height(Length::Fill)
            .padding(10)
            .class(cosmic::theme::Container::Card)
            .into();
        }

        container(
            column::with_capacity(2)
                .spacing(8)
                .push(
                    row::with_capacity(3)
                        .align_y(Alignment::Center)
                        .push(text::heading("Slides Grid"))
                        .push(Space::new().width(Length::Fill))
                        .push(text::caption(
                            "Click any card to project • Space / Arrows to advance",
                        )),
                )
                .push(widget::scrollable(grid_rows).height(Length::Fill)),
        )
        .width(Length::FillPortion(5))
        .height(Length::Fill)
        .padding(10)
        .class(cosmic::theme::Container::Card)
        .into()
    }

    fn view_slide_thumbnail_card<'a>(
        &'a self,
        idx: usize,
        slide: &'a SlideContent,
    ) -> Element<'a, Message> {
        let is_selected = idx == self.current_index;
        let header_color = slide_badge_color(&slide.title);

        let header_bar = container(
            row::with_capacity(3)
                .spacing(6)
                .align_y(Alignment::Center)
                .push(text::caption(format!("{}", idx + 1)))
                .push(text::caption(&slide.title))
                .push(Space::new().width(Length::Fill)),
        )
        .width(Length::Fill)
        .padding([4, 8])
        .class(cosmic::theme::Container::Custom(Box::new(
            move |_theme: &Theme| container::Style {
                background: Some(Background::Color(header_color)),
                text_color: Some(Color::WHITE),
                border: Border {
                    radius: Radius {
                        top_left: 6.0,
                        top_right: 6.0,
                        bottom_right: 0.0,
                        bottom_left: 0.0,
                    },
                    ..Default::default()
                },
                ..Default::default()
            },
        )));
        let body_preview = container(
            text::caption(&slide.body)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(86.0))
        .padding(8);
        let card = container(column::with_capacity(2).push(header_bar).push(body_preview))
            .width(Length::FillPortion(1))
            .class(cosmic::theme::Container::Custom(Box::new(
                move |_theme: &Theme| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.08, 0.09, 0.11, 0.95))),
                    text_color: Some(Color::from_rgb(0.92, 0.93, 0.95)),
                    border: Border {
                        color: if is_selected {
                            Color::from_rgb(0.95, 0.32, 0.52) // FreeShow pink-red active outline
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                        },
                        width: if is_selected { 2.5 } else { 1.0 },
                        radius: Radius::from(6.0),
                    },
                    ..Default::default()
                },
            )));
        mouse_area(card).on_press(Message::SelectSlide(idx)).into()
    }

    // ------------------------------------------------------------------------
    // Right Sidebar: True 16:9 Scaled Broadcast Output Monitor + Stage Controls
    // ------------------------------------------------------------------------
    fn view_output_sidebar(&self) -> Element<'_, Message> {
        static EMPTY_SLIDE: std::sync::OnceLock<SlideContent> = std::sync::OnceLock::new();
        let active_slide = self
            .slides
            .get(self.current_index)
            .unwrap_or_else(|| EMPTY_SLIDE.get_or_init(SlideContent::default));
        let projector_active = self.projector_window_id.is_some();

        // Live status pill in the monitor header
        let status_pill = container(text::caption(if projector_active {
            "● ON AIR"
        } else {
            "○ STANDBY"
        }))
        .padding([3, 8])
        .class(cosmic::theme::Container::Custom(Box::new(
            move |_theme: &Theme| container::Style {
                background: Some(Background::Color(if projector_active {
                    Color::from_rgb(0.78, 0.14, 0.22)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.10)
                })),
                text_color: Some(Color::WHITE),
                border: Border {
                    radius: Radius::from(4.0),
                    ..Default::default()
                },
                ..Default::default()
            },
        )));

        let header = row::with_capacity(3)
            .align_y(Alignment::Center)
            .push(text::heading("Output Monitor"))
            .push(Space::new().width(Length::Fill))
            .push(status_pill);

        let scaled_config = LuminaConfig {
            projector_main_font_size: 14,
            projector_footer_font_size: 10,
            ..self.config.clone()
        };

        let monitor_viewport = container(projector::view(
            active_slide,
            self.current_background_frame(),
            self.solid_background,
            scaled_config,
            self.is_blackout,
            self.is_text_cleared,
        ))
        .width(Length::Fill)
        .height(Length::FillPortion(3))
        .clip(true)
        .padding(3)
        .class(cosmic::theme::Container::Custom(Box::new(
            move |_theme: &Theme| container::Style {
                background: Some(Background::Color(Color::BLACK)),
                border: Border {
                    color: if projector_active {
                        Color::from_rgb(0.85, 0.20, 0.30)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                    },
                    width: 1.5,
                    radius: Radius::from(6.0),
                },
                ..Default::default()
            },
        )));

        // Centered Slide Deck Transport Bar
        let slide_counter = if self.slides.is_empty() {
            "0 / 0".to_string()
        } else {
            format!("{} / {}", self.current_index + 1, self.slides.len())
        };

        let transport_row = row::with_capacity(5)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(Space::new().width(Length::Fill))
            .push(button::standard("← Prev").on_press(Message::PreviousSlide))
            .push(text::body(slide_counter))
            .push(button::suggested("Next →").on_press(Message::NextSlide))
            .push(Space::new().width(Length::Fill));

        // FreeShow-style Layer Clear Strip
        let clear_strip = row::with_capacity(4)
            .spacing(4)
            .push(
                button::standard("Clear BG")
                    .width(Length::FillPortion(1))
                    .on_press(Message::StopBackgroundMedia),
            )
            .push(
                button::standard("Clear Text")
                    .width(Length::FillPortion(1))
                    .on_press(Message::ToggleClearText),
            )
            .push(
                button::standard("Clear All")
                    .width(Length::FillPortion(1))
                    .on_press(Message::ClearAll),
            )
            .push(
                button::destructive("Blackout")
                    .width(Length::FillPortion(1))
                    .on_press(Message::ToggleBlackout),
            );

        // Stage Background & Capture Deck
        let mut media_btn_row = row::with_capacity(3).spacing(6).push(
            button::standard("Load Video")
                .width(Length::FillPortion(1))
                .on_press(Message::OpenVideoBackgroundClicked),
        );

        if self.media_active {
            let pause_label = if self.is_video_paused {
                "Resume"
            } else {
                "Pause"
            };
            media_btn_row = media_btn_row
                .push(
                    button::standard(pause_label)
                        .width(Length::FillPortion(1))
                        .on_press(Message::TogglePauseVideo),
                )
                .push(
                    button::destructive("Unload")
                        .width(Length::FillPortion(1))
                        .on_press(Message::StopBackgroundMedia),
                );
        } else {
            media_btn_row = media_btn_row.push(
                button::standard("Refresh Screens")
                    .width(Length::FillPortion(1))
                    .on_press(Message::RefreshCaptureSources),
            );
        }

        let mut media_section = column::with_capacity(2).spacing(6).push(media_btn_row);

        if let Some(first_source) = self.capture_sources.first() {
            let raw_name = match first_source {
                CaptureSource::Monitor { name, .. } => name.as_str(),
                CaptureSource::Window { title, .. } => title.as_str(),
            };

            let short_name: String = if raw_name.chars().count() > 16 {
                format!("{}…", raw_name.chars().take(15).collect::<String>())
            } else {
                raw_name.to_string()
            };

            let label = match first_source {
                CaptureSource::Monitor { .. } => format!("Share Screen ({short_name})"),
                CaptureSource::Window { .. } => format!("Share Window ({short_name})"),
            };

            // media_section = media_section.push(
            //     button::standard(label)
            //         .width(Length::Fill)
            //         .on_press(Message::StartScreenCapture(first_source.clone())),
            // );

            media_section = media_section.push(
                button::standard(label)
                    .width(Length::Fill)
                    .on_press(Message::RefreshCaptureSources),
            );
        }

        let media_card = container(media_section)
            .width(Length::Fill)
            .padding(8)
            .class(cosmic::theme::Container::Custom(Box::new(
                |_theme: &Theme| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                        width: 1.0,
                        radius: Radius::from(6.0),
                    },
                    ..Default::default()
                },
            )));

        // Quick 1-Click Countdown Timers
        let mut quick_timer_row = row::with_capacity(5)
            .spacing(4)
            .align_y(Alignment::Center)
            .push(text::caption("Timer:"))
            .push(
                button::standard("5m")
                    .width(Length::FillPortion(1))
                    .on_press(Message::StartQuickTimer(5 * 60)),
            )
            .push(
                button::standard("10m")
                    .width(Length::FillPortion(1))
                    .on_press(Message::StartQuickTimer(10 * 60)),
            )
            .push(
                button::standard("15m")
                    .width(Length::FillPortion(1))
                    .on_press(Message::StartQuickTimer(15 * 60)),
            );

        if self.timer_remaining_secs.is_some() {
            quick_timer_row = quick_timer_row
                .push(button::destructive("Stop").on_press(Message::StopCountdownTimer));
        }

        // Quick 1-Click Motion Backgrounds
        let presets = crate::media::built_in_presets();
        let mut quick_bg_row = row::with_capacity(4).spacing(4);
        for preset in presets.into_iter().take(3) {
            let short_label = preset.name.split_whitespace().next().unwrap_or(preset.name);
            quick_bg_row = quick_bg_row.push(
                button::standard(short_label)
                    .width(Length::FillPortion(1))
                    .on_press(Message::ApplyQuickBgPreset(preset.config)),
            );
        }
        quick_bg_row = quick_bg_row.push(button::suggested("More…").on_press(
            Message::OpenCreatorOnTab(crate::app::CreatorTab::Background),
        ));

        let quick_stage_card = container(
            column::with_capacity(3)
                .spacing(6)
                .push(quick_timer_row)
                .push(text::caption("Quick Motion Backgrounds"))
                .push(quick_bg_row),
        )
        .width(Length::Fill)
        .padding(8)
        .class(cosmic::theme::Container::Custom(Box::new(
            |_theme: &Theme| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                ..Default::default()
            },
        )));

        let lower_controls = column::with_capacity(4)
            .spacing(6)
            .width(Length::Fill)
            .push(transport_row)
            .push(clear_strip)
            .push(media_card)
            .push(quick_stage_card);

        container(
            column::with_capacity(3)
                .spacing(6)
                .push(header)
                .push(monitor_viewport)
                .push(widget::scrollable(lower_controls).height(Length::FillPortion(2))),
        )
        .width(Length::FillPortion(2))
        .height(Length::Fill)
        .padding(8)
        .class(cosmic::theme::Container::Card)
        .into()
    }

    // ------------------------------------------------------------------------
    // Bottom Resource Drawer: Songs, Sermons & Bible Library Browser
    // ------------------------------------------------------------------------
    fn view_bottom_drawer(&self) -> Element<'_, Message> {
        let all_tab = if self.library_filter == LibraryFilter::All {
            button::suggested("All Library").on_press(Message::SetLibraryFilter(LibraryFilter::All))
        } else {
            button::standard("All Library").on_press(Message::SetLibraryFilter(LibraryFilter::All))
        };

        let songs_tab = if self.library_filter == LibraryFilter::Songs {
            button::suggested("Songs").on_press(Message::SetLibraryFilter(LibraryFilter::Songs))
        } else {
            button::standard("Songs").on_press(Message::SetLibraryFilter(LibraryFilter::Songs))
        };

        let sermons_tab = if self.library_filter == LibraryFilter::Sermons {
            button::suggested("Sermons").on_press(Message::SetLibraryFilter(LibraryFilter::Sermons))
        } else {
            button::standard("Sermons").on_press(Message::SetLibraryFilter(LibraryFilter::Sermons))
        };

        let bible_tab = if self.library_filter == LibraryFilter::Bible {
            button::suggested("Bible").on_press(Message::SetLibraryFilter(LibraryFilter::Bible))
        } else {
            button::standard("Bible").on_press(Message::SetLibraryFilter(LibraryFilter::Bible))
        };

        let search_input = text_input(
            "Search Songs, Sermons, or Scripture (e.g. John 3:16 or 'grace')...",
            &self.search_query,
        )
        .width(Length::Fixed(420.0))
        .on_input(Message::SearchQueryChanged);

        let drawer_header = row::with_capacity(7)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::heading("Library"))
            .push(all_tab)
            .push(songs_tab)
            .push(sermons_tab)
            .push(bible_tab)
            .push(Space::new().width(Length::Fill))
            .push(search_input);

        // ====================================================================
        // Dedicated Interactive Bible Browser (Books -> Chapters -> Verses)
        // ====================================================================
        if self.library_filter == LibraryFilter::Bible && self.search_query.trim().is_empty() {
            // BibleTime SWORD & Imported Translations Switcher Strip
            let mut trans_row = row::with_capacity(self.sword_modules.len() + 2)
                .spacing(6)
                .align_y(Alignment::Center)
                .push(text::caption("BibleTime Translations:"));

            for module in &self.sword_modules {
                let is_active = self
                    .config
                    .default_bible_translation
                    .eq_ignore_ascii_case(&module.code);
                let btn = if is_active {
                    button::suggested(&module.code)
                        .on_press(Message::SelectSwordTranslation(module.clone()))
                } else {
                    button::standard(&module.code)
                        .on_press(Message::SelectSwordTranslation(module.clone()))
                };
                trans_row = trans_row.push(btn);
            }

            if self.bible_books.is_empty() {
                let empty_msg = if self.sword_modules.is_empty() {
                    "No BibleTime modules found in ~/.sword or /usr/share/sword. Install a Bible in BibleTime or import an XML file in Settings."
                } else {
                    "Click a BibleTime translation above to load its books and chapters."
                };

                return container(
                    column::with_capacity(3)
                        .spacing(8)
                        .push(drawer_header)
                        .push(widget::scrollable(trans_row))
                        .push(text::caption(empty_msg)),
                )
                .width(Length::Fill)
                .height(Length::FillPortion(4))
                .padding(10)
                .class(cosmic::theme::Container::Card)
                .into();
            }

            // Column 1: Compact Books List (160px fixed)
            let mut books_col = column::with_capacity(self.bible_books.len())
                .spacing(4)
                .padding([0, 4, 0, 0]);
            for book in &self.bible_books {
                let btn = if *book == self.selected_bible_book {
                    button::suggested(book)
                        .width(Length::Fill)
                        .on_press(Message::SelectBibleBook(book.clone()))
                } else {
                    button::standard(book)
                        .width(Length::Fill)
                        .on_press(Message::SelectBibleBook(book.clone()))
                };
                books_col = books_col.push(btn);
            }

            // Column 2: Compact Chapter Numbers (68px fixed)
            let mut chapters_col = column::with_capacity(self.bible_chapters.len())
                .spacing(4)
                .padding([0, 4, 0, 0]);
            for &ch in &self.bible_chapters {
                let label = format!("{ch}");
                let btn = if ch == self.selected_bible_chapter {
                    button::suggested(label)
                        .width(Length::Fill)
                        .on_press(Message::SelectBibleChapter(ch))
                } else {
                    button::standard(label)
                        .width(Length::Fill)
                        .on_press(Message::SelectBibleChapter(ch))
                };
                chapters_col = chapters_col.push(btn);
            }

            // Column 3: Full-Width Wrapping Verse Cards (Zero Horizontal Clipping)
            let mut verses_col = column::with_capacity(self.bible_chapter_verses.len())
                .spacing(6)
                .width(Length::Fill)
                .padding([0, 8, 0, 0]);

            for v in &self.bible_chapter_verses {
                let verse_card = container(
                    row::with_capacity(3)
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .push(
                            text::heading(format!("{}:{}", v.chapter, v.verse))
                                .width(Length::Fixed(54.0)),
                        )
                        .push(text::body(&v.text).width(Length::Fill))
                        .push(
                            button::suggested("Present")
                                .on_press(Message::PresentVerseImmediately(v.clone())),
                        ),
                )
                .width(Length::Fill)
                .padding([8, 12])
                .class(cosmic::theme::Container::Custom(Box::new(
                    |_theme: &Theme| container::Style {
                        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
                        border: Border {
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                            width: 1.0,
                            radius: Radius::from(6.0),
                        },
                        ..Default::default()
                    },
                )));

                verses_col = verses_col.push(
                    mouse_area(verse_card).on_press(Message::PresentVerseImmediately(v.clone())),
                );
            }

            let chapter_and_verses = row::with_capacity(2)
                .spacing(6)
                .width(Length::Fill)
                .height(Length::Fill)
                .push(
                    widget::scrollable(chapters_col)
                        .width(Length::Fixed(68.0))
                        .height(Length::Fill),
                )
                .push(
                    widget::scrollable(verses_col)
                        .width(Length::Fill)
                        .height(Length::Fill),
                );

            let bible_browser = row::with_capacity(2)
                .spacing(12)
                .width(Length::Fill)
                .height(Length::Fill)
                .push(
                    widget::scrollable(books_col)
                        .width(Length::Fixed(160.0))
                        .height(Length::Fill),
                )
                .push(chapter_and_verses);

            let mut bible_container = column::with_capacity(3).spacing(8).push(drawer_header);

            if !self.sword_modules.is_empty() {
                bible_container = bible_container.push(widget::scrollable(trans_row));
            }

            bible_container = bible_container.push(bible_browser);

            return container(bible_container)
                .width(Length::Fill)
                .height(Length::FillPortion(4))
                .padding(10)
                .class(cosmic::theme::Container::Card)
                .into();
        }

        // ====================================================================
        // Unified Search & Songs / Sermons Browser
        // ====================================================================
        let mut results_list = column::with_capacity(self.search_results.len()).spacing(6);

        if self.search_results.is_empty() {
            results_list = results_list.push(text::caption(
                "No matching Songs, Sermons, or Verses found. Try another search or click 'Bible' to browse chapters.",
            ));
        } else {
            for hit in &self.search_results {
                let matches_filter = match (self.library_filter, hit) {
                    (LibraryFilter::All, _) => true,
                    (LibraryFilter::Songs, SearchHit::Song(_)) => true,
                    (LibraryFilter::Sermons, SearchHit::Preaching(_)) => true,
                    (LibraryFilter::Bible, SearchHit::Scripture(_)) => true,
                    _ => false,
                };
                if !matches_filter {
                    continue;
                }

                let (badge, title, snippet, edit_msg) = match hit {
                    SearchHit::Song(s) => {
                        let display_title = if s.author.trim().is_empty() {
                            s.title.clone()
                        } else {
                            format!("{} — {}", s.title, s.author)
                        };
                        (
                            "[SONG]",
                            display_title,
                            s.lyrics.replace('\n', " / "),
                            Some(Message::EditSongRequested(s.song_id)),
                        )
                    }
                    SearchHit::Preaching(p) => (
                        "[SERMON]",
                        format!("{} — {}", p.sermon_title, p.heading),
                        p.body.replace('\n', " "),
                        Some(Message::EditSermonRequested(p.sermon_id)),
                    ),
                    SearchHit::Scripture(v) => (
                        "[BIBLE]",
                        format!("{} {}:{} ({})", v.book, v.chapter, v.verse, v.translation),
                        v.text.clone(),
                        None,
                    ),
                };

                let mut hit_row = row::with_capacity(3)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .push(
                        button::standard(format!("{badge}  {title}  —  {snippet}"))
                            .width(Length::Fill)
                            .on_press(Message::AddSearchHitToService(hit.clone())),
                    )
                    .push(
                        button::suggested("+ Add to Show")
                            .on_press(Message::AddSearchHitToService(hit.clone())),
                    );

                if let Some(msg) = edit_msg {
                    hit_row = hit_row.push(button::standard("Edit").on_press(msg));
                }

                results_list = results_list.push(hit_row);
            }
        }
        container(
            column::with_capacity(2)
                .spacing(8)
                .push(drawer_header)
                .push(widget::scrollable(results_list).height(Length::Fill)),
        )
        .width(Length::Fill)
        .height(Length::FillPortion(2))
        .padding(10)
        .class(cosmic::theme::Container::Card)
        .into()
    }

    // ========================================================================
    // 3. Dedicated "Settings" Workspace (Projector Settings + Mobile Remote QR)
    // ========================================================================
    fn view_settings_workspace(&self) -> Element<'_, Message> {
        let projector_card = container(
            column::with_capacity(6)
                .spacing(14)
                .push(text::title4("Projector Display Settings"))
                .push(text::body(format!(
                    "Main Slide Font Size: {}px",
                    self.config.projector_main_font_size
                )))
                .push(slider(
                    24..=96,
                    self.config.projector_main_font_size,
                    Message::SetProjectorFontSize,
                ))
                .push(text::body("Default Bible Translation"))
                .push(
                    text_input("ESV", &self.config.default_bible_translation)
                        .width(Length::Fixed(240.0))
                        .on_input(Message::SetDefaultTranslation),
                )
                .push(
                    toggler(self.config.loop_background_videos)
                        .label("Loop Background Videos Automatically".to_string())
                        .on_toggle(Message::ToggleLoopVideos),
                ),
        )
        .width(Length::FillPortion(1))
        .height(Length::Fill)
        .padding(20)
        .class(cosmic::theme::Container::Card);
        let remote_card = container(if let Some(ref data) = self.qr_data {
            column::with_capacity(5)
                .spacing(12)
                .align_x(Alignment::Center)
                .push(text::title4("Mobile Stage Remote"))
                .push(text::caption(
                    "Scan this QR code from a phone or tablet on the same Wi-Fi network.",
                ))
                .push(qr_code(data).cell_size(6))
                .push(text::heading(format!("PIN: {}", self.remote_server.pin)))
                .push(text::body(&self.remote_server.connect_url))
        } else {
            column::with_capacity(2)
                .spacing(10)
                .push(text::title4("Mobile Stage Remote"))
                .push(text::caption("Remote WebSocket server offline"))
        })
        .width(Length::FillPortion(1))
        .height(Length::Fill)
        .padding(20)
        .class(cosmic::theme::Container::Card);

        let transfer_card = container(
            column::with_capacity(4)
                .spacing(12)
                .push(text::title4("Library Backup: Import & Export"))
                .push(text::caption(
                    "Export all Songs (.xml) and Sermons (.md) to a folder, or import exported files back into your database.",
                ))
                .push(
                    row::with_capacity(2)
                        .spacing(10)
                        .push(
                            button::suggested("Import XML / MD Files")
                                .on_press(Message::ImportContentClicked),
                        )
                        .push(
                            button::standard("Export All Songs & Sermons")
                                .on_press(Message::ExportLibraryClicked),
                        ),
                ),
        )
        .width(Length::Fill)
        .padding(20)
        .class(cosmic::theme::Container::Card);

        let left_settings = column::with_capacity(2)
            .spacing(12)
            .width(Length::FillPortion(1))
            .height(Length::Fill)
            .push(projector_card)
            .push(transfer_card);

        row::with_capacity(2)
            .spacing(12)
            .height(Length::Fill)
            .push(left_settings)
            .push(remote_card)
            .into()
    }
}
/// Assigns FreeShow-style color-coded header accents based on slide section title.
fn slide_badge_color(title: &str) -> Color {
    let lower = title.to_lowercase();
    if lower.contains("chorus") || lower.contains("refrain") {
        Color::from_rgb(0.16, 0.56, 0.44) // Emerald green
    } else if lower.contains("bridge") || lower.contains("tag") {
        Color::from_rgb(0.75, 0.42, 0.14) // Warm amber
    } else if lower.contains(':') {
        Color::from_rgb(0.46, 0.30, 0.72) // Scripture purple
    } else {
        Color::from_rgb(0.20, 0.44, 0.74) // Default Verse/Slide blue
    }
}
