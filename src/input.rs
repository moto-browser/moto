// SPDX-License-Identifier: MPL-2.0

use euclid::Point2D;
use iced::Event;
use iced::Task;
use iced::event::Status;
use iced::keyboard::Key as IcedKey;
use iced::keyboard::key::Named as IcedNamedKey;
use iced::mouse::Event as MouseEvent;
use iced::mouse::ScrollDelta;
use iced::window::{Event as IcedWindowEvent, Id as IcedWindowId};
use servo::{Key, KeyState, Modifiers, MouseMoveEvent, NamedKey, WheelEvent};

use crate::MotoMessage;
use crate::MotoState;

// TODO: Find a better way to address this other than a magic number
const CHROME_HEIGHT: f32 = 86.0;
// Mostly calibrated by feel right now, maybe make configurable?
const SCROLL_DELTA_MULTIPLIER: f32 = 64.0;

pub fn handle_iced_event(
    state: &mut MotoState,
    event: Event,
    status: Status,
    window_id: IcedWindowId,
) -> Task<MotoMessage> {
    if status == Status::Captured {
        return Task::none();
    }
    let window = state
        .windows
        .get_mut(&window_id)
        .expect("Failed to get window!");
    let Some(webview) = window.focused_webview.and_then(|w| state.webviews.get(&w)) else {
        return Task::none();
    };
    match event {
        Event::Keyboard(event) => match event {
            iced::keyboard::Event::KeyPressed { key, .. } => {
                webview.notify_input_event(servo::InputEvent::Keyboard(
                    servo::KeyboardEvent::from_state_and_key(
                        KeyState::Down,
                        iced_key_to_servo_key(key),
                    ),
                ));
            }
            iced::keyboard::Event::KeyReleased { key, .. } => {
                let servo_key = iced_key_to_servo_key(key);
                webview.notify_input_event(servo::InputEvent::Keyboard(
                    servo::KeyboardEvent::from_state_and_key(KeyState::Up, servo_key.clone()),
                ));
            }
            iced::keyboard::Event::ModifiersChanged(_modifiers) => {}
        },
        Event::Mouse(mouse_event) => {
            let current_point = servo::WebViewPoint::Device(window.mouse_position);
            match mouse_event {
                MouseEvent::CursorEntered => {
                    // TODO
                }
                MouseEvent::CursorLeft => {
                    // TODO
                }
                MouseEvent::CursorMoved { position } => {
                    window.mouse_position.x = position.x;
                    window.mouse_position.y = position.y - CHROME_HEIGHT;
                    webview.notify_input_event(servo::InputEvent::MouseMove(MouseMoveEvent {
                        point: servo::WebViewPoint::Device(Point2D::new(
                            position.x,
                            position.y - CHROME_HEIGHT,
                        )),
                        is_compatibility_event_for_touch: false,
                    }));
                }
                MouseEvent::ButtonPressed(button) => match button {
                    iced::mouse::Button::Left => {
                        webview.notify_input_event(servo::InputEvent::MouseButton(
                            servo::MouseButtonEvent {
                                action: servo::MouseButtonAction::Down,
                                button: servo::MouseButton::Primary,
                                point: current_point,
                                is_compatibility_event_for_touch: false,
                            },
                        ));
                    }
                    iced::mouse::Button::Right => {
                        webview.notify_input_event(servo::InputEvent::MouseButton(
                            servo::MouseButtonEvent {
                                action: servo::MouseButtonAction::Down,
                                button: servo::MouseButton::Secondary,
                                point: current_point,
                                is_compatibility_event_for_touch: false,
                            },
                        ));
                    }
                    _ => {}
                },
                MouseEvent::ButtonReleased(button) => match button {
                    iced::mouse::Button::Left => {
                        webview.notify_input_event(servo::InputEvent::MouseButton(
                            servo::MouseButtonEvent {
                                action: servo::MouseButtonAction::Up,
                                button: servo::MouseButton::Primary,
                                point: current_point,
                                is_compatibility_event_for_touch: false,
                            },
                        ));
                    }
                    iced::mouse::Button::Right => {
                        webview.notify_input_event(servo::InputEvent::MouseButton(
                            servo::MouseButtonEvent {
                                action: servo::MouseButtonAction::Up,
                                button: servo::MouseButton::Secondary,
                                point: current_point,
                                is_compatibility_event_for_touch: false,
                            },
                        ));
                    }
                    iced::mouse::Button::Middle => todo!(),
                    iced::mouse::Button::Back => {
                        if webview.can_go_back() {
                            webview.go_back(1);
                        }
                    }
                    iced::mouse::Button::Forward => {
                        if webview.can_go_forward() {
                            webview.go_forward(1);
                        }
                    }
                    iced::mouse::Button::Other(_) => todo!(),
                },
                MouseEvent::WheelScrolled { delta } => {
                    let (x, y, mode) = match delta {
                        ScrollDelta::Lines { x, y } => (
                            x * SCROLL_DELTA_MULTIPLIER,
                            y * SCROLL_DELTA_MULTIPLIER,
                            servo::WheelMode::DeltaLine,
                        ),
                        ScrollDelta::Pixels { x, y } => (x, y, servo::WheelMode::DeltaPixel),
                    };
                    webview.notify_input_event(servo::InputEvent::Wheel(WheelEvent::new(
                        servo::WheelDelta {
                            x: x as f64,
                            y: y as f64,
                            z: 0.,
                            mode,
                        },
                        current_point,
                        Modifiers::empty(),
                    )));
                }
            }
        }
        Event::Window(event) => match event {
            IcedWindowEvent::Closed => {
                state.windows.remove(&window_id);
                if state.windows.is_empty() {
                    return iced::exit();
                }
            }
            IcedWindowEvent::FileDropped(_path) => {
                todo!("Support file drop")
            }
            _ => {}
        },
        _ => {} // Touch, InputMethod
    }

    Task::none()
}

fn iced_key_to_servo_key(value: IcedKey) -> Key {
    match value {
        IcedKey::Named(named) => match named {
            IcedNamedKey::Escape => Key::Named(NamedKey::Escape),
            IcedNamedKey::Shift => Key::Named(NamedKey::Shift),
            IcedNamedKey::Control => Key::Named(NamedKey::Control),
            IcedNamedKey::Enter => Key::Named(NamedKey::Enter),
            IcedNamedKey::Backspace => Key::Named(NamedKey::Backspace),
            _ => {
                println!("Unhandled key: {:?}", value);
                Key::Named(NamedKey::Unidentified)
            }
        },
        IcedKey::Character(char) => Key::Character(char.to_string()),
        IcedKey::Unidentified => Key::Named(NamedKey::Unidentified),
    }
}
