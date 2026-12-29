use crate::app::{Message, SlideContent};
use crate::config::LuminaConfig;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::stack;
use cosmic::iced::{Alignment, Background, Color, ContentFit, Length};
use cosmic::widget::{Space, column, container, image, text};
use cosmic::{Element, Theme};

/// Renders the audience output with live video, screen capture, or custom solid background.
pub fn view<'a>(
    slide: &'a SlideContent,
    background_frame: Option<image::Handle>,
    solid_background: Option<Color>,
    config: LuminaConfig,
    is_blackout: bool,
    is_text_cleared: bool,
) -> Element<'a, Message> {
    let black_backdrop = |_theme: &Theme| container::Style {
        background: Some(Background::Color(Color::BLACK)),
        text_color: Some(Color::WHITE),
        ..Default::default()
    };

    if is_blackout {
        return container(Space::new().height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(black_backdrop)))
            .into();
    }

    let base_color = solid_background.unwrap_or(Color::BLACK);
    let solid_backdrop = move |_theme: &Theme| container::Style {
        background: Some(Background::Color(base_color)),
        text_color: Some(Color::WHITE),
        ..Default::default()
    };

    let has_video_frame = background_frame.is_some();

    // 2. Bottom Layer: Live Video Frame, Screen Capture Frame, or Custom Solid Color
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
            .class(cosmic::theme::Container::Custom(Box::new(solid_backdrop)))
            .into()
    };

    if is_text_cleared {
        return media_layer;
    }

    let scrim_alpha = if solid_background.is_some() && !has_video_frame {
        0.0
    } else {
        config.video_scrim_opacity.clamp(0.0, 0.45)
    };

    let text_scrim = move |_theme: &Theme| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.0,
            0.0,
            0.0,
            scrim_alpha,
        ))),
        text_color: Some(Color::WHITE),
        ..Default::default()
    };

    let main_text = text::title1(&slide.body)
        .size(config.projector_main_font_size)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);

    let footer_text = text::body(&slide.footer)
        .size(config.projector_footer_font_size)
        .align_x(Horizontal::Center);

    let edge_padding = (config.projector_main_font_size / 2).clamp(8, 48);

    let text_overlay = container(
        column::with_capacity(4)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .padding(edge_padding)
            .push(Space::new().height(Length::Fill))
            .push(main_text)
            .push(Space::new().height(Length::Fill))
            .push(footer_text),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .class(cosmic::theme::Container::Custom(Box::new(text_scrim)));

    stack![media_layer, text_overlay]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
