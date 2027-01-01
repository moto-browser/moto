// SPDX-License-Identifier: MPL-2.0

//! Handles presenting Servo color pickers as an Iced overlay.

use iced::window::Id as IcedWindowId;
use iced::{Color, Element, Point};
use servo::{ColorPicker, RgbColor, WebViewId};

use crate::MotoMessage;
use crate::input::CHROME_HEIGHT;
use crate::ui::widgets::overlay_host::OverlayHost;

pub struct OpenColorPicker {
    pub webview_id: WebViewId,
    pub picker: ColorPicker,
}

/// Wraps `content` in an overlay host presenting the given Servo color picker.
pub fn color_picker_element<'a>(
    content: Element<'a, MotoMessage>,
    window_id: IcedWindowId,
    open: &OpenColorPicker,
) -> Element<'a, MotoMessage> {
    let rect = open.picker.position();
    let anchor = Point::new(
        rect.min.x as f32 + rect.width() as f32 / 2.0,
        rect.min.y as f32 + rect.height() as f32 / 2.0 + CHROME_HEIGHT,
    );
    let initial_color = open
        .picker
        .current_color()
        .map(|color| Color::from_rgb8(color.red, color.green, color.blue))
        .unwrap_or_else(|| Color::from_rgb8(0, 0, 0));

    OverlayHost::new(content, MotoMessage::ColorPickerCancel(window_id))
        .color_picker(
            anchor,
            initial_color,
            MotoMessage::ColorPickerCancel(window_id),
            move |color| MotoMessage::ColorPickerSubmit(window_id, color),
        )
        .into()
}

pub fn to_rgb_color(color: Color) -> RgbColor {
    RgbColor {
        red: (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        green: (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        blue: (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    }
}
