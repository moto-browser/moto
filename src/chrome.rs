use iced::{
    Alignment, ContentFit, Element, Length,
    alignment::Vertical,
    widget::{
        button,
        image::{self, Handle},
        row, text,
    },
};
use servo::WebViewId;

use crate::MotoMessage;

pub fn tab<'a>(
    id: WebViewId,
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
            text(title)
                .size(12)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            button("X")
                .on_press(MotoMessage::CloseTab(id))
                .padding([0, 4])
                .width(Length::Fill)
                .style(style),
        ]
        .align_y(Vertical::Center),
    )
    .on_press(MotoMessage::TabSelected(id))
    .style(style)
    .into()
}
