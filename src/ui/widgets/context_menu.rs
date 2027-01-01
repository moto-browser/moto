// SPDX-License-Identifier: MPL-2.0

//! Handles presenting Servo context menus as an Iced overlay.

use iced::widget::{button, column, container, text};
use iced::window::Id as IcedWindowId;
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Theme, Vector};
use servo::{ContextMenu, ContextMenuItem, WebViewId};

use crate::MotoMessage;

pub struct OpenContextMenu {
    pub webview_id: WebViewId,
    pub menu: ContextMenu,
}

/// Builds the Iced menu contents for a Servo context menu.
pub fn menu_element(menu: &ContextMenu, window_id: IcedWindowId) -> Element<'static, MotoMessage> {
    let mut items: Vec<Element<'static, MotoMessage>> = Vec::new();

    for item in menu.items() {
        match item {
            ContextMenuItem::Item {
                label,
                action,
                enabled,
            } => {
                let enabled = *enabled;
                let label = text(label.clone())
                    .size(12)
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill)
                    .align_x(Alignment::Start);
                items.push(
                    button(label)
                        .on_press_maybe(
                            enabled.then_some(MotoMessage::ContextMenuSelect(window_id, *action)),
                        )
                        .padding([4, 8])
                        .width(Length::Fill)
                        .style(move |theme, status| item_style(theme, status, enabled))
                        .into(),
                );
            }
            ContextMenuItem::Separator => {
                items.push(
                    container(iced::widget::rule::horizontal(1))
                        .padding([4, 0])
                        .width(Length::Fill)
                        .into(),
                );
            }
        }
    }

    container(column(items).spacing(1).padding(4))
        .width(256)
        .style(menu_style)
        .into()
}

fn menu_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.weak.color)),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 4.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        text_color: Some(palette.background.weak.text),
        ..container::Style::default()
    }
}

fn item_style(theme: &Theme, status: button::Status, enabled: bool) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: None,
        text_color: if enabled {
            palette.background.weak.text
        } else {
            Color {
                a: 0.4,
                ..palette.background.weak.text
            }
        },
        ..button::Style::default()
    };

    if !enabled {
        return base;
    }

    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.primary.weak.color)),
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.primary.strong.color)),
            ..base
        },
        _ => base,
    }
}
