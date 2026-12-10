use super::{AppModel, Message, PANEL_VIEW_COUNT, panel_power_source_label, panel_value_with_unit, keep_value_unit_together, format_bandwidth};
use super::environment::format_temperature;
use super::panel_layout::{panel_item_is_visible, panel_item_is_enabled, panel_order_group_key};
use crate::energy::{input_display_power_w, has_input_device};
use cosmic::prelude::*;
use cosmic::widget;
use std::sync::atomic::Ordering;
use std::sync::LazyLock;
use std::sync::atomic::AtomicBool;

static AUTOSIZE_MAIN_ID: LazyLock<widget::Id> =
    LazyLock::new(|| widget::Id::new("cosmic-smartenergy-monitor-autosize-main"));
static FIRST_POPULATED_PANEL_RENDERED: AtomicBool = AtomicBool::new(false);

impl AppModel {
    pub(super) fn panel_view(&self) -> Element<'_, Message> {
        if crate::diagnostics::enabled() {
            PANEL_VIEW_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        let power = if self.live.power.has_output {
            format!("{} W", self.live.power.output_w)
        } else {
            "-- W".to_string()
        };
        let temperature = self.live.temperature.map(|value| format_temperature(value, &self.settings.temperature_unit));
        let input_power = self.live.power.has_input.then(|| format!("{} W", input_display_power_w(self.live.power.input_w)));

        // Keep the configured panel font size in both single-line and
        // two-line layouts; multiline mode changes arrangement, not typography.
        let panel_text_size = f32::from(self.settings.panel_text_size);

        // Keep values compact while preserving right alignment for multiline text.
        let panel_value_with_width = |value: String, shared_width: f32| -> cosmic::Element<'static, Message> {
            // The panel text-size setting is authoritative in every layout.
            // Multiline mode changes arrangement and line height, not font size.
            let font_size = panel_text_size;
            // Normalize each line independently. A trailing space on the
            // second line is especially visible in the compact panel because
            // it makes the value appear not to reach the right edge.
            let lines: Vec<String> = value
                .lines()
                .map(|line| line.trim_end().to_owned())
                .collect();
            let width = lines
                .iter()
                .map(|line| line.chars().count())
                .max()
                .unwrap_or_default() as f32
                * font_size
                * 0.62;
            // Paired readings need a common right edge, even when their
            // individual strings have different widths.
            // Reserve whole logical pixels plus glyph overhang for damage tracking.
            let width = if self.settings.panel_multiline {
                (width.max(shared_width) + 2.0).ceil()
            } else {
                width
            };
            if lines.len() > 1 {
                // Build the two lines as separate fixed-height rows. Relying on
                // embedded newlines lets the text renderer choose its own line
                // metrics, which can collapse the value and unit into one row
                // in the COSMIC panel.
                let row_height = (font_size * 1.15).clamp(16.0, 22.0).ceil();
                // Give the column and every line the same explicit width.
                // Fill inside a shrink-sized Column can otherwise leave each
                // line at its natural width, so short second-line readings
                // end at different positions instead of sharing the right edge.
                let column = lines.into_iter().fold(
                    widget::Column::new()
                        .width(cosmic::iced::Length::Fixed(width))
                        .spacing(0),
                    |column, line| {
                        let text = self
                            .core
                            .applet
                            .text(line)
                            .size(font_size)
                            .line_height(cosmic::iced::widget::text::LineHeight::Relative(1.0))
                            .width(cosmic::iced::Length::Fixed(width))
                            .align_x(cosmic::iced::Alignment::End);
                        column.push(
                            widget::container(text)
                                .width(cosmic::iced::Length::Fixed(width))
                                .height(cosmic::iced::Length::Fixed(row_height))
                                .align_x(cosmic::iced::Alignment::End)
                                .center_y(row_height as u16),
                        )
                    },
                );
                widget::container(column)
                    .width(cosmic::iced::Length::Fixed(width))
                    .align_x(cosmic::iced::Alignment::End)
                    .into()
            } else {
                let text = self
                    .core
                    .applet
                    .text(value)
                    .size(font_size)
                    .line_height(cosmic::iced::widget::text::LineHeight::Relative(1.0))
                    .width(if self.settings.panel_multiline {
                        cosmic::iced::Length::Fixed(width)
                    } else {
                        cosmic::iced::Length::Shrink
                    })
                    .align_x(cosmic::iced::Alignment::End);
                widget::container(text)
                    .width(if self.settings.panel_multiline {
                        cosmic::iced::Length::Fixed(width)
                    } else {
                        cosmic::iced::Length::Shrink
                    })
                    .align_x(cosmic::iced::Alignment::End)
                    .into()
            }
        };

        let panel_value = |value: String| panel_value_with_width(value, 0.0);
        let pair_width = |first: &str, second: &str| {
            first.lines().chain(second.lines())
                .map(|line| line.trim_end().chars().count())
                .max().unwrap_or_default() as f32 * panel_text_size * 0.62
        };

        // Keep every reading at its intrinsic width. Expanding each child to
        // Fill inside the horizontal panel row pushes later readings off-screen.
        let panel_item = |tooltip_label: String,
                          icon: Option<cosmic::Element<'static, Message>>,
                          value: cosmic::Element<'static, Message>,
                          icon_at_top: bool|
         -> cosmic::Element<'static, Message> {
            let multiline_row_height = (panel_text_size * 1.15).clamp(16.0, 22.0).ceil();
            let item_height = if self.settings.panel_multiline {
                // A two-line value occupies exactly two standard panel rows.
                // Its value baselines therefore line up with the two separate
                // rows used by paired readings (for example weather/temperature).
                multiline_row_height * if icon_at_top { 2.0 } else { 1.0 }
            } else {
                24.0
            };
            // This row is nested in an autosized/shrink-wrapped panel.
            // Never request Fill width from within that tree: an unbounded
            // Fill constraint can propagate into the Wayland surface resize
            // after live measurements replace the initial placeholder.
            // The shared 16 px icon slot aligns the values in paired rows.
            let mut item = widget::Row::new()
                .width(cosmic::iced::Length::Shrink)
                .spacing(4)
                .align_y(if icon_at_top {
                    cosmic::iced::Alignment::Start
                } else {
                    cosmic::iced::Alignment::Center
                });
            if let Some(icon) = icon {
                // In two-line mode, center the icon on the first text line;
                // in single-line mode, center it on the value itself.
                let icon_height = if icon_at_top { 28.0 } else { item_height };
                let icon_width = if icon_at_top { 28.0 } else { 16.0 };
                let icon_column = widget::container(icon)
                    .width(cosmic::iced::Length::Fixed(icon_width))
                    .height(cosmic::iced::Length::Fixed(icon_height))
                    .center_x(icon_width as u16)
                    .center_y(icon_height as u16);
                item = item.push(icon_column);
            }
            // The numeric value already has a fixed-width text slot; avoid
            // expanding its tooltip container beyond that intrinsic width.
            // Keep hover help inside the panel's own widget tree. A separate
            // Wayland tooltip popup can race the grabbed XDG menu and cause a
            // fatal popup protocol error in some COSMIC compositor versions.
            // Only the explicit panel button handles opening the main menu.
            let tooltip_value = widget::tooltip(
                value,
                widget::text::body(tooltip_label),
                widget::tooltip::Position::Bottom,
            );
            let mut value = widget::container(tooltip_value)
                .width(cosmic::iced::Length::Shrink)
                .align_x(cosmic::iced::Alignment::Start);
            if !icon_at_top {
                value = value.center_y(item_height as u16);
            }
            item = item.height(cosmic::iced::Length::Fixed(item_height));
            // Panel hover should not spawn an XDG tooltip popup or interact
            // with the main menu's outside-click dismissal. The button below
            // is the only event that opens or closes the applet menu.
            item.push(value).into()
        };

        // A Fill-sized root can make COSMIC reserve the entire available
        // panel width for this applet once live readings change its layout.
        // Size to the actual readings so other panel applets stay visible.
        let mut content = widget::Row::new()
            .width(cosmic::iced::Length::Shrink)
            .spacing(f32::from(self.settings.panel_item_spacing))
            .align_y(cosmic::iced::Alignment::Center);
        let mut panel_items: Vec<(&str, cosmic::Element<'static, Message>)> = Vec::new();

        let live_weather = self.weather.as_ref().filter(|_| self.weather_error.is_none());
        let weather_temperature = self.live.weather_temperature;
        let weather_panel_visible = self.settings.weather_enabled
            && panel_item_is_visible(&self.settings.hidden_panel_items, "weather")
            && weather_temperature.is_some_and(f64::is_finite);
        let temperature_pair_width = pair_width(
            &weather_temperature.map(|value| format_temperature(value, &self.settings.temperature_unit)).unwrap_or_default(),
            temperature.as_deref().unwrap_or_default(),
        );
        let power_pair_width = pair_width(&power, input_power.as_deref().unwrap_or_default());
        if weather_panel_visible && let Some(weather_temperature) = weather_temperature {
            panel_items.push((
                "weather",
                panel_item(
                    self.live.weather_source_name.clone()
                        .map(|name| {
                            if let Some(error) = &self.weather_error {
                                format!("{name} · Weather unavailable: {error}")
                            } else {
                                name
                            }
                        })
                        .unwrap_or_else(|| "Outdoor weather".to_string()),
                    Some(
                        widget::icon::from_name(
                            live_weather
                                .map(|weather| weather.icon_name())
                                .unwrap_or("temperature-symbolic"),
                        )
                            .size(
                                if self.settings.panel_multiline
                                    && self
                                        .settings
                                        .hidden_panel_items
                                        .iter()
                                        .any(|hidden| hidden == "temperature")
                                {
                                    28
                                } else {
                                    10
                                },
                            )
                            .into(),
                    ),
                    panel_value_with_width(panel_value_with_unit(
                        format_temperature(weather_temperature, &self.settings.temperature_unit),
                        self.settings.panel_multiline
                            && self
                                .settings
                                .hidden_panel_items
                                .iter()
                                .any(|hidden| hidden == "temperature"),
                    ), temperature_pair_width),
                    self.settings.panel_multiline
                        && self
                            .settings
                            .hidden_panel_items
                            .iter()
                            .any(|hidden| hidden == "temperature"),
                ),
            ));
        }
        if self.error.is_none() {
            if panel_item_is_visible(&self.settings.hidden_panel_items, "power-consumption") {
                panel_items.push((
                    "power-consumption",
                    panel_item(
                        panel_power_source_label(
                            &self.readings,
                            &self.settings.input_ains,
                            false,
                        ),
                        Some(
                            widget::svg(widget::svg::Handle::from_memory(
                                br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3v5M16 3v5"/><path d="M6 8h12v3a6 6 0 0 1-6 6h0a6 6 0 0 1-6-6V8Z"/><path d="M12 17v2a3 3 0 0 0 3 3h1"/></svg>"#.to_vec(),
                            ))
                            .width(10)
                            .height(10)
                            .class(cosmic::theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
                                color: Some(theme.cosmic().on_bg_color().into()),
                            }))
                            .into(),
                        ),
                        panel_value_with_width(keep_value_unit_together(power), power_pair_width),
                        false,
                    ),
                ));
            }
            if has_input_device(&self.settings)
                && panel_item_is_enabled(&self.settings, "solar-power")
                && let Some(input_power) = input_power
            {
                panel_items.push((
                    "solar-power",
                    panel_item(
                        panel_power_source_label(
                            &self.readings,
                            &self.settings.input_ains,
                            true,
                        ),
                        Some(
                            widget::svg(widget::svg::Handle::from_memory(
                                br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m3 9 2-5h14l2 5H3Z"/><path d="M4 9h16l-2 11H6L4 9Z"/><path d="M8 9l1 11M16 9l-1 11M5 13h14M6 17h12"/><path d="M12 1v2M2 5l2 1M22 5l-2 1"/></svg>"#.to_vec(),
                            ))
                            .width(10)
                            .height(10)
                            .class(cosmic::theme::Svg::custom(|theme| {
                                cosmic::iced::widget::svg::Style {
                                    color: Some(theme.cosmic().on_bg_color().into()),
                                }
                            }))
                            .into(),
                        ),
                        panel_value_with_width(keep_value_unit_together(input_power), power_pair_width),
                        false,
                    ),
                ));
            }

            if panel_item_is_enabled(&self.settings, "internet-bandwidth") {
                let (download, upload) = self
                    .internet_bandwidth
                    .as_ref()
                    .map(|bandwidth| {
                        (
                            format_bandwidth(bandwidth.download_bits_per_second),
                            format_bandwidth(bandwidth.upload_bits_per_second),
                        )
                    })
                    .unwrap_or_else(|| ("-- Mb/s".to_string(), "-- Mb/s".to_string()));
                // Render download and upload through the same panel-item
                // layout used by every other reading.
                let bandwidth_pair_width = pair_width(&download, &upload);
                let bandwidth_row = |label: &'static str, icon: &'static str, value: String| {
                    panel_item(
                        label.to_string(),
                        Some(widget::icon::from_name(icon).size(10).into()),
                        panel_value_with_width(keep_value_unit_together(value), bandwidth_pair_width),
                        false,
                    )
                };
                let bandwidth_rows: cosmic::Element<'static, Message> =
                    if self.settings.panel_multiline {
                        widget::Column::new()
                            .spacing(0)
                            .align_x(cosmic::iced::Alignment::Start)
                            .push(bandwidth_row("Download", "go-down-symbolic", download))
                            .push(bandwidth_row("Upload", "go-up-symbolic", upload))
                            .into()
                    } else {
                        widget::Row::new()
                            .spacing(4)
                            .align_y(cosmic::iced::Alignment::Center)
                            .push(bandwidth_row("Download", "go-down-symbolic", download))
                            .push(bandwidth_row("Upload", "go-up-symbolic", upload))
                            .into()
                    };
                panel_items.push(("internet-bandwidth", bandwidth_rows));
            }
            if let Some(temperature) = temperature
                .filter(|_| panel_item_is_visible(&self.settings.hidden_panel_items, "temperature"))
            {
                panel_items.push((
                    "temperature",
                    panel_item(
                        if self.settings.panel_average_temperature {
                            "Average temperature".to_string()
                        } else {
                            self.live.primary_name.clone()
                                .unwrap_or_else(|| "Temperature".to_string())
                        },
                        Some(
                            widget::svg(widget::svg::Handle::from_memory(
                                br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 14.76V5a2 2 0 0 0-4 0v9.76a4 4 0 1 0 4 0Z"/><path d="M12 11v6"/></svg>"#.to_vec(),
                            ))
                            .width(if self.settings.panel_multiline
                                && !weather_panel_visible { 28 } else { 16 })
                            .height(if self.settings.panel_multiline
                                && !weather_panel_visible { 28 } else { 16 })
                            .class(cosmic::theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
                                color: Some(theme.cosmic().on_bg_color().into()),
                            }))
                            .into(),
                        ),
                        panel_value_with_width(panel_value_with_unit(
                                temperature,
                                self.settings.panel_multiline
                                    && !weather_panel_visible,
                            ), temperature_pair_width),
                        self.settings.panel_multiline
                            && !weather_panel_visible,
                    ),
                ));
            }
        }
        // Humidity is independent of the FRITZ!Box connection.
        if panel_item_is_enabled(&self.settings, "humidity") {
            let indoor = self.live.indoor_humidity.map(|value| format!("{value:.0}%"));
            let outdoor = self.live.outdoor_humidity
                .filter(|_| !self.settings.panel_exclude_outdoor_humidity)
                .map(|value| format!("{value:.0}%"));
            let width = pair_width(
                indoor.as_deref().unwrap_or_default(),
                outdoor.as_deref().unwrap_or_default(),
            );
            let mut readings = [
                ("Indoor humidity", "go-home-symbolic", indoor),
                ("Outdoor humidity", "weather-clear-symbolic", outdoor),
            ].into_iter().filter_map(|(label, icon, value)| {
                value.map(|value| panel_item(
                    crate::i18n::tr(&self.settings.language, label).to_owned(),
                    Some(widget::icon::from_name(icon).size(10).into()),
                    panel_value_with_width(value, width),
                    false,
                ))
            });
            if let Some(first) = readings.next() {
                let item = match readings.next() {
                    Some(second) if self.settings.panel_multiline => widget::Column::new()
                        .spacing(0)
                        .align_x(cosmic::iced::Alignment::Start)
                        .push(first)
                        .push(second)
                        .into(),
                    Some(second) => widget::Row::new()
                        .spacing(4)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(first)
                        .push(second)
                        .into(),
                    None => first,
                };
                panel_items.push(("humidity", item));
            }
        }
        // First apply the user's item order. Any readings missing from an older
        // saved order are appended so newly introduced items remain visible.
        let mut ordered_panel_items: Vec<(&str, cosmic::Element<'static, Message>)> =
            Vec::with_capacity(panel_items.len());
        for item_id in &self.settings.panel_order {
            if let Some(index) = panel_items
                .iter()
                .position(|(existing_id, _)| *existing_id == item_id.as_str())
            {
                ordered_panel_items.push(panel_items.remove(index));
            }
        }
        ordered_panel_items.append(&mut panel_items);
        // Even when all configured data is unavailable or every panel metric
        // has been hidden, keep a small clickable applet entry. Otherwise the
        // autosized content becomes empty and looks as if the applet crashed.
        if ordered_panel_items.is_empty() && self.error.is_none() && self.weather_error.is_none() {
            ordered_panel_items.push((
                "no-live-readings",
                panel_item(
                    "No live readings; click to open settings".to_string(),
                    Some(
                        widget::icon::from_name("view-refresh-symbolic")
                            .size(14)
                            .into(),
                    ),
                    panel_value("—".to_string()),
                    false,
                ),
            ));
        }

        if self.settings.panel_multiline {
            // Keep related readings together as two-line groups while each
            // member remains its own horizontal icon/value pair. Starting
            // each row at the same left edge aligns the icon slots; the
            // value renderer keeps each value right-aligned in its own slot.
            let mut panel_groups: Vec<(
                Option<&'static str>,
                Vec<cosmic::Element<'static, Message>>,
            )> = Vec::new();
            for (id, item) in ordered_panel_items {
                let key = panel_order_group_key(id, true);
                let group_key = (key != id).then_some(key);
                if let Some(key) = group_key {
                    if let Some((_, members)) = panel_groups
                        .iter_mut()
                        .find(|(existing, _)| *existing == Some(key))
                    {
                        members.push(item);
                    } else {
                        panel_groups.push((Some(key), vec![item]));
                    }
                } else {
                    panel_groups.push((None, vec![item]));
                }
            }

            for (_, mut members) in panel_groups {
                if members.len() == 1 {
                    content = content.push(members.remove(0));
                } else {
                    let mut rows = widget::Column::new()
                        .spacing(0)
                        .align_x(cosmic::iced::Alignment::Start);
                    for member in members {
                        rows = rows.push(member);
                    }
                    content = content.push(rows);
                }
            }
        } else {
            // Single-line mode keeps every reading independently positionable.
            for (_, item) in ordered_panel_items {
                content = content.push(item);
            }
        }
        // Keep connection health visible even when the popup is closed.
        if self.error.is_some() {
            content = content.push(panel_item(
                "Connection error".to_string(),
                Some(
                    widget::icon::from_name("dialog-warning-symbolic")
                        .size(self.settings.panel_text_size.into())
                        .into(),
                ),
                panel_value("Connection error".to_string()),
                false,
            ));
        }
        if let Some(error) = self.weather_error.as_ref().filter(|_| !weather_panel_visible) {
            let weather_error_item = panel_item(
                format!("Weather unavailable: {error}"),
                Some(
                    widget::icon::from_name("weather-severe-alert-symbolic")
                        .size(10)
                        .into(),
                ),
                panel_value("ERR".to_string()),
                false,
            );
            if self.settings.panel_multiline {
                content = content.push(
                    widget::Column::new()
                        .spacing(0)
                        .push(widget::Space::new().height(cosmic::iced::Length::Fixed(
                            (panel_text_size * 1.15).clamp(16.0, 22.0),
                        )))
                        .push(weather_error_item),
                );
            } else {
                content = content.push(weather_error_item);
            }
        }

        // Keep the full readings row in its own popup button so every
        // configured panel item can use its natural width. button_from_element
        // is intended for single applet icons and constrains the row to icon size.
        let button = widget::button::custom(content)
            .on_press(Message::TogglePopup)
            .padding(0)
            .class(cosmic::theme::Button::AppletIcon);

        let refresh_button = self
            .core
            .applet
            .button_from_element(
                widget::icon::from_name("view-refresh-symbolic").size(16),
                true,
            )
            .on_press(Message::Refresh)
            .name(crate::i18n::tr(&self.settings.language, "Refresh now"));

        let panel_controls = if self.settings.panel_refresh_button {
            widget::Row::new()
                .spacing(0)
                .align_y(cosmic::iced::Alignment::Center)
                .push(button)
                .push(refresh_button)
        } else {
            widget::Row::new().push(button)
        };
        let panel = widget::autosize::autosize(
            widget::container(panel_controls).padding([0, 6, 0, 0]),
            AUTOSIZE_MAIN_ID.clone(),
        );
        if !self.readings.is_empty()
            && !FIRST_POPULATED_PANEL_RENDERED.swap(true, Ordering::Relaxed)
        {
            // Confirms the first populated widget tree was constructed.
            // Rendering to the compositor still happens asynchronously.
            crate::diagnostics::info(format!(
                "first populated panel widget tree constructed (readings: {})",
                self.readings.len()
            ));
        }
        panel.into()
    }
}
