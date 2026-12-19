//! Smooth wheel and pixel scrolling with section snapping on the native scrollable.
use super::Message;
use cosmic::{Element, Renderer, Theme};
use cosmic::iced::{
    Event, Length, Rectangle, Size, Vector, mouse, window,
    advanced::{Clipboard, Layout, Shell, Widget, clipboard, layout, overlay, renderer, widget::{self, Tree}},
};
use cosmic::iced::advanced::widget::operation::{Scrollable, scrollable::AbsoluteOffset};
use cosmic::iced::time::{Duration, Instant};

// Iced translates one line into 60 logical pixels. Scroll four times
// that distance, easing the movement over successive redraws.
const WHEEL_DISTANCE: f32 = 240.0;
const PIXEL_SCROLL_MULTIPLIER: f32 = 2.5;
const SNAP_DISTANCE: f32 = 80.0;
const WHEEL_EASE_SECONDS: f32 = 0.055;
const PIXEL_EASE_SECONDS: f32 = 0.025;
const GESTURE_IDLE: Duration = Duration::from_millis(120);
const WHEEL_SNAP_HOLD: Duration = Duration::from_millis(60);

// Paths are relative to the native scrollable's content layout. Only real
// section boundaries are registered, never arbitrary rows of controls.
pub(super) enum SnapPoint {
    At(Vec<usize>),
    Children(Vec<usize>),
}

/// Collect native column children and record section starts as they are built.
#[derive(Default)]
pub(super) struct SectionColumn<'a> {
    children: Vec<Element<'a, Message>>,
    sections: Vec<usize>,
}

impl<'a> SectionColumn<'a> {
    pub(super) fn push(mut self, child: impl Into<Element<'a, Message>>) -> Self {
        self.children.push(child.into());
        self
    }

    pub(super) fn section(mut self, child: impl Into<Element<'a, Message>>) -> Self {
        self.sections.push(self.children.len());
        self.push(child)
    }

    pub(super) fn finish(self) -> (cosmic::widget::Column<'a, Message, Theme, Renderer>, Vec<usize>) {
        // Preserve native Column::push sizing; from_vec skips child size hints.
        (cosmic::widget::Column::with_children(self.children), self.sections)
    }
}

pub(super) fn smooth_wheel<'a>(content: impl Into<Element<'a, Message>>, sections: Vec<SnapPoint>, page: String) -> Element<'a, Message> {
    Element::new(SmoothWheel { content: content.into(), sections, page })
}

struct SmoothWheel<'a> {
    content: Element<'a, Message>,
    sections: Vec<SnapPoint>,
    page: String,
}

#[derive(Default)]
struct Motion {
    page: String,
    target: Option<f32>,
    last_frame: Option<Instant>,
    wheel_snap: Option<(Instant, f32)>,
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

impl SmoothWheel<'_> {
    fn position(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, move_to: Option<f32>) -> ScrollPosition {
        let mut position = ScrollPosition { move_to, ..Default::default() };
        self.content.as_widget_mut().operate(tree, layout, renderer, &mut position);
        position
    }

    fn snap_target(&self, layout: Layout<'_>, origin: f32, target: f32, maximum: f32, crossed: bool) -> f32 {
        if self.sections.is_empty() || (target - origin).abs() < 1.0 {
            return target;
        }
        let Some(content) = layout.children().next() else { return target; };
        let direction = (target - origin).signum();
        let reference = if crossed { origin } else { target };
        let mut nearest: Option<f32> = None;
        let mut consider = |section: Layout<'_>| {
            let anchor = section.bounds().y - content.bounds().y;
            if anchor >= 0.0 && anchor <= maximum
                && (anchor - origin) * direction > 2.0
                && (if crossed {
                    (anchor - target) * direction <= SNAP_DISTANCE
                } else {
                    (anchor - target).abs() <= SNAP_DISTANCE
                })
                && nearest.is_none_or(|old| (anchor - reference).abs() < (old - reference).abs())
            {
                nearest = Some(anchor);
            }
        };
        for point in &self.sections {
            let path = match point {
                SnapPoint::At(path) | SnapPoint::Children(path) => path,
            };
            let Some(section) = path.iter().try_fold(content, |node, &index| node.children().nth(index)) else {
                continue;
            };
            match point {
                SnapPoint::At(_) => consider(section),
                SnapPoint::Children(_) => section.children().for_each(&mut consider),
            }
        }
        nearest.unwrap_or(target)
    }
}

// Preserve native layout, input routing, scrollbars, overlays and accessibility.
impl Widget<Message, Theme, Renderer> for SmoothWheel<'_> {
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }
    fn size_hint(&self) -> Size<Length> { self.content.as_widget().size_hint() }
    fn tag(&self) -> widget::tree::Tag { widget::tree::Tag::of::<Motion>() }
    fn state(&self) -> widget::tree::State { widget::tree::State::new(Motion { page: self.page.clone(), ..Default::default() }) }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(self.content.as_widget())] }
    fn diff(&mut self, tree: &mut Tree) {
        // Iced's scrollable ID includes a freshly generated scrollbar ID.
        // Compare the logical popup page instead to preserve in-flight motion
        // across normal data and animation updates.
        let motion = tree.state.downcast_mut::<Motion>();
        if motion.page != self.page {
            *motion = Motion { page: self.page.clone(), ..Default::default() };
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

        // Direct manipulation must immediately stop any pending easing.
        if matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(_) | Event::Keyboard(_)) {
            *motion = Motion { page: self.page.clone(), ..Default::default() };
        }

        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && (motion.target.is_some() || motion.pixel_gesture.is_some()) {
            let position = self.position(native, layout, renderer, None);
            if let Some((last_input, origin, raw_target)) = motion.pixel_gesture {
                if now.saturating_duration_since(last_input) >= GESTURE_IDLE {
                    let target = raw_target.clamp(0.0, position.maximum);
                    motion.target = Some(self.snap_target(layout, origin, target, position.maximum, false));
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
                        self.snap_target(layout, origin, raw_target, after.maximum, true)
                    } else {
                        motion.pixel_gesture = None;
                        let held = motion.wheel_snap.is_some_and(|(started, direction)| {
                            now.saturating_duration_since(started) < WHEEL_SNAP_HOLD
                                && direction * delta > 0.0
                        });
                        if held {
                            origin
                        } else {
                            let raw_target = (origin + delta).clamp(0.0, after.maximum);
                            let snapped = self.snap_target(layout, origin, raw_target, after.maximum, true);
                            motion.wheel_snap = ((snapped - raw_target).abs() > 0.5)
                                .then_some((now, delta.signum()));
                            snapped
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
