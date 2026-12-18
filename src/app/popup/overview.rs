use super::super::{AppModel, Message, format_uptime, format_link_rate, keep_value_unit_together, menu_card_needs_divider, format_compact_decimal};
use super::super::widgets::{popup_section_heading, compact_popup_section_heading, weather_background, weather_image_info, weather_detail_metric_label, weather_detail_metric, device_detail_grid, device_sort_header, device_toggle_column_width, error_notice, action_button};
use super::super::energy_view::{menu_energy_values, daily_energy_history_section, energy_flow_overview, LivePowerSummaryData, live_power_summary, total_power_overview};
use super::super::environment::{temperature_unit_label, format_temperature, netatmo_weather_extra_metrics, outdoor_air_pollution_metrics};
use super::super::device_list::{device_order_position, is_device_expanded, compare_optional_device_values, hue_device_id, hue_device_list_key, hue_device_is_visible, sorted_device_readings};
use crate::energy::{energy_for_calendar_days, has_input_device};
use cosmic::widget;
use super::scroll::{SectionColumn, SnapPoint};
use std::collections::HashMap;

impl AppModel {
    pub(super) fn overview_content(&self) -> (cosmic::Element<'_, Message>, Vec<SnapPoint>) {
        let mut sections = Vec::new();
        let mut room_sections = Vec::new();
        let spacing = cosmic::theme::spacing();
        let has_input_device = has_input_device(&self.settings);
        let mut content = SectionColumn::default();

        let mut weather_menu_card: Option<cosmic::Element<'_, Message>> = None;
        let show_weather = !self.settings.hidden_menu_elements.iter().any(|key| key == "weather");
        if let Some(weather) = self.weather.as_ref().filter(|_| show_weather) {
            let mut weather_section = widget::Column::new().spacing(0);
            let weather_collapsed = self.settings.collapsed_menu_sections.contains("weather-details");
            let sunrise = chrono::DateTime::from_timestamp(weather.sunrise_unix, 0)
                .map(|time| {
                    time.with_timezone(&chrono::Local)
                        .format("%H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| "—".into());
            let sunset = chrono::DateTime::from_timestamp(weather.sunset_unix, 0)
                .map(|time| {
                    time.with_timezone(&chrono::Local)
                        .format("%H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| "—".into());
            let current_date = crate::i18n::system_date(chrono::Local::now().date_naive());
            let date_row = widget::Row::new()
                .align_y(cosmic::iced::Alignment::Center)
                .push(widget::text::caption(current_date))
                .push(widget::Space::new().width(cosmic::iced::Length::Fill));
            let weather_summary = widget::Row::new()
                .spacing(spacing.space_s)
                .align_y(cosmic::iced::Alignment::Center)
                .push(widget::icon::from_name(weather.icon_name()).size(36))
                .push(
                    widget::Column::new()
                        .spacing(spacing.space_xxxs)
                        .push(widget::text::body(weather.description.clone()))
                        .push(widget::text::caption(format!(
                            "{} {}",
                            crate::i18n::tr(&self.settings.language, "Feels like"),
                            format_temperature(
                                weather.feels_like_c,
                                &self.settings.temperature_unit
                            )
                        ))),
                );
            // OpenWeatherMap and optional Netatmo measurements share one
            // four-column metric grid with identical text and spacing.
            let mut weather_metric_tiles = vec![
                weather_detail_metric(
                    &self.settings.language,
                    "Humidity",
                    format!("{}%", weather.humidity_percent),
                ),
                weather_detail_metric(
                    &self.settings.language,
                    "Clouds",
                    format!("{}%", weather.cloudiness_percent),
                ),
                weather_detail_metric(
                    &self.settings.language,
                    "Visibility",
                    if weather.visibility_m >= 1000 {
                        format!("{:.1} km", weather.visibility_m as f64 / 1000.0)
                    } else {
                        format!("{} m", weather.visibility_m)
                    },
                ),
                weather_detail_metric(
                    &self.settings.language,
                    "Pressure",
                    format!("{} hPa", weather.pressure_hpa),
                ),
                weather_detail_metric(
                    &self.settings.language,
                    "Wind",
                    format!("{:.1} m/s", weather.wind_speed_mps),
                ),
                weather_detail_metric(
                    &self.settings.language,
                    "Wind direction",
                    crate::weather::wind_direction_compass(weather.wind_direction_degrees)
                        .unwrap_or("—")
                        .to_string(),
                ),
                weather_detail_metric(&self.settings.language, "Sunrise", sunrise),
                weather_detail_metric(&self.settings.language, "Sunset", sunset),
            ];
            // True ambient pollution values are sourced from the
            // OpenWeatherMap Air Pollution API, not from the Netatmo
            // CO₂ sensor; keep their labels and units distinct.
            if let Some(pollution) = &weather.air_pollution {
                for (label, value) in outdoor_air_pollution_metrics(pollution) {
                    weather_metric_tiles.push(weather_detail_metric_label(label, value));
                }
            }
            if self.settings.weather_netatmo_extra_metrics {
                for (label, value) in netatmo_weather_extra_metrics(
                    &self.netatmo_sensors,
                    &self.settings.hidden_netatmo_devices,
                ) {
                    weather_metric_tiles.push(weather_detail_metric_label(label, value));
                }
            }
            let metric_count = weather_metric_tiles.len();
            let mut weather_metric_grid = widget::Column::new()
                .spacing(spacing.space_xs)
                .width(cosmic::iced::Length::Fill);
            let mut metric_row = widget::Row::new()
                .spacing(spacing.space_s)
                .width(cosmic::iced::Length::Fill);
            for (index, metric) in weather_metric_tiles.into_iter().enumerate() {
                if index > 0 && index % 4 == 0 {
                    weather_metric_grid = weather_metric_grid.push(metric_row);
                    metric_row = widget::Row::new()
                        .spacing(spacing.space_s)
                        .width(cosmic::iced::Length::Fill);
                }
                metric_row = metric_row.push(metric);
            }
            // Pad a short final row to keep every metric aligned to the
            // same four grid columns.
            for _ in 0..((4 - metric_count % 4) % 4) {
                metric_row =
                    metric_row.push(widget::Space::new().width(cosmic::iced::Length::Fill));
            }
            weather_metric_grid = weather_metric_grid.push(metric_row);
            let weather_heading = popup_section_heading(
                widget::Row::new()
                    .push(widget::text::body(weather.description.to_uppercase()))
                    .push(widget::icon::from_name(weather.icon_name()).size(20))
                    .push(widget::Space::new().width(cosmic::iced::Length::Fill))
                    .push(widget::text::body(format_temperature(
                        self.live.weather_temperature.unwrap_or(f64::NAN),
                        &self.settings.temperature_unit,
                    ))),
                weather_collapsed,
                Message::ToggleMenuSection("weather-details".into()),
            );
            weather_section = weather_section.push(weather_heading);
            if !weather_collapsed {
                let mut location_row = widget::Row::new()
                    .spacing(spacing.space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::caption(weather.location_name.clone()))
                    .push(widget::Space::new().width(cosmic::iced::Length::Fill));
                if let Some(info) = weather_image_info(&weather.icon_code, &self.settings.language) {
                    location_row = location_row.push(info);
                }
                let weather_content = widget::Column::new()
                    .spacing(spacing.space_s)
                    .width(cosmic::iced::Length::Fill)
                    .push(location_row)
                    .push(date_row)
                    .push(weather_summary)
                    .push(weather_metric_grid);
                weather_section = weather_section
                    .push(weather_background(
                        &weather.icon_code,
                        widget::container(weather_content)
                            .width(cosmic::iced::Length::Fill)
                            .padding([spacing.space_xs, spacing.space_s])
                            .into(),
                    ))
                    .push(
                        popup_section_heading(
                            widget::Row::new()
                                .push(widget::text::body(crate::i18n::tr(
                                    &self.settings.language,
                                    "Forecast data by Open-Meteo",
                                )))
                                .push(widget::Space::new().width(cosmic::iced::Length::Fill)),
                            !self.settings.weather_forecast_expanded,
                            Message::ToggleWeatherForecast,
                        ),
                    );
            }
            if !weather_collapsed && self.settings.weather_forecast_expanded {
                let forecast_days = self.weather_forecast_days.unwrap_or(7);
                let forecast_range_selector = widget::dropdown::dropdown(
                    vec![crate::i18n::tr(&self.settings.language, "7d").to_owned(), crate::i18n::tr(&self.settings.language, "14d").to_owned()],
                    Some(usize::from(forecast_days == 14)),
                    |index| Message::SelectWeatherForecast(if index == 1 { 14 } else { 7 }),
                );
                let mut forecast_content = widget::Column::new()
                    .spacing(spacing.space_xs)
                    .width(cosmic::iced::Length::Fill)
                    .padding([spacing.space_xs, spacing.space_s])
                    .push(widget::divider::horizontal::default())
                    .push(
                        widget::Row::new()
                            .spacing(spacing.space_xs)
                            .align_y(cosmic::iced::Alignment::Center)
                            .push(widget::text::title3(
                                if crate::i18n::language(&self.settings.language) == "de" {
                                    format!("{forecast_days}-Tage-Vorhersage")
                                } else {
                                    format!("{forecast_days}-day forecast")
                                },
                            ))
                            .push(widget::Space::new().width(cosmic::iced::Length::Fill))
                            .push(forecast_range_selector),
                    )
                    .push(widget::text::caption(crate::i18n::tr(
                        &self.settings.language,
                        "Forecast data by Open-Meteo",
                    )));
                if self.weather_forecast_loading {
                    forecast_content = forecast_content.push(widget::text::caption(
                        crate::i18n::tr(&self.settings.language, "Loading forecast…"),
                    ));
                }
                if let Some(error) = &self.weather_forecast_error {
                    forecast_content = forecast_content.push(error_notice(
                        crate::i18n::tr(&self.settings.language, "FORECAST UNAVAILABLE"),
                        error,
                    ));
                }
                if let Some(forecast) = &self.weather_forecast {
                    for day in &forecast.days {
                        let date_label =
                            chrono::NaiveDate::parse_from_str(&day.date, "%Y-%m-%d")
                                .map(|date| crate::i18n::system_date(date))
                                .unwrap_or_else(|_| day.date.clone());
                        let day_row = widget::Row::new()
                            .spacing(spacing.space_xs)
                            .align_y(cosmic::iced::Alignment::Center)
                            .push(
                                widget::Column::new()
                                    .spacing(spacing.space_xxxs)
                                    .width(cosmic::iced::Length::Fill)
                                    .push(widget::text::body(date_label))
                                    .push(widget::text::caption(day.description.clone())),
                            )
                            .push(
                                widget::Column::new()
                                    .width(cosmic::iced::Length::Fixed(36.0))
                                    .align_x(cosmic::iced::Alignment::Center)
                                    .push(widget::icon::from_name(day.icon_name()).size(22)),
                            )
                            .push(
                                widget::Column::new()
                                    .width(cosmic::iced::Length::Fixed(82.0))
                                    .align_x(cosmic::iced::Alignment::End)
                                    .push(
                                        widget::text::body(format!(
                                            "{}\n{}",
                                            format_temperature(day.max_temperature_c, &self.settings.temperature_unit),
                                            format_temperature(day.min_temperature_c, &self.settings.temperature_unit),
                                        ))
                                        .width(cosmic::iced::Length::Fill)
                                        .align_x(cosmic::iced::Alignment::End),
                                    ),
                            )
                            .push(
                                widget::Column::new()
                                    .width(cosmic::iced::Length::Fixed(68.0))
                                    .spacing(spacing.space_xxxs)
                                    .align_x(cosmic::iced::Alignment::End)
                                    .push(widget::text::caption(format!(
                                        "{}% {}",
                                        day.precipitation_probability_percent,
                                        crate::i18n::tr(&self.settings.language, "rain")
                                    )))
                                    .push(widget::text::caption(format!(
                                        "{:.0} km/h",
                                        day.wind_speed_kmh
                                    ))),
                            );
                        forecast_content = forecast_content.push(day_row);
                    }
                }
                weather_section = weather_section.push(forecast_content);
            }
            if let Some(error) = self.weather_error.as_ref().filter(|_| !weather_collapsed) {
                weather_section = weather_section.push(widget::container(error_notice(
                    crate::i18n::tr(&self.settings.language, "WEATHER UNAVAILABLE"),
                    error,
                )).padding([spacing.space_xs, spacing.space_s]));
            }
            if !weather_collapsed {
                weather_section = weather_section.push(widget::divider::horizontal::default());
            }
            weather_menu_card = Some(weather_section.into());
        } else if show_weather && self.settings.weather_enabled {
            let mut weather_section = widget::Column::new().spacing(spacing.space_xs)
                .width(cosmic::iced::Length::Fill)
                .padding([spacing.space_xs, spacing.space_s]);
            weather_section = weather_section.push(
                widget::Row::new()
                    .width(cosmic::iced::Length::Fill)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::title3(crate::i18n::tr(
                        &self.settings.language,
                        "Weather",
                    ))),
            );
            if let Some(error) = &self.weather_error {
                weather_section = weather_section.push(error_notice(
                    crate::i18n::tr(&self.settings.language, "WEATHER UNAVAILABLE"),
                    error,
                ));
            } else {
                weather_section = weather_section.push(widget::text::body(crate::i18n::tr(
                    &self.settings.language,
                    "Weather data is loading…",
                )));
            }
            weather_section = weather_section.push(widget::divider::horizontal::default());
            weather_menu_card = Some(weather_section.into());
        }

        // Hue devices remain visible even if the router connection is down or
        // there are no selected metered devices.
        let show_device_list = (self.error.is_none()
            && (!self.readings.is_empty() || !self.missing_device_ains.is_empty()))
            || !self.settings.hue_bridge_ip.trim().is_empty()
            || !self.netatmo_sensors.is_empty()
            || self.settings.blink_enabled
            || !self.live.groups.is_empty()
            || self.tasmota_diagnostic_error.is_some();
        if show_device_list {
            let visible = |key: &str| !self.settings.hidden_menu_elements.iter().any(|hidden| hidden == key);
            let cache = &self.menu_energy_cache;
            let daily = || cache.daily.read("all").unwrap_or_default();
            let show_summary = visible("summary") && self.error.is_none()
                && (!self.readings.is_empty() || !self.missing_device_ains.is_empty());
            let show_overview = visible("total-power-output");
            let show_history = visible("history");
            let show_grid_import = has_input_device && (show_history
                || (self.settings.solar_uncompensated_export && show_overview
                    && !self.settings.collapsed_menu_sections.contains("total-power-overview")));
            let (imports, surplus) = if has_input_device && (show_summary || show_grid_import) {
                cache.flows.read("all").unwrap_or_default()
            } else {
                Default::default()
            };
            let grid_import = show_grid_import.then_some(imports);
            let mut menu_cards: Vec<(String, cosmic::Element<'_, Message>)> = Vec::new();
            if show_summary && self.settings.collapsed_menu_sections.contains("summary") {
                // The collapsed heading uses live power directly; its body
                // and animation widgets are never displayed.
                menu_cards.push(("0-summary".to_string(), widget::Space::new().into()));
            } else if show_summary {
                let energy_flow = energy_flow_overview(
                    self.live.flow,
                    self.flow_animation_frame,
                    &self.settings.language,
                );
                let days = daily();
                let today = chrono::Local::now().date_naive();
                let (yesterday_input_wh, today_input_wh) = energy_for_calendar_days(&days, today, true);
                let (yesterday_output_wh, today_output_wh) = energy_for_calendar_days(&days, today, false);
                let previous_date = today - chrono::Duration::days(2);
                let (previous_input_wh, previous_output_wh) = days.iter()
                    .find(|(date, _, _)| *date == previous_date)
                    .map(|(_, input, output)| (*input, *output))
                    .unwrap_or_default();
                let solar_surplus = has_input_device.then(|| surplus.clone());
                let summary_card = live_power_summary(
                    &self.settings.language,
                    LivePowerSummaryData {
                        energy_flow,
                        current_output_w: if self.live.power.has_output { self.live.power.output_w as f64 } else { f64::NAN },
                        today_input_wh,
                        today_output_wh,
                        yesterday_input_wh,
                        yesterday_output_wh,
                        previous_input_wh,
                        previous_output_wh,
                        has_input_device,
                        solar_surplus,
                    },

                );

                let mut summary = widget::Column::new().width(cosmic::iced::Length::Fill)
                    .push(summary_card);
                if let Some(graphs) = self.device_graph_previews(crate::device_graph::CURRENT_POWER_KEY) {
                    summary = summary.push(graphs);
                }
                menu_cards.push(("0-summary".to_string(), summary.into()));
            }
            if let Some(weather_card) = weather_menu_card.take() {
                menu_cards.push(("1-weather".to_string(), weather_card));
            }
            let language = &self.settings.language;
            let connection_row = |label: &'static str, value: String| {
                widget::Row::new()
                    .spacing(spacing.space_xs)
                    .width(cosmic::iced::Length::Fill)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::caption(crate::i18n::tr(language, label))
                        .width(cosmic::iced::Length::Fill))
                    .push(widget::text::body(value))
            };
            let info = self.fritzbox_system_info.as_ref();
            let wan = info.and_then(|info| info.wan.as_ref());
            let wan_details = [
                ("Maximum download rate", wan.and_then(|w| w.download_bits_per_second).map(format_link_rate)),
                ("Maximum upload rate", wan.and_then(|w| w.upload_bits_per_second).map(format_link_rate)),
                ("WAN access type", wan.and_then(|w| w.access_type.clone())),
                ("WAN link status", wan.and_then(|w| w.physical_link_status.clone())),
            ];
            let router_details = [
                ("FRITZ!Box model", info.and_then(|i| i.model.clone().or_else(|| i.product_class.clone()))),
                ("FRITZ!OS version", info.and_then(|i| i.software_version.clone())),
                ("Router uptime", info.and_then(|i| i.uptime_seconds).map(format_uptime)),
            ];
            let mut bandwidth_card = widget::Column::new()
                .width(cosmic::iced::Length::Fill)
                .spacing(spacing.space_xs)
                .padding([spacing.space_xs, spacing.space_s]);
            let mut has_wan_details = false;
            for (label, value) in wan_details {
                if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
                    bandwidth_card = bandwidth_card.push(connection_row(label, value));
                    has_wan_details = true;
                }
            }
            let mut first_router_detail = true;
            for (label, value) in router_details {
                if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
                    if first_router_detail && has_wan_details {
                        bandwidth_card = bandwidth_card.push(widget::divider::horizontal::default());
                    }
                    first_router_detail = false;
                    bandwidth_card = bandwidth_card.push(connection_row(label, value));
                }
            }
            menu_cards.push(("bandwidth".to_string(), bandwidth_card.into()));
            // Live sort keys also cover Hue rows without treating missing
            // metering data as 0 W or writing Hue values into power history.
            let mut device_sort_metadata: HashMap<String, (String, Option<f64>, Option<f64>)> =
                HashMap::new();
            if visible("devices") {
                let device_type = |ain: &str| {
                    crate::i18n::tr(&self.settings.language, crate::device::power_provider_label(ain))
                };
                // Custom order remains the default; column sort overrides it only in this list.
                let ordered_readings = sorted_device_readings(
                    &self.readings,
                    &self.settings.device_order,
                    &self.live.attributed_power,
                    &self.settings.input_ains,
                    &self.settings.device_sort,
                    self.settings.device_sort_descending,
                );
                for reading in &ordered_readings {
                    let watts = crate::energy::displayed_watts(reading, &self.live.attributed_power, &self.settings.input_ains);
                    let device_key = crate::fritz::normalize_ain_for_selection(&reading.ain);
                    let is_expanded = is_device_expanded(&self.settings.expanded_devices, &device_key);
                    let power_toggle: cosmic::Element<'_, Message> = {
                        let is_on = reading.power_state.unwrap_or(false);
                        let ain = reading.ain.clone();
                        let key = crate::fritz::normalize_ain_for_selection(&ain);
                        let can_toggle = reading.power_controllable
                            && reading.power_toggle_allowed
                            && reading.power_state.is_some()
                            && !self.pending_power_targets.contains_key(&key);
                        let toggle = widget::toggler(is_on);
                        if can_toggle {
                            toggle
                                .on_toggle(move |requested| {
                                    Message::SetDevicePower(ain.clone(), requested)
                                })
                                .into()
                        } else {
                            // A COSMIC toggler without an on_toggle handler is
                            // non-interactive and is rendered with its disabled style.
                            toggle.into()
                        }
                    };
                    // Keep the disclosure trigger separate from the power switch:
                    // interactive controls must not be nested inside another button.
                    // Keep the switch and readings outside the disclosure button.
                    let device_heading_button = widget::button::custom(
                            widget::Row::new()
                                .spacing(spacing.space_xs)
                                .align_y(cosmic::iced::Alignment::Center)
                                .push(
                                    widget::Column::new()
                                        .spacing(spacing.space_xxxs)
                                        .width(cosmic::iced::Length::Fill)
                                        .push(widget::text::body(reading.name.clone()))
                                        .push(widget::text::caption(device_type(&reading.ain))),
                                )
                                .push(widget::icon::from_name(if is_expanded { "go-down-symbolic" } else { "go-next-symbolic" }).size(16)),
                        )
                        .padding([spacing.space_xs, spacing.space_s])
                        .class(cosmic::theme::Button::Text)
                        .on_press(Message::ToggleDeviceDetails(reading.ain.clone()))
                        .width(cosmic::iced::Length::Fill);
                    let device_heading = widget::Row::new()
                        .spacing(spacing.space_xs)
                        .width(cosmic::iced::Length::Fill)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(self.device_graph_add_button(&reading.ain))
                        .push(device_heading_button)
                        .push(
                            widget::text::body(keep_value_unit_together(
                                watts.map(|value| format!("{value} W")).unwrap_or_else(|| "— W".to_string()),
                            ))
                            .width(cosmic::iced::Length::Fixed(76.0))
                            .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(
                            widget::text::body(keep_value_unit_together(format_temperature(
                                reading.temperature_c,
                                &self.settings.temperature_unit,
                            )))
                            .width(cosmic::iced::Length::Fixed(90.0))
                            .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(
                            widget::container(power_toggle).padding([0, spacing.space_s, 0, 0])
                                .width(device_toggle_column_width()),
                        );
                    // Device rows already have explicit padding. Avoid the list
                    // widget's minimum height for short expanded status notes.

                    let mut card_column = widget::Column::new()
                        .width(cosmic::iced::Length::Fill)
                        .spacing(0)
                        .push(device_heading);
                    if is_expanded && visible("devices") {
                        let (device_energy, _) =
                            cache.device.read(&crate::fritz::canonical_device_key(&reading.ain)).unwrap_or_default();
                        let (device_yesterday_wh, device_today_wh) = (device_energy[5], device_energy[6]);
                        if watts.is_some()
                            || device_yesterday_wh.is_some_and(f64::is_finite)
                            || device_today_wh.is_some_and(f64::is_finite)
                        {
                            card_column = card_column
                                .push(widget::divider::horizontal::default())
                                .push(widget::container(menu_energy_values(
                                    &self.settings.language,
                                    watts.map(|value| value as f64),
                                    device_yesterday_wh,
                                    device_today_wh,
                                ))
                                .padding([spacing.space_xs, spacing.space_s])
                                .width(cosmic::iced::Length::Fill));
                        }
                        if let Some(graphs) = self.device_graph_previews(&reading.ain) {
                            card_column = card_column.push(widget::divider::horizontal::default()).push(graphs);
                        }
                    }
                    let device_card = widget::container(card_column)
                        .width(cosmic::iced::Length::Fill);
                    let row_key = format!("2-{device_key}");
                    device_sort_metadata.insert(
                        row_key.clone(),
                        (
                            reading.name.to_lowercase(),
                            watts.map(|value| value as f64),
                            reading
                                .temperature_c
                                .is_finite()
                                .then_some(reading.temperature_c),
                        ),
                    );
                    menu_cards.push((row_key, device_card.into()));
                }

                // Keep every selected device visible in the popup even when its
                // latest request failed. This is especially important for Tasmota:
                // its inventory is persistent, while live readings are transient.
                let mut missing_devices: Vec<_> = self
                    .settings.known_devices
                    .iter()
                    .filter(|device| {
                        self.settings.ains.iter().any(|selected| {
                            crate::fritz::normalize_ain_for_selection(selected)
                                == crate::fritz::normalize_ain_for_selection(&device.ain)
                        }) && !self.readings.iter().any(|reading| {
                            crate::fritz::normalize_ain_for_selection(&reading.ain)
                                == crate::fritz::normalize_ain_for_selection(&device.ain)
                        })
                    })
                    .collect();
                missing_devices.sort_by(|left, right| {
                    let comparison = if self.settings.device_sort == "name" {
                        let comparison = left.name.to_lowercase().cmp(&right.name.to_lowercase());
                        if self.settings.device_sort_descending {
                            comparison.reverse()
                        } else {
                            comparison
                        }
                    } else {
                        std::cmp::Ordering::Equal
                    };
                    comparison.then_with(|| {
                        device_order_position(&self.settings.device_order, &left.ain).cmp(
                            &device_order_position(&self.settings.device_order, &right.ain),
                        )
                    })
                });
                for device in missing_devices {
                    let device_key = crate::fritz::normalize_ain_for_selection(&device.ain);
                    let is_expanded = is_device_expanded(&self.settings.expanded_devices, &device_key);
                    // Keep unavailable devices in the same column grid as
                    // reachable ones; disconnected switches cannot be operated.
                    let device_row = widget::Column::new()
                        .width(cosmic::iced::Length::Fill)
                        .spacing(0)
                        .push(
                            widget::Row::new()
                                .spacing(spacing.space_xs)
                                .width(cosmic::iced::Length::Fill)
                                .align_y(cosmic::iced::Alignment::Center)
                                .push(self.device_graph_add_button(&device.ain))
                                .push(
                                    widget::button::custom(
                            widget::Row::new()
                                .spacing(spacing.space_xs)
                                .align_y(cosmic::iced::Alignment::Center)
                                .push(
                                    widget::Column::new()
                                        .spacing(spacing.space_xxxs)
                                        .width(cosmic::iced::Length::Fill)
                                        .push(widget::text::body(device.name.clone()))
                                        .push(widget::text::caption(device_type(&device.ain))),
                                )
                                .push(widget::icon::from_name(if is_expanded { "go-down-symbolic" } else { "go-next-symbolic" }).size(16)),
                        )
                        .padding([spacing.space_xs, spacing.space_s])
                        .class(cosmic::theme::Button::Text)
                                        .on_press(Message::ToggleDeviceDetails(device.ain.clone()))
                                        .width(cosmic::iced::Length::Fill),
                                )
                                .push(
                                    widget::text::body("— W")
                                        .width(cosmic::iced::Length::Fixed(76.0))
                                        .align_x(cosmic::iced::Alignment::End),
                                )
                                .push(
                                    widget::text::body(format!(
                                        "— {}",
                                        temperature_unit_label(&self.settings.temperature_unit)
                                    ))
                                    .width(cosmic::iced::Length::Fixed(90.0))
                                    .align_x(cosmic::iced::Alignment::End),
                                )
                                .push(
                                    widget::container(widget::toggler(false)).padding([0, spacing.space_s, 0, 0])
                                        .width(device_toggle_column_width()),
                                ),
                        );
                    let device_row = if is_expanded {
                        device_row.push(widget::divider::horizontal::default()).push(
                            widget::container(widget::text::caption(
                                self.device_diagnostics.get(&device_key).map(String::as_str)
                                    .unwrap_or_else(|| crate::i18n::tr(&self.settings.language, "No live reading available")),
                            ))
                            .padding([spacing.space_xxs, spacing.space_s]),
                        )
                    } else {
                        device_row
                    };
                    let device_row = if is_expanded {
                        if let Some(graphs) = self.device_graph_previews(&device.ain) {
                            device_row.push(widget::divider::horizontal::default()).push(graphs)
                        } else { device_row }
                    } else { device_row };
                    let device_card = widget::container(device_row)
                        .width(cosmic::iced::Length::Fill);
                    let row_key = if self.missing_device_ains.contains(&crate::fritz::canonical_device_key(&device.ain)) {
                        format!("2-inactive-{device_key}")
                    } else {
                        format!("2-{device_key}")
                    };
                    device_sort_metadata
                        .insert(row_key.clone(), (device.name.to_lowercase(), None, None));
                    menu_cards.push((row_key, device_card.into()));
                }

                // Hue lights are independently refreshed, switchable devices, but
                // do not publish measured watts or device temperatures.
                for light in &self.hue_lights {
                    let device_key = hue_device_id("light", &light.id);
                    if !hue_device_is_visible(&self.settings.hidden_hue_devices, &device_key) {
                        continue;
                    }
                    let row_key = hue_device_list_key("light", &light.id);
                    let expanded = is_device_expanded(&self.settings.expanded_devices, &device_key);
                    let toggle: cosmic::Element<'_, Message> = if !self.hue_loading
                        && light.reachable
                        && light.on.is_some()
                        && !self.hue_pending.contains(&light.id)
                    {
                        let id = light.id.clone();
                        widget::toggler(light.on.unwrap_or(false))
                            .on_toggle(move |enabled| {
                                Message::SetHueLightPower(id.clone(), enabled)
                            })
                            .into()
                    } else {
                        widget::toggler(light.on.unwrap_or(false)).into()
                    };
                    let heading = widget::Row::new()
                        .spacing(spacing.space_xs)
                        .width(cosmic::iced::Length::Fill)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(self.device_graph_add_button(&device_key))
                        .push(
                            widget::button::custom(
                                widget::Row::new()
                                    .spacing(spacing.space_xs)
                                    .align_y(cosmic::iced::Alignment::Center)
                                    .push(
                                        widget::Column::new()
                                            .spacing(spacing.space_xxxs)
                                            .width(cosmic::iced::Length::Fill)
                                            .push(widget::text::body(light.name.clone()))
                                            .push(widget::text::caption(format!("Hue · {}", crate::i18n::tr(&self.settings.language, "Light")))),
                                    )
                                    .push(
                                        widget::icon::from_name(if expanded {
                                            "go-down-symbolic"
                                        } else {
                                            "go-next-symbolic"
                                        })
                                        .size(16),
                                    ),
                            )
                            .on_press(Message::ToggleDeviceDetails(device_key.clone()))
                            .padding([spacing.space_xs, spacing.space_s])
                            .width(cosmic::iced::Length::Fill)
                            .class(cosmic::theme::Button::Text),
                        )
                        .push(
                            widget::text::body("—")
                                .width(cosmic::iced::Length::Fixed(76.0))
                                .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(
                            widget::text::body("—")
                                .width(cosmic::iced::Length::Fixed(90.0))
                                .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(widget::container(toggle).padding([0, spacing.space_s, 0, 0]).width(device_toggle_column_width()));
                    let mut card = widget::Column::new()
                        .width(cosmic::iced::Length::Fill)
                        .spacing(0)
                        .push(heading);
                    if expanded {
                        card = card.push(widget::divider::horizontal::default()).push(
                            widget::container(widget::text::caption(
                                if !light.reachable || light.on.is_none() {
                                    format!("Hue Bridge · {} · {}", crate::i18n::tr(&self.settings.language, "Light"), crate::i18n::tr(&self.settings.language, "Unavailable"))
                                } else if light.on == Some(true) {
                                    format!("Hue Bridge · {} · {} · {}", crate::i18n::tr(&self.settings.language, "Light"), crate::i18n::tr(&self.settings.language, "On"), crate::i18n::tr(&self.settings.language, "No power meter"))
                                } else {
                                    format!("Hue Bridge · {} · {} · {}", crate::i18n::tr(&self.settings.language, "Light"), crate::i18n::tr(&self.settings.language, "Off"), crate::i18n::tr(&self.settings.language, "No power meter"))
                                },
                            ))
                            .padding([spacing.space_xxs, spacing.space_s]),
                        );
                    }
                    if expanded {
                        if let Some(graphs) = self.device_graph_previews(&device_key) { card = card.push(widget::divider::horizontal::default()).push(graphs); }
                    }
                    device_sort_metadata
                        .insert(row_key.clone(), (light.name.to_lowercase(), None, None));
                    menu_cards.push((
                        row_key,
                        widget::container(card)
                            .width(cosmic::iced::Length::Fill)
                            .into(),
                    ));
                }

                // Hue motion sensors share the device-list columns; illuminance
                // is displayed separately from power readings.
                for sensor in &self.hue_sensors {
                    let device_key = hue_device_id("sensor", &sensor.id);
                    if !hue_device_is_visible(&self.settings.hidden_hue_devices, &device_key) {
                        continue;
                    }
                    let row_key = hue_device_list_key("sensor", &sensor.id);
                    let expanded = is_device_expanded(&self.settings.expanded_devices, &device_key);
                    let temperature = sensor
                        .temperature_c
                        .filter(|_| sensor.reachable)
                        .map(|value| format_temperature(value, &self.settings.temperature_unit))
                        .unwrap_or_else(|| "—".into());
                    let lux = sensor
                        .illuminance_lux
                        .filter(|_| sensor.reachable)
                        .map(crate::app::environment::format_illuminance)
                        .unwrap_or_else(|| "—".into());
                    let motion = if !sensor.reachable {
                        crate::i18n::tr(&self.settings.language, "Unavailable")
                    } else if sensor.motion_enabled == Some(false) {
                        crate::i18n::tr(&self.settings.language, "Disabled")
                    } else {
                        match sensor.motion {
                            Some(true) => crate::i18n::tr(&self.settings.language, "Motion detected"),
                            Some(false) => crate::i18n::tr(&self.settings.language, "No motion"),
                            None => crate::i18n::tr(&self.settings.language, "Motion unavailable"),
                        }
                    };
                    let toggle: cosmic::Element<'_, Message> = if let Some(id) = &sensor.motion_id {
                        let toggle = widget::toggler(sensor.motion_enabled.unwrap_or(false));
                        let toggle = if sensor.reachable && sensor.motion_enabled.is_some()
                            && !self.hue_loading && !self.hue_pending.contains(id)
                        {
                            let id = id.clone();
                            toggle.on_toggle(move |enabled| Message::SetHueMotionEnabled(id.clone(), enabled))
                        } else {
                            toggle
                        };
                        widget::container(toggle).padding([0, spacing.space_s, 0, 0])
                            .width(device_toggle_column_width()).into()
                    } else {
                        widget::Space::new().width(device_toggle_column_width()).into()
                    };
                    let heading = widget::Row::new()
                        .spacing(spacing.space_xs)
                        .width(cosmic::iced::Length::Fill)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(self.device_graph_add_button(&device_key))
                        .push(
                            widget::button::custom(
                                widget::Row::new()
                                    .spacing(spacing.space_xs)
                                    .align_y(cosmic::iced::Alignment::Center)
                                    .push(
                                        widget::Column::new()
                                            .spacing(spacing.space_xxxs)
                                            .width(cosmic::iced::Length::Fill)
                                            .push(widget::text::body(sensor.name.clone()))
                                            .push(widget::text::caption(format!("Hue · {}", crate::i18n::tr(&self.settings.language, "Sensor")))),
                                    )
                                    .push(
                                        widget::icon::from_name(if expanded {
                                            "go-down-symbolic"
                                        } else {
                                            "go-next-symbolic"
                                        })
                                        .size(16),
                                    ),
                            )
                            .on_press(Message::ToggleDeviceDetails(device_key.clone()))
                            .padding([spacing.space_xs, spacing.space_s])
                            .width(cosmic::iced::Length::Fill)
                            .class(cosmic::theme::Button::Text),
                        )
                        .push(
                            widget::text::body("—")
                                .width(cosmic::iced::Length::Fixed(76.0))
                                .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(
                            widget::text::body(keep_value_unit_together(temperature))
                                .width(cosmic::iced::Length::Fixed(90.0))
                                .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(toggle);
                    let mut card = widget::Column::new()
                        .width(cosmic::iced::Length::Fill)
                        .spacing(0)
                        .push(heading);
                    if expanded {
                        let tr = |key| crate::i18n::tr(&self.settings.language, key);
                        let mut metrics = vec![(tr("Motion").to_string(), motion.to_string())];
                        if sensor.reachable && sensor.illuminance_lux.is_some() {
                            metrics.push((tr("Illuminance").to_string(), lux));
                        }
                        let details = widget::Column::new()
                            .spacing(spacing.space_xs)
                            .width(cosmic::iced::Length::Fill)
                            .push(device_detail_grid(metrics))
                            .push(widget::text::caption(
                                format!("Hue Bridge · {} · {}", tr("Sensor"), tr("No measured W or power history")),
                            ));
                        card = card.push(widget::divider::horizontal::default()).push(widget::container(details).padding([spacing.space_xs, spacing.space_s]));
                    }
                    if expanded {
                        if let Some(graphs) = self.device_graph_previews(&device_key) { card = card.push(widget::divider::horizontal::default()).push(graphs); }
                    }
                    device_sort_metadata.insert(
                        row_key.clone(),
                        (
                            sensor.name.to_lowercase(),
                            None,
                            sensor.temperature_c.filter(|_| sensor.reachable),
                        ),
                    );
                    menu_cards.push((
                        row_key,
                        widget::container(card)
                            .width(cosmic::iced::Length::Fill)
                            .into(),
                    ));
                }

                for camera in &self.blink_cameras {
                    if self.settings.hidden_blink_devices.contains(&camera.id) { continue; }
                    let tr = |key| crate::i18n::tr(&self.settings.language, key);
                    let id = camera.id.clone();
                    let row_key = format!("2-{id}");
                    let expanded = is_device_expanded(&self.settings.expanded_devices, &id);
                    let temperature = camera.temperature_c.map(|v| format_temperature(v, &self.settings.temperature_unit))
                        .unwrap_or_else(|| "—".into());
                    let mut subtitle = format!("Blink · {}", tr(if camera.doorbell { "Doorbell" } else { "Camera" }));
                    if self.blink_error.is_some() || camera.online == Some(false) {
                        subtitle.push_str(" · ");
                        subtitle.push_str(tr("Offline or stale data"));
                    }
                    let heading = widget::Row::new()
                        .spacing(spacing.space_xs)
                        .width(cosmic::iced::Length::Fill)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(self.device_graph_add_button(&id))
                        .push(widget::button::custom(widget::Row::new()
                            .spacing(spacing.space_xs).align_y(cosmic::iced::Alignment::Center)
                            .push(widget::Column::new().spacing(spacing.space_xxxs).width(cosmic::iced::Length::Fill)
                                .push(widget::text::body(camera.name.clone()))
                                .push(widget::text::caption(subtitle)))
                            .push(widget::icon::from_name(if expanded { "go-down-symbolic" } else { "go-next-symbolic" }).size(16)))
                            .on_press(Message::ToggleDeviceDetails(id.clone()))
                            .padding([spacing.space_xs, spacing.space_s])
                            .width(cosmic::iced::Length::Fill).class(cosmic::theme::Button::Text))
                        .push(widget::text::body("—").width(cosmic::iced::Length::Fixed(76.0)).align_x(cosmic::iced::Alignment::End))
                        .push(widget::text::body(keep_value_unit_together(temperature)).width(cosmic::iced::Length::Fixed(90.0)).align_x(cosmic::iced::Alignment::End))
                        .push(widget::Space::new().width(device_toggle_column_width()));
                    let mut card = widget::Column::new()
                        .width(cosmic::iced::Length::Fill)
                        .spacing(0)
                        .push(heading);
                    if expanded {
                        let mut metrics = Vec::new();
                        if let Some(online) = camera.online {
                            metrics.push((tr("Connection").to_string(), tr(if online { "Online" } else { "Offline" }).to_string()));
                        }
                        if let Some(low) = camera.battery_low {
                            metrics.push((tr("Battery").to_string(), tr(if low { "Low" } else { "OK" }).to_string()));
                        }
                        if let Some(voltage) = camera.battery_voltage {
                            metrics.push((tr("Battery voltage").to_string(), format!("{voltage:.2} V")));
                        }
                        if let Some(enabled) = camera.motion_enabled {
                            metrics.push((tr("Motion detection").to_string(), tr(if enabled { "Enabled" } else { "Disabled" }).to_string()));
                        }
                        if !metrics.is_empty() {
                            let details = widget::Column::new().spacing(spacing.space_xs)
                                .width(cosmic::iced::Length::Fill)
                                .push(widget::text::caption(tr("Last reported cloud readings")))
                                .push(device_detail_grid(metrics));
                            card = card
                                .push(widget::divider::horizontal::default())
                                .push(widget::container(details).padding([spacing.space_xs, spacing.space_s]));
                        }
                    }
                    if expanded {
                        if let Some(graphs) = self.device_graph_previews(&id) { card = card.push(widget::divider::horizontal::default()).push(graphs); }
                    }
                    device_sort_metadata.insert(row_key.clone(), (camera.name.to_lowercase(), None, camera.temperature_c));
                    menu_cards.push((row_key, widget::container(card).width(cosmic::iced::Length::Fill).into()));
                }
                // Netatmo is a read-only cloud Weather Station source,
                // not a power meter. Keep missing/stale values unavailable.
                for sensor in &self.netatmo_sensors {
                    if self.settings.hidden_netatmo_devices.contains(&sensor.id) {
                        continue;
                    }
                    let id = format!("NETATMO:{}", sensor.id);
                    let row_key = format!("2-{id}");
                    let expanded = is_device_expanded(&self.settings.expanded_devices, &id);
                    let temperature = sensor
                        .temperature_c
                        .filter(|_| sensor.reachable)
                        .map(|temperature| {
                            format_temperature(temperature, &self.settings.temperature_unit)
                        })
                        .unwrap_or_else(|| "—".into());
                    let heading = widget::Row::new()
                        .spacing(spacing.space_xs)
                        .width(cosmic::iced::Length::Fill)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(self.device_graph_add_button(&id))
                        .push(
                            widget::button::custom(
                                widget::Row::new()
                                    .spacing(spacing.space_xs)
                                    .align_y(cosmic::iced::Alignment::Center)
                                    .push(
                                        widget::Column::new()
                                            .spacing(spacing.space_xxxs)
                                            .width(cosmic::iced::Length::Fill)
                                            .push(widget::text::body(sensor.name.clone()))
                                            .push(widget::text::caption(
                                                format!("Netatmo · {}", crate::i18n::tr(&self.settings.language, "Weather Station")),
                                            )),
                                    )
                                    .push(
                                        widget::icon::from_name(if expanded {
                                            "go-down-symbolic"
                                        } else {
                                            "go-next-symbolic"
                                        })
                                        .size(16),
                                    ),
                            )
                            .on_press(Message::ToggleDeviceDetails(id.clone()))
                            .padding([spacing.space_xs, spacing.space_s])
                            .width(cosmic::iced::Length::Fill)
                            .class(cosmic::theme::Button::Text),
                        )
                        .push(
                            widget::text::body("—")
                                .width(cosmic::iced::Length::Fixed(76.0))
                                .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(
                            widget::text::body(keep_value_unit_together(temperature))
                                .width(cosmic::iced::Length::Fixed(90.0))
                                .align_x(cosmic::iced::Alignment::End),
                        )
                        .push(widget::Space::new().width(device_toggle_column_width()));
                    let mut card = widget::Column::new()
                        .width(cosmic::iced::Length::Fill)
                        .spacing(0)
                        .push(heading);
                    if expanded {
                        let tr = |key| crate::i18n::tr(&self.settings.language, key);
                        let mut metrics: Vec<_> = [
                            (tr("Humidity"), sensor.humidity_percent, "%"),
                            ("CO₂", sensor.co2_ppm, "ppm"),
                            (tr("Pressure"), sensor.pressure_hpa, "hPa"),
                            (tr("Noise"), sensor.noise_db, "dB"),
                            (tr("Rain"), sensor.rain_mm, "mm"),
                            (tr("Wind"), sensor.wind_kmh, "km/h"),
                        ].into_iter().filter_map(|(label, value, unit)| {
                            value.map(|value| (label.to_string(), format!("{value:.1} {unit}")))
                        }).collect();
                        if let Some(percent) = sensor.battery_percent {
                            metrics.push((tr("Battery").to_string(), format!("{percent:.0}%")));
                        }
                        let mut details = widget::Column::new()
                            .spacing(spacing.space_xs)
                            .width(cosmic::iced::Length::Fill)
                            .push(widget::text::caption(if sensor.reachable {
                                format!("Netatmo · {} · {}", tr("Weather Station"), tr("Live read-only measurements"))
                            } else {
                                format!("Netatmo · {} · {}", tr("Weather Station"), tr("Offline or stale data"))
                            }));
                        let detail_padding = if metrics.is_empty() {
                            spacing.space_xxs
                        } else {
                            details = details.push(device_detail_grid(metrics));
                            spacing.space_xs
                        };
                        details = details.push(widget::text::caption(tr("No measured W or power history")));
                        card = card
                            .push(widget::divider::horizontal::default())
                            .push(widget::container(details).padding([detail_padding, spacing.space_s]));
                    }
                    if expanded {
                        if let Some(graphs) = self.device_graph_previews(&id) { card = card.push(widget::divider::horizontal::default()).push(graphs); }
                    }
                    device_sort_metadata.insert(
                        row_key.clone(),
                        (
                            sensor.name.to_lowercase(),
                            None,
                            sensor.temperature_c.filter(|_| sensor.reachable),
                        ),
                    );
                    menu_cards.push((
                        row_key,
                        widget::container(card)
                            .width(cosmic::iced::Length::Fill)
                            .into(),
                    ));
                }

            }

            let mut temperature_summary = Vec::new();
            if visible("temperatures") {
                if !self.live.groups.is_empty() {
                    let mut rows = SectionColumn::default();
                    if self.settings.collapsed_menu_sections.contains("temperatures") {
                        let split = self.settings.panel_average_temperature && self.settings.panel_exclude_outdoor_temperature;
                        let values = if split {
                            [(self.live.temperature, "Indoor"), (self.live.outdoor_temperature, "Outdoor")]
                        } else {
                            [(self.live.temperature, "Temperature"), (self.live.weather_temperature, "Outdoor")]
                        };
                        for (value, label) in values {
                            if let Some(value) = value {
                                temperature_summary.push(format!("{} {}", crate::i18n::tr(&self.settings.language, label),
                                    keep_value_unit_together(format_temperature(value, &self.settings.temperature_unit))));
                            }
                        }
                    } else {
                        let metric_row = |entry: &crate::app::environment::TemperatureEntry, incomplete: bool| {
                            let secondary = [
                                entry.power_state.map(|on| crate::i18n::tr(&self.settings.language, if on { "On" } else { "Off" }).to_owned()),
                                entry.motion.map(|motion| crate::i18n::tr(&self.settings.language, if motion { "Motion" } else { "No motion" }).to_owned()),
                                entry.pressure_hpa.map(|pressure| format!("{pressure:.0} hPa")),
                                entry.noise_db.map(|noise| format!("{noise:.0} dB")),
                                entry.illuminance_lux.map(crate::app::environment::format_illuminance),
                                entry.co2_ppm.map(|ppm| format!("{ppm:.0} ppm")),
                                entry.humidity_percent.map(|humidity| format!("{humidity:.0}%")),
                            ].into_iter().flatten().map(keep_value_unit_together)
                                .collect::<Vec<_>>().join("  ");
                            // Lay out secondary readings as a single text run so short
                            // values share the available space instead of wrapping as
                            // independent widgets. Keep the primary columns separate.
                            let mut row = widget::Row::new()
                                .width(cosmic::iced::Length::Fill)
                                .spacing(spacing.space_xxs)
                                .align_y(cosmic::iced::Alignment::Center)
                                .push(widget::text::body(secondary)
                                    .width(cosmic::iced::Length::Fill)
                                    .align_x(cosmic::iced::Alignment::End));
                            if let Some(watts) = entry.power_w {
                                let value = if incomplete { format!("~{watts} W") } else { format!("{watts} W") };
                                row = row.push(widget::text::body(keep_value_unit_together(value))
                                    .width(cosmic::iced::Length::Fixed(60.0))
                                    .align_x(cosmic::iced::Alignment::End));
                            }
                            if entry.temperature_c.is_finite() {
                                row = row.push(widget::text::body(keep_value_unit_together(
                                    format_temperature(entry.temperature_c, &self.settings.temperature_unit)))
                                    .width(cosmic::iced::Length::Fixed(64.0))
                                    .align_x(cosmic::iced::Alignment::End));
                            }
                            row
                        };
                        let today = chrono::Local::now().date_naive();
                        // Reserve a shared name and light-control column only
                        // when rooms have lights; otherwise use natural name widths.
                        let show_light_column = self.live.groups.iter().any(|group| !group.hue_lights.is_empty());
                        let label_width = cosmic::iced::Length::Fixed(128.0);
                        let bulb_width = cosmic::iced::Length::Fixed(28.0);
                        for group in &self.live.groups {
                            let expanded = self.settings.expanded_groups.contains(&group.name);
                            let name = if group.name.is_empty() {
                                crate::i18n::tr(&self.settings.language, "Unassigned").to_owned()
                            } else { group.name.clone() };
                            let heading = widget::Row::new().spacing(spacing.space_xxs)
                                .align_y(cosmic::iced::Alignment::Center)
                                .width(if show_light_column { label_width } else { cosmic::iced::Length::Shrink })
                                .push(widget::icon::from_name(if expanded { "go-down-symbolic" } else { "go-next-symbolic" }).size(16))
                                .push(widget::container(widget::text::body(name))
                                    .max_width(144.0));
                            let values = metric_row(&group.totals, group.incomplete_power);
                            let disclosure = |content: cosmic::Element<'static, Message>, width| {
                                widget::button::custom(content)
                                    .width(width)
                                    .padding([spacing.space_xxxs, 0])
                                    .class(cosmic::theme::Button::Text)
                                    .on_press(Message::ToggleGroup(group.name.clone()))
                            };
                            let graph_key = crate::device_graph::group_key(&group.name);
                            let mut room_row = widget::Row::new().spacing(0)
                                .align_y(cosmic::iced::Alignment::Center)
                                .width(cosmic::iced::Length::Fill)
                                .push(self.device_graph_add_button(&graph_key));
                            if group.hue_lights.is_empty() {
                                let mut content = widget::Row::new().spacing(0)
                                    .align_y(cosmic::iced::Alignment::Center)
                                    .width(cosmic::iced::Length::Fill).push(heading);
                                if show_light_column {
                                    content = content.push(widget::Space::new().width(bulb_width));
                                }
                                room_row = room_row.push(disclosure(content.push(values).into(), cosmic::iced::Length::Fill));
                            } else {
                                let lights = group.hue_lights.iter()
                                    .filter_map(|&index| self.hue_lights.get(index))
                                    .filter(|light| light.reachable && light.on.is_some());
                                // A mixed room is on: the next toggle turns its lights off.
                                let on = lights.clone().any(|light| light.on == Some(true));
                                let available = lights.clone().next().is_some();
                                let enabled = available && !self.hue_loading && self.hue_pending.is_empty();
                                let label = crate::i18n::tr(&self.settings.language, if !available {
                                    "Lights unavailable"
                                } else if on {
                                    "Click: next scene · Hold: turn lights off"
                                } else {
                                    "Turn lights on"
                                });
                                // The native button supports both press-down and release.
                                // Keep the compact icon size and padding of its extra-small preset.
                                let toggle = widget::button::custom(
                                    widget::icon(super::super::widgets::room_light_icon(on)).size(16)
                                ).padding(spacing.space_xxs)
                                    .width(bulb_width)
                                    .class(cosmic::theme::Button::Icon)
                                    .name(label)
                                    .on_press_maybe(enabled.then(|| Message::RoomLightReleased(group.name.clone())));
                                let toggle = if enabled {
                                    toggle.on_press_down(Message::RoomLightPressed(group.name.clone()))
                                } else { toggle };
                                let toggle = widget::tooltip(toggle,
                                    widget::text::caption(label), widget::tooltip::Position::Top);
                                room_row = room_row
                                    .push(disclosure(heading.into(), label_width))
                                    .push(toggle)
                                    .push(disclosure(values.into(), cosmic::iced::Length::Fill));
                            }
                            rows = rows.section(widget::container(room_row)
                                .width(cosmic::iced::Length::Fill)
                                .padding([0, spacing.space_s, 0, 0]));
                            if expanded {
                                for &index in &group.members {
                                    let entry = &self.live.entries[index];
                                    let row = widget::Row::new().spacing(spacing.space_xxs)
                                        .align_y(cosmic::iced::Alignment::Center)
                                        .push(widget::Space::new().width(cosmic::iced::Length::Fixed(24.0)))
                                        .push(widget::container(widget::text::body(entry.name.clone()))
                                            .max_width(176.0))
                                        .push(metric_row(entry, false));
                                    rows = rows.push(widget::container(row)
                                        .width(cosmic::iced::Length::Fill)
                                        .padding([0, spacing.space_s, 0, 0]));
                                }
                                let history = cache.groups.read(&group.name).unwrap_or_default();
                                let temperature = self.room_temperature_history(&group.name);
                                if let Some(previews) = super::super::daily_graphs::group_previews(
                                    &self.settings, &group.name, &history, today, &temperature,
                                ) {
                                    rows = rows.section(widget::container(previews)
                                        .width(cosmic::iced::Length::Fill)
                                        .padding([0, spacing.space_s, 0, 0]));
                                }
                                if let Some(previews) = self.device_graph_previews(&graph_key) {
                                    rows = rows.section(previews);
                                }
                            }
                        }
                    }
                    let (rows, indices) = rows.finish();
                    room_sections = indices;
                    menu_cards.push(("temperatures".into(), rows.spacing(spacing.space_xxs)
                        .width(cosmic::iced::Length::Fill)
                        .padding([spacing.space_xxs, 0, spacing.space_xxs, spacing.space_xxxs]).into()));
                }
            }
            if show_overview {
                menu_cards.extend(total_power_overview(
                    self.live.power,
                    &self.settings,
                    &self.settings.collapsed_menu_sections,
                    grid_import.as_ref().filter(|_| self.settings.solar_uncompensated_export),
                    cache,
                    self.device_graph_add_button(crate::device_graph::POWER_OVERVIEW_KEY),
                    if self.settings.collapsed_menu_sections.contains("total-power-overview") { None }
                    else { self.device_graph_previews(crate::device_graph::POWER_OVERVIEW_KEY) },
                ));
            }
            if show_history {
                menu_cards.push((
                    "5-history".to_string(),
                    daily_energy_history_section(
                        &self.settings,
                        daily(),
                        self.settings.collapsed_menu_sections
                            .contains("daily-energy-history"),
                        has_input_device,
                        grid_import.as_ref(),
                        has_input_device.then_some(&surplus),
                        &if has_input_device && !self.settings.collapsed_menu_sections.contains("daily-energy-history") {
                            cache.older_solar.read("all").unwrap_or_default()
                        } else { Default::default() },
                        self.device_graph_add_button(crate::device_graph::DAILY_KEY),
                        if self.settings.collapsed_menu_sections.contains("daily-energy-history") { None }
                        else { self.device_graph_previews(crate::device_graph::DAILY_KEY) },
                    ),
                ));
            }
            // The configured bridge is a device source even before its first
            // snapshot; expose setup/connection state inside Devices.
            if visible("devices") && !self.settings.hue_bridge_ip.trim().is_empty()
                && self.hue_lights.is_empty()
                && self.hue_sensors.is_empty()
            {
                let note = if self.hue_loading {
                    "Loading Hue lights and sensors…".to_string()
                } else if let Some(error) = &self.hue_error {
                    format!("Hue Bridge unavailable: {error}")
                } else {
                    "No Hue devices found. Pair and refresh in Connection settings.".to_string()
                };
                menu_cards.push((
                    "2-hue-bridge-placeholder".into(),
                    widget::container(widget::text::caption(note))
                        .padding([spacing.space_xs, spacing.space_s])
                        .width(cosmic::iced::Length::Fill)
                        .into(),
                ));
            }
            menu_cards.retain(|(key, _)| {
                let element = if key == "temperatures" {
                    "temperatures"
                } else if key == "0-summary" {
                    "summary"
                } else if key == "1-weather" {
                    "weather"
                } else if key == "bandwidth" {
                    "internet-bandwidth"
                } else if key.starts_with("2-") {
                    "devices"
                } else if key.starts_with("3-") {
                    "total-power-output"
                } else if key.starts_with("5-") {
                    "history"
                } else {
                    "devices"
                };
                !self
                    .settings
                    .hidden_menu_elements
                    .iter()
                    .any(|hidden| hidden == element)
            });
            // Sort all device types in one list; numeric sorting keeps
            // unsupported/missing measurements at the end in either direction.
            menu_cards.sort_by(|(left, _), (right, _)| {
                let section = |key: &str| {
                    if key == "temperatures" {
                    "temperatures"
                } else if key == "0-summary" {
                        "summary"
                    } else if key == "1-weather" {
                        "weather"
                    } else if key == "bandwidth" {
                        "internet-bandwidth"
                    } else if key.starts_with("2-") {
                        "devices"
                    } else if key.starts_with("3-") {
                        "total-power-output"
                    } else if key.starts_with("5-") {
                        "history"
                    } else {
                        "devices"
                    }
                };
                let section_position = |key: &str| {
                    self.settings
                        .menu_order
                        .iter()
                        .position(|candidate| candidate == section(key))
                        .unwrap_or(usize::MAX)
                };
                section_position(left)
                    .cmp(&section_position(right))
                    .then_with(|| {
                        if !left.starts_with("2-") || !right.starts_with("2-") {
                            return std::cmp::Ordering::Equal;
                        }
                        let inactive = |key: &str| key.starts_with("2-inactive-");
                        let inactive_cmp = inactive(left).cmp(&inactive(right));
                        if inactive_cmp != std::cmp::Ordering::Equal {
                            return inactive_cmp;
                        }
                        let (
                            Some((left_name, left_power, left_temperature)),
                            Some((right_name, right_power, right_temperature)),
                        ) = (
                            device_sort_metadata.get(left),
                            device_sort_metadata.get(right),
                        )
                        else {
                            return std::cmp::Ordering::Equal;
                        };
                        let descending = self.settings.device_sort_descending;
                        match self.settings.device_sort.as_str() {
                            "name" => {
                                let cmp = left_name.cmp(right_name);
                                if descending { cmp.reverse() } else { cmp }
                            }
                            "power" => compare_optional_device_values(
                                *left_power,
                                *right_power,
                                descending,
                            )
                            .then_with(|| left_name.cmp(right_name)),
                            "temperature" => compare_optional_device_values(
                                *left_temperature,
                                *right_temperature,
                                descending,
                            )
                            .then_with(|| left_name.cmp(right_name)),
                            _ => device_order_position(
                                &self.settings.device_order,
                                left.strip_prefix("2-").unwrap_or(left),
                            )
                            .cmp(&device_order_position(
                                &self.settings.device_order,
                                right.strip_prefix("2-").unwrap_or(right),
                            )),
                        }
                    })
            });
            let device_count = menu_cards
                .iter()
                .filter(|(key, _)| key.starts_with("2-") && key != "2-hue-bridge-placeholder")
                .count();
            let inactive_count = menu_cards
                .iter()
                .filter(|(key, _)| key.starts_with("2-inactive-"))
                .count();
            let mut device_section_started = false;
            let mut inactive_section_started = false;
            // Record the actual child index of each top-level section header.
            let mut device_cards: Vec<cosmic::Element<'_, Message>> = Vec::new();
            let devices_collapsed = self.settings.collapsed_menu_sections.contains("devices");
            for (index, (key, card)) in menu_cards.into_iter().enumerate() {
                if menu_card_needs_divider(
                    index,
                    &key,
                    device_section_started,
                    devices_collapsed,
                ) {
                    device_cards.push(widget::divider::horizontal::default().into());
                }
                if key.starts_with("2-") {
                    if !device_section_started {
                        let collapsed = self.settings.collapsed_menu_sections.contains("devices");
                        sections.push(SnapPoint::At(vec![0, 0, device_cards.len()]));
                        device_cards.push(popup_section_heading(
                            widget::Row::new()
                                .push(widget::text::body(crate::i18n::tr(
                                    &self.settings.language,
                                    "DEVICES",
                                )))
                                .push(widget::Space::new().width(cosmic::iced::Length::Fill))
                                .push(widget::text::caption(device_count.to_string())),
                            collapsed,
                            Message::ToggleMenuSection("devices".into()),
                        ));
                        if !collapsed {
                            device_cards.push(device_sort_header(
                                &self.settings.device_sort,
                                self.settings.device_sort_descending,
                                &self.settings.temperature_unit,
                                &self.settings.language,
                            ));
                            if let Some(error) = &self.hue_error {
                                device_cards.push(
                                    widget::container(widget::text::caption(format!(
                                        "Hue Bridge: {error}"
                                    )))
                                    .padding([spacing.space_xxs, spacing.space_s]).into(),
                                );
                            } else if let Some(warning) = &self.hue_sensor_warning {
                                device_cards.push(
                                    widget::container(widget::text::caption(warning.clone()))
                                        .padding([spacing.space_xxs, spacing.space_s]).into(),
                                );
                            }
                        }
                        device_section_started = true;
                    }
                    if !self.settings.collapsed_menu_sections.contains("devices") {
                        if key.starts_with("2-inactive-") && !inactive_section_started {
                            device_cards.push(widget::divider::horizontal::default().into());
                            sections.push(SnapPoint::At(vec![0, 0, device_cards.len()]));
                            device_cards.push(
                                    widget::Row::new()
                                        .spacing(spacing.space_xs)
                                        .padding([spacing.space_xs, spacing.space_s])
                                        .width(cosmic::iced::Length::Fill)
                                        .push(
                                            widget::icon::from_name("dialog-warning-symbolic")
                                                .size(16),
                                        )
                                        .push(widget::text::caption(crate::i18n::tr(
                                            &self.settings.language,
                                            "INACTIVE DEVICES",
                                        )))
                                        .push(
                                            widget::Space::new()
                                                .width(cosmic::iced::Length::Fill),
                                        )
                                        .push(widget::text::caption(
                                            inactive_count.to_string(),
                                        )).into(),
                                );
                            inactive_section_started = true;
                        }
                        if key != "2-hue-bridge-placeholder" {
                            sections.push(SnapPoint::At(vec![0, 0, device_cards.len()]));
                        }
                        device_cards.push(card);
                    }
                    continue;
                }
                if key.starts_with("3-") || key.starts_with("4-") || key.starts_with("5-") {
                    // Daily energy contains independently ordered graph/table rows.
                    let index = device_cards.len();
                    sections.push(SnapPoint::At(vec![0, 0, index]));
                    if key == "5-history" && !self.settings.collapsed_menu_sections.contains("daily-energy-history") {
                        sections.push(SnapPoint::Children(vec![0, 0, index, 1, 0]));
                    }
                    device_cards.push(card);
                    continue;
                }
                // Weather owns its disclosure header and forecast controls.
                if key == "1-weather" {
                    let index = device_cards.len();
                    sections.push(SnapPoint::At(vec![0, 0, index]));
                    if self.weather.is_some() && !self.settings.collapsed_menu_sections.contains("weather-details") {
                        sections.push(SnapPoint::At(vec![0, 0, index, 2]));
                    }
                    device_cards.push(card);
                    continue;
                }
                let section = match key.as_str() {
                    "temperatures" => ("temperatures", crate::i18n::tr(&self.settings.language, "GROUPS / ROOMS")),
                    "0-summary" => (
                        "summary",
                        crate::i18n::tr(&self.settings.language, "CURRENT POWER"),
                    ),
                    "bandwidth" => (
                        "internet-bandwidth",
                        crate::i18n::tr(&self.settings.language, "INTERNET BANDWIDTH"),
                    ),
                    _ => continue,
                };
                let collapsed = self.settings.collapsed_menu_sections.contains(section.0);
                let collapsed_value = if collapsed {
                    match section.0 {
                        "temperatures" => Some((temperature_summary.join(" · "), None)),
                        "summary" => Some((
                            if self.live.power.has_output { format!("{} W", self.live.power.output_w) } else { "— W".into() },
                            self.live.temperature.map(|value| format_temperature(value, &self.settings.temperature_unit)),
                        )),
                        "internet-bandwidth" => Some((
                            self.internet_bandwidth
                                .as_ref()
                                .map(|bandwidth| {
                                    format!(
                                        "↓{} ↑{}",
                                        format_compact_decimal(
                                            bandwidth.download_bits_per_second as f64
                                                / 1_000_000.0,
                                        ),
                                        format_compact_decimal(
                                            bandwidth.upload_bits_per_second as f64
                                                / 1_000_000.0,
                                        ),
                                    )
                                })
                                .unwrap_or_else(|| "…".to_string()),
                            None,
                        )),
                        _ => None,
                    }
                } else {
                    None
                };
                let heading_row = widget::Row::new()
                    .spacing(spacing.space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::body(section.1))
                    .push(widget::Space::new().width(cosmic::iced::Length::Fill));
                let heading_row = if let Some((power, temperature)) = collapsed_value {
                    let heading_row = heading_row.push(widget::text::body(power));
                    if let Some(temperature) = temperature {
                        heading_row.push(widget::text::body(temperature))
                    } else {
                        heading_row
                    }
                } else {
                    heading_row
                };
                let heading = if section.0 == "summary" {
                    widget::Row::new().align_y(cosmic::iced::Alignment::Center)
                        .width(cosmic::iced::Length::Fill)
                        .push(widget::container(self.device_graph_add_button(crate::device_graph::CURRENT_POWER_KEY))
                            .padding([0, 0, 0, spacing.space_xxxs]))
                        .push(compact_popup_section_heading(heading_row, collapsed, Message::ToggleMenuSection(section.0.into())))
                        .into()
                } else {
                    popup_section_heading(heading_row, collapsed, Message::ToggleMenuSection(section.0.into()))
                };
                let mut section_column = widget::Column::new()
                    .spacing(0)
                    .width(cosmic::iced::Length::Fill)
                    .push(heading);
                if !collapsed {
                    section_column = section_column.push(card);
                }
                let index = device_cards.len();
                sections.push(SnapPoint::At(vec![0, 0, index]));
                if key == "temperatures" && !collapsed {
                    sections.extend(room_sections.iter().map(|&row| SnapPoint::At(vec![0, 0, index, 1, row])));
                }
                device_cards.push(section_column.into());
            }
            let device_list = widget::container(widget::Column::from_vec(device_cards).spacing(0)
                .width(cosmic::iced::Length::Fill))
                .width(cosmic::iced::Length::Fill)
                .class(cosmic::theme::Container::List);
            content = content.push(device_list);
        } else if self.settings.known_devices.is_empty() {
            if self.devices_loading {
                content = content.push(
                    widget::Row::new()
                        .spacing(spacing.space_xs)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(widget::icon::from_name("view-refresh-symbolic").size(16))
                        .push(widget::text::body(crate::i18n::tr(
                            &self.settings.language,
                            "Discovering devices…",
                        ))),
                );
            } else {
                content = content
                    .push(widget::text::body(crate::i18n::tr(
                        &self.settings.language,
                        "No devices found yet.",
                    )))
                    .push(action_button(
                        "view-refresh-symbolic",
                        crate::i18n::tr(&self.settings.language, "Discover devices"),
                        Message::DiscoverDevices,
                    ));
            }
        } else {
            let selected_devices: Vec<_> = self
                .settings.known_devices
                .iter()
                .filter(|device| {
                    self.settings.ains.iter().any(|ain| {
                        crate::fritz::normalize_ain_for_selection(ain)
                            == crate::fritz::normalize_ain_for_selection(&device.ain)
                    })
                })
                .collect();
            if !selected_devices.is_empty() {
                let mut loading_list = widget::Column::new().spacing(spacing.space_xs);
                for device in selected_devices {
                    loading_list = loading_list.push(
                        widget::Row::new()
                            .spacing(spacing.space_s)
                            .align_y(cosmic::iced::Alignment::Center)
                            .push(widget::icon::from_name("computer-symbolic").size(20))
                            .push(
                                widget::Column::new()
                                    .spacing(spacing.space_xxxs)
                                    .width(cosmic::iced::Length::Fill)
                                    .push(widget::text::body(device.name.clone()))
                                    .push(widget::text::caption(crate::i18n::tr(
                                        &self.settings.language,
                                        "Waiting for first reading…",
                                    ))),
                            )
                            .push(widget::icon::from_name("view-refresh-symbolic").size(16)),
                    );
                }
                content = content.push(loading_list);
            } else if !self.settings.ains.is_empty() {
                content = content.push(widget::text::body(crate::i18n::tr(
                    &self.settings.language,
                    "Loading saved devices…",
                )));
            } else {
                content = content.push(widget::text::body(crate::i18n::tr(
                    &self.settings.language,
                    "No devices selected. Select devices in Settings.",
                )));
            }
        }

        if let Some(weather_card) = weather_menu_card.take() {
            content = content.section(weather_card);
        }

        if let Some(error) = &self.error {
            content = content.section(widget::container(error_notice(
                crate::i18n::tr(&self.settings.language, "CONNECTION ERROR"),
                error,
            )).padding([0, spacing.space_s]));
        }
        let (content, indices) = content.finish();
        sections.extend(indices.into_iter().map(|index| SnapPoint::At(vec![index])));
        (content.spacing(spacing.space_s).width(cosmic::iced::Length::Fill).into(), sections)
    }
}
