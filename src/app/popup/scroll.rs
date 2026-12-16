//! Smooth discrete wheel scrolling and section snapping on the native scrollable.
use super::Message;
use cosmic::{Element, Renderer, Theme};
use cosmic::iced::{
    Event, Length, Rectangle, Size, Vector, mouse, window,
    advanced::{Clipboard, Layout, Shell, Widget, clipboard, layout, overlay, renderer, widget::{self, Tree}},
};
use cosmic::iced::advanced::widget::operation::{Scrollable, scrollable::AbsoluteOffset};
use std::time::Instant;

// Iced translates one line into 60 logical pixels. Preserve the existing
// doubled wheel speed, but ease the movement over successive redraws.
const WHEEL_DISTANCE: f32 = 120.0;
const SNAP_DISTANCE: f32 = 36.0;
const EASE_SECONDS: f32 = 0.055;

pub(super) fn smooth_wheel<'a>(content: impl Into<Element<'a, Message>>, section_indices: Vec<usize>, page: &'static str) -> Element<'a, Message> {
    Element::new(SmoothWheel { content: content.into(), section_indices, page })
}

struct SmoothWheel<'a> {
    content: Element<'a, Message>,
    section_indices: Vec<usize>,
    page: &'static str,
}

#[derive(Default)]
struct Motion {
    page: &'static str,
    target: Option<f32>,
    last_frame: Option<Instant>,
}

// Query or change only the outer native scrollable. No descendant traversal
// and no application messages are needed for animation frames.
#[derive(Default)]
struct ScrollPosition {
    offset: f32,
    maximum: f32,
    move_to: Option<f32>,
}

impl widget::Operation for ScrollPosition {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn widget::Operation)) {}

    fn scrollable(&mut self, _id: Option<&widget::Id>, bounds: Rectangle,
        content_bounds: Rectangle, translation: Vector, state: &mut dyn Scrollable,
    ) {
        self.maximum = (content_bounds.height - bounds.height).max(0.0);
        self.offset = translation.y.clamp(0.0, self.maximum);
        if let Some(target) = self.move_to {
            state.scroll_to(AbsoluteOffset { x: None, y: Some(target.clamp(0.0, self.maximum)) });
        }
    }
}

impl SmoothWheel<'_> {
    fn position(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, move_to: Option<f32>) -> ScrollPosition {
        let mut position = ScrollPosition { move_to, ..Default::default() };
        self.content.as_widget_mut().operate(tree, layout, renderer, &mut position);
        position
    }

    fn snap_target(&self, layout: Layout<'_>, origin: f32, target: f32, maximum: f32) -> f32 {
        if self.section_indices.is_empty() || (target - origin).abs() < 1.0 {
            return target;
        }
        // Scrollable -> overview column -> list container -> section column.
        // Indices are recorded when the visible overview is built, so they
        // follow its actual order and current collapsed/expanded heights.
        let Some(content) = layout.children().next() else { return target; };
        let Some(list) = content.children().next() else { return target; };
        let Some(sections) = list.children().next() else { return target; };
        let direction = (target - origin).signum();
        self.section_indices.iter().filter_map(|&index| sections.children().nth(index))
            .map(|section| (section.bounds().y - content.bounds().y).clamp(0.0, maximum))
            .filter(|&anchor| (anchor - origin) * direction > 2.0
                && (anchor - target) * direction <= SNAP_DISTANCE)
            .min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs()))
            // Stop at a crossed heading, or gently align with a nearby one.
            .unwrap_or(target)
    }
}

// Preserve native layout, input routing, scrollbars, overlays and accessibility.
impl Widget<Message, Theme, Renderer> for SmoothWheel<'_> {
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.content.as_widget().size_hint() }
    fn tag(&self) -> widget::tree::Tag { widget::tree::Tag::of::<Motion>() }
    fn state(&self) -> widget::tree::State { widget::tree::State::new(Motion { page: self.page, ..Default::default() }) }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(self.content.as_widget())] }
    fn diff(&mut self, tree: &mut Tree) {
        // Iced's scrollable ID includes a freshly generated scrollbar ID.
        // Compare the logical popup page instead to preserve in-flight motion
        // across normal data and animation updates.
        let motion = tree.state.downcast_mut::<Motion>();
        if motion.page != self.page {
            *motion = Motion { page: self.page, ..Default::default() };
        }
        tree.children[0].diff(self.content.as_widget_mut());
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor,
        renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let motion = tree.state.downcast_mut::<Motion>();
        let native = &mut tree.children[0];
        let now = Instant::now();

        // Leave high-resolution pixel input and touchpad inertia alone.
        // Cancel pending wheel motion on direct manipulation or navigation.
        if matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_)
            | mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Pixels { .. } })
            | Event::Touch(_) | Event::Keyboard(_)) {
            *motion = Motion { page: self.page, ..Default::default() };
        }

        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            if let Some(target) = motion.target {
                let position = self.position(native, layout, renderer, None);
                let target = target.clamp(0.0, position.maximum);
                let remaining = target - position.offset;
                let dt = motion.last_frame.map_or(0.016, |last| now.saturating_duration_since(last).as_secs_f32()).min(0.06);
                let done = remaining.abs() < 0.5;
                let next = if done { target } else {
                    position.offset + remaining * (1.0 - (-dt / EASE_SECONDS).exp())
                };
                self.position(native, layout, renderer, Some(next));
                motion.target = (!done).then_some(target);
                motion.last_frame = Some(now);
                if !done { shell.request_redraw(); }
            }
        }

        if let Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x, y } }) = event
            && *x == 0.0 && *y != 0.0 && cursor.is_over(layout.bounds()) {
            let before = self.position(native, layout, renderer, None);
            // Let Iced route the original event first, including unmodified
            // wheel input for nested scrollables and other controls.
            self.content.as_widget_mut().update(native, event, layout, cursor, renderer, clipboard, shell, viewport);
            let after = self.position(native, layout, renderer, None);
            let delta = -*y * WHEEL_DISTANCE;
            if (after.offset - before.offset) * delta > 0.0 {
                let origin = motion.target.filter(|target| (*target - before.offset) * delta > 0.0)
                    .unwrap_or(before.offset);
                let target = (origin + delta).clamp(0.0, after.maximum);
                let target = self.snap_target(layout, origin, target, after.maximum);
                // The native wheel movement has not been drawn yet. Keep a
                // small immediate response without overshooting a nearby heading.
                let initial = before.offset + (after.offset - before.offset) * 0.2;
                let initial = initial.clamp(before.offset.min(target), before.offset.max(target));
                self.position(native, layout, renderer, Some(initial));
                motion.target = Some(target);
                motion.last_frame = Some(now);
                shell.request_redraw();
            } else {
                *motion = Motion { page: self.page, ..Default::default() };
            }
            return;
        }
        self.content.as_widget_mut().update(native, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style,
        layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor,
        viewport: &Rectangle, renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'a>(&'a mut self, tree: &'a mut Tree, layout: Layout<'a>, renderer: &Renderer,
        viewport: &Rectangle, translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }

    fn a11y_nodes(&self, layout: Layout<'_>, state: &Tree, cursor: mouse::Cursor) -> iced_accessibility::A11yTree {
        self.content.as_widget().a11y_nodes(layout, &state.children[0], cursor)
    }

    fn drag_destinations(&self, state: &Tree, layout: Layout<'_>, renderer: &Renderer,
        rectangles: &mut clipboard::DndDestinationRectangles,
    ) {
        self.content.as_widget().drag_destinations(&state.children[0], layout, renderer, rectangles);
    }
}
