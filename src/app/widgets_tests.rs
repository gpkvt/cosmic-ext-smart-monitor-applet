//! Regression checks: equivalent controls must share code and geometry.
use super::*;
use cosmic::iced::advanced::{layout::{Layout, Limits}, renderer::Headless, widget::Tree};
use cosmic::iced::{Font, Length, Pixels, Rectangle, Size};
use std::path::Path;

const WIDTH: f32 = 600.0;

/// Absolute bounds of every node in the real widget layout.
fn bounds(mut element: cosmic::Element<'_, Message>) -> Vec<Rectangle> {
    fn collect(layout: Layout<'_>, output: &mut Vec<Rectangle>) {
        output.push(layout.bounds());
        for child in layout.children() { collect(child, output); }
    }
    let renderer = futures::executor::block_on(
        <cosmic::Renderer as Headless>::new(Font::DEFAULT, Pixels(14.0), Some("tiny-skia"))
    ).expect("software renderer");
    let mut tree = Tree::new(element.as_widget());
    element.as_widget_mut().diff(&mut tree);
    let node = element.as_widget_mut().layout(&mut tree, &renderer,
        &Limits::new(Size::ZERO, Size::new(WIDTH, 4000.0)));
    let mut output = Vec::new();
    collect(Layout::new(&node), &mut output);
    output
}

/// Arrow buttons only, deduplicating wrappers with the same bounds.
fn arrows(element: cosmic::Element<'_, Message>) -> Vec<Rectangle> {
    let mut found: Vec<Rectangle> = Vec::new();
    for rect in bounds(element) {
        if rect.width == COMPACT_BUTTON_WIDTH && rect.height == COMPACT_BUTTON_WIDTH && !found.contains(&rect) {
            found.push(rect);
        }
    }
    found
}

fn previews(slots: &[PreviewSlot], heights: &[f32], hold: bool) -> cosmic::Element<'static, Message> {
    reorderable_previews("en", slots,
        |index, _| widget::Space::new().width(Length::Fill).height(heights[index]).into(),
        |_, _, _| if hold {
            ReorderAction::MoveOrToggleWidth { pressed: Message::Refresh, released: Message::Refresh }
        } else { ReorderAction::Move(Message::Refresh) })
}

const FULL: PreviewSlot = PreviewSlot { full_width: true, fill_when_alone: false };
const HALF: PreviewSlot = PreviewSlot { full_width: false, fill_when_alone: false };

#[test]
fn preview_arrows_are_centered_and_clear_of_the_scrollbar() {
    let spacing = cosmic::theme::spacing();
    let inset = f32::from(spacing.space_s);
    for height in [90.0, 160.0, 301.0] {
        for hold in [false, true] {
            let found = arrows(previews(&[FULL], &[height], hold));
            assert_eq!(found.len(), 2, "height {height}, hold {hold}");
            let center = f32::from(spacing.space_xs) + height / 2.0;
            assert!((found[0].y + found[0].height - center).abs() <= 1.0, "{found:?} not centered at {center}");
            assert_eq!(found[0].y + found[0].height, found[1].y);
            for arrow in &found { assert_eq!(arrow.x + arrow.width, WIDTH - inset); }
        }
    }
}

#[test]
fn full_and_paired_previews_share_the_same_right_edge() {
    let found = arrows(previews(&[FULL, HALF, HALF, HALF], &[100.0; 4], true));
    assert_eq!(found.len(), 8);
    let right = |index: usize| found[index].x + found[index].width;
    assert_eq!(right(0), right(4), "the second half aligns with a full-width preview");
    assert_eq!(right(2), right(6), "a lone half keeps its own half");
    assert!(right(2) < right(4));
}

#[test]
fn settings_arrows_are_centered_and_do_not_move_at_the_ends() {
    let row = |position| {
        let content = widget::Row::new().width(Length::Fill)
            .push(widget::Space::new().width(Length::Fill).height(60.0));
        arrows(reorderable_row(content, "en", position, |_| Message::Refresh).into())
    };
    let middle = row((true, true));
    assert_eq!(middle.len(), 2);
    for arrow in &middle { assert!((arrow.y + arrow.height / 2.0 - 30.0).abs() <= 1.0, "{arrow:?}"); }
    for end in [(false, true), (true, false), (false, false)] { assert_eq!(row(end), middle); }
}

#[test]
fn only_movable_directions_are_offered() {
    assert_eq!(reorder_position(0, 1), (false, false));
    assert_eq!(reorder_position(0, 3), (false, true));
    assert_eq!(reorder_position(1, 3), (true, true));
    assert_eq!(reorder_position(2, 3), (true, false));
}

fn sources(directory: &Path, output: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { sources(&path, output); }
        else if path.extension().is_some_and(|extension| extension == "rs") {
            output.push((path.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Glyphs of shared controls may only appear in the shared module. Extend the
/// shared widget instead of adding an exception for another button.
#[test]
fn shared_controls_are_not_reimplemented() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app"), &mut files);
    assert!(files.iter().any(|(name, _)| name == "daily_graphs.rs"));
    let mut violations = Vec::new();
    for (name, source) in &files {
        if matches!(name.as_str(), "widgets.rs" | "widgets_tests.rs") { continue; }
        for (number, line) in source.lines().enumerate() {
            // The panel shows transfer directions, not controls.
            if name == "panel.rs" && line.contains("bandwidth_row(") { continue; }
            if ["go-up", "go-down", "go-next", "pan-up", "pan-down", "pan-end"].iter().any(|glyph| line.contains(glyph)) {
                violations.push(format!("{name}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    assert!(violations.is_empty(), "use the shared controls in widgets.rs:\n{}", violations.join("\n"));
}
