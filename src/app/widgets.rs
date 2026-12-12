use super::{Message, SliderTarget, quick_slider_position, quick_slider_value};
use super::environment::format_temperature;
use crate::fritz::TemperatureAlertThresholds;
use cosmic::widget;

pub(super) const LOCAL_REFRESH_ANCHORS: &[f32] = &[10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];
pub(super) const CLOUD_REFRESH_ANCHORS: &[f32] = &[5.0, 10.0, 30.0, 60.0, 120.0, 360.0, 720.0, 1440.0];
pub(super) const RETENTION_ANCHORS: &[f32] = &[1440.0, 4320.0, 10080.0, 20160.0, 43200.0];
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

/// A decorative, translucent condition image behind the existing weather controls.
/// Static SVG handles are reused across views; the selected handle follows the
/// last successful weather snapshot without another request or timer.
pub(super) fn weather_background<'a>(
    icon_code: &str,
    content: cosmic::Element<'a, Message>,
) -> cosmic::Element<'a, Message> {
    const DEFINITIONS: &str = r##"
        <defs>
            <g id="sun" fill="#e2a840" stroke="#e2a840" stroke-width="5" stroke-linecap="round">
                <circle cx="0" cy="0" r="25" stroke="none"/>
                <path d="M0 -43V-35 M0 35V43 M-43 0H-35 M35 0H43
                         M-30 -30L-25 -25 M25 25L30 30 M-30 30L-25 25 M25 -25L30 -30"/>
            </g>
            <path id="moon" fill="#879dc8" d="M12 -36A38 38 0 1 0 38 12A32 32 0 0 1 12 -36Z"/>
            <path id="cloud" fill="#8898ac" d="M-56 26A21 21 0 0 1 -62 -15
                A30 30 0 0 1 -8 -29A37 37 0 0 1 62 -8A18 18 0 0 1 57 26Z"/>
            <path id="rain" fill="none" stroke="#508ac0" stroke-width="6" stroke-linecap="round"
                d="M-36 37L-45 54 M0 37L-9 54 M36 37L27 54"/>
            <g id="snow" fill="none" stroke="#70a8c1" stroke-width="3" stroke-linecap="round">
                <path d="M0 -10V10 M-9 -5L9 5 M-9 5L9 -5"/>
            </g>
        </defs>"##;
    const SCENES: [&str; 11] = [
        r##"<use xlink:href="#sun" transform="translate(132 70) scale(1.35)"/>"##,
        r##"<use xlink:href="#moon" transform="translate(132 70) scale(1.3)"/>
            <g fill="#879dc8"><circle cx="187" cy="30" r="3"/><circle cx="70" cy="29" r="2"/><circle cx="193" cy="87" r="2"/></g>"##,
        r##"<use xlink:href="#sun" transform="translate(155 48)"/>
            <use xlink:href="#cloud" transform="translate(118 88)"/>"##,
        r##"<use xlink:href="#moon" transform="translate(155 48)"/>
            <use xlink:href="#cloud" transform="translate(118 88)"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(153 47) scale(.8)"/>
            <use xlink:href="#cloud" transform="translate(105 90)"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(156 42) scale(.85)"/>
            <use xlink:href="#cloud" transform="translate(100 76) scale(1.1)"/>
            <use xlink:href="#cloud" transform="translate(166 98) scale(.8)"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(120 58)"/>
            <use xlink:href="#rain" transform="translate(120 58)"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(150 39) scale(.8)"/>
            <use xlink:href="#cloud" transform="translate(110 63)"/>
            <use xlink:href="#rain" transform="translate(110 63)"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(120 50)"/>
            <path fill="#d2a13f" d="M122 68H104L90 99H111L99 128L141 88H119L133 68Z"/>
            <path fill="none" stroke="#508ac0" stroke-width="5" stroke-linecap="round" d="M65 86L58 103 M165 86L158 103"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(120 50)"/>
            <use xlink:href="#snow" transform="translate(78 92)"/>
            <use xlink:href="#snow" transform="translate(120 110)"/>
            <use xlink:href="#snow" transform="translate(164 94)"/>"##,
        r##"<use xlink:href="#cloud" transform="translate(128 42) scale(.9)"/>
            <path fill="none" stroke="#8898ac" stroke-width="6" stroke-linecap="round"
                d="M40 77H198 M57 93H213 M34 109H184 M81 125H202"/>"##,
    ];
    static ARTWORK: std::sync::LazyLock<[widget::svg::Handle; 11]> =
        std::sync::LazyLock::new(|| SCENES.map(|scene| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="240" height="140" viewBox="0 0 240 140">{DEFINITIONS}<g opacity="0.16">{scene}</g></svg>"#
            );
            widget::svg::Handle::from_memory(svg.into_bytes())
        }));

    let index = match icon_code {
        "01d" => 0,
        "01n" => 1,
        "02d" => 2,
        "02n" => 3,
        "03d" | "03n" => 4,
        "04d" | "04n" => 5,
        "09d" | "09n" => 6,
        "10d" | "10n" => 7,
        "11d" | "11n" => 8,
        "13d" | "13n" => 9,
        "50d" | "50n" => 10,
        _ => return content,
    };
    let background = widget::container(
        widget::svg(ARTWORK[index].clone())
            .width(cosmic::iced::Length::Fixed(240.0))
            .height(cosmic::iced::Length::Fill),
    )
    .width(cosmic::iced::Length::Fill)
    .height(cosmic::iced::Length::Fill)
    .align_x(cosmic::iced::Alignment::End);

    cosmic::iced::widget::Stack::new()
        .push(content)
        .push_under(background)
        .width(cosmic::iced::Length::Fill)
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

pub(super) fn device_settings_expand_button(id: &str, expanded: bool, language: &str) -> cosmic::Element<'static, Message> {
    icon_action_button(
        if expanded { "go-down-symbolic" } else { "go-next-symbolic" },
        crate::i18n::tr(language, "Settings"),
        Message::ToggleDeviceSettings(crate::fritz::canonical_device_key(id)),
    )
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
) -> cosmic::Element<'static, Message> {
    let selection_id = id.clone();
    let header = widget::Row::new()
        .spacing(cosmic::theme::spacing().space_xs)
        .width(cosmic::iced::Length::Fill)
        .align_y(cosmic::iced::Alignment::Center)
        .push(device_settings_expand_button(&id, expanded, language))
        .push(
            widget::checkbox(visible)
                .label(name)
                .on_toggle(move |checked| {
                    Message::ToggleHueDeviceVisible(selection_id.clone(), checked)
                }),
        )
        .push(widget::Space::new().width(cosmic::iced::Length::Fill))
        .push(icon_action_button(
            "go-up-symbolic",
            crate::i18n::tr(language, "Move device up"),
            Message::MoveDevice(id.clone(), true),
        ))
        .push(icon_action_button(
            "go-down-symbolic",
            crate::i18n::tr(language, "Move device down"),
            Message::MoveDevice(id, false),
        ))
        .push(widget::Space::new().width(cosmic::iced::Length::Fixed(36.0)));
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
        widget::text::caption(format!("{label}{indicator}")).align_x(if column == "name" {
            cosmic::iced::Alignment::Start
        } else {
            cosmic::iced::Alignment::End
        }),
    )
    .on_press(Message::SortDeviceList(column))
    .width(width)
    .padding([4, if column == "name" { 12 } else { 2 }])
    .class(cosmic::theme::Button::Text)
    .into()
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
            cosmic::iced::Length::Fixed(76.0),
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
            cosmic::iced::Length::Fixed(90.0),
        ))
        .push(widget::Space::new().width(cosmic::iced::Length::Fixed(52.0)))
        .into()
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
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g transform="rotate({angle} 12 12)" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 7v5h-5"/><path d="M4 17v-5h5"/><path d="M5.6 9a7 7 0 0 1 11.55-2.6L20 12M4 12l2.85 5.6A7 7 0 0 0 18.4 15"/></g></svg>"#
        );
        widget::container(
            widget::svg(widget::svg::Handle::from_memory(svg.into_bytes()))
                .width(16)
                .height(16),
        )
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
