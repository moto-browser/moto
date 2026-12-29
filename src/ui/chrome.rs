// SPDX-License-Identifier: MPL-2.0

//! Handles anything related to the browser chrome of Moto.

use iced::{
    Alignment, Background, Element, Length, Theme,
    widget::{button, container, row, text},
    window::Id as IcedWindowId,
};

use crate::MotoMessage;

fn menubar_style(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: None,
        text_color: palette.background.base.text,
        ..button::Style::default()
    };

    match status {
        button::Status::Hovered | button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.primary.weak.color)),
            ..base
        },
        _ => base,
    }
}

pub fn menubar_button<'a>(text: &'a str) -> Element<'a, MotoMessage> {
    button(text)
        .padding([2, 4])
        .height(24)
        .on_press(MotoMessage::Noop)
        .style(menubar_style)
        .into()
}

pub fn menubar_list_item<'a>(
    text: impl Into<String>,
    message: MotoMessage,
) -> Element<'a, MotoMessage> {
    button(
        iced::widget::text(text.into())
            .wrapping(text::Wrapping::None)
            .width(Length::Fill)
            .align_x(Alignment::Start),
    )
    .on_press(message)
    .style(menubar_style)
    .into()
}

pub fn menubar_history_item<'a>(
    label: impl Into<String>,
    url: String,
    id: i64,
    window_id: IcedWindowId,
) -> Element<'a, MotoMessage> {
    let mut shortened_label = label.into();
    shortened_label.truncate(32);
    row![
        button(
            iced::widget::text(shortened_label)
                .wrapping(text::Wrapping::None)
                .width(Length::Fill)
                .align_x(Alignment::Start),
        )
        .on_press(MotoMessage::NavigateTo(window_id, url))
        .style(menubar_style)
        .width(Length::Fill),
        button("X")
            .on_press(MotoMessage::HistoryRemove(id))
            .style(menubar_style)
            .padding([5, 4]),
    ]
    .width(Length::Fill)
    .into()
}

pub fn status_text<'a>(text: Option<String>) -> Element<'a, MotoMessage> {
    match text {
        None => iced::widget::space().into(),
        Some(text) => container(container(iced::widget::text(text)).padding([2, 4]).style(
            |theme: &Theme| container::Style {
                background: Some(Background::Color(
                    theme.extended_palette().background.weak.color,
                )),
                ..container::Style::default()
            },
        ))
        .height(Length::Fill)
        .align_y(Alignment::End)
        .into(),
    }
}
