// SPDX-License-Identifier: MPL-2.0

use iced::{
    Alignment, ContentFit, Element, Length,
    alignment::Vertical,
    widget::{
        button,
        image::{self, Handle},
        row, text,
    },
    window::Id as IcedWindowId,
};
use servo::WebViewId;

use crate::MotoMessage;

pub fn menubar_button<'a>(text: &'a str) -> Element<'a, MotoMessage> {
    button(text)
        .padding([2, 4])
        .height(24)
        .style(button::primary)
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
    .style(button::primary)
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
        .style(button::primary)
        .width(Length::Fill),
        button("×")
            .on_press(MotoMessage::HistoryRemove(id))
            .style(button::primary)
            .padding([0, 4]),
    ]
    .width(Length::Fill)
    .into()
}

pub fn tab<'a>(
    id: WebViewId,
    window_id: IcedWindowId,
    title: String,
    favicon: Option<image::Handle>,
    active: bool,
) -> Element<'a, MotoMessage> {
    let handle = favicon.unwrap_or(Handle::from_rgba(16, 16, vec![0; 1024]));
    let style = if active {
        button::primary
    } else {
        button::secondary
    };
    button(
        row![
            iced::widget::image(handle)
                .width(16)
                .height(16)
                .content_fit(ContentFit::Contain),
            text(format!(" {} ", title)) // TODO: Has to be a better way to do this
                .size(12)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            button("X")
                .on_press(MotoMessage::CloseTab(id, window_id))
                .padding([0, 4])
                .width(Length::Fill)
                .style(style),
        ]
        .align_y(Vertical::Center),
    )
    .on_press(MotoMessage::TabSelected(id, window_id))
    .style(style)
    .into()
}
