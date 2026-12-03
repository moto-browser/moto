// SPDX-License-Identifier: MPL-2.0

mod chrome;
mod input;
mod rendering;
mod webview_delegate;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use euclid::Point2D;
use iced::futures::channel::mpsc::{self, Sender, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::shader::Shader;
use iced::widget::{Row, button, column, mouse_area, row, scrollable, text_input};
use iced::{Element, Event, Length, Subscription, Task};
use iced_aw::{Menu, menu_bar, menu_items};
use servo::{
    Cursor, DevicePixel, EventLoopWaker, RenderingContext, Servo, ServoBuilder,
    SoftwareRenderingContext, WebView, WebViewBuilder, WebViewId,
};

use crate::chrome::{menubar_button, menubar_list_item, tab};
use crate::input::handle_iced_event;
use crate::rendering::{ServoProgram, SharedFrame, render_servo};
use crate::webview_delegate::{MotoWebViewDelegate, interaction_for_cursor};

// This is needed to ensure the proper GPU is chosen by Surfman (i.e. integrated vs discrete)
surfman::declare_surfman!();

/// Top-level app state passed around to iced.
struct MotoState {
    servo: Option<Servo>,
    rendering_context: Rc<SoftwareRenderingContext>,
    webviews: HashMap<WebViewId, WebView>,
    focused_webview: Option<WebViewId>,
    frame: Arc<SharedFrame>,
    frame_dirty: Rc<Cell<bool>>,
    address_bar: Rc<RefCell<String>>,
    mouse_position: Point2D<f32, DevicePixel>,
    cursor_state: Rc<Cell<Cursor>>,
    chrome_focused: bool,
    viewport_size: Rc<Cell<(u32, u32)>>,
    tab_list: Vec<WebViewId>,
    favicons: Rc<RefCell<HashMap<WebViewId, iced::widget::image::Handle>>>,
}

impl Default for MotoState {
    fn default() -> Self {
        Self {
            servo: None,
            rendering_context: Rc::new(SoftwareRenderingContext::new((1920, 1080).into()).unwrap()),
            webviews: HashMap::new(),
            focused_webview: None,
            frame: Arc::new(SharedFrame::default()),
            frame_dirty: Rc::new(Cell::new(false)),
            address_bar: Rc::new(RefCell::new(String::new())),
            mouse_position: Point2D::origin(),
            cursor_state: Rc::new(Cell::new(Cursor::Default)),
            chrome_focused: false,
            viewport_size: Rc::new(Cell::new((0, 0))),
            tab_list: vec![],
            favicons: Rc::new(RefCell::new(HashMap::new())),
        }
    }
}

fn initialize_servo(state: &mut MotoState, sender: mpsc::UnboundedSender<()>) {
    state
        .rendering_context
        .make_current()
        .expect("Failed to make rendering context current");

    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(MotoEventLoop { sender }))
        .build();
    servo.setup_logging();

    servo.set_preference("dom_webgl2_enabled", servo::PrefValue::Bool(true));

    let delegate = MotoWebViewDelegate::new(
        state.address_bar.clone(),
        state.cursor_state.clone(),
        state.frame_dirty.clone(),
        state.favicons.clone(),
    );

    let webview = WebViewBuilder::new(&servo, state.rendering_context.clone())
        .delegate(Rc::new(delegate))
        .url("https://www.servo.org/".parse().unwrap())
        .build();

    let (width, height) = state.viewport_size.get();
    if width > 0 && height > 0 {
        webview.resize((width, height).into());
    }

    state.focused_webview = Some(webview.id());
    state.tab_list.push(webview.id());
    state.webviews.insert(webview.id(), webview);
    state.servo = Some(servo);
}

#[derive(Clone)]
enum MotoMessage {
    InstallWaker(UnboundedSender<()>),
    ServoWake,
    IcedEvent(Event),
    AddressBarChanged(String),
    AddressBarSubmit,
    HistoryBack,
    HistoryForward,
    Quit,
    ViewportResized(u32, u32),
    NewTab,
    CloseTab(WebViewId),
    TabSelected(WebViewId),
}

pub struct MotoEventLoop {
    sender: UnboundedSender<()>,
}

impl EventLoopWaker for MotoEventLoop {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(MotoEventLoop {
            sender: self.sender.clone(),
        })
    }

    fn wake(&self) {
        let _ = self.sender.unbounded_send(());
    }
}

fn main() -> iced::Result {
    let window_settings = iced::window::Settings {
        icon: Some(iced::window::icon::from_file("res/moto32.png").unwrap()),
        ..Default::default()
    };
    iced::application(MotoState::default, update, view)
        .font(iced_aw::ICED_AW_FONT_BYTES)
        .window(window_settings)
        .subscription(subscription)
        .run()
}

fn update(state: &mut MotoState, message: MotoMessage) -> Task<MotoMessage> {
    match message {
        MotoMessage::InstallWaker(sender) => {
            if state.servo.is_none() {
                initialize_servo(state, sender);
            }
        }
        MotoMessage::ServoWake => {
            if let Some(servo) = &mut state.servo {
                servo.spin_event_loop();
            }

            if !state.frame_dirty.replace(false) {
                return Task::none();
            }

            render_servo(state);
        }
        MotoMessage::IcedEvent(event) => handle_iced_event(state, event),
        MotoMessage::AddressBarChanged(url) => {
            state.address_bar.replace(url);
        }
        MotoMessage::AddressBarSubmit => {
            if let Some(id) = &state.focused_webview {
                let url = state.address_bar.borrow().parse().unwrap();
                state.webviews.get(id).map(|w| w.load(url));
                state.chrome_focused = false;
            }
        }
        MotoMessage::HistoryBack => {
            if let Some(id) = &state.focused_webview {
                state.webviews.get(id).map(|w| w.go_back(1));
            }
        }
        MotoMessage::HistoryForward => {
            if let Some(id) = &state.focused_webview {
                state.webviews.get(id).map(|w| w.go_forward(1));
            }
        }
        MotoMessage::Quit => {
            return iced::exit();
        }
        MotoMessage::ViewportResized(w, h) => {
            state.viewport_size.set((w, h));

            if let Some(id) = &state.focused_webview {
                state.webviews.get(id).map(|wv| wv.resize((w, h).into()));
            }
        }
        MotoMessage::NewTab => {
            let Some(servo) = &state.servo else {
                return Task::none();
            };
            let delegate = MotoWebViewDelegate::new(
                state.address_bar.clone(),
                state.cursor_state.clone(),
                state.frame_dirty.clone(),
                state.favicons.clone(),
            );
            let webview = WebViewBuilder::new(servo, state.rendering_context.clone())
                .delegate(Rc::new(delegate))
                .url("https://duckduckgo.com".parse().unwrap())
                .build();

            if let Some(old_id) = state.focused_webview.replace(webview.id()) {
                state.webviews.get(&old_id).map(|w| w.hide());
            }
            webview.show();
            state.tab_list.push(webview.id());
            state.webviews.insert(webview.id(), webview);
        }
        MotoMessage::CloseTab(id) => {
            state.webviews.remove_entry(&id).map(|(_, w)| {
                w.hide();
            });
            state.tab_list.retain(|tab_id| *tab_id != id);
            if state.webviews.is_empty() {
                return iced::exit();
            } else if let Some(id) = state.tab_list.last() {
                state.webviews.get(id).map(|w| w.show());
                state.focused_webview = Some(*id);
            }
        }
        MotoMessage::TabSelected(id) => {
            if let Some(old_id) = state.focused_webview.replace(id) {
                state.webviews.get(&old_id).map(|w| w.hide());
            }
            state.webviews.get(&id).map(|w| w.show());
            render_servo(state);
        }
    }

    Task::none()
}

fn view(state: &MotoState) -> Element<'_, MotoMessage> {
    let Some(id) = state.focused_webview else {
        return column![].into();
    };
    let webview = state.webviews.get(&id);
    let tabs: Vec<_> = {
        let favicons = state.favicons.borrow();
        state
            .tab_list
            .iter()
            .map(|tab_id| {
                let w = state.webviews.get(tab_id).expect("WebView became invalid!");
                let mut title = w.page_title().unwrap_or("New Tab".to_string());
                title.truncate(32);
                tab(*tab_id, title, favicons.get(tab_id).cloned(), *tab_id == id)
            })
            .collect()
    };
    let tab_strip = scrollable(Row::with_children(tabs).spacing(2))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::hidden(),
        ))
        .width(Length::Fill)
        .height(32);
    column![
        // Menubar
        menu_bar!(
            (
                menubar_button("File"),
                Menu::new(menu_items!(
                    (menubar_list_item("New Tab", MotoMessage::NewTab)),
                    (menubar_list_item("New Window", MotoMessage::NewTab)),
                    (menubar_list_item("Quit", MotoMessage::Quit))
                ))
                .width(128)
            ),
            (menubar_button("History")),
            (menubar_button("Help")),
        )
        .height(24),
        // Tabs
        row![tab_strip, button("+").on_press(MotoMessage::NewTab)],
        // Toolbar
        row![
            // Forward/Back History Buttons
            button("←")
                .on_press_maybe(
                    webview.and_then(|w| w.can_go_back().then(|| MotoMessage::HistoryBack))
                )
                .padding([2, 4])
                .height(32),
            button("→")
                .on_press_maybe(
                    webview
                        .and_then(|w| { w.can_go_forward().then(|| MotoMessage::HistoryForward) })
                )
                .padding([2, 4])
                .height(32),
            // Address bar
            text_input("Type URL here...", &state.address_bar.borrow_mut())
                .on_input(MotoMessage::AddressBarChanged)
                .on_submit(MotoMessage::AddressBarSubmit),
        ]
        .height(32),
        // Servo view
        mouse_area(
            Shader::new(ServoProgram {
                frame: state.frame.clone(),
                viewport_size: state.viewport_size.clone(),
            })
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .interaction(interaction_for_cursor(state.cursor_state.get()))
    ]
    .into()
}

fn subscription(_state: &MotoState) -> Subscription<MotoMessage> {
    Subscription::batch([
        Subscription::run(servo_events),
        iced::event::listen_with(|event, _, _| Some(MotoMessage::IcedEvent(event))),
    ])
}

fn servo_events() -> impl Stream<Item = MotoMessage> {
    iced::stream::channel(16, |mut output: Sender<MotoMessage>| async move {
        let (sender, mut receiver) = mpsc::unbounded::<()>();

        // Give the application the sender needed to construct Servo.
        if output
            .send(MotoMessage::InstallWaker(sender))
            .await
            .is_err()
        {
            return;
        }

        // Request an initial Servo event-loop iteration.
        if output.send(MotoMessage::ServoWake).await.is_err() {
            return;
        }

        // Forward subsequent Servo wake notifications to Iced.
        while receiver.next().await.is_some() {
            if output.send(MotoMessage::ServoWake).await.is_err() {
                break;
            }
        }
    })
}
