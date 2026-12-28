use crate::app::{Message, SlideContent};
use crate::config::LuminaConfig;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::stack;
use cosmic::iced::{Alignment, Background, Color, ContentFit, Length};
use cosmic::widget::{Space, column, container, image, text};
use cosmic::{Element, Theme};

/// Renders the audience output with optional live video or screen capture behind text.
pub fn view<'a>(
    slide: &'a SlideContent,
    background_frame: Option<image::Handle>,
    config: &'a LuminaConfig,
    is_blackout: bool,
    is_text_cleared: bool,
) -> Element<'a, Message> {
    let black_backdrop = |_theme: &Theme| container::Style {
        background: Some(Background::Color(Color::BLACK)),
        text_color: Some(Color::WHITE),
        ..Default::default()
    };

    // 1. Blackout [B]: cuts both video/capture and text to pure black
    if is_blackout {
        return container(Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(black_backdrop)))
            .into();
    }

    // 2. Bottom Layer: Live Video Frame, Screen Capture Frame, or Solid Black
    let media_layer: Element<'a, Message> = if let Some(handle) = background_frame {
        image(handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        container(container(Space::new()))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(cosmic::theme::Container::Custom(Box::new(black_backdrop)))
            .into()
    };

    // 3. Clear Text [C]: keeps motion video / screen capture playing with no text overlay
    if is_text_cleared {
        return media_layer;
    }

    // 4. Top Layer: Semi-transparent readability scrim + centered typography
    let scrim_alpha = config.video_scrim_opacity.clamp(0.0, 1.0);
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

    let text_overlay = container(
        column::with_capacity(4)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .padding(48)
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
