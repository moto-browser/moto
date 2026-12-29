// SPDX-License-Identifier: MPL-2.0

//! A draggable, reorderable tab bar for Moto.
//! 
//! Vendored+adapted from `iced_draggable_tabs` to be Moto-specific.

use iced::advanced::image as core_image;
use iced::advanced::layout::{self, Layout, Node};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::mouse;
use iced::widget::image;
use iced::window::Id as IcedWindowId;
use iced::{
    Background, Border, Color, Element, Event, Font, Length, Point, Rectangle, Size, Theme,
};
use servo::WebViewId;

use crate::MotoMessage;

const TAB_HEIGHT: f32 = 32.0;
const TAB_SPACING: f32 = 2.0;
const TAB_PADDING: f32 = 8.0;
const TAB_MIN_WIDTH: f32 = 40.0;
const ICON_SIZE: f32 = 16.0;
const ICON_GAP: f32 = 6.0;
const CLOSE_SIZE: f32 = 16.0;
const CLOSE_GAP: f32 = 4.0;
const TEXT_SIZE: f32 = 12.0;
const CLOSE_TEXT_SIZE: f32 = 14.0;
const DRAG_THRESHOLD: f32 = 8.0;
const GHOST_OPACITY: f32 = 0.8;

/// A tab shown in the tab bar.
#[derive(Clone)]
pub struct Tab {
    pub id: WebViewId,
    pub title: String,
    pub favicon: Option<image::Handle>,
}

/// A draggable, reorderable tab bar for a Moto window.
pub struct TabBar {
    window_id: IcedWindowId,
    tabs: Vec<Tab>,
    active: WebViewId,
}

impl TabBar {
    pub fn new(window_id: IcedWindowId, tabs: Vec<Tab>, active: WebViewId) -> Self {
        Self {
            window_id,
            tabs,
            active,
        }
    }
}

#[derive(Default)]
struct State {
    widths: Vec<f32>,
    drag: Option<Drag>,
}

struct Drag {
    tab_id: WebViewId,
    press_start: Point,
    cursor_window: Point,
    widget_screen_y: f32,
    active: bool,
    moved: bool,
    order: Vec<usize>,
}

impl Widget<MotoMessage, Theme, iced::Renderer> for TabBar {
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fixed(TAB_HEIGHT),
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> Node {
        let limits = limits.width(Length::Fill);
        let max_width = limits.max().width;
        let n = self.tabs.len();

        let state = tree.state.downcast_mut::<State>();
        state.widths.clear();

        for tab in &self.tabs {
            state.widths.push(natural_tab_width(tab));
        }

        let total_spacing = TAB_SPACING * (n.saturating_sub(1) as f32);

        if max_width.is_finite() && n > 0 {
            let natural_tabs: f32 = state.widths.iter().sum();
            let natural_width = natural_tabs + total_spacing;

            if natural_width > max_width && natural_width > 0.0 {
                let available_tabs = (max_width - total_spacing).max(0.0);
                let scale = available_tabs / natural_tabs;

                for width in &mut state.widths {
                    *width = (*width * scale).max(TAB_MIN_WIDTH);
                }
            }
        }

        let final_width: f32 = state.widths.iter().sum::<f32>() + total_spacing;
        let node_width = if max_width.is_finite() {
            max_width
        } else {
            final_width
        };

        Node::new(Size::new(node_width, TAB_HEIGHT))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, MotoMessage>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();

        if state.widths.len() != self.tabs.len() {
            state.widths = self.tabs.iter().map(natural_tab_width).collect();
        }

        if state.drag.as_ref().is_some_and(|drag| {
            drag.order.len() != self.tabs.len()
                || drag.order.iter().any(|&index| index >= self.tabs.len())
                || !drag.order.iter().any(|&index| {
                    self.tabs
                        .get(index)
                        .is_some_and(|tab| tab.id == drag.tab_id)
                })
        }) {
            state.drag = None;
        }

        let order: Vec<usize> = state
            .drag
            .as_ref()
            .map(|drag| drag.order.clone())
            .unwrap_or_else(|| (0..self.tabs.len()).collect());
        let tab_bounds = tab_bounds(&state.widths, &order, bounds);

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(position) = cursor.position() else {
                    return;
                };

                let Some((display_idx, tab_rect)) = tab_bounds
                    .iter()
                    .enumerate()
                    .find(|(_, tab_rect)| tab_rect.contains(position))
                else {
                    return;
                };

                let tab = &self.tabs[order[display_idx]];

                if close_rect(*tab_rect).contains(position) {
                    shell.publish(MotoMessage::CloseTab(tab.id, self.window_id));
                } else {
                    state.drag = Some(Drag {
                        tab_id: tab.id,
                        press_start: position,
                        cursor_window: position,
                        widget_screen_y: bounds.y,
                        active: false,
                        moved: false,
                        order,
                    });
                    shell.request_redraw();
                }

                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved {
                position: raw_position,
            }) => {
                let Some(drag) = state.drag.as_mut() else {
                    return;
                };

                let raw_position = *raw_position;
                drag.cursor_window = raw_position;

                let Some(position) = cursor.position() else {
                    return;
                };

                if let Some(relative) = cursor.position_in(bounds) {
                    drag.widget_screen_y = raw_position.y - relative.y;
                }

                if !drag.active {
                    let dx = (position.x - drag.press_start.x).abs();
                    let dy = (position.y - drag.press_start.y).abs();

                    if dx.max(dy) > DRAG_THRESHOLD {
                        drag.active = true;
                    }

                    shell.request_redraw();
                    shell.capture_event();
                    return;
                }

                let Some(drag_idx) = drag.order.iter().position(|&index| {
                    self.tabs
                        .get(index)
                        .is_some_and(|tab| tab.id == drag.tab_id)
                }) else {
                    return;
                };

                for (i, tab_rect) in tab_bounds.iter().enumerate() {
                    if i == drag_idx {
                        continue;
                    }

                    let mid_x = tab_rect.x + tab_rect.width / 2.0;
                    let should_swap = if i < drag_idx {
                        position.x < mid_x
                    } else {
                        position.x > mid_x
                    };

                    if should_swap {
                        let item = drag.order.remove(drag_idx);
                        drag.order.insert(i, item);
                        drag.moved = true;
                        break;
                    }
                }

                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let Some(drag) = state.drag.take() else {
                    return;
                };

                if drag.active && drag.moved {
                    let order = drag
                        .order
                        .iter()
                        .map(|&index| self.tabs.get(index).map(|tab| tab.id))
                        .collect::<Option<Vec<_>>>();

                    if let Some(order) = order {
                        shell.publish(MotoMessage::TabReordered(self.window_id, order));
                    }
                } else if !drag.active {
                    shell.publish(MotoMessage::TabSelected(drag.tab_id, self.window_id));
                }

                shell.request_redraw();
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let extended = theme.extended_palette();
        let order: Vec<usize> = state
            .drag
            .as_ref()
            .map(|drag| drag.order.clone())
            .unwrap_or_else(|| (0..self.tabs.len()).collect());
        let tab_bounds = tab_bounds(&state.widths, &order, bounds);

        for (display_idx, &original_idx) in order.iter().enumerate() {
            let Some(tab) = self.tabs.get(original_idx) else {
                continue;
            };
            let Some(&tab_rect) = tab_bounds.get(display_idx) else {
                continue;
            };

            let is_active = tab.id == self.active;
            let is_being_dragged = state
                .drag
                .as_ref()
                .is_some_and(|drag| drag.active && drag.tab_id == tab.id);
            let is_hovered = state.drag.as_ref().is_none_or(|drag| !drag.active)
                && cursor
                    .position()
                    .is_some_and(|position| tab_rect.contains(position));

            if is_being_dragged {
                let active_bg = extended.primary.base.color;
                let text_color = if is_active {
                    extended.primary.base.text
                } else {
                    extended.secondary.base.text
                };

                fill_quad(
                    renderer,
                    tab_rect,
                    Border {
                        color: Color {
                            a: 0.4,
                            ..active_bg
                        },
                        width: 2.0,
                        ..Border::default().rounded(2.0)
                    },
                    Color {
                        a: 0.15,
                        ..active_bg
                    },
                    iced::Shadow::default(),
                );

                draw_tab_contents(renderer, tab_rect, tab, text_color, 0.2);
                continue;
            }

            let pair = if is_active {
                if is_hovered {
                    extended.primary.strong
                } else {
                    extended.primary.base
                }
            } else if is_hovered {
                extended.secondary.strong
            } else {
                extended.secondary.base
            };

            fill_quad(
                renderer,
                tab_rect,
                Border::default().rounded(2.0),
                pair.color,
                iced::Shadow::default(),
            );

            draw_tab_contents(renderer, tab_rect, tab, pair.text, 1.0);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _viewport: &Rectangle,
        _translation: iced::Vector,
    ) -> Option<overlay::Element<'b, MotoMessage, Theme, iced::Renderer>> {
        let state = tree.state.downcast_ref::<State>();
        let drag = state.drag.as_ref()?;

        if !drag.active {
            return None;
        }

        let original_idx = drag.order.iter().copied().find(|&index| {
            self.tabs
                .get(index)
                .is_some_and(|tab| tab.id == drag.tab_id)
        })?;
        let tab = self.tabs.get(original_idx)?;
        let bounds = layout.bounds();
        let tab_width = state.widths.get(original_idx).copied().unwrap_or(60.0);

        Some(overlay::Element::new(Box::new(GhostOverlay {
            position: Point::new(
                drag.cursor_window.x - tab_width / 2.0,
                drag.widget_screen_y - 4.0,
            ),
            size: Size::new(tab_width, bounds.height),
            tab: tab.clone(),
            is_active: tab.id == self.active,
        })))
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();

        if state.drag.as_ref().is_some_and(|drag| drag.active) {
            return mouse::Interaction::Grabbing;
        }

        if cursor.is_over(layout.bounds()) {
            return mouse::Interaction::Pointer;
        }

        mouse::Interaction::default()
    }
}

impl<'a> From<TabBar> for Element<'a, MotoMessage> {
    fn from(tab_bar: TabBar) -> Self {
        Self::new(tab_bar)
    }
}

struct GhostOverlay {
    position: Point,
    size: Size,
    tab: Tab,
    is_active: bool,
}

impl overlay::Overlay<MotoMessage, Theme, iced::Renderer> for GhostOverlay {
    fn layout(&mut self, _renderer: &iced::Renderer, _bounds: Size) -> Node {
        Node::new(self.size).move_to(self.position)
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
    ) {
        let ghost_rect = layout.bounds();
        let extended = theme.extended_palette();
        let pair = if self.is_active {
            extended.primary.base
        } else {
            extended.secondary.base
        };
        let border_color = if self.is_active {
            extended.primary.strong.color
        } else {
            extended.secondary.strong.color
        };

        fill_quad(
            renderer,
            ghost_rect,
            Border {
                color: border_color,
                width: 2.0,
                ..Border::default().rounded(2.0)
            },
            Color {
                a: GHOST_OPACITY,
                ..pair.color
            },
            iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
                offset: iced::Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
        );

        draw_tab_contents(renderer, ghost_rect, &self.tab, pair.text, GHOST_OPACITY);
    }
}

fn natural_tab_width(tab: &Tab) -> f32 {
    let text_width = measure_text_width(&tab.title);
    let fixed_width = TAB_PADDING * 2.0 + ICON_SIZE + ICON_GAP + CLOSE_GAP + CLOSE_SIZE;

    (text_width + fixed_width).max(TAB_MIN_WIDTH)
}

fn measure_text_width(text: &str) -> f32 {
    let paragraph: text::paragraph::Plain<<iced::Renderer as text::Renderer>::Paragraph> =
        text::paragraph::Plain::new(text::Text {
            content: text.to_string(),
            bounds: Size::new(f32::INFINITY, TAB_HEIGHT),
            size: TEXT_SIZE.into(),
            line_height: iced::widget::text::LineHeight::default(),
            font: Font::default(),
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: iced::alignment::Vertical::Center,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        });

    paragraph.min_bounds().width
}

fn tab_bounds(widths: &[f32], order: &[usize], bounds: Rectangle) -> Vec<Rectangle> {
    let mut x = bounds.x;

    order
        .iter()
        .map(|&original_idx| {
            let width = widths.get(original_idx).copied().unwrap_or(60.0);
            let rect = Rectangle {
                x,
                y: bounds.y,
                width,
                height: bounds.height,
            };
            x += width + TAB_SPACING;
            rect
        })
        .collect()
}

fn close_rect(tab_rect: Rectangle) -> Rectangle {
    Rectangle {
        x: tab_rect.x + tab_rect.width - TAB_PADDING - CLOSE_SIZE,
        y: tab_rect.y + (tab_rect.height - CLOSE_SIZE) / 2.0,
        width: CLOSE_SIZE,
        height: CLOSE_SIZE,
    }
}

fn fill_quad(
    renderer: &mut iced::Renderer,
    bounds: Rectangle,
    border: Border,
    color: Color,
    shadow: iced::Shadow,
) {
    renderer::Renderer::fill_quad(
        renderer,
        renderer::Quad {
            bounds,
            border,
            shadow,
            snap: false,
        },
        Background::Color(color),
    );
}

fn draw_tab_contents(
    renderer: &mut iced::Renderer,
    tab_rect: Rectangle,
    tab: &Tab,
    text_color: Color,
    opacity: f32,
) {
    let icon_rect = Rectangle {
        x: tab_rect.x + TAB_PADDING,
        y: tab_rect.y + (tab_rect.height - ICON_SIZE) / 2.0,
        width: ICON_SIZE,
        height: ICON_SIZE,
    };

    if let Some(favicon) = &tab.favicon {
        core_image::Renderer::draw_image(
            renderer,
            core_image::Image::new(favicon.clone()).opacity(opacity),
            icon_rect,
            tab_rect,
        );
    }

    let close_rect = close_rect(tab_rect);
    let title_x = icon_rect.x + ICON_SIZE + ICON_GAP;
    let title_rect = Rectangle {
        x: title_x,
        y: tab_rect.y,
        width: (close_rect.x - CLOSE_GAP - title_x).max(0.0),
        height: tab_rect.height,
    };

    text::Renderer::fill_text(
        renderer,
        text::Text {
            content: tab.title.clone(),
            bounds: Size::new(title_rect.width, title_rect.height),
            size: TEXT_SIZE.into(),
            line_height: iced::widget::text::LineHeight::default(),
            font: Font::default(),
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: iced::alignment::Vertical::Center,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        },
        Point::new(title_rect.center_x(), title_rect.center_y()),
        Color {
            a: text_color.a * opacity,
            ..text_color
        },
        title_rect,
    );

    text::Renderer::fill_text(
        renderer,
        text::Text {
            content: "\u{00D7}".to_string(),
            bounds: Size::new(close_rect.width, close_rect.height),
            size: CLOSE_TEXT_SIZE.into(),
            line_height: iced::widget::text::LineHeight::default(),
            font: Font::default(),
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: iced::alignment::Vertical::Center,
            shaping: text::Shaping::Basic,
            wrapping: text::Wrapping::None,
        },
        Point::new(close_rect.center_x(), close_rect.center_y()),
        Color {
            a: text_color.a * opacity * 0.65,
            ..text_color
        },
        close_rect,
    );
}
