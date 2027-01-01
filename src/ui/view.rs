// SPDX-License-Identifier: MPL-2.0

//! Handles the Iced view that makes up the layout of a Moto window.

use iced::widget::rule::Style;
use iced::widget::shader::Shader;
use iced::widget::{Stack, button, column, container, mouse_area, row, text, text_input};
use iced::window::Id as IcedWindowId;
use iced::{Element, Length, Point, Theme};
use iced_aw::menu::Item;
use iced_aw::{Menu, menu_bar, menu_items};

use crate::MotoState;
use crate::delegates::webview_delegate::interaction_for_cursor;
use crate::input::CHROME_HEIGHT;
use crate::messaging::MotoMessage;
use crate::rendering::ServoProgram;
use crate::ui::chrome::{menubar_button, menubar_history_item, menubar_list_item, status_text};
use crate::ui::widgets::color_picker::color_picker_element;
use crate::ui::widgets::context_menu::menu_element;
use crate::ui::widgets::overlay_host::OverlayHost;
use crate::ui::widgets::tab_bar::{Tab, TabBar};

pub fn view(state: &MotoState, window_id: IcedWindowId) -> Element<'_, MotoMessage> {
    let window = state
        .windows
        .get(&window_id)
        .expect("Failed to get window!");
    let Some(id) = window.focused_webview else {
        return column![].into();
    };
    let webview = state.webviews.get(&id);
    let separator = || {
        Item::new(
            container(iced::widget::rule::horizontal(1))
                .padding([4, 0])
                .width(Length::Fill),
        )
        .close_on_click(false)
    };
    let mut history_items: Vec<Item<'_, _, _, _>> = state
        .history
        .iter()
        .map(|entry| {
            let label = if entry.title.trim().is_empty() {
                entry.url.clone()
            } else {
                entry.title.clone()
            };
            Item::new(menubar_history_item(
                label,
                entry.url.clone(),
                entry.id,
                window_id,
            ))
        })
        .collect();
    if history_items.is_empty() {
        history_items.push(Item::new(text("No history")));
    } else {
        history_items.push(separator());
        history_items.push(Item::new(menubar_list_item(
            "Clear History",
            MotoMessage::HistoryClear,
        )));
    }
    let history_menu = Menu::new(history_items).width(320);
    let is_bookmarked = state
        .bookmarks
        .iter()
        .any(|bookmark| bookmark.url == *window.address_bar.borrow());
    let bookmarks_menu = if !state.bookmarks.is_empty() {
        Menu::new(
            state
                .bookmarks
                .iter()
                .map(|bookmark| {
                    let label = if bookmark.title.trim().is_empty() {
                        bookmark.url.clone()
                    } else {
                        bookmark.title.clone()
                    };
                    Item::new(menubar_list_item(
                        label,
                        MotoMessage::NavigateTo(window_id, bookmark.url.clone()),
                    ))
                })
                .collect(),
        )
    } else {
        Menu::new(vec![Item::new(text("No bookmarks"))])
    };
    let tabs: Vec<Tab> = {
        let favicons = state.favicons.borrow();
        window
            .tab_list
            .iter()
            .map(|tab_id| {
                let w = state.webviews.get(tab_id).expect("WebView became invalid!");
                let mut title = w.page_title().unwrap_or("New Tab".to_string());
                title.truncate(32);
                Tab {
                    id: *tab_id,
                    title,
                    favicon: favicons.get(tab_id).cloned(),
                }
            })
            .collect()
    };
    let tab_strip = TabBar::new(window_id, tabs, id);
    let base_view = column![
        // Menubar
        menu_bar!(
            (
                menubar_button("File"),
                Menu::new(menu_items!(
                    (menubar_list_item("New Tab", MotoMessage::NewTab(window_id))),
                    (menubar_list_item("New Window", MotoMessage::NewWindow)),
                    (menubar_list_item("Quit", MotoMessage::Quit))
                ))
                .width(128)
            ),
            (menubar_button("History"), history_menu),
            (menubar_button("Bookmarks"), bookmarks_menu.width(256)),
            (menubar_button("Help")), // TODO: Help
        )
        .height(24),
        // Spacer
        iced::widget::rule::horizontal(4).style(|theme: &Theme| Style {
            color: theme.palette().background,
            ..iced::widget::rule::default(theme)
        }),
        // Tabs
        row![
            tab_strip,
            button("+").on_press(MotoMessage::NewTab(window_id))
        ],
        // Toolbar
        row![
            // Forward/Back History Buttons
            button("←")
                .on_press_maybe(
                    webview
                        .and_then(|w| w.can_go_back().then(|| MotoMessage::HistoryBack(window_id)))
                )
                .padding([4, 4])
                .height(32),
            button("→")
                .on_press_maybe(webview.and_then(|w| {
                    w.can_go_forward()
                        .then(|| MotoMessage::HistoryForward(window_id))
                }))
                .padding([4, 4])
                .height(32),
            button("🗘")
                .on_press_maybe(webview.map(|w| MotoMessage::RefreshTab(w.id())))
                .padding([4, 4])
                .height(32),
            // Address bar
            text_input("Type URL here...", &window.address_bar.borrow_mut())
                .on_input(move |value| MotoMessage::AddressBarChanged(value, window_id))
                .on_submit(MotoMessage::AddressBarSubmit(window_id)),
            button(if is_bookmarked { "★" } else { "☆" })
                .on_press_maybe(webview.and_then(|w| {
                    w.url().map(|url| {
                        MotoMessage::ToggleBookmark(
                            url.to_string(),
                            w.page_title().unwrap_or("Page".to_string()),
                        )
                    })
                }))
                .padding([4, 4])
                .height(32),
        ]
        .height(32),
        // Servo view
        mouse_area(
            Shader::new(ServoProgram {
                frame: window.frame.clone(),
                viewport_size: window.viewport_size.clone(),
                window_id,
            })
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .interaction(interaction_for_cursor(window.cursor_state.get())),
    ];
    let status_text = status_text(webview.and_then(|w| w.status_text()));
    let mut combined_view = Stack::new();
    combined_view = combined_view.push(base_view);
    combined_view = combined_view.push(status_text);
    let mut combined_view: Element<'_, MotoMessage> = combined_view.into();

    if let Some(open) = window
        .color_picker
        .as_ref()
        .filter(|open| open.webview_id == id)
    {
        combined_view = color_picker_element(combined_view, window_id, open);
    }

    if let Some(open) = window
        .context_menu
        .as_ref()
        .filter(|open| open.webview_id == id)
    {
        let rect = open.menu.position();
        let position = Point::new(rect.min.x as f32, rect.min.y as f32 + CHROME_HEIGHT);
        combined_view = OverlayHost::new(combined_view, MotoMessage::ContextMenuDismiss(window_id))
            .positioned(position, menu_element(&open.menu, window_id))
            .into();
    }

    combined_view
}
