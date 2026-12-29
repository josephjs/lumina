use crate::app::{CreatorTab, LuminaApp, Message};
use cosmic::iced::border::Radius;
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

        let tab_bar = row::with_capacity(6)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::title4("Create Presentation Content"))
            .push(Space::new().width(Length::Fill))
            .push(song_tab)
            .push(preaching_tab)
            .push(timer_tab)
            .push(bg_tab);

        let content: Element<'_, Message> = match self.creator_tab {
            CreatorTab::Song => self.view_creator_song(),
            CreatorTab::Preaching => self.view_creator_preaching(),
            CreatorTab::Timer => self.view_creator_timer(),
            CreatorTab::Background => self.view_creator_background(),
        };

        container(
            column::with_capacity(2)
                .spacing(12)
                .push(tab_bar)
                .push(widget::scrollable(content).height(Length::Fill)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .into()
    }

    fn view_creator_song(&self) -> Element<'_, Message> {
        let meta_row = row::with_capacity(3)
            .spacing(10)
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(2))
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

        let instructions = text::caption(
            "Separate each slide with '---' on its own line. Start a block with '[Chorus]' or '[Verse 1]' to label it.",
        );

        let lyrics_input = text_input(
            "[Verse 1]\nAmazing grace! How sweet the sound...\n---\n[Chorus]\nMy chains are gone...",
            &self.creator_song_lyrics,
        )
        .on_input(Message::CreatorSongLyricsChanged);

        let save_btn =
            button::suggested("Save Song & Add to Service").on_press(Message::SaveCreatedSong);

        container(
            column::with_capacity(5)
                .spacing(12)
                .push(meta_row)
                .push(instructions)
                .push(lyrics_input)
                .push(
                    row::with_capacity(2)
                        .push(Space::new().width(Length::Fill))
                        .push(save_btn),
                ),
        )
        .width(Length::Fill)
        .padding(16)
        .class(cosmic::theme::Container::Card)
        .into()
    }

    fn view_creator_preaching(&self) -> Element<'_, Message> {
        let meta_row = row::with_capacity(2)
            .spacing(10)
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(2))
                    .spacing(4)
                    .push(text::caption("Sermon Title *"))
                    .push(
                        text_input("e.g. Walking in Faith", &self.creator_sermon_title)
                            .on_input(Message::CreatorSermonTitleChanged),
                    ),
            )
            .push(
                column::with_capacity(2)
                    .width(Length::FillPortion(1))
                    .spacing(4)
                    .push(text::caption("Speaker / Preacher"))
                    .push(
                        text_input("e.g. Pastor John", &self.creator_sermon_speaker)
                            .on_input(Message::CreatorSermonSpeakerChanged),
                    ),
            );

        let instructions = text::caption(
            "Separate sermon slides using '---'. The first line of each block becomes the slide heading.",
        );

        let body_input = text_input(
            "Point 1: Faith Over Fear\nHebrews 11:1 - Now faith is the substance...\n---\nPoint 2: Trusting God's Timing...",
            &self.creator_sermon_body,
        )
        .on_input(Message::CreatorSermonBodyChanged);

        let save_btn = button::suggested("Save Preaching & Add to Service")
            .on_press(Message::SaveCreatedSermon);

        container(
            column::with_capacity(4)
                .spacing(12)
                .push(meta_row)
                .push(instructions)
                .push(body_input)
                .push(
                    row::with_capacity(2)
                        .push(Space::new().width(Length::Fill))
                        .push(save_btn),
                ),
        )
        .width(Length::Fill)
        .padding(16)
        .class(cosmic::theme::Container::Card)
        .into()
    }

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

    fn view_creator_background(&self) -> Element<'_, Message> {
        let presets = row::with_capacity(5)
            .spacing(8)
            .push(
                button::standard("Pure Black")
                    .on_press(Message::SetSolidBackground(Some(Color::BLACK))),
            )
            .push(
                button::standard("Midnight Blue").on_press(Message::SetSolidBackground(Some(
                    Color::from_rgb(0.06, 0.12, 0.28),
                ))),
            )
            .push(
                button::standard("Deep Crimson").on_press(Message::SetSolidBackground(Some(
                    Color::from_rgb(0.28, 0.05, 0.10),
                ))),
            )
            .push(
                button::standard("Forest Emerald").on_press(Message::SetSolidBackground(Some(
                    Color::from_rgb(0.05, 0.24, 0.18),
                ))),
            )
            .push(
                button::standard("Royal Purple").on_press(Message::SetSolidBackground(Some(
                    Color::from_rgb(0.18, 0.08, 0.32),
                ))),
            );
        let r = self.creator_bg_r;
        let g = self.creator_bg_g;
        let b = self.creator_bg_b;
        let preview_color = Color::from_rgb8(r, g, b);
        let swatch = container(Space::new().width(Length::Fill).height(Length::Fixed(64.0)))
            .width(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(
                move |_theme: &Theme| container::Style {
                    background: Some(Background::Color(preview_color)),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
                        width: 1.0,
                        radius: Radius::from(8.0),
                    },
                    ..Default::default()
                },
            )));
        let sliders = column::with_capacity(6)
            .spacing(8)
            .push(text::caption(format!("Red: {r}")))
            .push(slider(0..=255, r, Message::CreatorBgRedChanged))
            .push(text::caption(format!("Green: {g}")))
            .push(slider(0..=255, g, Message::CreatorBgGreenChanged))
            .push(text::caption(format!("Blue: {b}")))
            .push(slider(0..=255, b, Message::CreatorBgBlueChanged));
        let actions = row::with_capacity(3)
            .spacing(10)
            .push(
                button::suggested("Apply Custom Background")
                    .on_press(Message::ApplyCustomSolidBackground),
            )
            .push(button::standard("Reset to Black").on_press(Message::SetSolidBackground(None)));
        container(
            column::with_capacity(6)
                .spacing(14)
                .push(text::heading("Preset Stage Backgrounds"))
                .push(presets)
                .push(text::heading("Custom Color Builder"))
                .push(swatch)
                .push(sliders)
                .push(actions),
        )
        .width(Length::Fill)
        .padding(16)
        .class(cosmic::theme::Container::Card)
        .into()
    }
}
