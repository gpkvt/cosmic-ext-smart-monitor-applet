//! Smooth accelerated wheel and pixel scrolling on the native scrollable.
use super::Message;
use cosmic::{Element, Renderer, Theme};
use cosmic::iced::{
    Event, Length, Rectangle, Size, Vector, mouse, window,
    advanced::{Clipboard, Layout, Shell, Widget, clipboard, layout, overlay, renderer, widget::{self, Tree}},
};
use cosmic::iced::advanced::widget::operation::{Scrollable, scrollable::AbsoluteOffset};
use cosmic::iced::time::{Duration, Instant};

// Accelerate wheel input while keeping movement smooth across redraws.
const WHEEL_DISTANCE: f32 = 240.0;
const PIXEL_SCROLL_MULTIPLIER: f32 = 2.5;
const WHEEL_EASE_SECONDS: f32 = 0.055;
const PIXEL_EASE_SECONDS: f32 = 0.025;
const GESTURE_IDLE: Duration = Duration::from_millis(120);

/// Collect native column children for a native Iced column.
#[derive(Default)]
pub(super) struct SectionColumn<'a> {
    children: Vec<Element<'a, Message>>,
}

impl<'a> SectionColumn<'a> {
    pub(super) fn push(mut self, child: impl Into<Element<'a, Message>>) -> Self {
        self.children.push(child.into());
        self
    }

    pub(super) fn finish(self) -> cosmic::widget::Column<'a, Message, Theme, Renderer> {
        // Preserve native Column::push sizing; from_vec skips child size hints.
        cosmic::widget::Column::with_children(self.children)
    }
}

pub(super) fn smooth_wheel<'a>(content: impl Into<Element<'a, Message>>, page: String) -> Element<'a, Message> {
    Element::new(SmoothWheel { content: content.into(), page })
}

struct SmoothWheel<'a> {
    content: Element<'a, Message>,
    page: String,
}

#[derive(Default)]
struct Motion {
    page: String,
    target: Option<f32>,
    last_frame: Option<Instant>,
    wheel_snap: Option<(Instant, f32)>,
    scroll_to_end: bool,
    // Keep unsnapped input separate so continuous gestures can escape a
    // magnetic section boundary without accumulating against the snap point.
    pixel_gesture: Option<(Instant, f32, f32)>,
}

// Query or change only the outer native scrollable. No descendant traversal
// and no application messages are needed for animation frames.
#[derive(Default)]
struct ScrollPosition {
    offset: f32,
    maximum: f32,
    move_to: Option<f32>,
    section_offsets: Vec<f32>,
    found: bool,
}

impl widget::Operation for ScrollPosition {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        if !self.found { operate(self); }
    }

    fn scrollable(&mut self, _id: Option<&widget::Id>, bounds: Rectangle,
        content_bounds: Rectangle, translation: Vector, state: &mut dyn Scrollable,
    ) {
        if self.found { return; }
        self.found = true;
        self.maximum = (content_bounds.height - bounds.height).max(0.0);
        self.offset = translation.y.clamp(0.0, self.maximum);
        if let Some(target) = self.move_to {
            state.scroll_to(AbsoluteOffset { x: None, y: Some(target.clamp(0.0, self.maximum)) });
        }
    }
}


// Snap overview gestures to the closest first-level section boundary in
// the requested direction. Comparing distance rather than requiring a
// boundary beyond the raw wheel delta prevents ordinary wheel steps from
// skipping short sections.
fn snap_target(origin: f32, raw_target: f32, sections: &[f32], maximum: f32) -> f32 {
    if raw_target > origin + 1.0 {
        sections.iter().copied()
            .filter(|offset| *offset > origin + 1.0)
            .chain(std::iter::once(maximum))
            .min_by(|left, right| {
                (left - raw_target).abs().total_cmp(&(right - raw_target).abs())
            })
            .unwrap_or(maximum)
    } else if raw_target < origin - 1.0 {
        sections.iter().rev().copied()
            .filter(|offset| *offset < origin - 1.0)
            .chain(std::iter::once(0.0))
            .min_by(|left, right| {
                (left - raw_target).abs().total_cmp(&(right - raw_target).abs())
            })
            .unwrap_or(0.0)
    } else {
        origin
    }.clamp(0.0, maximum)
}

impl SmoothWheel<'_> {
    fn position(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, move_to: Option<f32>) -> ScrollPosition {
        let mut position = ScrollPosition { move_to, ..Default::default() };
        self.content.as_widget_mut().operate(tree, layout, renderer, &mut position);

        // The overview's scrollable contains a list-styled container whose
        // child column holds the first-level sections. Read their laid-out
        // positions so snapping follows the actual section sizes and order.
        let viewport_y = layout.bounds().y;
        if let Some(container) = layout.children().next() {
            if let Some(column) = container.children().next() {
                position.section_offsets = column.children()
                    .map(|section| (section.position().y - viewport_y + position.offset).max(0.0))
                    .collect();
            }
        }
        position.section_offsets.sort_by(|left, right| left.total_cmp(right));
        position.section_offsets.dedup_by(|left, right| (*left - *right).abs() < 1.0);
        position
    }


}

// Preserve native layout, input routing, scrollbars, overlays and accessibility.
impl Widget<Message, Theme, Renderer> for SmoothWheel<'_> {
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.content.as_widget().size_hint() }
    fn tag(&self) -> widget::tree::Tag { widget::tree::Tag::of::<Motion>() }
    fn state(&self) -> widget::tree::State { widget::tree::State::new(Motion { page: self.page.clone(), scroll_to_end: self.page == "overview:new-graph", ..Default::default() }) }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(self.content.as_widget())] }
    fn diff(&mut self, tree: &mut Tree) {
        // Iced's scrollable ID includes a freshly generated scrollbar ID.
        // Compare the logical popup page instead to preserve in-flight motion
        // across normal data and animation updates.
        let motion = tree.state.downcast_mut::<Motion>();
        if motion.page != self.page {
            *motion = Motion { page: self.page.clone(), scroll_to_end: self.page == "overview:new-graph", ..Default::default() };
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
        let native = &mut tree.children[0];
        let now = Instant::now();
        if tree.state.downcast_mut::<Motion>().scroll_to_end {
            let position = self.position(native, layout, renderer, None);
            let motion = tree.state.downcast_mut::<Motion>();
            if position.maximum > 0.0 {
                motion.target = Some(position.maximum);
                motion.scroll_to_end = false;
                motion.last_frame = Some(now);
            }
            shell.request_redraw();
        }
        let motion = tree.state.downcast_mut::<Motion>();

        // Direct manipulation must immediately stop any pending easing.
        if matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(_) | Event::Keyboard(_)) {
            // Preserve a pending auto-scroll across the click that returns from
            // the graph editor to the overview.
            let scroll_to_end = motion.scroll_to_end;
            *motion = Motion { page: self.page.clone(), scroll_to_end, ..Default::default() };
        }

        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && (motion.target.is_some() || motion.pixel_gesture.is_some()) {
            let position = self.position(native, layout, renderer, None);
            if let Some((last_input, origin, raw_target)) = motion.pixel_gesture {
                if now.saturating_duration_since(last_input) >= GESTURE_IDLE {
                    let target = if self.page.starts_with("overview") {
                        snap_target(origin, raw_target, &position.section_offsets, position.maximum)
                    } else {
                        raw_target.clamp(0.0, position.maximum)
                    };
                    motion.target = Some(target);
                    motion.pixel_gesture = None;
                }
            }
            if let Some(target) = motion.target {
                let target = target.clamp(0.0, position.maximum);
                let remaining = target - position.offset;
                let dt = motion.last_frame.map_or(0.016, |last| now.saturating_duration_since(last).as_secs_f32()).min(0.06);
                let done = remaining.abs() < 0.5;
                let ease = if motion.pixel_gesture.is_some() { PIXEL_EASE_SECONDS } else { WHEEL_EASE_SECONDS };
                let next = if done { target } else {
                    position.offset + remaining * (1.0 - (-dt / ease).exp())
                };
                self.position(native, layout, renderer, Some(next));
                motion.target = (!done).then_some(target);
                motion.last_frame = Some(now);
            }
            self.content.as_widget_mut().update(native, event, layout, cursor, renderer, clipboard, shell, viewport);
            if motion.target.is_some() {
                shell.request_redraw();
            } else if let Some((last_input, _, _)) = motion.pixel_gesture {
                shell.request_redraw_at(last_input + GESTURE_IDLE);
            }
            return;
        }

        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            let (x, y, pixels) = match *delta {
                mouse::ScrollDelta::Lines { x, y } => (x, y, false),
                mouse::ScrollDelta::Pixels { x, y } => (x, y, true),
            };
            if y != 0.0 && y.abs() >= x.abs() && cursor.is_over(layout.bounds()) {
                let before = self.position(native, layout, renderer, None);
                // Preserve Iced's event routing, including nested controls.
                self.content.as_widget_mut().update(native, event, layout, cursor, renderer, clipboard, shell, viewport);
                let after = self.position(native, layout, renderer, None);
                let delta = -y * if pixels { PIXEL_SCROLL_MULTIPLIER } else { WHEEL_DISTANCE };
                if (after.offset - before.offset) * delta > 0.0 {
                    let origin = motion.target.filter(|target| (*target - before.offset) * delta > 0.0)
                        .unwrap_or(before.offset);
                    let target = if pixels {
                        motion.wheel_snap = None;
                        let (gesture_origin, raw_origin) = motion.pixel_gesture
                            .filter(|(last, start, raw)| now.saturating_duration_since(*last) < GESTURE_IDLE
                                && (*raw - *start) * delta >= 0.0)
                            .map_or((before.offset, before.offset), |(_, start, raw)| (start, raw));
                        let raw_target = (raw_origin + delta).clamp(0.0, after.maximum);
                        motion.pixel_gesture = Some((now, gesture_origin, raw_target));
                        raw_target
                    } else {
                        motion.pixel_gesture = None;
                        let raw_target = (origin + delta).clamp(0.0, after.maximum);
                        if self.page.starts_with("overview") {
                            snap_target(origin, raw_target, &after.section_offsets, after.maximum)
                        } else {
                            raw_target
                        }
                    };
                    // A small immediate response avoids lag; ease the rest.
                    let initial = before.offset + (after.offset - before.offset) * if pixels { 0.65 } else { 0.2 };
                    self.position(native, layout, renderer, Some(initial.clamp(before.offset.min(target), before.offset.max(target))));
                    motion.target = Some(target);
                    motion.last_frame = Some(now);
                    shell.request_redraw();
                } else if motion.target.is_none() {
                    motion.pixel_gesture = None;
                }
                return;
            }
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
