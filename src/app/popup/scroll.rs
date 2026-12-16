//! Increase discrete wheel speed without replacing the native scrollable.
use super::Message;
use cosmic::{Element, Renderer, Theme};
use cosmic::iced::{
    Event, Length, Rectangle, Size, Vector, mouse,
    advanced::{Clipboard, Layout, Shell, Widget, clipboard, layout, overlay, renderer, widget::{self, Tree}},
};

const WHEEL_SPEED: f32 = 2.0;

pub(super) fn faster_wheel<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(FasterWheel(content.into()))
}

// The pinned Iced scrollable has no speed setter. Forward its complete widget
// interface unchanged, adjusting only line-based wheel events. Pixel-based
// touchpad scrolling, scrollbar dragging and accessibility remain native.
struct FasterWheel<'a>(Element<'a, Message>);

impl Widget<Message, Theme, Renderer> for FasterWheel<'_> {
    fn size(&self) -> Size<Length> { self.0.as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.0.as_widget().size_hint() }
    fn tag(&self) -> widget::tree::Tag { self.0.as_widget().tag() }
    fn state(&self) -> widget::tree::State { self.0.as_widget().state() }
    fn children(&self) -> Vec<Tree> { self.0.as_widget().children() }
    fn diff(&mut self, tree: &mut Tree) { self.0.as_widget_mut().diff(tree); }
    fn id(&self) -> Option<widget::Id> { self.0.as_widget().id() }
    fn set_id(&mut self, id: widget::Id) { self.0.as_widget_mut().set_id(id); }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.0.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        self.0.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor,
        renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let accelerated;
        let event = match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x, y } }) => {
                accelerated = Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines { x: *x, y: *y * WHEEL_SPEED },
                });
                &accelerated
            }
            _ => event,
        };
        self.0.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style,
        layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle,
    ) {
        self.0.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor,
        viewport: &Rectangle, renderer: &Renderer,
    ) -> mouse::Interaction {
        self.0.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'a>(&'a mut self, tree: &'a mut Tree, layout: Layout<'a>, renderer: &Renderer,
        viewport: &Rectangle, translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.0.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }

    fn a11y_nodes(&self, layout: Layout<'_>, state: &Tree, cursor: mouse::Cursor) -> iced_accessibility::A11yTree {
        self.0.as_widget().a11y_nodes(layout, state, cursor)
    }

    fn drag_destinations(&self, state: &Tree, layout: Layout<'_>, renderer: &Renderer,
        rectangles: &mut clipboard::DndDestinationRectangles,
    ) {
        self.0.as_widget().drag_destinations(state, layout, renderer, rectangles);
    }
}
