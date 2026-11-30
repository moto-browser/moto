// SPDX-License-Identifier: MPL-2.0

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use iced::mouse::Interaction;
use servo::{Cursor, WebView, WebViewDelegate};
use url::Url;

pub struct MotoWebViewDelegate {
    address_bar: Rc<RefCell<String>>,
    cursor_state: Rc<Cell<Cursor>>,
    frame_dirty: Rc<Cell<bool>>,
}

impl MotoWebViewDelegate {
    pub fn new(
        address_bar: Rc<RefCell<String>>,
        cursor_state: Rc<Cell<Cursor>>,
        frame_dirty: Rc<Cell<bool>>,
    ) -> Self {
        Self {
            address_bar,
            cursor_state,
            frame_dirty,
        }
    }
}

impl WebViewDelegate for MotoWebViewDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        self.frame_dirty.set(true);
    }

    fn notify_url_changed(&self, _: WebView, url: Url) {
        self.address_bar.replace(url.to_string());
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        self.cursor_state.set(cursor);
    }
}

pub fn interaction_for_cursor(value: Cursor) -> Interaction {
    match value {
        Cursor::None => Interaction::None,
        Cursor::ContextMenu => Interaction::ContextMenu,
        Cursor::Help => Interaction::Help,
        Cursor::Pointer => Interaction::Pointer,
        Cursor::Progress => Interaction::Progress,
        Cursor::Wait => Interaction::Wait,
        Cursor::Cell => Interaction::Cell,
        Cursor::Crosshair => Interaction::Crosshair,
        Cursor::Text => Interaction::Text,
        Cursor::Alias => Interaction::Alias,
        Cursor::Copy => Interaction::Copy,
        Cursor::Move => Interaction::Move,
        Cursor::NoDrop => Interaction::NoDrop,
        Cursor::NotAllowed => Interaction::NotAllowed,
        Cursor::Grab => Interaction::Grab,
        Cursor::Grabbing => Interaction::Grabbing,
        Cursor::NeswResize => Interaction::ResizingDiagonallyUp,
        Cursor::NwseResize => Interaction::ResizingDiagonallyDown,
        Cursor::ColResize => Interaction::ResizingColumn,
        Cursor::RowResize => Interaction::ResizingRow,
        Cursor::AllScroll => Interaction::AllScroll,
        Cursor::ZoomIn => Interaction::ZoomIn,
        Cursor::ZoomOut => Interaction::ZoomOut,
        _ => Interaction::default(),
    }
}
