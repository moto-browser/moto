// SPDX-License-Identifier: MPL-2.0

//! Handles integration with Servo and its embedding API.

use std::rc::Rc;

use clap::Parser;
use iced::futures::channel::mpsc::{self, Sender, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::window::Id as IcedWindowId;
use servo::{EventLoopWaker, GamepadIndex, RenderingContext, ServoBuilder, WebViewBuilder};

use crate::MotoState;
use crate::cli::Args;
use crate::delegates::gamepad_delegate::MotoGamepadDelegate;
use crate::delegates::webview_delegate::MotoWebViewDelegate;
use crate::messaging::MotoMessage;
use crate::protocols::protocol_registry;
use crate::rendering::render_servo;
use crate::webxr::XrDiscoveryWebXrRegistry;

pub fn initialize_servo(state: &mut MotoState, sender: mpsc::UnboundedSender<MotoServoEvent>) {
    let args = Args::parse();

    state.reload_history();
    state.reload_bookmarks();

    let initial_window = state
        .focused_window
        .and_then(|id| state.windows.get_mut(&id))
        .expect("No focused window!");

    initial_window
        .rendering_context
        .make_current()
        .expect("Failed to make rendering context current");

    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(MotoEventLoop {
            sender: sender.clone(),
        }))
        .protocol_registry(protocol_registry())
        .build();
    servo.setup_logging();

    // Create delegates
    let gamepad_delegate = Rc::new(MotoGamepadDelegate::new(sender));

    // Setup WebXR
    let webxr_registry = XrDiscoveryWebXrRegistry::new_boxed();
    servo.register_webxr_registry(webxr_registry);

    let delegate = MotoWebViewDelegate::new(
        initial_window.address_bar.clone(),
        initial_window.cursor_state.clone(),
        initial_window.frame_dirty.clone(),
        state.favicons.clone(),
        state.history_events.clone(),
        state.embedder_control_events.clone(),
    );

    let webview = WebViewBuilder::new(&servo, initial_window.rendering_context.clone())
        .delegate(Rc::new(delegate))
        .gamepad_delegate(gamepad_delegate.clone())
        .url(args.url.parse().unwrap())
        .build();

    let (width, height) = initial_window.viewport_size.get();
    if width > 0 && height > 0 {
        webview.resize((width, height).into());
    }

    initial_window.focused_webview = Some(webview.id());
    initial_window.tab_list.push(webview.id());
    state.webviews.insert(webview.id(), webview);
    state.gamepad_delegate = Some(gamepad_delegate);
    state.servo = Some(servo);
}

pub fn spin_servo(state: &mut MotoState) {
    if let Some(servo) = &mut state.servo {
        servo.spin_event_loop();
    }
    state.process_history_events();
    state.process_embedder_control_events();

    let dirty_windows: Vec<IcedWindowId> = state
        .windows
        .iter()
        .filter_map(|(id, w)| w.frame_dirty.get().then_some(*id))
        .collect();

    for window in dirty_windows {
        render_servo(state, window);
    }
}

pub enum MotoServoEvent {
    Wake,
    Gamepad(gilrs::Event, String, GamepadIndex),
}

pub fn servo_events() -> impl Stream<Item = MotoMessage> {
    iced::stream::channel(16, |mut output: Sender<MotoMessage>| async move {
        let (sender, mut receiver) = mpsc::unbounded::<MotoServoEvent>();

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
        while let Some(event) = receiver.next().await {
            let message = match event {
                MotoServoEvent::Wake => MotoMessage::ServoWake,
                MotoServoEvent::Gamepad(event, name, index) => {
                    MotoMessage::Gamepad(event, name, index)
                }
            };
            if output.send(message).await.is_err() {
                break;
            }
        }
    })
}

pub struct MotoEventLoop {
    sender: UnboundedSender<MotoServoEvent>,
}

impl EventLoopWaker for MotoEventLoop {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(MotoEventLoop {
            sender: self.sender.clone(),
        })
    }

    fn wake(&self) {
        let _ = self.sender.unbounded_send(MotoServoEvent::Wake);
    }
}
