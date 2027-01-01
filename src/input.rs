// SPDX-License-Identifier: MPL-2.0

//! Handles anything related to user input for Moto.

use euclid::Point2D;
use iced::Event;
use iced::Task;
use iced::event::Status;
use iced::keyboard::Key as IcedKey;
use iced::keyboard::key::{Code as IcedKeyCode, Named as IcedNamedKey};
use iced::mouse::Event as MouseEvent;
use iced::mouse::ScrollDelta;
use iced::window::{Event as IcedWindowEvent, Id as IcedWindowId};
use servo::{Key, KeyState, Modifiers, MouseMoveEvent, NamedKey, WheelEvent};

use crate::MotoMessage;
use crate::MotoState;

// TODO: Find a better way to address this other than a magic number
pub const CHROME_HEIGHT: f32 = 86.0;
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
    if window.color_picker.is_some() {
        return Task::none();
    }
    let Some(webview) = window.focused_webview.and_then(|w| state.webviews.get(&w)) else {
        return Task::none();
    };
    match event {
        Event::Keyboard(event) => match event {
            iced::keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                ..
            } => {
                let code = match physical_key {
                    iced::keyboard::key::Physical::Code(code) => code,
                    iced::keyboard::key::Physical::Unidentified(_) => todo!("Handle this!"),
                };
                webview.notify_input_event(servo::InputEvent::Keyboard(
                    servo::KeyboardEvent::new_without_event(
                        KeyState::Down,
                        iced_key_to_servo_key(key),
                        iced_code_to_servo_code(code),
                        servo::Location::Standard,
                        iced_modifiers_to_servo_modifiers(modifiers),
                        false,
                        false,
                    ),
                ));
            }
            iced::keyboard::Event::KeyReleased {
                key,
                physical_key,
                modifiers,
                ..
            } => {
                let code = match physical_key {
                    iced::keyboard::key::Physical::Code(code) => code,
                    iced::keyboard::key::Physical::Unidentified(_) => todo!("Handle this!"),
                };
                webview.notify_input_event(servo::InputEvent::Keyboard(
                    servo::KeyboardEvent::new_without_event(
                        KeyState::Up,
                        iced_key_to_servo_key(key),
                        iced_code_to_servo_code(code),
                        servo::Location::Standard,
                        iced_modifiers_to_servo_modifiers(modifiers),
                        false,
                        false,
                    ),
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
            IcedNamedKey::ArrowLeft => Key::Named(NamedKey::ArrowLeft),
            IcedNamedKey::ArrowRight => Key::Named(NamedKey::ArrowRight),
            IcedNamedKey::ArrowUp => Key::Named(NamedKey::ArrowUp),
            IcedNamedKey::ArrowDown => Key::Named(NamedKey::ArrowDown),
            IcedNamedKey::Super => Key::Named(NamedKey::Meta),
            IcedNamedKey::Space => Key::Character(" ".to_string()),
            IcedNamedKey::Home => Key::Named(NamedKey::Home),
            IcedNamedKey::End => Key::Named(NamedKey::End),
            _ => {
                println!("Unhandled key: {:?}", value);
                Key::Named(NamedKey::Unidentified)
            }
        },
        IcedKey::Character(char) => Key::Character(char.to_string()),
        IcedKey::Unidentified => Key::Named(NamedKey::Unidentified),
    }
}

fn iced_code_to_servo_code(value: IcedKeyCode) -> servo::Code {
    match value {
        IcedKeyCode::Backquote => servo::Code::Backquote,
        IcedKeyCode::Backslash => servo::Code::Backslash,
        IcedKeyCode::BracketLeft => servo::Code::BracketLeft,
        IcedKeyCode::BracketRight => servo::Code::BracketRight,
        IcedKeyCode::Comma => servo::Code::Comma,
        IcedKeyCode::Digit0 => servo::Code::Digit0,
        IcedKeyCode::Digit1 => servo::Code::Digit1,
        IcedKeyCode::Digit2 => servo::Code::Digit2,
        IcedKeyCode::Digit3 => servo::Code::Digit3,
        IcedKeyCode::Digit4 => servo::Code::Digit4,
        IcedKeyCode::Digit5 => servo::Code::Digit5,
        IcedKeyCode::Digit6 => servo::Code::Digit6,
        IcedKeyCode::Digit7 => servo::Code::Digit7,
        IcedKeyCode::Digit8 => servo::Code::Digit8,
        IcedKeyCode::Digit9 => servo::Code::Digit9,
        IcedKeyCode::Equal => servo::Code::Equal,
        IcedKeyCode::IntlBackslash => servo::Code::IntlBackslash,
        IcedKeyCode::IntlRo => servo::Code::IntlRo,
        IcedKeyCode::IntlYen => servo::Code::IntlYen,
        IcedKeyCode::KeyA => servo::Code::KeyA,
        IcedKeyCode::KeyB => servo::Code::KeyB,
        IcedKeyCode::KeyC => servo::Code::KeyC,
        IcedKeyCode::KeyD => servo::Code::KeyD,
        IcedKeyCode::KeyE => servo::Code::KeyE,
        IcedKeyCode::KeyF => servo::Code::KeyF,
        IcedKeyCode::KeyG => servo::Code::KeyG,
        IcedKeyCode::KeyH => servo::Code::KeyH,
        IcedKeyCode::KeyI => servo::Code::KeyI,
        IcedKeyCode::KeyJ => servo::Code::KeyJ,
        IcedKeyCode::KeyK => servo::Code::KeyK,
        IcedKeyCode::KeyL => servo::Code::KeyL,
        IcedKeyCode::KeyM => servo::Code::KeyM,
        IcedKeyCode::KeyN => servo::Code::KeyN,
        IcedKeyCode::KeyO => servo::Code::KeyO,
        IcedKeyCode::KeyP => servo::Code::KeyP,
        IcedKeyCode::KeyQ => servo::Code::KeyQ,
        IcedKeyCode::KeyR => servo::Code::KeyR,
        IcedKeyCode::KeyS => servo::Code::KeyS,
        IcedKeyCode::KeyT => servo::Code::KeyT,
        IcedKeyCode::KeyU => servo::Code::KeyU,
        IcedKeyCode::KeyV => servo::Code::KeyV,
        IcedKeyCode::KeyW => servo::Code::KeyW,
        IcedKeyCode::KeyX => servo::Code::KeyX,
        IcedKeyCode::KeyY => servo::Code::KeyY,
        IcedKeyCode::KeyZ => servo::Code::KeyZ,
        IcedKeyCode::Minus => servo::Code::Minus,
        IcedKeyCode::Period => servo::Code::Period,
        IcedKeyCode::Quote => servo::Code::Quote,
        IcedKeyCode::Semicolon => servo::Code::Semicolon,
        IcedKeyCode::Slash => servo::Code::Slash,
        IcedKeyCode::AltLeft => servo::Code::AltLeft,
        IcedKeyCode::AltRight => servo::Code::AltRight,
        IcedKeyCode::Backspace => servo::Code::Backspace,
        IcedKeyCode::CapsLock => servo::Code::CapsLock,
        IcedKeyCode::ContextMenu => servo::Code::ContextMenu,
        IcedKeyCode::ControlLeft => servo::Code::ControlLeft,
        IcedKeyCode::ControlRight => servo::Code::ControlRight,
        IcedKeyCode::Enter => servo::Code::Enter,
        IcedKeyCode::SuperLeft => servo::Code::MetaLeft,
        IcedKeyCode::SuperRight => servo::Code::MetaRight,
        IcedKeyCode::ShiftLeft => servo::Code::ShiftLeft,
        IcedKeyCode::ShiftRight => servo::Code::ShiftRight,
        IcedKeyCode::Space => servo::Code::Space,
        IcedKeyCode::Tab => servo::Code::Tab,
        IcedKeyCode::Convert => servo::Code::Convert,
        IcedKeyCode::KanaMode => servo::Code::KanaMode,
        IcedKeyCode::Lang1 => servo::Code::Lang1,
        IcedKeyCode::Lang2 => servo::Code::Lang2,
        IcedKeyCode::Lang3 => servo::Code::Lang3,
        IcedKeyCode::Lang4 => servo::Code::Lang4,
        IcedKeyCode::Lang5 => servo::Code::Lang5,
        IcedKeyCode::NonConvert => servo::Code::NonConvert,
        IcedKeyCode::Delete => servo::Code::Delete,
        IcedKeyCode::End => servo::Code::End,
        IcedKeyCode::Help => servo::Code::Help,
        IcedKeyCode::Home => servo::Code::Home,
        IcedKeyCode::Insert => servo::Code::Insert,
        IcedKeyCode::PageDown => servo::Code::PageDown,
        IcedKeyCode::PageUp => servo::Code::PageUp,
        IcedKeyCode::ArrowDown => servo::Code::ArrowDown,
        IcedKeyCode::ArrowLeft => servo::Code::ArrowLeft,
        IcedKeyCode::ArrowRight => servo::Code::ArrowRight,
        IcedKeyCode::ArrowUp => servo::Code::ArrowUp,
        IcedKeyCode::NumLock => servo::Code::NumLock,
        IcedKeyCode::Numpad0 => servo::Code::Numpad0,
        IcedKeyCode::Numpad1 => servo::Code::Numpad1,
        IcedKeyCode::Numpad2 => servo::Code::Numpad2,
        IcedKeyCode::Numpad3 => servo::Code::Numpad3,
        IcedKeyCode::Numpad4 => servo::Code::Numpad4,
        IcedKeyCode::Numpad5 => servo::Code::Numpad5,
        IcedKeyCode::Numpad6 => servo::Code::Numpad6,
        IcedKeyCode::Numpad7 => servo::Code::Numpad7,
        IcedKeyCode::Numpad8 => servo::Code::Numpad8,
        IcedKeyCode::Numpad9 => servo::Code::Numpad9,
        IcedKeyCode::NumpadAdd => servo::Code::NumpadAdd,
        IcedKeyCode::NumpadBackspace => servo::Code::NumpadBackspace,
        IcedKeyCode::NumpadClear => servo::Code::NumpadClear,
        IcedKeyCode::NumpadClearEntry => servo::Code::NumpadClearEntry,
        IcedKeyCode::NumpadComma => servo::Code::NumpadComma,
        IcedKeyCode::NumpadDecimal => servo::Code::NumpadDecimal,
        IcedKeyCode::NumpadDivide => servo::Code::NumpadDivide,
        IcedKeyCode::NumpadEnter => servo::Code::NumpadEnter,
        IcedKeyCode::NumpadEqual => servo::Code::NumpadEqual,
        IcedKeyCode::NumpadHash => servo::Code::NumpadHash,
        IcedKeyCode::NumpadMemoryAdd => servo::Code::NumpadMemoryAdd,
        IcedKeyCode::NumpadMemoryClear => servo::Code::NumpadMemoryClear,
        IcedKeyCode::NumpadMemoryRecall => servo::Code::NumpadMemoryRecall,
        IcedKeyCode::NumpadMemoryStore => servo::Code::NumpadMemoryStore,
        IcedKeyCode::NumpadMemorySubtract => servo::Code::NumpadMemorySubtract,
        IcedKeyCode::NumpadMultiply => servo::Code::NumpadMultiply,
        IcedKeyCode::NumpadParenLeft => servo::Code::NumpadParenLeft,
        IcedKeyCode::NumpadParenRight => servo::Code::NumpadParenRight,
        IcedKeyCode::NumpadStar => servo::Code::NumpadStar,
        IcedKeyCode::NumpadSubtract => servo::Code::NumpadSubtract,
        IcedKeyCode::Escape => servo::Code::Escape,
        IcedKeyCode::Fn => servo::Code::Fn,
        IcedKeyCode::FnLock => servo::Code::FnLock,
        IcedKeyCode::PrintScreen => servo::Code::PrintScreen,
        IcedKeyCode::ScrollLock => servo::Code::ScrollLock,
        IcedKeyCode::Pause => servo::Code::Pause,
        IcedKeyCode::BrowserBack => servo::Code::BrowserBack,
        IcedKeyCode::BrowserFavorites => servo::Code::BrowserFavorites,
        IcedKeyCode::BrowserForward => servo::Code::BrowserForward,
        IcedKeyCode::BrowserHome => servo::Code::BrowserHome,
        IcedKeyCode::BrowserRefresh => servo::Code::BrowserRefresh,
        IcedKeyCode::BrowserSearch => servo::Code::BrowserSearch,
        IcedKeyCode::BrowserStop => servo::Code::BrowserStop,
        IcedKeyCode::Eject => servo::Code::Eject,
        IcedKeyCode::LaunchApp1 => servo::Code::LaunchApp1,
        IcedKeyCode::LaunchApp2 => servo::Code::LaunchApp2,
        IcedKeyCode::LaunchMail => servo::Code::LaunchMail,
        IcedKeyCode::MediaPlayPause => servo::Code::MediaPlayPause,
        IcedKeyCode::MediaSelect => servo::Code::MediaSelect,
        IcedKeyCode::MediaStop => servo::Code::MediaStop,
        IcedKeyCode::MediaTrackNext => servo::Code::MediaTrackNext,
        IcedKeyCode::MediaTrackPrevious => servo::Code::MediaTrackPrevious,
        IcedKeyCode::Power => servo::Code::Power,
        IcedKeyCode::Sleep => servo::Code::Sleep,
        IcedKeyCode::AudioVolumeDown => servo::Code::AudioVolumeDown,
        IcedKeyCode::AudioVolumeMute => servo::Code::AudioVolumeMute,
        IcedKeyCode::AudioVolumeUp => servo::Code::AudioVolumeUp,
        IcedKeyCode::WakeUp => servo::Code::WakeUp,
        IcedKeyCode::Meta => servo::Code::MetaLeft,
        IcedKeyCode::Hyper => servo::Code::MetaLeft,
        IcedKeyCode::Turbo => servo::Code::MetaLeft,
        IcedKeyCode::Abort => servo::Code::Abort,
        IcedKeyCode::Resume => servo::Code::Resume,
        IcedKeyCode::Suspend => servo::Code::Suspend,
        IcedKeyCode::Again => servo::Code::Again,
        IcedKeyCode::Copy => servo::Code::Copy,
        IcedKeyCode::Cut => servo::Code::Cut,
        IcedKeyCode::Find => servo::Code::Find,
        IcedKeyCode::Open => servo::Code::Open,
        IcedKeyCode::Paste => servo::Code::Paste,
        IcedKeyCode::Props => servo::Code::Props,
        IcedKeyCode::Select => servo::Code::Select,
        IcedKeyCode::Undo => servo::Code::Undo,
        IcedKeyCode::Hiragana => servo::Code::Hiragana,
        IcedKeyCode::Katakana => servo::Code::Katakana,
        IcedKeyCode::F1 => servo::Code::F1,
        IcedKeyCode::F2 => servo::Code::F2,
        IcedKeyCode::F3 => servo::Code::F3,
        IcedKeyCode::F4 => servo::Code::F4,
        IcedKeyCode::F5 => servo::Code::F5,
        IcedKeyCode::F6 => servo::Code::F6,
        IcedKeyCode::F7 => servo::Code::F7,
        IcedKeyCode::F8 => servo::Code::F8,
        IcedKeyCode::F9 => servo::Code::F9,
        IcedKeyCode::F10 => servo::Code::F10,
        IcedKeyCode::F11 => servo::Code::F11,
        IcedKeyCode::F12 => servo::Code::F12,
        IcedKeyCode::F13 => servo::Code::F13,
        IcedKeyCode::F14 => servo::Code::F14,
        IcedKeyCode::F15 => servo::Code::F15,
        IcedKeyCode::F16 => servo::Code::F16,
        IcedKeyCode::F17 => servo::Code::F17,
        IcedKeyCode::F18 => servo::Code::F18,
        IcedKeyCode::F19 => servo::Code::F19,
        IcedKeyCode::F20 => servo::Code::F20,
        IcedKeyCode::F21 => servo::Code::F21,
        IcedKeyCode::F22 => servo::Code::F22,
        IcedKeyCode::F23 => servo::Code::F23,
        IcedKeyCode::F24 => servo::Code::F24,
        IcedKeyCode::F25 => servo::Code::F25,
        IcedKeyCode::F26 => servo::Code::F26,
        IcedKeyCode::F27 => servo::Code::F27,
        IcedKeyCode::F28 => servo::Code::F28,
        IcedKeyCode::F29 => servo::Code::F29,
        IcedKeyCode::F30 => servo::Code::F30,
        IcedKeyCode::F31 => servo::Code::F31,
        IcedKeyCode::F32 => servo::Code::F32,
        IcedKeyCode::F33 => servo::Code::F33,
        IcedKeyCode::F34 => servo::Code::F34,
        IcedKeyCode::F35 => servo::Code::F35,
        _ => unreachable!("Unhandled keycode conversion!"),
    }
}

fn iced_modifiers_to_servo_modifiers(modifiers: iced::keyboard::Modifiers) -> Modifiers {
    let mut servo_modifiers = Modifiers::empty();
    if modifiers.alt() {
        servo_modifiers.insert(Modifiers::ALT);
    }
    if modifiers.command() {
        servo_modifiers.insert(Modifiers::CONTROL);
    }
    if modifiers.control() {
        servo_modifiers.insert(Modifiers::CONTROL);
    }
    if modifiers.jump() {
        if cfg!(target_os = "macos") {
            servo_modifiers.insert(Modifiers::ALT);
        } else {
            servo_modifiers.insert(Modifiers::CONTROL);
        }
    }
    if modifiers.logo() {
        servo_modifiers.insert(Modifiers::META);
    }
    // TODO: Handle macos_command
    if modifiers.shift() {
        servo_modifiers.insert(Modifiers::SHIFT);
    }

    servo_modifiers
}
