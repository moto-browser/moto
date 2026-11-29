// SPDX-License-Identifier: MPL-2.0

mod input;
mod rendering;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use euclid::Point2D;
use iced::futures::channel::mpsc::{self, Sender, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::shader::Shader;
use iced::widget::{button, column, row, text_input};
use iced::{Element, Event, Length, Subscription, Task};
use iced_aw::{Menu, menu_bar, menu_items};
use servo::{
    DevicePixel, EventLoopWaker, RenderingContext, Servo, ServoBuilder, SoftwareRenderingContext,
    WebView, WebViewBuilder, WebViewDelegate,
};
use url::Url;

use crate::input::handle_iced_event;
use crate::rendering::{ServoProgram, SharedFrame, render_servo};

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
    chrome_focused: bool,
}

impl Default for MotoState {
    fn default() -> Self {
        Self {
            servo: None,
            rendering_context: Rc::new(SoftwareRenderingContext::new((1024, 768).into()).unwrap()),
            webview: None,
            frame: Arc::new(SharedFrame::default()),
            frame_dirty: Rc::new(Cell::new(false)),
            address_bar: Rc::new(RefCell::new(String::new())),
            mouse_position: Point2D::origin(),
            chrome_focused: false,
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

    let delegate = MotoWebViewDelegate {
        address_bar: state.address_bar.clone(),
        frame_dirty: state.frame_dirty.clone(),
    };

    let webview = WebViewBuilder::new(&servo, state.rendering_context.clone())
        .delegate(Rc::new(delegate))
        .url("https://www.servo.org/".parse().unwrap())
        .build();

    state.webview = Some(webview);
    state.servo = Some(servo);
}

struct MotoWebViewDelegate {
    address_bar: Rc<RefCell<String>>,
    frame_dirty: Rc<Cell<bool>>,
}

impl WebViewDelegate for MotoWebViewDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        self.frame_dirty.set(true);
    }

    fn notify_url_changed(&self, _: WebView, url: Url) {
        self.address_bar.replace(url.to_string());
    }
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
    }

    Task::none()
}

fn view(state: &MotoState) -> Element<'_, MotoMessage> {
    let webview = state.webview.as_ref();
    column![
        // Menubar
        menu_bar!((
            button("File"),
            Menu::new(menu_items!((button("Quit").on_press(MotoMessage::Quit)))).width(64)
        ))
        .height(32),
        row![
            // Forward/Back History Buttons
            button("←").on_press_maybe(
                webview.and_then(|w| w.can_go_back().then(|| MotoMessage::HistoryBack))
            ),
            button("→").on_press_maybe(
                webview.and_then(|w| { w.can_go_forward().then(|| MotoMessage::HistoryForward) })
            ),
            // Address bar
            text_input("Type URL here...", &state.address_bar.borrow_mut())
                .on_input(MotoMessage::AddressBarChanged)
                .on_submit(MotoMessage::AddressBarSubmit),
        ]
        .height(32),
        Shader::new(ServoProgram {
            frame: state.frame.clone()
        })
        .width(Length::Fixed(1024.0))
        .height(Length::Fixed(768.0)),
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
