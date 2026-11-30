// SPDX-License-Identifier: MPL-2.0

mod input;
mod rendering;
mod webview_delegate;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use euclid::Point2D;
use iced::futures::channel::mpsc::{self, Sender, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::shader::Shader;
use iced::widget::{button, column, mouse_area, row, text_input};
use iced::{Element, Event, Length, Subscription, Task};
use iced_aw::{Menu, menu_bar, menu_items};
use servo::{
    Cursor, DevicePixel, EventLoopWaker, RenderingContext, Servo, ServoBuilder,
    SoftwareRenderingContext, WebView, WebViewBuilder,
};

use crate::input::handle_iced_event;
use crate::rendering::{ServoProgram, SharedFrame, render_servo};
use crate::webview_delegate::{MotoWebViewDelegate, interaction_for_cursor};

// This is needed to ensure the proper GPU is chosen by Surfman (i.e. integrated vs discrete)
surfman::declare_surfman!();

/// Top-level app state passed around to iced.
struct MotoState {
    servo: Option<Servo>,
    rendering_context: Rc<SoftwareRenderingContext>,
    webview: Option<WebView>,
    frame: Arc<SharedFrame>,
    frame_dirty: Rc<Cell<bool>>,
    address_bar: Rc<RefCell<String>>,
    mouse_position: Point2D<f32, DevicePixel>,
    cursor_state: Rc<Cell<Cursor>>,
    chrome_focused: bool,
    viewport_size: Rc<Cell<(u32, u32)>>,
}

impl Default for MotoState {
    fn default() -> Self {
        Self {
            servo: None,
            rendering_context: Rc::new(SoftwareRenderingContext::new((1920, 1080).into()).unwrap()),
            webview: None,
            frame: Arc::new(SharedFrame::default()),
            frame_dirty: Rc::new(Cell::new(false)),
            address_bar: Rc::new(RefCell::new(String::new())),
            mouse_position: Point2D::origin(),
            cursor_state: Rc::new(Cell::new(Cursor::Default)),
            chrome_focused: false,
            viewport_size: Rc::new(Cell::new((0, 0))),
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
    );

    let webview = WebViewBuilder::new(&servo, state.rendering_context.clone())
        .delegate(Rc::new(delegate))
        .url("https://www.servo.org/".parse().unwrap())
        .build();

    let (width, height) = state.viewport_size.get();
    if width > 0 && height > 0 {
        webview.resize((width, height).into());
    }

    state.webview = Some(webview);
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
    iced::application(MotoState::default, update, view)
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
            if let Some(webview) = &state.webview {
                webview.load(state.address_bar.borrow().parse().unwrap());
                state.chrome_focused = false;
            }
        }
        MotoMessage::HistoryBack => {
            if let Some(webview) = &state.webview {
                webview.go_back(1);
            }
        }
        MotoMessage::HistoryForward => {
            if let Some(webview) = &state.webview {
                webview.go_forward(1);
            }
        }
        MotoMessage::Quit => {
            return iced::exit();
        }
        MotoMessage::ViewportResized(width, height) => {
            state.viewport_size.set((width, height));

            if let Some(webview) = &state.webview {
                webview.resize((width, height).into());
            }
        }
    }

    Task::none()
}

fn view(state: &MotoState) -> Element<'_, MotoMessage> {
    let webview = state.webview.as_ref();
    column![
        // Menubar
        menu_bar!((
            button("File").padding([2, 2]).height(24),
            Menu::new(menu_items!((button("Quit").on_press(MotoMessage::Quit)))).width(64)
        ))
        .height(24),
        // Toolbar
        row![
            // Forward/Back History Buttons
            button("←").on_press_maybe(
                webview.and_then(|w| w.can_go_back().then(|| MotoMessage::HistoryBack))
            ).padding([2, 2]).height(24),
            button("→").on_press_maybe(
                webview.and_then(|w| { w.can_go_forward().then(|| MotoMessage::HistoryForward) })
            ).padding([2, 2]).height(24),
            // Address bar
            text_input("Type URL here...", &state.address_bar.borrow_mut())
                .on_input(MotoMessage::AddressBarChanged)
                .on_submit(MotoMessage::AddressBarSubmit),
        ]
        .height(24),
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
