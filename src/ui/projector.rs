use crate::app::{Message, SlideContent};
use crate::config::LuminaConfig;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::stack;
use cosmic::iced::widget::text::LineHeight;
use cosmic::iced::{Alignment, Background, Color, ContentFit, Length};
use cosmic::widget::{Space, column, container, image, text};
use cosmic::{Element, Theme};

pub fn view<'a>(
    slide: &'a SlideContent,
    background_frame: Option<image::Handle>,
    solid_background: Option<Color>,
    config: LuminaConfig,
    is_blackout: bool,
    is_text_cleared: bool,
) -> Element<'a, Message> {
    if is_blackout {
        return container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(black_backdrop)))
            .into();
    }

    let has_video_frame = background_frame.is_some();
    let base_bg_color = solid_background.unwrap_or(Color::BLACK);

    // 1. Bottom Layer: Live Video, Motion Background, Screen Capture, or Solid Color
    let media_layer: Element<'a, Message> = if let Some(handle) = background_frame {
        container(
            image(handle)
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Contain),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .class(cosmic::theme::Container::Custom(Box::new(black_backdrop)))
        .into()
    } else {
        container(Space::new().height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(
                move |_theme: &Theme| container::Style {
                    background: Some(Background::Color(base_bg_color)),
                    ..Default::default()
                },
            )))
            .into()
    };

    // 2. Scrim Layer: Soft dark contrast veil so white text stays crisp over bright motion
    let scrim_alpha = if solid_background.is_some() && !has_video_frame {
        0.0
    } else {
        config.video_scrim_opacity.clamp(0.18, 0.48)
    };

    // Scale vertical line spacing & stage padding proportionally for both Output Monitor & Projector
    let main_size = config.projector_main_font_size as f32;
    let footer_size = config.projector_footer_font_size as f32;
    let line_gap = (main_size * 0.34).round().clamp(4.0, 26.0);
    let pad_x = (main_size * 1.1).round().clamp(12.0, 96.0);
    let pad_y = (main_size * 0.7).round().clamp(8.0, 64.0);

    // 3. Foreground Layer: Professionally Spaced Stage Typography
    let text_overlay: Element<'a, Message> = if is_text_cleared || slide.body.trim().is_empty() {
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(
                move |_theme: &Theme| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.0,
                        0.0,
                        0.0,
                        scrim_alpha,
                    ))),
                    ..Default::default()
                },
            )))
            .into()
    } else {
        // Render each non-empty line in a spaced column with generous 1.42x line height
        let lines: Vec<&str> = slide
            .body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();

        let mut body_column = column::with_capacity(lines.len())
            .spacing(line_gap)
            .width(Length::Fill)
            .align_x(Alignment::Center);

        for line in lines {
            body_column = body_column.push(
                text(line)
                    .size(main_size)
                    .line_height(LineHeight::Relative(1.42))
                    .align_x(Horizontal::Center)
                    .align_y(Vertical::Center),
            );
        }

        let mut stage_stack = column::with_capacity(4)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .padding([pad_y as u16, pad_x as u16])
            .push(Space::new().height(Length::Fill))
            .push(body_column)
            .push(Space::new().height(Length::Fill));

        if !slide.footer.trim().is_empty() {
            stage_stack = stage_stack.push(
                container(
                    text(&slide.footer)
                        .size(footer_size)
                        .line_height(LineHeight::Relative(1.3))
                        .align_x(Horizontal::Center),
                )
                .padding([4, 14])
                .class(cosmic::theme::Container::Custom(Box::new(
                    |_theme: &Theme| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.35))),
                        text_color: Some(Color::from_rgba(0.92, 0.94, 0.98, 0.88)),
                        border: cosmic::iced::border::Border {
                            radius: cosmic::iced::border::Radius::from(6.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                ))),
            );
        }

        container(stage_stack)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(
                move |_theme: &Theme| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.0,
                        0.0,
                        0.0,
                        scrim_alpha,
                    ))),
                    text_color: Some(Color::WHITE),
                    ..Default::default()
                },
            )))
            .into()
    };

    stack![media_layer, text_overlay]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn black_backdrop(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::BLACK)),
        text_color: Some(Color::WHITE),
        ..Default::default()
    }
}
