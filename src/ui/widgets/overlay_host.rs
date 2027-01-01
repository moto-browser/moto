// SPDX-License-Identifier: MPL-2.0

//! Shared host widget for modal overlays used by Servo embedder controls.

use iced::advanced::layout::{self, Layout, Node};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::keyboard;
use iced::mouse;
use iced::touch;
use iced::{Color, Element, Event, Length, Point, Rectangle, Size, Theme, Vector};
use iced_aw::style::StyleFn;
use iced_aw::style::color_picker::Style;
use iced_aw::widget::color_picker::State as ColorPickerState;
use iced_aw::widget::overlay::ColorPickerOverlay;
use iced_aw::widget::overlay::color_picker::ColorPickerOverlayButtons;

use crate::MotoMessage;

/// The content displayed by an [`OverlayHost`] on top of its underlay.
pub enum HostOverlay<'a> {
    /// An element positioned at a point, flipped to stay inside the window.
    Positioned {
        position: Point,
        element: Element<'a, MotoMessage>,
    },
    /// An `iced_aw` color picker centered on an anchor point.
    ColorPicker {
        anchor: Point,
        initial_color: Color,
        on_cancel: MotoMessage,
        on_submit: Box<dyn Fn(Color) -> MotoMessage>,
    },
}

/// A host widget that draws a modal overlay above its content.
pub struct OverlayHost<'a> {
    content: Element<'a, MotoMessage>,
    overlay: Option<HostOverlay<'a>>,
    dismiss: MotoMessage,
    dismiss_on_resize: bool,
    modal: bool,
}

impl<'a> OverlayHost<'a> {
    pub fn new(content: Element<'a, MotoMessage>, dismiss: MotoMessage) -> Self {
        Self {
            content,
            overlay: None,
            dismiss,
            dismiss_on_resize: true,
            modal: false,
        }
    }

    pub fn positioned(mut self, position: Point, element: Element<'a, MotoMessage>) -> Self {
        self.overlay = Some(HostOverlay::Positioned { position, element });
        self
    }

    pub fn color_picker(
        mut self,
        anchor: Point,
        initial_color: Color,
        on_cancel: MotoMessage,
        on_submit: impl Fn(Color) -> MotoMessage + 'static,
    ) -> Self {
        self.overlay = Some(HostOverlay::ColorPicker {
            anchor,
            initial_color,
            on_cancel,
            on_submit: Box::new(on_submit),
        });
        self.modal = true;
        self
    }

    pub fn dismiss_on_resize(mut self, dismiss_on_resize: bool) -> Self {
        self.dismiss_on_resize = dismiss_on_resize;
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }
}

impl<'a> From<OverlayHost<'a>> for Element<'a, MotoMessage> {
    fn from(host: OverlayHost<'a>) -> Self {
        Self::new(host)
    }
}

struct HostState {
    class: StyleFn<'static, Theme, Style>,
    picker: Option<ColorPickerState>,
    picker_color: Option<Color>,
    picker_active: bool,
}

impl Default for HostState {
    fn default() -> Self {
        Self {
            class: Box::new(iced_aw::style::color_picker::primary),
            picker: None,
            picker_color: None,
            picker_active: false,
        }
    }
}

fn color_picker_buttons() -> Element<'static, MotoMessage> {
    ColorPickerOverlayButtons::<MotoMessage, Theme>::default().into()
}

impl<'a> Widget<MotoMessage, Theme, iced::Renderer> for OverlayHost<'a> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<HostState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(HostState::default())
    }

    fn children(&self) -> Vec<Tree> {
        let overlay_tree = match &self.overlay {
            Some(HostOverlay::Positioned { element, .. }) => Tree::new(element),
            Some(HostOverlay::ColorPicker { .. }) => Tree::new(&color_picker_buttons()),
            None => Tree::empty(),
        };
        vec![Tree::new(&self.content), overlay_tree]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(&self.content);
        let state = tree.state.downcast_mut::<HostState>();
        match &self.overlay {
            Some(HostOverlay::Positioned { element, .. }) => {
                tree.children[1].diff(element);
                state.picker_active = false;
                state.picker_color = None;
            }
            Some(HostOverlay::ColorPicker { initial_color, .. }) => {
                let buttons = color_picker_buttons();
                tree.children[1].diff(&buttons);
                if !state.picker_active || state.picker_color != Some(*initial_color) {
                    state.picker = Some(ColorPickerState::new(*initial_color));
                    state.picker_color = Some(*initial_color);
                }
                state.picker_active = true;
            }
            None => {
                tree.children[1] = Tree::empty();
                state.picker_active = false;
                state.picker_color = None;
            }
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
        viewport: &Rectangle,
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
        viewport: &Rectangle,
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
        viewport: &Rectangle,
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
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, MotoMessage, Theme, iced::Renderer>> {
        let Some(overlay_spec) = &mut self.overlay else {
            return self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            );
        };

        let inner = match overlay_spec {
            HostOverlay::Positioned { position, element } => {
                overlay::Element::new(Box::new(PositionedElementOverlay {
                    position: *position + translation,
                    tree: &mut tree.children[1],
                    content: element,
                    viewport: Rectangle::new(Point::ORIGIN, viewport.size()),
                }))
            }
            HostOverlay::ColorPicker {
                anchor,
                initial_color,
                on_cancel,
                on_submit,
            } => {
                let state = tree.state.downcast_mut::<HostState>();
                if state.picker.is_none() {
                    state.picker = Some(ColorPickerState::new(*initial_color));
                    state.picker_color = Some(*initial_color);
                    state.picker_active = true;
                }
                let HostState { class, picker, .. } = state;
                let picker_state = picker.as_mut().expect("Color picker state should exist");
                ColorPickerOverlay::new(
                    picker_state,
                    on_cancel.clone(),
                    &**on_submit,
                    None,
                    *anchor + translation,
                    class,
                    &mut tree.children[1],
                    *viewport,
                )
                .overlay()
            }
        };

        Some(overlay::Element::new(Box::new(ModalOverlay {
            inner,
            dismiss: self.dismiss.clone(),
            dismiss_on_resize: self.dismiss_on_resize,
            modal: self.modal,
        })))
    }
}

struct PositionedElementOverlay<'a, 'b>
where
    'b: 'a,
{
    position: Point,
    tree: &'a mut Tree,
    content: &'a mut Element<'b, MotoMessage>,
    viewport: Rectangle,
}

impl<'a, 'b> overlay::Overlay<MotoMessage, Theme, iced::Renderer>
    for PositionedElementOverlay<'a, 'b>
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
        self.viewport = Rectangle::new(Point::ORIGIN, bounds);
        content
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.content.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &self.viewport,
        );
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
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
        self.content.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &self.viewport,
        );
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &self.viewport,
            renderer,
        )
    }
}

struct ModalOverlay<'a> {
    inner: overlay::Element<'a, MotoMessage, Theme, iced::Renderer>,
    dismiss: MotoMessage,
    dismiss_on_resize: bool,
    modal: bool,
}

impl<'a> overlay::Overlay<MotoMessage, Theme, iced::Renderer> for ModalOverlay<'a> {
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> Node {
        let inner = self.inner.as_overlay_mut().layout(renderer, bounds);
        Node::with_children(bounds, vec![inner])
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let inner_layout = layout
            .children()
            .next()
            .expect("Overlay host should have an inner overlay layout.");
        self.inner
            .as_overlay()
            .draw(renderer, theme, style, inner_layout, cursor);
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let inner_layout = layout
            .children()
            .next()
            .expect("Overlay host should have an inner overlay layout.");
        self.inner
            .as_overlay_mut()
            .operate(inner_layout, renderer, operation);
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
        let inner_layout = layout
            .children()
            .next()
            .expect("Overlay host should have an inner overlay layout.");
        let over_content = cursor.is_over(inner_layout.bounds());

        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. })
                if *key == keyboard::Key::Named(keyboard::key::Named::Escape) =>
            {
                shell.publish(self.dismiss.clone());
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Window(iced::window::Event::Resized { .. }) if self.dismiss_on_resize => {
                shell.publish(self.dismiss.clone());
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if over_content {
                    self.inner.as_overlay_mut().update(
                        event,
                        inner_layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                    );
                } else {
                    shell.publish(self.dismiss.clone());
                    shell.request_redraw();
                }
                shell.capture_event();
            }
            Event::Mouse(_) | Event::Touch(_) => {
                if over_content {
                    self.inner.as_overlay_mut().update(
                        event,
                        inner_layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                    );
                    shell.capture_event();
                } else if self.modal {
                    shell.capture_event();
                }
            }
            Event::Keyboard(_) => {
                if over_content || self.modal {
                    self.inner.as_overlay_mut().update(
                        event,
                        inner_layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                    );
                    if self.modal {
                        shell.capture_event();
                    }
                }
            }
            _ => {
                if over_content {
                    self.inner.as_overlay_mut().update(
                        event,
                        inner_layout,
                        cursor,
                        renderer,
                        clipboard,
                        shell,
                    );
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
        let inner_layout = layout
            .children()
            .next()
            .expect("Overlay host should have an inner overlay layout.");
        if cursor.is_over(inner_layout.bounds()) {
            self.inner
                .as_overlay()
                .mouse_interaction(inner_layout, cursor, renderer)
        } else {
            mouse::Interaction::None
        }
    }
}
