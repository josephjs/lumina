use crate::app::{CreatorTab, LuminaApp, Message};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::widget::text_editor;
use cosmic::iced::{Alignment, Background, Border, Color, Length};
use cosmic::widget::{self, Space, button, column, container, row, slider, text, text_input};
use cosmic::{Element, Theme};

impl LuminaApp {
    pub(crate) fn view_creator_window(&self) -> Element<'_, Message> {
        let song_tab = if self.creator_tab == CreatorTab::Song {
            button::suggested("Song").on_press(Message::SetCreatorTab(CreatorTab::Song))
        } else {
            button::standard("Song").on_press(Message::SetCreatorTab(CreatorTab::Song))
        };

        let preaching_tab = if self.creator_tab == CreatorTab::Preaching {
            button::suggested("Preaching").on_press(Message::SetCreatorTab(CreatorTab::Preaching))
        } else {
            button::standard("Preaching").on_press(Message::SetCreatorTab(CreatorTab::Preaching))
        };

        let timer_tab = if self.creator_tab == CreatorTab::Timer {
            button::suggested("Countdown Timer").on_press(Message::SetCreatorTab(CreatorTab::Timer))
        } else {
            button::standard("Countdown Timer").on_press(Message::SetCreatorTab(CreatorTab::Timer))
        };

        let bg_tab = if self.creator_tab == CreatorTab::Background {
            button::suggested("Background").on_press(Message::SetCreatorTab(CreatorTab::Background))
        } else {
            button::standard("Background").on_press(Message::SetCreatorTab(CreatorTab::Background))
        };

        let verse_tab = if self.creator_tab == CreatorTab::BibleVerse {
            button::suggested("Bible Verse")
                .on_press(Message::SetCreatorTab(CreatorTab::BibleVerse))
        } else {
            button::standard("Bible Verse").on_press(Message::SetCreatorTab(CreatorTab::BibleVerse))
        };

        let tab_bar = row::with_capacity(8)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::title4("Create Presentation Content"))
            .push(Space::new().width(Length::Fill))
            .push(song_tab)
            .push(preaching_tab)
            .push(verse_tab)
            .push(timer_tab)
            .push(bg_tab)
            .push(button::destructive("Close").on_press(Message::ToggleCreatorWindow));

        let content: Element<'_, Message> = match self.creator_tab {
            CreatorTab::Song => self.view_creator_song(),
            CreatorTab::Preaching => self.view_creator_preaching(),
            CreatorTab::BibleVerse => self.view_creator_bible_verse(),
            CreatorTab::Timer => self.view_creator_timer(),
            CreatorTab::Background => self.view_creator_background(),
        };

        container(
            column::with_capacity(2)
                .spacing(12)
                .push(tab_bar)
                .push(content),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .into()
    }

    // ========================================================================
    // 1. Presentation-Style Song Slide Deck Editor
    // ========================================================================
    fn view_creator_song(&self) -> Element<'_, Message> {
        let mode_heading = if self.editing_song_id.is_some() {
            text::heading("Editing Existing Song")
        } else {
            text::heading("New Song")
        };

        let mut header_actions = row::with_capacity(4)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(mode_heading)
            .push(Space::new().width(Length::Fill));

        if self.editing_song_id.is_some() {
            header_actions = header_actions
                .push(button::standard("Cancel Edit").on_press(Message::CancelSongEdit))
                .push(
                    button::suggested("Update Song & Sync Service")
                        .on_press(Message::SaveCreatedSong),
                );
        } else {
            header_actions = header_actions.push(
                button::suggested("Save Song & Add to Service").on_press(Message::SaveCreatedSong),
            );
        }

        let meta_inputs = row::with_capacity(3)
            .spacing(10)
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(3))
                    .spacing(4)
                    .push(text::caption("Song Title *"))
                    .push(
                        text_input("e.g. Amazing Grace", &self.creator_song_title)
                            .on_input(Message::CreatorSongTitleChanged),
                    ),
            )
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(2))
                    .spacing(4)
                    .push(text::caption("Author / Artist"))
                    .push(
                        text_input("e.g. John Newton", &self.creator_song_author)
                            .on_input(Message::CreatorSongAuthorChanged),
                    ),
            )
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(1))
                    .spacing(4)
                    .push(text::caption("CCLI #"))
                    .push(
                        text_input("Optional", &self.creator_song_ccli)
                            .on_input(Message::CreatorSongCcliChanged),
                    ),
            );

        let meta_bar = container(
            column::with_capacity(2)
                .spacing(8)
                .push(header_actions)
                .push(meta_inputs),
        )
        .width(Length::Fill)
        .padding(10)
        .class(cosmic::theme::Container::Card);

        // Left Rail: Slide Deck Thumbnails + Quick Section Presets
        let preset_row_1 = row::with_capacity(3)
            .spacing(4)
            .push(
                button::standard("+ Verse")
                    .width(Length::FillPortion(1))
                    .on_press(Message::AddSongDraftSlide("Verse".into())),
            )
            .push(
                button::standard("+ Chorus")
                    .width(Length::FillPortion(1))
                    .on_press(Message::AddSongDraftSlide("Chorus".into())),
            )
            .push(
                button::standard("+ Bridge")
                    .width(Length::FillPortion(1))
                    .on_press(Message::AddSongDraftSlide("Bridge".into())),
            );

        let preset_row_2 = row::with_capacity(2)
            .spacing(4)
            .push(
                button::standard("+ Pre-Chorus")
                    .width(Length::FillPortion(1))
                    .on_press(Message::AddSongDraftSlide("Pre-Chorus".into())),
            )
            .push(
                button::standard("+ Tag / Outro")
                    .width(Length::FillPortion(1))
                    .on_press(Message::AddSongDraftSlide("Tag".into())),
            );

        let mut slide_list = column::with_capacity(self.creator_song_slides.len()).spacing(6);
        for (idx, slide) in self.creator_song_slides.iter().enumerate() {
            let is_active = idx == self.creator_song_active_idx;
            let raw_text = slide.content.text();
            let first_line = raw_text
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("(Empty slide)");
            let card_title = format!("{}. {} — {}", idx + 1, slide.label, first_line);

            let select_btn = if is_active {
                button::suggested(card_title)
                    .width(Length::Fill)
                    .on_press(Message::SelectSongDraftSlide(idx))
            } else {
                button::standard(card_title)
                    .width(Length::Fill)
                    .on_press(Message::SelectSongDraftSlide(idx))
            };

            let item_controls = row::with_capacity(5)
                .spacing(2)
                .align_y(Alignment::Center)
                .push(select_btn)
                .push(button::text("↑").on_press(Message::MoveSongDraftSlideUp(idx)))
                .push(button::text("↓").on_press(Message::MoveSongDraftSlideDown(idx)))
                .push(button::text("+").on_press(Message::DuplicateSongDraftSlide(idx)))
                .push(button::text("×").on_press(Message::RemoveSongDraftSlide(idx)));

            slide_list = slide_list.push(item_controls);
        }

        let left_deck = container(
            column::with_capacity(4)
                .spacing(8)
                .push(text::heading(format!(
                    "Song Slides ({})",
                    self.creator_song_slides.len()
                )))
                .push(preset_row_1)
                .push(preset_row_2)
                .push(widget::scrollable(slide_list).height(Length::Fill)),
        )
        .width(Length::FillPortion(3))
        .height(Length::Fill)
        .padding(10)
        .class(cosmic::theme::Container::Card);

        // Center: Multi-line Slide Editor for Active Slide
        let active_slide = &self.creator_song_slides[self.creator_song_active_idx];
        let active_text = active_slide.content.text();

        let editor_pane = container(
            column::with_capacity(4)
                .spacing(10)
                .push(
                    row::with_capacity(3)
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .push(text::heading(format!(
                            "Editing Slide {}",
                            self.creator_song_active_idx + 1
                        )))
                        .push(Space::new().width(Length::Fill))
                        .push(text::caption("Section Label:")),
                )
                .push(
                    text_input("Verse 1, Chorus, Bridge...", &active_slide.label)
                        .on_input(Message::SongDraftLabelChanged),
                )
                .push(text::caption(
                    "Type or paste lyrics for this slide (blank line splits into multiple slides):",
                ))
                .push(
                    text_editor(&active_slide.content)
                        .placeholder("Type slide lyrics here...")
                        .height(Length::Fill)
                        .on_action(Message::SongDraftEditorAction),
                ),
        )
        .width(Length::FillPortion(4))
        .height(Length::Fill)
        .padding(12)
        .class(cosmic::theme::Container::Card);

        // Right: Live 16:9 Slide Preview
        let preview_title = if self.creator_song_title.trim().is_empty() {
            active_slide.label.clone()
        } else {
            format!(
                "{} • {}",
                self.creator_song_title.trim(),
                active_slide.label
            )
        };
        let right_preview = self.view_draft_slide_preview(preview_title, active_text);

        let workspace = row::with_capacity(3)
            .spacing(10)
            .height(Length::Fill)
            .push(left_deck)
            .push(editor_pane)
            .push(right_preview);

        column::with_capacity(2)
            .spacing(10)
            .height(Length::Fill)
            .push(meta_bar)
            .push(workspace)
            .into()
    }

    // ========================================================================
    // 2. Presentation-Style Preaching / Sermon Slide Deck Editor
    // ========================================================================
    fn view_creator_preaching(&self) -> Element<'_, Message> {
        let mode_heading = if self.editing_sermon_id.is_some() {
            text::heading("Editing Existing Preaching")
        } else {
            text::heading("New Preaching")
        };

        let mut header_actions = row::with_capacity(4)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(mode_heading)
            .push(Space::new().width(Length::Fill));

        if self.editing_sermon_id.is_some() {
            header_actions = header_actions
                .push(button::standard("Cancel Edit").on_press(Message::CancelSermonEdit))
                .push(
                    button::suggested("Update Preaching & Sync Service")
                        .on_press(Message::SaveCreatedSermon),
                );
        } else {
            header_actions = header_actions.push(
                button::suggested("Save Preaching & Add to Service")
                    .on_press(Message::SaveCreatedSermon),
            );
        }

        let meta_inputs = row::with_capacity(2)
            .spacing(10)
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(3))
                    .spacing(4)
                    .push(text::caption("Sermon Title *"))
                    .push(
                        text_input("e.g. Walking in Faith", &self.creator_sermon_title)
                            .on_input(Message::CreatorSermonTitleChanged),
                    ),
            )
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(2))
                    .spacing(4)
                    .push(text::caption("Speaker / Preacher"))
                    .push(
                        text_input("e.g. Pastor John", &self.creator_sermon_speaker)
                            .on_input(Message::CreatorSermonSpeakerChanged),
                    ),
            );
        let meta_bar = container(
            column::with_capacity(2)
                .spacing(8)
                .push(header_actions)
                .push(meta_inputs),
        )
        .width(Length::Fill)
        .padding(10)
        .class(cosmic::theme::Container::Card);
        // Left Rail: Sermon Slides List
        let mut slide_list = column::with_capacity(self.creator_sermon_slides.len()).spacing(6);
        for (idx, slide) in self.creator_sermon_slides.iter().enumerate() {
            let is_active = idx == self.creator_sermon_active_idx;
            let label = format!("{}. {}", idx + 1, slide.heading);
            let select_btn = if is_active {
                button::suggested(label)
                    .width(Length::Fill)
                    .on_press(Message::SelectSermonDraftSlide(idx))
            } else {
                button::standard(label)
                    .width(Length::Fill)
                    .on_press(Message::SelectSermonDraftSlide(idx))
            };
            let item_controls = row::with_capacity(5)
                .spacing(2)
                .align_y(Alignment::Center)
                .push(select_btn)
                .push(button::text("↑").on_press(Message::MoveSermonDraftSlideUp(idx)))
                .push(button::text("↓").on_press(Message::MoveSermonDraftSlideDown(idx)))
                .push(button::text("+").on_press(Message::DuplicateSermonDraftSlide(idx)))
                .push(button::text("×").on_press(Message::RemoveSermonDraftSlide(idx)));
            slide_list = slide_list.push(item_controls);
        }
        let left_deck = container(
            column::with_capacity(3)
                .spacing(8)
                .push(
                    row::with_capacity(2)
                        .align_y(Alignment::Center)
                        .push(text::heading(format!(
                            "Sermon Slides ({})",
                            self.creator_sermon_slides.len()
                        )))
                        .push(Space::new().width(Length::Fill))
                        .push(
                            button::suggested("+ Add Slide").on_press(Message::AddSermonDraftSlide),
                        ),
                )
                .push(widget::scrollable(slide_list).height(Length::Fill)),
        )
        .width(Length::FillPortion(3))
        .height(Length::Fill)
        .padding(10)
        .class(cosmic::theme::Container::Card);
        // Center: Multi-line Sermon Slide Editor
        let active_slide = &self.creator_sermon_slides[self.creator_sermon_active_idx];
        let active_text = active_slide.content.text();
        let editor_pane = container(
                            column::with_capacity(4)
                            .spacing(10)
                            .push(text::heading(format!(
                            "Editing Slide {}",
                            self.creator_sermon_active_idx + 1
                            )))
                            .push(
                            text_input("Slide Heading / Point Title", &active_slide.heading)
                            .on_input(Message::SermonDraftHeadingChanged),
                            )
                            .push(text::caption(
                            "Type or paste sermon points, scripture quotes, or notes (press Enter for new lines):",
                            ))
                            .push(
                            text_editor(&active_slide.content)
                            .placeholder("Type sermon slide content here...")
                            .height(Length::Fill)
                            .on_action(Message::SermonDraftEditorAction),
                            ),
                            )
                            .width(Length::FillPortion(4))
                            .height(Length::Fill)
                            .padding(12)
                            .class(cosmic::theme::Container::Card);
        // Right: Live 16:9 Slide Preview
        let right_preview =
            self.view_draft_slide_preview(active_slide.heading.clone(), active_text);
        let workspace = row::with_capacity(3)
            .spacing(10)
            .height(Length::Fill)
            .push(left_deck)
            .push(editor_pane)
            .push(right_preview);
        column::with_capacity(2)
            .spacing(10)
            .height(Length::Fill)
            .push(meta_bar)
            .push(workspace)
            .into()
    }
    // Shared 16:9 Live Slide Preview Panel inside Creator
    fn view_draft_slide_preview(
        &self,
        footer_label: String,
        body_text: String,
    ) -> Element<'_, Message> {
        let display_body = if body_text.trim().is_empty() {
            "Slide text preview will appear here as you type...".to_string()
        } else {
            body_text
        };

        let stage_box = container(
            column::with_capacity(4)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .padding(16)
                .push(Space::new().height(Length::Fill))
                .push(
                    text::body(display_body)
                        .align_x(Horizontal::Center)
                        .align_y(Vertical::Center),
                )
                .push(Space::new().height(Length::Fill))
                .push(text::caption(footer_label).align_x(Horizontal::Center)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(210.0))
        .class(cosmic::theme::Container::Custom(Box::new(
            |_theme: &Theme| container::Style {
                background: Some(Background::Color(Color::BLACK)),
                text_color: Some(Color::WHITE),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.2),
                    width: 1.0,
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            },
        )));

        container(
            column::with_capacity(3)
                .spacing(10)
                .push(text::heading("Slide Preview"))
                .push(stage_box)
                .push(text::caption(
                    "Tip: Keep each slide to 2–4 short lines for easy reading from the back row.",
                )),
        )
        .width(Length::FillPortion(3))
        .height(Length::Fill)
        .padding(12)
        .class(cosmic::theme::Container::Card)
        .into()
    }

    // ========================================================================
    // 3. Countdown Timer Tab
    // ========================================================================
    fn view_creator_timer(&self) -> Element<'_, Message> {
        let status_text = if let Some(secs) = self.timer_remaining_secs {
            let mins = secs / 60;
            let rem = secs % 60;
            format!("Timer Active: {:02}:{:02} remaining", mins, rem)
        } else {
            "Timer Stopped".into()
        };
        let duration_row = row::with_capacity(3)
            .spacing(12)
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(2))
                    .spacing(4)
                    .push(text::caption("Timer Heading / Label"))
                    .push(
                        text_input("Service Begins In", &self.creator_timer_label)
                            .on_input(Message::CreatorTimerLabelChanged),
                    ),
            )
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(1))
                    .spacing(4)
                    .push(text::caption("Minutes"))
                    .push(
                        text_input("5", &self.creator_timer_minutes)
                            .on_input(Message::CreatorTimerMinutesChanged),
                    ),
            )
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(1))
                    .spacing(4)
                    .push(text::caption("Seconds"))
                    .push(
                        text_input("00", &self.creator_timer_seconds)
                            .on_input(Message::CreatorTimerSecondsChanged),
                    ),
            );
        let controls = row::with_capacity(3)
            .spacing(10)
            .align_y(Alignment::Center)
            .push(
                button::suggested("Start Timer & Add Slide").on_press(Message::StartCountdownTimer),
            )
            .push(button::destructive("Stop Timer").on_press(Message::StopCountdownTimer))
            .push(text::body(status_text));
        container(
            column::with_capacity(3)
                .spacing(14)
                .push(text::heading("Live Stage Countdown Timer"))
                .push(duration_row)
                .push(controls),
        )
        .width(Length::Fill)
        .padding(16)
        .class(cosmic::theme::Container::Card)
        .into()
    }
    // ========================================================================
    // 4. Solid Background Tab
    // ========================================================================
    fn view_creator_background(&self) -> Element<'_, Message> {
        use crate::media::{BackgroundAnimation, BackgroundStyle, built_in_presets};

        // 1. Curated Worship Presets
        let presets = built_in_presets();
        let mut preset_row = row::with_capacity(presets.len()).spacing(6);
        for preset in presets {
            preset_row = preset_row
                .push(button::standard(preset.name).on_press(Message::LoadBgPreset(preset.config)));
        }

        // 2. Style & Animation Mode Selectors
        let mut style_row = row::with_capacity(4).spacing(6);
        for style in BackgroundStyle::ALL {
            let btn = if self.draft_bg.style == style {
                button::suggested(style.label()).on_press(Message::SetBgStyle(style))
            } else {
                button::standard(style.label()).on_press(Message::SetBgStyle(style))
            };
            style_row = style_row.push(btn);
        }

        let mut anim_row = row::with_capacity(4).spacing(6);
        for anim in BackgroundAnimation::ALL {
            let btn = if self.draft_bg.animation == anim {
                button::suggested(anim.label()).on_press(Message::SetBgAnimation(anim))
            } else {
                button::standard(anim.label()).on_press(Message::SetBgAnimation(anim))
            };
            anim_row = anim_row.push(btn);
        }

        // 3. 3-Stop Color Scheme Editor (Primary, Secondary, Accent)
        let stop_tabs = row::with_capacity(3)
            .spacing(8)
            .push(if self.draft_bg_stop_index == 0 {
                button::suggested("Stop 1: Primary").on_press(Message::SetBgActiveStop(0))
            } else {
                button::standard("Stop 1: Primary").on_press(Message::SetBgActiveStop(0))
            })
            .push(if self.draft_bg_stop_index == 1 {
                button::suggested("Stop 2: Secondary").on_press(Message::SetBgActiveStop(1))
            } else {
                button::standard("Stop 2: Secondary").on_press(Message::SetBgActiveStop(1))
            })
            .push(if self.draft_bg_stop_index == 2 {
                button::suggested("Stop 3: Accent").on_press(Message::SetBgActiveStop(2))
            } else {
                button::standard("Stop 3: Accent").on_press(Message::SetBgActiveStop(2))
            });

        let (r, g, b) = match self.draft_bg_stop_index {
            0 => self.draft_bg.color_primary,
            1 => self.draft_bg.color_secondary,
            _ => self.draft_bg.color_accent,
        };

        let c_pri = self.draft_bg.primary_color();
        let c_sec = self.draft_bg.secondary_color();
        let c_acc = self.draft_bg.accent_color();

        let palette_bar = row::with_capacity(3)
            .spacing(8)
            .push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(36.0)))
                    .width(Length::FillPortion(1))
                    .class(cosmic::theme::Container::Custom(Box::new(
                        move |_theme: &Theme| container::Style {
                            background: Some(Background::Color(c_pri)),
                            border: Border {
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
                                width: 1.0,
                                radius: Radius::from(6.0),
                            },
                            ..Default::default()
                        },
                    ))),
            )
            .push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(36.0)))
                    .width(Length::FillPortion(1))
                    .class(cosmic::theme::Container::Custom(Box::new(
                        move |_theme: &Theme| container::Style {
                            background: Some(Background::Color(c_sec)),
                            border: Border {
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
                                width: 1.0,
                                radius: Radius::from(6.0),
                            },
                            ..Default::default()
                        },
                    ))),
            )
            .push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(36.0)))
                    .width(Length::FillPortion(1))
                    .class(cosmic::theme::Container::Custom(Box::new(
                        move |_theme: &Theme| container::Style {
                            background: Some(Background::Color(c_acc)),
                            border: Border {
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
                                width: 1.0,
                                radius: Radius::from(6.0),
                            },
                            ..Default::default()
                        },
                    ))),
            );

        let color_sliders = column::with_capacity(6)
            .spacing(6)
            .push(text::caption(format!("Red: {r}")))
            .push(slider(0..=255, r, Message::SetBgStopRed))
            .push(text::caption(format!("Green: {g}")))
            .push(slider(0..=255, g, Message::SetBgStopGreen))
            .push(text::caption(format!("Blue: {b}")))
            .push(slider(0..=255, b, Message::SetBgStopBlueChanged));

        // 4. Geometry, Motion Speed & Readability Vignette Sliders
        let motion_sliders = column::with_capacity(6)
            .spacing(6)
            .push(text::caption(format!(
                "Gradient Angle: {:.0}°",
                self.draft_bg.angle_degrees
            )))
            .push(slider(
                0.0..=360.0,
                self.draft_bg.angle_degrees,
                Message::SetBgAngle,
            ))
            .push(text::caption(format!(
                "Animation Speed: {:.2}x",
                self.draft_bg.speed
            )))
            .push(slider(0.2..=2.0, self.draft_bg.speed, Message::SetBgSpeed))
            .push(text::caption(format!(
                "Edge Readability Vignette: {:.0}%",
                self.draft_bg.vignette * 100.0
            )))
            .push(slider(
                0.0..=0.8,
                self.draft_bg.vignette,
                Message::SetBgVignette,
            ));

        // 5. Live Preview & Apply Actions
        let preview_handle = self
            .draft_bg_preview_frame
            .clone()
            .unwrap_or_else(|| self.draft_bg.render_frame(0.0));

        let live_preview = container(
            cosmic::widget::image(preview_handle)
                .width(Length::Fixed(240.0))
                .height(Length::Fixed(135.0))
                .content_fit(cosmic::iced::ContentFit::Contain),
        )
        .width(Length::Fill)
        .height(Length::Fixed(145.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .class(cosmic::theme::Container::Custom(Box::new(
            |_theme: &Theme| container::Style {
                background: Some(Background::Color(Color::BLACK)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.2),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                ..Default::default()
            },
        )));

        let actions = row::with_capacity(2)
            .spacing(10)
            .push(
                button::suggested("Apply to Stage & Projector")
                    .on_press(Message::ApplyProceduralBackground),
            )
            .push(button::standard("Clear Background").on_press(Message::StopBackgroundMedia));

        let left_controls = container(
            column::with_capacity(9)
                .spacing(10)
                .push(text::heading("1. Worship Color Presets"))
                .push(widget::scrollable(preset_row))
                .push(text::heading("2. Background Style"))
                .push(style_row)
                .push(text::heading("3. Motion & Animation"))
                .push(anim_row)
                .push(text::heading("4. 3-Stop Color Palette"))
                .push(stop_tabs)
                .push(palette_bar)
                .push(color_sliders),
        )
        .width(Length::FillPortion(3))
        .padding(14)
        .class(cosmic::theme::Container::Card);

        let right_controls = container(
            column::with_capacity(4)
                .spacing(10)
                .push(text::heading("Live Background Preview"))
                .push(live_preview)
                .push(motion_sliders)
                .push(actions),
        )
        .width(Length::Fill)
        .padding(14)
        .class(cosmic::theme::Container::Card);

        row::with_capacity(2)
            .spacing(12)
            .height(Length::Fill)
            .push(widget::scrollable(left_controls).width(Length::FillPortion(3)))
            .push(widget::scrollable(right_controls).width(Length::FillPortion(2)))
            .into()
    }

    fn view_creator_bible_verse(&self) -> Element<'_, Message> {
        if let Some(ref verse) = self.editing_verse {
            let header = row::with_capacity(3)
                .spacing(10)
                .align_y(Alignment::Center)
                .push(text::heading(format!(
                    "Editing {} {}:{} ({})",
                    verse.book, verse.chapter, verse.verse, verse.translation
                )))
                .push(Space::new().width(Length::Fill))
                .push(button::standard("Cancel").on_press(Message::CancelBibleVerseEdit))
                .push(
                    button::suggested("Save Verse & Sync Service")
                        .on_press(Message::SaveUpdatedBibleVerse),
                )
                .push(
                    button::standard("Split Into 2 Slides")
                        .on_press(Message::SplitBibleVerseIntoTwo),
                );

            container(
                column::with_capacity(3)
                    .spacing(12)
                    .push(header)
                    .push(text::caption(
                        "Correct any typos in the imported scripture text:",
                    ))
                    .push(
                        text_editor(&self.creator_verse_content)
                            .height(Length::Fill)
                            .on_action(Message::CreatorVerseEditorAction),
                    ),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(16)
            .class(cosmic::theme::Container::Card)
            .into()
        } else {
            container(
                column::with_capacity(2)
                    .spacing(8)
                    .push(text::heading("Bible Verse Editor"))
                    .push(text::caption(
                        "Search for any scripture verse in the bottom drawer and click 'Edit' to fix typos.",
                    )),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(16)
            .class(cosmic::theme::Container::Card)
            .into()
        }
    }
}
