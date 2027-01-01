// SPDX-License-Identifier: MPL-2.0

//! Handles anything related to the platform windows created by Moto.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use euclid::Point2D;
use servo::{Cursor, DevicePixel, SoftwareRenderingContext, WebViewId};

use crate::SharedFrame;
use crate::ui::widgets::color_picker::OpenColorPicker;
use crate::ui::widgets::context_menu::OpenContextMenu;

pub struct MotoWindow {
    pub rendering_context: Rc<SoftwareRenderingContext>,
    pub focused_webview: Option<WebViewId>,
    pub frame: Arc<SharedFrame>,
    pub frame_dirty: Rc<Cell<bool>>,
    pub address_bar: Rc<RefCell<String>>,
    pub mouse_position: Point2D<f32, DevicePixel>,
    pub cursor_state: Rc<Cell<Cursor>>,
    pub viewport_size: Rc<Cell<(u32, u32)>>,
    pub tab_list: Vec<WebViewId>,
    pub context_menu: Option<OpenContextMenu>,
    pub color_picker: Option<OpenColorPicker>,
}

impl Default for MotoWindow {
    fn default() -> Self {
        Self {
            rendering_context: Rc::new(SoftwareRenderingContext::new((1920, 1080).into()).unwrap()),
            focused_webview: None,
            frame: Arc::new(SharedFrame::default()),
            frame_dirty: Rc::new(Cell::new(false)),
            address_bar: Rc::new(RefCell::new(String::new())),
            mouse_position: Point2D::origin(),
            cursor_state: Rc::new(Cell::new(Cursor::Default)),
            viewport_size: Rc::new(Cell::new((0, 0))),
            tab_list: vec![],
            context_menu: None,
            color_picker: None,
        }
    }
}
