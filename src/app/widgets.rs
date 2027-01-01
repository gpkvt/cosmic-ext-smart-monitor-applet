use super::{Message, SliderTarget, quick_slider_position, quick_slider_value};
use super::environment::format_temperature;
use crate::fritz::TemperatureAlertThresholds;
use cosmic::widget;

pub(super) const LOCAL_REFRESH_ANCHORS: &[f32] = &[10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
pub(super) const CLOUD_REFRESH_ANCHORS: &[f32] = &[5.0, 10.0, 30.0, 60.0, 120.0, 360.0, 720.0, 1440.0];
pub(super) const RETENTION_ANCHORS: &[f32] = &[10080.0, 20160.0, crate::energy_ledger::MAX_RETENTION_MINUTES as f32];
static ANCHOR_POSITIONS: [f32; 8] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];

pub(super) fn keyboard_slider<'a>(
    slider: impl Into<cosmic::Element<'a, Message>>,
    target: SliderTarget,
) -> cosmic::Element<'a, Message> {
    cosmic::iced::widget::MouseArea::new(slider)
        .on_enter(Message::SliderHovered(target.clone()))
        .on_exit(Message::SliderExited(target))
        .into()
}

pub(super) fn anchored_settings_slider<'a>(
    value: f32,
    anchors: &'static [f32],
    target: SliderTarget,
    on_change: impl Fn(f32) -> Message + 'a,
    on_release: Option<Message>,
) -> cosmic::Element<'a, Message> {
    let mut slider = widget::slider(
        0.0..=(anchors.len() - 1) as f32,
        quick_slider_position(value, anchors),
        move |position| on_change(quick_slider_value(position, anchors)),
    ).step(0.01_f32).breakpoints(&ANCHOR_POSITIONS[..anchors.len()]);
    if let Some(message) = on_release {
        slider = slider.on_release(message);
    }
    keyboard_slider(slider, target)
}

pub(super) fn quick_slider_anchor_labels<const N: usize>(labels: [&'static str; N]) -> cosmic::Element<'static, Message> {
    let mut row = widget::Row::new().width(cosmic::iced::Length::Fill).spacing(0);
    for (index, label) in labels.into_iter().enumerate() {
        let edge = index == 0 || index + 1 == N;
        let alignment = if index == 0 { cosmic::iced::Alignment::Start }
            else if index + 1 == N { cosmic::iced::Alignment::End }
            else { cosmic::iced::Alignment::Center };
        row = row.push(widget::container(widget::text::caption(label))
            .width(cosmic::iced::Length::FillPortion(if edge { 1 } else { 2 }))
            .align_x(alignment));
    }
    row.into()
}

/// Standard content inset for popup dashboard items.
/// Keep item padding centralized so sibling sections cannot drift apart.
pub(super) fn popup_section_content<'a>(
    content: impl Into<cosmic::Element<'a, Message>>,
) -> cosmic::Element<'a, Message> {
    let spacing = cosmic::theme::spacing();
    widget::container(content)
        .width(cosmic::iced::Length::Fill)
        .padding([spacing.space_xs, spacing.space_s])
        .into()
}

/// A compact, full-width disclosure row shared by popup sections.
pub(super) fn popup_section_heading<'a>(
    heading: widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer>,
    collapsed: bool,
    message: Message,
) -> cosmic::Element<'a, Message> {
    popup_section_heading_with_padding(heading, collapsed, message, false)
}

/// Graph-enabled power headers need less horizontal padding beside the controls.
fn compact_popup_section_heading<'a>(
    heading: widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer>,
    collapsed: bool,
    message: Message,
) -> cosmic::Element<'a, Message> {
    popup_section_heading_with_padding(heading, collapsed, message, true)
}

/// Common layout for every graph-enabled section header.
pub(super) fn graph_section_heading<'a>(
    graph: cosmic::Element<'a, Message>,
    heading: widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer>,
    collapsed: bool,
    message: Message,
) -> cosmic::Element<'a, Message> {
    graph_section_heading_with_action(graph, heading, collapsed, message, None)
}

/// Optional independent action, before the shared disclosure button.
pub(super) fn graph_section_heading_with_action<'a>(
    graph: cosmic::Element<'a, Message>,
    heading: widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer>,
    collapsed: bool,
    message: Message,
    action: Option<cosmic::Element<'a, Message>>,
) -> cosmic::Element<'a, Message> {
    let spacing = cosmic::theme::spacing();
    let mut row = widget::Row::new().spacing(0)
        .align_y(cosmic::iced::Alignment::Center)
        .width(cosmic::iced::Length::Fill)
        .push(widget::container(graph).padding([0, 0, 0, spacing.space_xxxs]));
    if let Some(action) = action {
        row = row.push(action);
    }
    row.push(compact_popup_section_heading(heading, collapsed, message)).into()
}

fn popup_section_heading_with_padding<'a>(
    heading: widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer>,
    collapsed: bool,
    message: Message,
    compact: bool,
) -> cosmic::Element<'a, Message> {
    let spacing = cosmic::theme::spacing();
    let horizontal = if compact { spacing.space_xxs } else { spacing.space_s };
    widget::button::custom(
        heading
            .spacing(spacing.space_xs)
            .align_y(cosmic::iced::Alignment::Center)
            .width(cosmic::iced::Length::Fill)
            .push(widget::icon::from_name(disclosure_glyph(!collapsed)).size(16)),
    )
    .on_press(message)
    .width(cosmic::iced::Length::Fill)
    .height(cosmic::iced::Length::Shrink)
    .padding([spacing.space_xxs, spacing.space_s, spacing.space_xxs, horizontal])
    .class(cosmic::theme::Button::Text)
    .into()
}

// The index selects the bundled handle; the second value is the upstream JPEG number.
fn weather_photo(icon_code: &str) -> Option<(usize, u8)> {
    Some(match icon_code {
        "01d" => (0, 18),
        "01n" => (1, 1),
        "02d" => (2, 16),
        "02n" | "03n" => (3, 8),
        "03d" => (4, 17),
        "04d" | "04n" => (5, 5),
        "09d" | "09n" | "10d" | "10n" => (6, 4),
        "11d" | "11n" => (7, 3),
        "13d" | "13n" => (8, 7),
        "50d" | "50n" => (9, 2),
        _ => return None,
    })
}

pub(super) fn weather_image_info(
    icon_code: &str,
    language: &str,
) -> Option<cosmic::Element<'static, Message>> {
    let (_, original) = weather_photo(icon_code)?;
    let tr = |key| crate::i18n::tr(language, key);
    let spacing = cosmic::theme::spacing();
    Some(widget::tooltip(
        widget::button::icon(widget::icon::from_name("dialog-information-symbolic").size(16))
            .name(tr("Open image source"))
            .on_press(Message::OpenWeatherImageSource(original))
            .padding(spacing.space_xxxs),
        widget::Column::new()
            .spacing(spacing.space_xxxs)
            .push(widget::text::body(tr("Weather image")))
            .push(widget::text::caption(format!("Unsplash / FluentWeather · {original}.jpg")))
            .push(widget::text::caption(tr("Unsplash License")))
            .push(widget::text::caption(tr("Illustrative photo, not a live image.")))
            .push(widget::text::caption(tr("Photographer not listed.")))
            .push(widget::text::body(tr("Click to open image source"))),
        widget::tooltip::Position::Bottom,
    ).into())
}

/// Display a locally bundled, translucent weather photograph behind the controls.
/// Reuse image handles across views and select from the last weather snapshot.
pub(super) fn weather_background<'a>(
    icon_code: &str,
    content: cosmic::Element<'a, Message>,
) -> cosmic::Element<'a, Message> {
    use cosmic::iced::{ContentFit, Length};
    use std::sync::LazyLock;
    static PHOTOS: LazyLock<[widget::image::Handle; 10]> = LazyLock::new(|| {
        [
            &include_bytes!("../../assets/weather/clear-day.jpg")[..],
            &include_bytes!("../../assets/weather/clear-night.jpg")[..],
            &include_bytes!("../../assets/weather/partly-cloudy-day.jpg")[..],
            &include_bytes!("../../assets/weather/cloudy-night.jpg")[..],
            &include_bytes!("../../assets/weather/scattered-clouds.jpg")[..],
            &include_bytes!("../../assets/weather/overcast.jpg")[..],
            &include_bytes!("../../assets/weather/rain.jpg")[..],
            &include_bytes!("../../assets/weather/thunderstorm.jpg")[..],
            &include_bytes!("../../assets/weather/snow.jpg")[..],
            &include_bytes!("../../assets/weather/fog.jpg")[..],
        ].map(widget::image::Handle::from_bytes)
    });
    let Some((index, _)) = weather_photo(icon_code) else { return content; };
    let background = widget::image(PHOTOS[index].clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(ContentFit::Fill)
        .opacity(0.20_f32);

    // Matching soft inset shadows along both edges, behind the foreground text.
    let shadow = |alignment, angle: f32| {
        widget::container(
            widget::container(widget::Space::new())
                .width(Length::Fill)
                .height(16)
                .style(move |_| {
                    use cosmic::iced::{Color, gradient};
                    widget::container::Style::default().background(
                        gradient::Linear::new(angle)
                            .add_stop(0.0, Color::TRANSPARENT)
                            .add_stop(1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.18)),
                    )
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(alignment)
    };

    cosmic::iced::widget::Stack::new()
        .push(content)
        .push_under(shadow(cosmic::iced::Alignment::Start, 0.0))
        .push_under(shadow(cosmic::iced::Alignment::End, std::f32::consts::PI))
        .push_under(background)
        // Iced clips upper layers, not its first layer. Keep the photo in
        // a clipped layer so the image cannot paint into the next section.
        .push_under(widget::Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Shrink)
        .clip(true)
        .into()
}

/// Keep the entire four-column weather table visible without an inner scrollbar.

pub(super) fn weather_detail_metric_label(label: String, value: String) -> cosmic::Element<'static, Message> {
    widget::Column::new()
        .spacing(cosmic::theme::spacing().space_xxxs)
        .width(cosmic::iced::Length::Fill)
        .push(widget::text::caption(label))
        .push(widget::text::body(value))
        .into()
}

pub(super) fn weather_detail_metric(
    language: &str,
    label: &'static str,
    value: String,
) -> cosmic::Element<'static, Message> {
    weather_detail_metric_label(crate::i18n::tr(language, label).to_string(), value)
}


/// Compact, equal-width measurement columns for expanded device details.
pub(super) fn device_detail_grid(
    metrics: Vec<(String, String)>,
) -> cosmic::Element<'static, Message> {
    const COLUMNS: usize = 3;
    let spacing = cosmic::theme::spacing();
    let count = metrics.len();
    let mut grid = widget::Column::new()
        .spacing(spacing.space_xs)
        .width(cosmic::iced::Length::Fill);
    let new_row = || widget::Row::new()
        .spacing(spacing.space_s)
        .width(cosmic::iced::Length::Fill);
    let mut row = new_row();
    for (index, (label, value)) in metrics.into_iter().enumerate() {
        row = row.push(weather_detail_metric_label(label, value));
        if (index + 1) % COLUMNS == 0 {
            grid = grid.push(row);
            row = new_row();
        }
    }
    let remaining = count % COLUMNS;
    if remaining != 0 {
        for _ in remaining..COLUMNS {
            row = row.push(widget::Space::new().width(cosmic::iced::Length::Fill));
        }
        grid = grid.push(row);
    }
    grid.into()
}

pub(super) fn surface_card<'a>(
    content: cosmic::Element<'a, Message>,
    padding: u16,
) -> cosmic::Element<'a, Message> {
    widget::container(content)
        .width(cosmic::iced::Length::Fill)
        .padding(padding)
        .class(cosmic::theme::Container::Card)
        .into()
}


/// Same controls for FRITZ!Box devices and Hue environmental sensors:
/// alerts are per physical device and thresholds are stored in Celsius.
pub(super) fn temperature_alert_controls(
    id: String,
    thresholds: Option<TemperatureAlertThresholds>,
    language: &str,
    unit: &str,
) -> cosmic::Element<'static, Message> {
    let toggle_id = id.clone();
    let mut controls = widget::Column::new()
        .spacing(cosmic::theme::spacing().space_xs)
        .width(cosmic::iced::Length::Fill)
        .push(widget::settings::item(
            crate::i18n::tr(language, "Temperature alerts"),
            widget::toggler(thresholds.is_some()).on_toggle(move |enabled| {
                Message::ToggleTemperatureAlert(toggle_id.clone(), enabled)
            }).width(cosmic::iced::Length::Shrink),
        ));
    if let Some(thresholds) = thresholds {
        let high_id = id.clone();
        let low_id = id.clone();
        controls = controls
            .push(widget::text::caption(format!(
                "{}: {}",
                crate::i18n::tr(language, "Upper limit"),
                format_temperature(f64::from(thresholds.high_c), unit)
            )))
            .push(
                keyboard_slider(
                    widget::slider(0.0..=40.0, f32::from(thresholds.high_c), move |value| {
                        Message::TemperatureAlertHighChanged(high_id.clone(), value.round() as i16)
                    }).step(1.0_f32).breakpoints(&[0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0]),
                    SliderTarget::TemperatureHigh(id.clone()),
                ),
            )
            .push(widget::text::caption(format!(
                "{}: {}",
                crate::i18n::tr(language, "Lower limit"),
                format_temperature(f64::from(thresholds.low_c), unit)
            )))
            .push(
                keyboard_slider(
                    widget::slider(-10.0..=30.0, f32::from(thresholds.low_c), move |value| {
                        Message::TemperatureAlertLowChanged(low_id.clone(), value.round() as i16)
                    }).step(1.0_f32).breakpoints(&[-10.0, -5.0, 0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0]),
                    SliderTarget::TemperatureLow(id),
                ),
            )
            .push(widget::text::caption(
                crate::i18n::tr(language, "Notify above the upper limit or below the lower limit"),
            ));
    }
    controls.into()
}

pub(super) const COMPACT_BUTTON_WIDTH: f32 = 24.0;
const COMPACT_BUTTON_PADDING: u16 = 4;

/// Base for every small icon button; callers add only their press behavior.
fn compact_button(glyph: &'static str, label: &'static str) -> widget::button::Button<'static, Message> {
    widget::button::custom(widget::icon::from_name(glyph).size(16))
        .width(COMPACT_BUTTON_WIDTH)
        .height(COMPACT_BUTTON_WIDTH)
        .padding(COMPACT_BUTTON_PADDING)
        .class(cosmic::theme::Button::Icon)
        .name(label)
}

fn labelled(button: widget::button::Button<'static, Message>, label: &'static str) -> cosmic::Element<'static, Message> {
    widget::tooltip(button, widget::text::caption(label), widget::tooltip::Position::Top).into()
}

pub(super) fn compact_icon_button(glyph: &'static str, label: &'static str, message: Message) -> cosmic::Element<'static, Message> {
    labelled(compact_button(glyph, label).on_press(message), label)
}

/// What a reorder arrow does; its appearance is not configurable.
pub(super) enum ReorderAction {
    Move(Message),
    /// Short press moves, long press toggles the graph width, including at the ends.
    MoveOrToggleWidth { pressed: Message, released: Message },
}

/// Private on purpose: use `reorderable_previews` or `reorderable_row`, which
/// also own the placement of the arrows.
fn reorder_button(language: &str, up: bool, can_move: bool, action: ReorderAction) -> cosmic::Element<'static, Message> {
    let label = crate::i18n::tr(language, match (&action, can_move, up) {
        (ReorderAction::Move(_), _, true) => "Move up",
        (ReorderAction::Move(_), _, false) => "Move down",
        (ReorderAction::MoveOrToggleWidth { .. }, false, _) => "Hold: toggle graph width",
        (ReorderAction::MoveOrToggleWidth { .. }, true, true) => "Move up · Hold: toggle graph width",
        (ReorderAction::MoveOrToggleWidth { .. }, true, false) => "Move down · Hold: toggle graph width",
    });
    let button = compact_button(if up { "go-up-symbolic" } else { "go-down-symbolic" }, label);
    labelled(match action {
        ReorderAction::Move(message) => button.on_press_maybe(can_move.then_some(message)),
        ReorderAction::MoveOrToggleWidth { pressed, released } => button.on_press_down(pressed).on_press(released),
    }, label)
}

/// Whether the entry at `index` can move up and down in a list of `len` entries.
pub(super) fn reorder_position(index: usize, len: usize) -> (bool, bool) {
    (index > 0, index.saturating_add(1) < len)
}

/// Append the reorder arrows to a settings row and center the whole row.
pub(super) fn reorderable_row<'a>(
    row: widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer>,
    language: &str,
    position: (bool, bool),
    message: impl Fn(bool) -> Message,
) -> widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer> {
    row.spacing(cosmic::theme::spacing().space_xs)
        .align_y(cosmic::iced::Alignment::Center)
        .push(reorder_button(language, true, position.0, ReorderAction::Move(message(true))))
        .push(reorder_button(language, false, position.1, ReorderAction::Move(message(false))))
}

/// Requested width of one graph preview.
#[derive(Clone, Copy)]
pub(super) struct PreviewSlot {
    pub(super) full_width: bool,
    /// Let a half-width preview without a partner use the whole row.
    pub(super) fill_when_alone: bool,
}

/// The only layout for reorderable graph previews. Packs them in saved order,
/// centers the arrows beside each card and keeps them clear of the scrollbar.
/// `build` and `action` receive the index and whether the card spans the row.
pub(super) fn reorderable_previews<'a>(
    language: &str,
    slots: &[PreviewSlot],
    mut build: impl FnMut(usize, bool) -> cosmic::Element<'a, Message>,
    action: impl Fn(usize, bool, bool) -> ReorderAction,
) -> cosmic::Element<'a, Message> {
    use cosmic::iced::{Alignment, Length};
    let spacing = cosmic::theme::spacing();
    let mut card = |index: usize, wide: bool| {
        let position = reorder_position(index, slots.len());
        widget::Row::new().width(Length::Fill).align_y(Alignment::Center)
            .push(widget::container(build(index, wide)).width(Length::Fill))
            .push(widget::Column::new()
                .push(reorder_button(language, true, position.0, action(index, true, wide)))
                .push(reorder_button(language, false, position.1, action(index, false, wide))))
    };
    let mut rows = widget::Column::new().spacing(spacing.space_xs).width(Length::Fill);
    let mut index = 0;
    while let Some(slot) = slots.get(index) {
        if slot.full_width {
            rows = rows.push(card(index, true));
            index += 1;
            continue;
        }
        let paired = slots.get(index + 1).is_some_and(|next| !next.full_width);
        if !paired && slot.fill_when_alone {
            rows = rows.push(card(index, true));
            index += 1;
            continue;
        }
        let mut pair = widget::Row::new().spacing(spacing.space_xs).width(Length::Fill).push(card(index, false));
        pair = if paired { pair.push(card(index + 1, false)) }
            else { pair.push(widget::Space::new().width(Length::Fill)) };
        rows = rows.push(pair);
        index += if paired { 2 } else { 1 };
    }
    popup_section_content(rows)
}

fn device_settings_expand_button(id: &str, expanded: bool, language: &str) -> cosmic::Element<'static, Message> {
    icon_action_button(
        disclosure_glyph(expanded),
        crate::i18n::tr(language, "Settings"),
        Message::ToggleDeviceSettings(crate::fritz::canonical_device_key(id)),
    )
}

/// Shared settings row with a reserved removal slot for read-only devices.
pub(super) fn device_settings_header(
    id: &str,
    expanded: bool,
    language: &str,
    selection: cosmic::Element<'static, Message>,
    removable: bool,
    position: (bool, bool),
) -> widget::Row<'static, Message, cosmic::Theme, cosmic::Renderer> {
    let tr = |key| crate::i18n::tr(language, key);
    let row = widget::Row::new()
        .width(cosmic::iced::Length::Fill)
        .push(device_settings_expand_button(id, expanded, language))
        .push(selection)
        .push(widget::Space::new().width(cosmic::iced::Length::Fill));
    let row = reorderable_row(row, language, position, |up| Message::MoveDevice(id.to_owned(), up));
    if removable {
        row.push(icon_action_button("window-close-symbolic", tr("Remove device from saved list"), Message::RemoveDevice(id.to_owned())))
    } else {
        row.push(widget::Space::new().width(cosmic::iced::Length::Fixed(36.0)))
    }
}

pub(super) fn hue_settings_card(
    id: String,
    name: String,
    visible: bool,
    expanded: bool,
    details: String,
    language: &str,
    light_control: Option<cosmic::Element<'static, Message>>,
    additional_controls: Option<cosmic::Element<'static, Message>>,
    position: (bool, bool),
) -> cosmic::Element<'static, Message> {
    let selection_id = id.clone();
    let header = device_settings_header(
        &id, expanded, language,
        widget::checkbox(visible).label(name).on_toggle(move |checked| {
            Message::ToggleHueDeviceVisible(selection_id.clone(), checked)
        }).into(),
        false,
        position,
    );
    let mut content = widget::Column::new()
        .spacing(cosmic::theme::spacing().space_xs)
        .push(header);
    if !expanded {
        return surface_card(content.into(), 8);
    }
    content = content.push(widget::text::caption(details));
    if let Some(control) = light_control {
        content = content.push(
            widget::settings::item(crate::i18n::tr(language, "Light power"), control),
        );
    }
    if let Some(controls) = additional_controls {
        content = content.push(controls);
    }
    surface_card(content.into(), 8)
}

/// COSMIC text buttons expose sort direction without adding a separate toolbar.
pub(super) fn device_sort_button(
    label: &str,
    column: &'static str,
    current_column: &str,
    descending: bool,
    width: cosmic::iced::Length,
) -> cosmic::Element<'static, Message> {
    table_sort_button(label, column, (current_column, descending), width,
        column == "name", Message::SortDeviceList(column))
}

pub(super) fn table_sort_button(
    label: &str,
    column: &'static str,
    sort: (&str, bool),
    width: cosmic::iced::Length,
    left: bool,
    message: Message,
) -> cosmic::Element<'static, Message> {
    let (current_column, descending) = sort;
    let indicator = if column == current_column {
        if column == "saved" {
            " ✓"
        } else if descending {
            " ↓"
        } else {
            " ↑"
        }
    } else {
        ""
    };
    widget::button::custom(
        widget::text::caption(format!("{label}{indicator}")).align_x(if left {
            cosmic::iced::Alignment::Start
        } else {
            cosmic::iced::Alignment::End
        }),
    )
    .on_press(message)
    .width(width)
    .padding([4, if left { 12 } else { 2 }])
    .class(cosmic::theme::Button::Text)
    .into()
}

const DEVICE_POWER_WIDTH: f32 = 76.0;
const DEVICE_TEMPERATURE_WIDTH: f32 = 90.0;

pub(super) fn disclosure_glyph(expanded: bool) -> &'static str {
    if expanded { "go-down-symbolic" } else { "go-next-symbolic" }
}

/// Shared device heading: provider-specific data and controls, one layout.
pub(super) fn device_header<'a>(
    graph: cosmic::Element<'a, Message>,
    name: String,
    subtitle: impl Into<String>,
    expanded: bool,
    id: String,
    power: String,
    temperature: String,
    toggle: Option<cosmic::Element<'a, Message>>,
    bulb: Option<cosmic::Element<'a, Message>>,
) -> widget::Row<'a, Message, cosmic::Theme, cosmic::Renderer> {
    use cosmic::iced::{Alignment, Length};
    let spacing = cosmic::theme::spacing();
    let heading = widget::Row::new()
        .push(widget::Column::new().spacing(spacing.space_xxxs).width(Length::Fill)
            .push(widget::text::body(name))
            .push(widget::text::caption(subtitle.into())))
        .push(widget::text::body(power).width(Length::Fixed(DEVICE_POWER_WIDTH)).align_x(Alignment::End))
        .push(widget::text::body(temperature).width(Length::Fixed(DEVICE_TEMPERATURE_WIDTH)).align_x(Alignment::End));
    let bulb = bulb.unwrap_or_else(|| widget::Space::new().width(light_bulb_width()).into());
    let heading = graph_section_heading_with_action(graph, heading, !expanded, Message::ToggleDeviceDetails(id), Some(bulb));
    let toggle: cosmic::Element<'a, Message> = match toggle {
        Some(toggle) => widget::container(toggle).padding([0, spacing.space_s, 0, 0])
            .width(device_toggle_column_width()).into(),
        None => widget::Space::new().width(device_toggle_column_width()).into(),
    };
    widget::Row::new().spacing(spacing.space_xs).width(Length::Fill)
        .align_y(Alignment::Center)
        .push(heading)
        .push(toggle)
}

/// Reserve the same trailing column for toggles, read-only devices and sorting.
pub(super) fn device_toggle_column_width() -> cosmic::iced::Length {
    cosmic::iced::Length::Fixed(52.0 + f32::from(cosmic::theme::spacing().space_s))
}

pub(super) fn device_sort_header(
    current_column: &str,
    descending: bool,
    temperature_unit: &str,
    language: &str,
) -> cosmic::Element<'static, Message> {
    widget::Row::new()
        .spacing(cosmic::theme::spacing().space_xs)
        .width(cosmic::iced::Length::Fill)
        .padding([2, 0])
        .align_y(cosmic::iced::Alignment::Center)
        .push(device_sort_button(
            crate::i18n::tr(language, "NAME"),
            "name",
            current_column,
            descending,
            cosmic::iced::Length::Fill,
        ))
        .push(device_sort_button(
            "W",
            "power",
            current_column,
            descending,
            cosmic::iced::Length::Fixed(DEVICE_POWER_WIDTH),
        ))
        .push(device_sort_button(
            if temperature_unit == "F" {
                "°F"
            } else {
                "°C"
            },
            "temperature",
            current_column,
            descending,
            cosmic::iced::Length::Fixed(DEVICE_TEMPERATURE_WIDTH),
        ))
        .push(widget::Space::new().width(cosmic::iced::Length::Fixed(
            16.0 + f32::from(cosmic::theme::spacing().space_s) + f32::from(cosmic::theme::spacing().space_xs)
        )))
        .push(widget::Space::new().width(device_toggle_column_width()))
        .into()
}


/// Connection settings use the same disclosure button style as popup sections.
pub(super) fn settings_connection_heading(
    title: impl Into<String>,
    collapsed: bool,
    section: String,
) -> cosmic::Element<'static, Message> {
    popup_section_heading(
        widget::Row::new().push(widget::text::body(title.into())),
        collapsed,
        Message::ToggleMenuSection(section),
    )
}

pub(super) fn settings_section_header<'a>(
    title: &'static str,
    section: &'static str,
    language: &str,
) -> widget::list::ListButton<'a, Message> {
    let (section_icon, description) = match section {
        "language" => ("preferences-desktop-locale-symbolic", "Interface language"),
        "panel" => (
            "preferences-desktop-display-symbolic",
            "Panel appearance and readings",
        ),
        "refresh" => ("view-refresh-symbolic", "How often readings are updated"),
        "weather" => (
            "weather-clear-symbolic",
            "Current weather conditions",
        ),
        "connection" => ("network-server-symbolic", "FRITZ!Box access and security"),
        "device" => ("computer-symbolic", "Choose and configure devices"),
        "temperatures" => ("temperature-symbolic", "Manage groups and assign devices"),
        "menu-order" => ("view-list-symbolic", "Arrange popup sections"),
        "notifications" => ("preferences-system-notifications-symbolic", "Desktop alert preferences"),
        "diagnostics" => ("dialog-information-symbolic", "Connection and save status"),
        _ => ("preferences-system-symbolic", "Applet preferences"),
    };
    let description = crate::i18n::tr(language, description);
    let title = crate::i18n::tr(language, title);
    widget::list::button(
        widget::settings::item::builder(title)
            .description(description)
            .icon(widget::icon::from_name(section_icon).size(20))
            .control(widget::icon::from_name("go-next-symbolic").size(16))
    )
    .on_press(Message::ToggleSettingsSection(section))
}

/// Symbolic bulb states are bundled because icon themes need not supply them.
pub(super) fn light_bulb_width() -> cosmic::iced::Length {
    cosmic::iced::Length::Fixed(28.0)
}

pub(super) fn light_bulb_toggle(
    on: bool,
    label: &str,
    release: Option<Message>,
    press: Option<Message>,
    right: Option<Message>,
) -> cosmic::Element<'static, Message> {
    let button = widget::button::custom(widget::icon(room_light_icon(on)).size(16))
        .padding(cosmic::theme::spacing().space_xxs)
        .width(light_bulb_width())
        .class(cosmic::theme::Button::Icon)
        .name(label.to_owned())
        .on_press_maybe(release);
    let button = if let Some(message) = press { button.on_press_down(message) } else { button };
    let area = cosmic::iced::widget::MouseArea::new(button);
    let area = if let Some(message) = right { area.on_right_press(message) } else { area };
    widget::tooltip(area, widget::text::caption(label.to_owned()), widget::tooltip::Position::Top).into()
}

fn room_light_icon(on: bool) -> widget::icon::Handle {
    const ON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path fill="currentColor" d="M8 3a4 4 0 0 0-3 6.65c.7.79 1 1.35 1 2.35h4c0-1 .3-1.56 1-2.35A4 4 0 0 0 8 3ZM6 13h4v1H6zM7 15h2v1H7zM7.5 0h1v2h-1zM0 6.5h2v1H0zM14 6.5h2v1h-2zM2 1.5l1.5 1.5-.7.7L1.3 2.2zM14 1.5l.7.7-1.5 1.5-.7-.7z"/></svg>"#;
    const OFF: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M6 11.5c0-1-.5-1.6-1.1-2.3A4 4 0 1 1 11.1 9.2c-.6.7-1.1 1.3-1.1 2.3zM6 13h4M7 15h2" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 2l12 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>"#;
    widget::icon::from_svg_bytes(if on { ON } else { OFF }).symbolic(true)
}

pub(super) fn icon_action_button<'a>(
    glyph: impl Into<String>,
    accessible_name: &'static str,
    message: Message,
) -> cosmic::Element<'a, Message> {
    // Keep the refresh symbol consistent and rotate its arrow while loading.
    let glyph = glyph.into();
    let icon: cosmic::Element<'a, Message> = if let Some(angle) =
        glyph.strip_prefix("refresh-rotating-")
    {
        widget::container(refresh_spinner_icon(angle))
        .center_x(36)
        .center_y(36)
        .into()
    } else {
        return widget::button::icon(widget::icon::from_name(glyph))
            .on_press(message)
            .tooltip(accessible_name)
            .width(cosmic::iced::Length::Fixed(36.0))
            .height(cosmic::iced::Length::Fixed(36.0))
            .padding(8)
            .into();
    };
    widget::button::custom(icon)
        .on_press(message)
        .padding(0)
        .width(cosmic::iced::Length::Fixed(36.0))
        .height(cosmic::iced::Length::Fixed(36.0))
        .class(cosmic::theme::Button::Icon)
        .into()
}

pub(super) fn countdown_action_button(seconds: u64, language: &str) -> cosmic::Element<'static, Message> {
    widget::button::text(format!("{seconds}s"))
        .on_press(Message::Refresh)
        .tooltip(crate::i18n::tr(language, "Reload now"))
        .padding(0)
        .width(cosmic::iced::Length::Fixed(36.0))
        .height(cosmic::iced::Length::Fixed(36.0))
        .into()
}

pub(super) fn error_notice<'a>(title: &'static str, message: &'a str) -> cosmic::Element<'a, Message> {
    widget::container(
        widget::Column::new()
            .spacing(cosmic::theme::spacing().space_xs)
            .push(
                widget::Row::new()
                    .spacing(cosmic::theme::spacing().space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::icon::from_name("dialog-warning-symbolic").size(18))
                    .push(widget::text::body(title)),
            )
            .push(
                widget::selectable_text::selectable_text(message).width(cosmic::iced::Length::Fill),
            ),
    )
    .width(cosmic::iced::Length::Fill)
    .padding(12)
    .into()
}

pub(super) fn diagnostic_section_heading(
    title: &'static str,
    description: &'static str,
) -> cosmic::Element<'static, Message> {
    widget::Column::new()
        .spacing(cosmic::theme::spacing().space_xxs)
        .push(widget::text::title3(title))
        .push(widget::text::caption(description))
        .into()
}

pub(super) fn diagnostic_status_row(
    label: &'static str,
    status: impl ToString,
    success: Option<bool>,
) -> cosmic::Element<'static, Message> {
    let icon = match success {
        Some(true) => "emblem-ok-symbolic",
        Some(false) => "dialog-error-symbolic",
        None => "dialog-warning-symbolic",
    };
    widget::Row::new()
        .spacing(cosmic::theme::spacing().space_xs)
        .align_y(cosmic::iced::Alignment::Center)
        .push(widget::icon::from_name(icon).size(20))
        .push(diagnostic_info_row(label, status))
        .into()
}

pub(super) fn diagnostic_info_row(
    label: &'static str,
    status: impl ToString,
) -> cosmic::Element<'static, Message> {
    widget::Column::new()
        .spacing(cosmic::theme::spacing().space_xxs)
        .width(cosmic::iced::Length::Fill)
        .push(widget::text::body(label))
        .push(widget::text::caption(status.to_string()))
        .into()
}

pub(super) fn action_button<'a>(
    icon_name: &'static str,
    label: &'static str,
    message: Message,
) -> cosmic::Element<'a, Message> {
    widget::button::standard(label)
        .leading_icon(widget::icon::from_name(icon_name))
        .on_press(message)
        .width(cosmic::iced::Length::Fill)
        .into()
}

pub(super) fn refresh_spinner_icon<'a>(angle: &str) -> cosmic::Element<'a, Message> {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g transform="rotate({angle} 12 12)" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 7v5h-5"/><path d="M4 17v-5h5"/><path d="M5.6 9a7 7 0 0 1 11.55-2.6L20 12M4 12l2.85 5.6A7 7 0 0 0 18.4 15"/></g></svg>"#
        );
    widget::svg(widget::svg::Handle::from_memory(svg.into_bytes())).width(16).height(16).into()
}

#[cfg(test)]
#[path = "widgets_tests.rs"]
mod tests;
