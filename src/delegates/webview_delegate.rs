// SPDX-License-Identifier: MPL-2.0

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use iced::mouse::Interaction;
use servo::{
    ColorPicker, ContextMenu, CreateNewWebViewRequest, Cursor, EmbedderControl, EmbedderControlId,
    LoadStatus, PixelFormat, WebView, WebViewDelegate, WebViewId,
};
use url::Url;

pub enum HistoryEvent {
    Visit(Url),
    Title { url: Url, title: String },
}

pub enum EmbedderControlEvent {
    ShowContextMenu {
        webview_id: WebViewId,
        menu: ContextMenu,
    },
    ShowColorPicker {
        webview_id: WebViewId,
        picker: ColorPicker,
    },
    HideControl {
        webview_id: WebViewId,
        id: EmbedderControlId,
    },
}

pub struct MotoWebViewDelegate {
    address_bar: Rc<RefCell<String>>,
    cursor_state: Rc<Cell<Cursor>>,
    frame_dirty: Rc<Cell<bool>>,
    favicons: Rc<RefCell<HashMap<WebViewId, iced::widget::image::Handle>>>,
    history_events: Rc<RefCell<Vec<HistoryEvent>>>,
    embedder_control_events: Rc<RefCell<Vec<EmbedderControlEvent>>>,
    current_url: RefCell<Option<Url>>,
    navigation_history: RefCell<Vec<Url>>,
}

impl MotoWebViewDelegate {
    pub fn new(
        address_bar: Rc<RefCell<String>>,
        cursor_state: Rc<Cell<Cursor>>,
        frame_dirty: Rc<Cell<bool>>,
        favicons: Rc<RefCell<HashMap<WebViewId, iced::widget::image::Handle>>>,
        history_events: Rc<RefCell<Vec<HistoryEvent>>>,
        embedder_control_events: Rc<RefCell<Vec<EmbedderControlEvent>>>,
    ) -> Self {
        Self {
            address_bar,
            cursor_state,
            frame_dirty,
            favicons,
            history_events,
            embedder_control_events,
            current_url: RefCell::new(None),
            navigation_history: RefCell::new(Vec::new()),
        }
    }
}

impl WebViewDelegate for MotoWebViewDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        self.frame_dirty.set(true);
    }

    fn notify_url_changed(&self, _webview: WebView, url: Url) {
        self.current_url.replace(Some(url.clone()));
        self.address_bar.replace(url.to_string());
    }

    fn notify_page_title_changed(&self, _webview: WebView, title: Option<String>) {
        let Some(title) = title.filter(|title| !title.trim().is_empty()) else {
            return;
        };
        let Some(url) = self.current_url.borrow().clone() else {
            return;
        };
        self.history_events
            .borrow_mut()
            .push(HistoryEvent::Title { url, title });
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        self.cursor_state.set(cursor);
    }

    fn notify_favicon_changed(&self, webview: WebView) {
        let id = webview.id();
        let Some(favicon) = webview.favicon() else {
            return;
        };
        self.favicons
            .borrow_mut()
            .insert(id, favicon_to_handle(&favicon));
    }

    fn notify_load_status_changed(&self, webview: WebView, status: servo::LoadStatus) {
        if status == LoadStatus::Started {
            self.favicons.borrow_mut().remove(&webview.id());
        }
    }

    fn notify_history_changed(&self, _webview: WebView, entries: Vec<Url>, current: usize) {
        let previous_url = self.navigation_history.borrow().get(current).cloned();
        let current_url = entries.get(current).cloned();

        if let Some(url) = current_url
            && previous_url.as_ref() != Some(&url)
        {
            self.history_events
                .borrow_mut()
                .push(HistoryEvent::Visit(url));
        }

        *self.navigation_history.borrow_mut() = entries;
    }

    fn show_embedder_control(&self, webview: WebView, embedder_control: EmbedderControl) {
        match embedder_control {
            EmbedderControl::SelectElement(_select_element) => {
                println!("TODO: Select element support")
            }
            EmbedderControl::ColorPicker(color_picker) => {
                self.embedder_control_events.borrow_mut().push(
                    EmbedderControlEvent::ShowColorPicker {
                        webview_id: webview.id(),
                        picker: color_picker,
                    },
                );
            }
            EmbedderControl::FilePicker(_file_picker) => {
                println!("TODO: File picker support")
            }
            EmbedderControl::InputMethod(_input_method_control) => {
                println!("TODO: InputMethod handling")
            }
            EmbedderControl::SimpleDialog(_simple_dialog) => {
                println!("TODO: Dialog support")
            }
            EmbedderControl::ContextMenu(context_menu) => {
                self.embedder_control_events.borrow_mut().push(
                    EmbedderControlEvent::ShowContextMenu {
                        webview_id: webview.id(),
                        menu: context_menu,
                    },
                );
            }
            EmbedderControl::Tooltip(tooltip_control) => {
                println!("Tooltip: {}", tooltip_control.text)
            }
        }
    }

    fn hide_embedder_control(&self, webview: WebView, control_id: EmbedderControlId) {
        self.embedder_control_events
            .borrow_mut()
            .push(EmbedderControlEvent::HideControl {
                webview_id: webview.id(),
                id: control_id,
            });
    }

    fn request_create_new(&self, _parent_webview: WebView, _request: CreateNewWebViewRequest) {
        // TODO: Create a new Moto tab/webview for window.open() and
        // "Open Link/Image in New Tab/Window" functionality.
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

fn favicon_to_handle(image: &servo::Image) -> iced::widget::image::Handle {
    let (width, height) = (image.width, image.height);
    let src = image.data();

    let mut rgba: Vec<u8> = match image.format {
        PixelFormat::RGBA8 => src.to_vec(),
        PixelFormat::BGRA8 => src
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect(),
        PixelFormat::RGB8 => src
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        PixelFormat::K8 => src.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        PixelFormat::KA8 => src
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
    };

    // Handle pre-multiplied alpha
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u16 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }

    iced::widget::image::Handle::from_rgba(width, height, rgba)
}
