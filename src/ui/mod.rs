// SPDX-License-Identifier: MPL-2.0

//! Exposes Moto UI modules and some shared helpers.

use iced::window::Id as IcedWindowId;
use iced::{Color, Theme};

use crate::MotoState;

pub mod browser_tab;
pub mod chrome;
pub mod view;
pub mod window;

const WINDOW_ICON_BYTES: &[u8] = include_bytes!("../../res/moto32.png");

pub fn window_icon() -> iced::window::Icon {
    iced::window::icon::from_file_data(WINDOW_ICON_BYTES, None)
        .expect("Failed to decode embedded window icon!")
}

pub fn theme(_state: &MotoState, _id: IcedWindowId) -> Theme {
    let mut palette = Theme::Dark.palette();

    // Replace primary (purple) color with Moto orange.
    palette.primary = Color::from_rgb8(247, 119, 0);

    Theme::custom("Moto", palette)
}
