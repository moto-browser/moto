use std::cell::Cell;
use std::rc::Rc;

use euclid::{Box2D, Point2D};
use iced::{Element, Subscription};
use iced::futures::channel::mpsc::{self, Sender, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::image::{Handle as IcedImageHandle, Image as IcedImage};
use servo::{
    EventLoopWaker, RenderingContext, Servo, ServoBuilder, SoftwareRenderingContext, WebView,
    WebViewBuilder, WebViewDelegate,
};

/// Top-level app state passed around to iced.
struct MotoState {
    servo: Option<Servo>,
    rendering_context: Rc<SoftwareRenderingContext>,
    webview: Option<WebView>,
    frame: Option<IcedImageHandle>,
    frame_dirty: Rc<Cell<bool>>,
}

impl Default for MotoState {
    fn default() -> Self {
        Self {
            servo: None,
            rendering_context: Rc::new(SoftwareRenderingContext::new((1024, 768).into()).unwrap()),
            webview: None,
            frame: None,
            frame_dirty: Rc::new(Cell::new(false)),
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
    frame_dirty: Rc<Cell<bool>>,
}

impl WebViewDelegate for MotoWebViewDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        self.frame_dirty.set(true);
    }
}

enum MotoMessage {
    InstallWaker(UnboundedSender<()>),
    ServoWake,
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

fn update(state: &mut MotoState, message: MotoMessage) {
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
                return;
            }

            state
                .rendering_context
                .make_current()
                .expect("Failed to make rendering context current");

            let Some(webview) = &state.webview else {
                return;
            };

            webview.paint();

            let size = state.rendering_context.size();
            let rect = Box2D::new(
                Point2D::new(0, 0),
                Point2D::new(size.width as i32, size.height as i32),
            );

            if let Some(image) = state.rendering_context.read_to_image(rect) {
                state.frame =
                    Some(IcedImageHandle::from_rgba(size.width, size.height, image.into_raw()));
            }

            state.rendering_context.present();
        }
    }
}

fn view(state: &MotoState) -> Element<'_, MotoMessage> {
    match &state.frame {
        Some(frame) => IcedImage::new(frame).into(),
        None => iced::widget::text!("Testing!").into(),
    }
}

fn subscription(_state: &MotoState) -> Subscription<MotoMessage> {
    Subscription::run(servo_events)
}

fn servo_events() -> impl Stream<Item = MotoMessage> {
    iced::stream::channel(16, |mut output: Sender<MotoMessage>| async move {
        let (sender, mut receiver) = mpsc::unbounded::<()>();

        // Give the application the sender needed to construct Servo.
        if output.send(MotoMessage::InstallWaker(sender)).await.is_err() {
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
