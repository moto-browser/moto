// SPDX-License-Identifier: MPL-2.0

//! Moto's high-level runtime logic, handling Iced initialization and app state.

#![windows_subsystem = "windows"]

mod cli;
mod db;
mod delegates;
mod input;
mod messaging;
mod protocols;
mod rendering;
mod resources;
mod servo;
mod ui;
mod webxr;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ::servo::{Servo, WebView, WebViewId};
use iced::widget::image::Handle as IcedImageHandle;
use iced::window::{self as IcedWindow, Id as IcedWindowId};
use iced::{Subscription, Task};

use crate::db::{HistoryEntry, MotoDb, SiteInfo};
use crate::delegates::gamepad_delegate::MotoGamepadDelegate;
use crate::delegates::webview_delegate::{EmbedderControlEvent, HistoryEvent};
use crate::messaging::{MotoMessage, update};
use crate::rendering::SharedFrame;
use crate::servo::{MotoServoEvent, servo_events};
use crate::ui::view::view;
use crate::ui::widgets::color_picker::OpenColorPicker;
use crate::ui::widgets::context_menu::OpenContextMenu;
use crate::ui::window::MotoWindow;
use crate::ui::{theme, window_icon};

// This is needed to ensure the proper GPU is chosen by Surfman (i.e. integrated vs discrete)
surfman::declare_surfman!();

/// Top-level app state passed around to iced.
struct MotoState {
    servo: Option<Servo>,
    gamepad_delegate: Option<Rc<MotoGamepadDelegate>>,
    webviews: HashMap<WebViewId, WebView>,
    favicons: Rc<RefCell<HashMap<WebViewId, IcedImageHandle>>>,
    history_events: Rc<RefCell<Vec<HistoryEvent>>>,
    embedder_control_events: Rc<RefCell<Vec<EmbedderControlEvent>>>,
    history: Vec<HistoryEntry>,
    bookmarks: Vec<SiteInfo>,
    windows: HashMap<IcedWindowId, MotoWindow>,
    focused_window: Option<IcedWindowId>,
    db: MotoDb,
}

impl Default for MotoState {
    fn default() -> Self {
        Self {
            servo: None,
            gamepad_delegate: None,
            webviews: HashMap::new(),
            favicons: Default::default(),
            history_events: Default::default(),
            embedder_control_events: Default::default(),
            history: Vec::new(),
            bookmarks: Vec::new(),
            windows: HashMap::new(),
            focused_window: None,
            db: MotoDb::new(),
        }
    }
}

impl MotoState {
    fn reload_history(&mut self) {
        match self.db.get_history() {
            Ok(history) => self.history = history,
            Err(error) => eprintln!("Failed to load history: {error}"),
        }
    }

    fn reload_bookmarks(&mut self) {
        match self.db.get_bookmarks() {
            Ok(bookmarks) => self.bookmarks = bookmarks,
            Err(error) => eprintln!("Failed to load bookmarks: {error}"),
        }
    }

    fn process_history_events(&mut self) {
        let events: Vec<HistoryEvent> = self.history_events.borrow_mut().drain(..).collect();
        let mut history_changed = false;

        for event in events {
            let result = match event {
                HistoryEvent::Visit(url) => {
                    history_changed = true;
                    self.db.add_history_entry(url.as_str())
                }
                HistoryEvent::Title { url, title } => {
                    history_changed = true;
                    self.db.update_history_title(url.as_str(), &title)
                }
            };

            if let Err(error) = result {
                eprintln!("Failed to update history: {error}");
            }
        }

        if history_changed {
            self.reload_history();
        }
    }

    fn process_embedder_control_events(&mut self) {
        let events: Vec<EmbedderControlEvent> = self
            .embedder_control_events
            .borrow_mut()
            .drain(..)
            .collect();

        for event in events {
            match event {
                EmbedderControlEvent::ShowContextMenu { webview_id, menu } => {
                    if let Some(window) = self
                        .windows
                        .values_mut()
                        .find(|window| window.tab_list.contains(&webview_id))
                    {
                        window.context_menu = Some(OpenContextMenu { webview_id, menu });
                    }
                }
                EmbedderControlEvent::ShowColorPicker { webview_id, picker } => {
                    if let Some(window) = self
                        .windows
                        .values_mut()
                        .find(|window| window.tab_list.contains(&webview_id))
                    {
                        window.color_picker = Some(OpenColorPicker { webview_id, picker });
                    }
                }
                EmbedderControlEvent::HideControl { webview_id, id } => {
                    if let Some(window) = self
                        .windows
                        .values_mut()
                        .find(|window| window.tab_list.contains(&webview_id))
                    {
                        if window.context_menu.as_ref().is_some_and(|open| {
                            open.webview_id == webview_id && open.menu.id() == id
                        }) {
                            window.context_menu = None;
                        }
                        if window.color_picker.as_ref().is_some_and(|open| {
                            open.webview_id == webview_id && open.picker.id() == id
                        }) {
                            window.color_picker = None;
                        }
                    }
                }
            }
        }
    }
}

fn main() -> iced::Result {
    iced::daemon(boot, update, view)
        .font(iced_aw::ICED_AW_FONT_BYTES)
        .subscription(subscription)
        .theme(theme)
        .run()
}

fn boot() -> (MotoState, Task<MotoMessage>) {
    let settings = iced::window::Settings {
        icon: Some(window_icon()),
        ..Default::default()
    };
    let (id, task) = IcedWindow::open(settings);
    let mut windows = HashMap::new();
    windows.insert(id, MotoWindow::default());
    let state = MotoState {
        windows,
        focused_window: Some(id),
        ..Default::default()
    };
    (state, task.discard())
}

fn subscription(_state: &MotoState) -> Subscription<MotoMessage> {
    Subscription::batch([
        Subscription::run(servo_events),
        iced::event::listen_with(|event, status, window_id| {
            Some(MotoMessage::IcedEvent(event, status, window_id))
        }),
    ])
}
