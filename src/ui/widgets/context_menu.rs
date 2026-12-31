// SPDX-License-Identifier: MPL-2.0

//! Handles presenting Servo context menus as an Iced overlay.

use iced::advanced::layout::{self, Layout, Node};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::keyboard;
use iced::mouse;
use iced::widget::{button, column, container, text};
use iced::window::Id as IcedWindowId;
use iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Point, Shadow, Size, Theme,
    Vector,
};
use servo::{ContextMenu, ContextMenuItem, WebViewId};

use crate::MotoMessage;

pub struct OpenContextMenu {
    pub webview_id: WebViewId,
    pub menu: ContextMenu,
}

/// Builds the Iced menu contents for a Servo context menu.
pub fn menu_element(menu: &ContextMenu, window_id: IcedWindowId) -> Element<'static, MotoMessage> {
    let mut items: Vec<Element<'static, MotoMessage>> = Vec::new();

    for item in menu.items() {
        match item {
            ContextMenuItem::Item {
                label,
                action,
                enabled,
            } => {
                let enabled = *enabled;
                let label = text(label.clone())
                    .size(12)
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill)
                    .align_x(Alignment::Start);
                items.push(
                    button(label)
                        .on_press_maybe(
                            enabled.then_some(MotoMessage::ContextMenuSelect(window_id, *action)),
                        )
                        .padding([4, 8])
                        .width(Length::Fill)
                        .style(move |theme, status| item_style(theme, status, enabled))
                        .into(),
                );
            }
            ContextMenuItem::Separator => {
                items.push(
                    container(iced::widget::rule::horizontal(1))
                        .padding([4, 0])
                        .width(Length::Fill)
                        .into(),
                );
            }
        }
    }

    container(column(items).spacing(1).padding(4))
        .width(256)
        .style(menu_style)
        .into()
}

fn menu_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(palette.background.weak.color)),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 4.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        text_color: Some(palette.background.weak.text),
        ..container::Style::default()
    }
}

fn item_style(theme: &Theme, status: button::Status, enabled: bool) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: None,
        text_color: if enabled {
            palette.background.weak.text
        } else {
            Color {
                a: 0.4,
                ..palette.background.weak.text
            }
        },
        ..button::Style::default()
    };

    if !enabled {
        return base;
    }

    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.primary.weak.color)),
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.primary.strong.color)),
            ..base
        },
        _ => base,
    }
}

/// A host widget that draws a context menu overlay above its content.
pub struct ContextMenuHost<'a> {
    content: Element<'a, MotoMessage>,
    window_id: IcedWindowId,
    menu: Option<(Point, Element<'a, MotoMessage>)>,
}

impl<'a> ContextMenuHost<'a> {
    pub fn new(content: Element<'a, MotoMessage>, window_id: IcedWindowId) -> Self {
        Self {
            content,
            window_id,
            menu: None,
        }
    }

    pub fn menu(mut self, position: Point, menu: Element<'a, MotoMessage>) -> Self {
        self.menu = Some((position, menu));
        self
    }
}

impl<'a> From<ContextMenuHost<'a>> for Element<'a, MotoMessage> {
    fn from(host: ContextMenuHost<'a>) -> Self {
        Self::new(host)
    }
}

impl<'a> Widget<MotoMessage, Theme, iced::Renderer> for ContextMenuHost<'a> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State)
    }

    fn children(&self) -> Vec<Tree> {
        let menu_tree = self
            .menu
            .as_ref()
            .map_or_else(Tree::empty, |(_, content)| Tree::new(content));
        vec![Tree::new(&self.content), menu_tree]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(&self.content);
        if let Some((_, content)) = &self.menu {
            tree.children[1].diff(content);
        } else {
            tree.children[1] = Tree::empty();
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, MotoMessage>,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, MotoMessage, Theme, iced::Renderer>> {
        let Some((position, content)) = &mut self.menu else {
            return self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            );
        };

        Some(overlay::Element::new(Box::new(MenuOverlay {
            window_id: self.window_id,
            position: *position + translation,
            tree: &mut tree.children[1],
            content,
        })))
    }
}

struct State;

struct MenuOverlay<'a, 'b>
where
    'b: 'a,
{
    window_id: IcedWindowId,
    position: Point,
    tree: &'a mut Tree,
    content: &'a mut Element<'b, MotoMessage>,
}

impl<'a, 'b> overlay::Overlay<MotoMessage, Theme, iced::Renderer> for MenuOverlay<'a, 'b>
where
    'b: 'a,
{
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let mut content = self
            .content
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let content_size = content.size();

        let mut position = self.position;
        if position.x + content_size.width > bounds.width {
            position.x = (position.x - content_size.width).max(0.0);
        }
        if position.y + content_size.height > bounds.height {
            position.y = (position.y - content_size.height).max(0.0);
        }

        content.move_to_mut(position);
        Node::with_children(bounds, vec![content])
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let content_layout = layout
            .children()
            .next()
            .expect("Context menu overlay should have a content layout.");
        self.content.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            content_layout,
            cursor,
            &layout.bounds(),
        );
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let content_layout = layout
            .children()
            .next()
            .expect("Context menu overlay should have a content layout.");
        self.content
            .as_widget_mut()
            .operate(self.tree, content_layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, MotoMessage>,
    ) {
        let root_bounds = layout.bounds();
        let content_layout = layout
            .children()
            .next()
            .expect("Context menu overlay should have a content layout.");
        let content_bounds = content_layout.bounds();
        let over_menu = cursor.is_over(content_bounds);

        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. })
                if *key == keyboard::Key::Named(keyboard::key::Named::Escape) =>
            {
                shell.publish(MotoMessage::ContextMenuDismiss(self.window_id));
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(iced::touch::Event::FingerPressed { .. }) => {
                if over_menu {
                    self.content.as_widget_mut().update(
                        self.tree,
                        event,
                        content_layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                        &root_bounds,
                    );
                } else {
                    shell.publish(MotoMessage::ContextMenuDismiss(self.window_id));
                    shell.request_redraw();
                }
                shell.capture_event();
            }
            Event::Window(iced::window::Event::Resized { .. }) => {
                shell.publish(MotoMessage::ContextMenuDismiss(self.window_id));
                shell.capture_event();
                shell.request_redraw();
            }
            _ => {
                if over_menu {
                    self.content.as_widget_mut().update(
                        self.tree,
                        event,
                        content_layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                        &root_bounds,
                    );
                    if matches!(event, Event::Mouse(_) | Event::Touch(_)) {
                        shell.capture_event();
                    }
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let content_layout = layout
            .children()
            .next()
            .expect("Context menu overlay should have a content layout.");
        let content_bounds = content_layout.bounds();

        if cursor.is_over(content_bounds) {
            self.content.as_widget().mouse_interaction(
                self.tree,
                content_layout,
                cursor,
                &content_bounds,
                renderer,
            )
        } else {
            mouse::Interaction::None
        }
    }
}
