// SPDX-License-Identifier: MPL-2.0

//! Handles anything related to Iced message passing for Moto.

use std::collections::HashSet;
use std::rc::Rc;
use std::str::FromStr;

use ::servo::{ContextMenuAction, GamepadIndex, WebViewBuilder, WebViewId};
use iced::event::Status;
use iced::futures::channel::mpsc::UnboundedSender;
use iced::window::{self as IcedWindow, Id as IcedWindowId};
use iced::{Color, Event, Task};
use url::Url;

use crate::MotoState;
use crate::delegates::webview_delegate::MotoWebViewDelegate;
use crate::input::handle_iced_event;
use crate::rendering::render_servo;
use crate::servo::{MotoServoEvent, initialize_servo, spin_servo};
use crate::ui::widgets::color_picker::to_rgb_color;
use crate::ui::window::MotoWindow;
use crate::ui::window_icon;

#[derive(Clone)]
pub enum MotoMessage {
    InstallWaker(UnboundedSender<MotoServoEvent>),
    ServoWake,
    IcedEvent(Event, Status, IcedWindowId),
    AddressBarChanged(String, IcedWindowId),
    AddressBarSubmit(IcedWindowId),
    HistoryBack(IcedWindowId),
    HistoryForward(IcedWindowId),
    HistoryRemove(i64),
    HistoryClear,
    NavigateTo(IcedWindowId, String),
    Quit,
    ViewportResized((u32, u32), IcedWindowId),
    NewTab(IcedWindowId),
    CloseTab(WebViewId, IcedWindowId),
    TabSelected(WebViewId, IcedWindowId),
    TabReordered(IcedWindowId, Vec<WebViewId>),
    RefreshTab(WebViewId),
    NewWindow,
    ToggleBookmark(String, String),
    ContextMenuSelect(IcedWindowId, ContextMenuAction),
    ContextMenuDismiss(IcedWindowId),
    ColorPickerSubmit(IcedWindowId, Color),
    ColorPickerCancel(IcedWindowId),
    Gamepad(gilrs::Event, String, GamepadIndex),
    Noop,
}

pub fn update(state: &mut MotoState, message: MotoMessage) -> Task<MotoMessage> {
    match message {
        MotoMessage::InstallWaker(sender) => {
            if state.servo.is_none() {
                initialize_servo(state, sender);
            }
        }
        MotoMessage::ServoWake => {
            spin_servo(state);
        }
        MotoMessage::IcedEvent(event, status, window_id) => {
            return handle_iced_event(state, event, status, window_id);
        }
        MotoMessage::AddressBarChanged(url, window_id) => {
            state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!")
                .address_bar
                .replace(url);
        }
        MotoMessage::AddressBarSubmit(window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview
                && let Ok(url) = window.address_bar.borrow().parse::<Url>()
                && let Some(w) = state.webviews.get(id)
            {
                w.load(url);
            }
        }
        MotoMessage::HistoryBack(window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview {
                state.webviews.get(id).map(|w| w.go_back(1));
            }
        }
        MotoMessage::HistoryForward(window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview {
                state.webviews.get(id).map(|w| w.go_forward(1));
            }
        }
        MotoMessage::HistoryRemove(id) => {
            if let Err(error) = state.db.remove_history_entry(id) {
                eprintln!("Failed to remove history entry: {error}");
            }
            state.reload_history();
        }
        MotoMessage::HistoryClear => {
            if let Err(error) = state.db.clear_history() {
                eprintln!("Failed to clear history: {error}");
            }
            state.reload_history();
        }
        MotoMessage::NavigateTo(window_id, url) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if let Some(id) = &window.focused_webview
                && let Ok(servo_url) = Url::from_str(&url)
            {
                *window.address_bar.borrow_mut() = servo_url.to_string();
                if let Some(w) = state.webviews.get(id) {
                    w.load(servo_url);
                }
            }
        }
        MotoMessage::Quit => {
            return iced::exit();
        }
        MotoMessage::ViewportResized((w, h), window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            window.viewport_size.set((w, h));

            if let Some(id) = &window.focused_webview
                && let Some(wv) = state.webviews.get(id)
            {
                wv.resize((w, h).into())
            }
        }
        MotoMessage::NewTab(window_id) => {
            let Some(servo) = &state.servo else {
                return Task::none();
            };
            let gamepad_delegate = state.gamepad_delegate.clone();
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            let delegate = MotoWebViewDelegate::new(
                window.address_bar.clone(),
                window.cursor_state.clone(),
                window.frame_dirty.clone(),
                state.favicons.clone(),
                state.history_events.clone(),
                state.embedder_control_events.clone(),
            );
            let mut builder = WebViewBuilder::new(servo, window.rendering_context.clone())
                .delegate(Rc::new(delegate))
                .url("https://duckduckgo.com".parse().unwrap());
            if let Some(gamepad_delegate) = gamepad_delegate {
                builder = builder.gamepad_delegate(gamepad_delegate);
            }
            let webview = builder.build();

            if let Some(old_id) = window.focused_webview.replace(webview.id())
                && let Some(w) = state.webviews.get(&old_id)
            {
                w.hide()
            }
            webview.show();
            window.tab_list.push(webview.id());
            state.webviews.insert(webview.id(), webview);
        }
        MotoMessage::CloseTab(id, window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            if window
                .context_menu
                .as_ref()
                .is_some_and(|open| open.webview_id == id)
            {
                window.context_menu = None;
            }
            if window
                .color_picker
                .as_ref()
                .is_some_and(|open| open.webview_id == id)
            {
                window.color_picker = None;
            }
            if let Some((_, w)) = state.webviews.remove_entry(&id) {
                w.hide();
            }
            window.tab_list.retain(|tab_id| *tab_id != id);
            if state.webviews.is_empty() {
                return iced::exit();
            } else if let Some(id) = window.tab_list.last()
                && let Some(w) = state.webviews.get(id)
            {
                w.show();
                window.focused_webview = Some(*id);
            }
        }
        MotoMessage::TabSelected(id, window_id) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            window.context_menu = None;
            window.color_picker = None;
            if let Some(old_id) = window.focused_webview.replace(id)
                && let Some(w) = state.webviews.get(&old_id)
            {
                w.hide();
            }
            if let Some(w) = state.webviews.get(&id) {
                w.show();
            }
            render_servo(state, window_id);
        }
        MotoMessage::TabReordered(window_id, order) => {
            let window = state
                .windows
                .get_mut(&window_id)
                .expect("Failed to get window!");
            let mut seen = HashSet::with_capacity(order.len());
            if order.len() == window.tab_list.len()
                && order.iter().all(|id| window.tab_list.contains(id))
                && order.iter().all(|id| seen.insert(*id))
            {
                window.tab_list = order;
            }
        }
        MotoMessage::RefreshTab(id) => {
            if let Some(w) = state.webviews.get(&id) {
                w.reload();
            }
        }
        MotoMessage::NewWindow => {
            let Some(servo) = &state.servo else {
                panic!("Could not find Servo!");
            };
            let gamepad_delegate = state.gamepad_delegate.clone();
            let settings = iced::window::Settings {
                icon: Some(window_icon()),
                ..Default::default()
            };
            let (id, task) = IcedWindow::open(settings);

            let mut new_window = MotoWindow::default();

            let delegate = MotoWebViewDelegate::new(
                new_window.address_bar.clone(),
                new_window.cursor_state.clone(),
                new_window.frame_dirty.clone(),
                state.favicons.clone(),
                state.history_events.clone(),
                state.embedder_control_events.clone(),
            );

            let mut builder = WebViewBuilder::new(servo, new_window.rendering_context.clone())
                .delegate(Rc::new(delegate))
                .url("https://www.servo.org/".parse().unwrap());
            if let Some(gamepad_delegate) = gamepad_delegate {
                builder = builder.gamepad_delegate(gamepad_delegate);
            }
            let webview = builder.build();

            let (width, height) = new_window.viewport_size.get();
            if width > 0 && height > 0 {
                webview.resize((width, height).into());
            }

            new_window.focused_webview = Some(webview.id());
            new_window.tab_list.push(webview.id());
            state.webviews.insert(webview.id(), webview);

            state.windows.insert(id, new_window);
            state.focused_window.replace(id);
            return task.discard();
        }
        MotoMessage::ToggleBookmark(url, title) => {
            let result = match state.bookmarks.iter().find(|bookmark| bookmark.url == url) {
                Some(bookmark) => state.db.remove_bookmark(&bookmark.url),
                None => state.db.add_bookmark(&url, &title),
            };
            if let Err(error) = result {
                eprintln!("Failed to update bookmark: {error}");
            }
            state.reload_bookmarks();
        }
        MotoMessage::ContextMenuSelect(window_id, action) => {
            if let Some(window) = state.windows.get_mut(&window_id)
                && let Some(open) = window.context_menu.take()
            {
                open.menu.select(action);
            }
            spin_servo(state);
        }
        MotoMessage::ContextMenuDismiss(window_id) => {
            if let Some(window) = state.windows.get_mut(&window_id)
                && let Some(open) = window.context_menu.take()
            {
                open.menu.dismiss();
            }
            spin_servo(state);
        }
        MotoMessage::ColorPickerSubmit(window_id, color) => {
            if let Some(window) = state.windows.get_mut(&window_id)
                && let Some(mut open) = window.color_picker.take()
            {
                open.picker.select(Some(to_rgb_color(color)));
                open.picker.submit();
            }
            spin_servo(state);
        }
        MotoMessage::ColorPickerCancel(window_id) => {
            if let Some(window) = state.windows.get_mut(&window_id) {
                window.color_picker = None;
            }
            spin_servo(state);
        }
        MotoMessage::Gamepad(event, name, index) => {
            let active_webview = state
                .focused_window
                .and_then(|id| state.windows.get(&id))
                .and_then(|window| window.focused_webview)
                .and_then(|id| state.webviews.get(&id))
                .cloned();
            if let (Some(delegate), Some(webview)) =
                (state.gamepad_delegate.as_ref(), active_webview)
            {
                delegate.handle_gamepad_events(event, name, index, webview);
            }
            spin_servo(state);
        }
        MotoMessage::Noop => {}
    }

    Task::none()
}
