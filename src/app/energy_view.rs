use super::{Message, keep_value_unit_together};
use super::cache::{DailyEnergy, MenuEnergyCache};
use super::widgets::surface_card;
use crate::energy::{EnergyFlow, LivePower, energy_for_calendar_days, energy_input_output_ratio_percent, has_input_device, input_display_power_w};
use crate::fritz::FritzSettings;
use cosmic::iced::Alignment;
use cosmic::widget;
use std::collections::HashSet;
use std::collections::BTreeMap;

pub(super) fn grid_import_summary(language: &str, values: &BTreeMap<chrono::NaiveDate, f64>) -> cosmic::Element<'static, Message> {
    let today = chrono::Local::now().date_naive();
    let display = |date| values.get(&date).map(|wh| format!("{wh:.0} Wh")).unwrap_or_else(|| "—".into());
    widget::Column::new().spacing(4).width(cosmic::iced::Length::Fill)
        .push(widget::Row::new().spacing(10).width(cosmic::iced::Length::Fill)
            .push(aligned_daily_power_metric(language, "TODAY GRID IMPORT", display(today), Alignment::Start))
            .push(aligned_daily_power_metric(language, "Y'DAY GRID IMPORT", display(today - chrono::Duration::days(1)), Alignment::Center))
            .push(aligned_daily_power_metric(language, "DAY BEFORE Y'DAY GRID IMPORT", display(today - chrono::Duration::days(2)), Alignment::End)))
        .into()
}

/// Device-provided daily energy replaces notebook-derived estimates per
/// device and calendar day, never in addition to them. This avoids double
/// counting and preserves local fallback for devices without energy history.
pub(super) fn menu_energy_values(
    language: &str,
    current_power_w: Option<f64>,
    yesterday_wh: Option<f64>,
    today_wh: Option<f64>,
) -> cosmic::Element<'static, Message> {
    let value_row = |label: &'static str, value: Option<f64>, unit: &'static str| {
        let display = value
            .filter(|value| value.is_finite())
            .map(|value| format!("{value:.0} {unit}"))
            .unwrap_or_else(|| format!("— {unit}"));
        widget::Row::new()
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .push(widget::text::caption(crate::i18n::tr(language, label)).width(cosmic::iced::Length::Fill))
            .push(
                widget::text::title3(keep_value_unit_together(display))
                    .width(cosmic::iced::Length::Fixed(92.0))
                    .align_x(cosmic::iced::Alignment::End),
            )
    };
    widget::Column::new()
        .spacing(4)
        .width(cosmic::iced::Length::Fill)
        .push(value_row("CURRENT", current_power_w, "W"))
        .push(value_row("Y'DAY", yesterday_wh, "Wh"))
        .push(value_row("TODAY", today_wh, "Wh"))
        .into()
}

fn menu_power_flow_summary(
    language: &str,
    data: &LivePowerSummaryData,
) -> cosmic::Element<'static, Message> {
    let display = |value: Option<f64>, unit: &str| {
        value.filter(|v| v.is_finite())
            .map(|v| format!("{v:.0} {unit}"))
            .unwrap_or_else(|| "—".into())
    };
    let spacing = cosmic::theme::spacing();
    let mut content = widget::Column::new().spacing(spacing.space_xs)
        .width(cosmic::iced::Length::Fill);
    if !data.has_input_device {
        content = content.push(daily_power_metric(language, "CURRENT", display(Some(data.current_output_w), "W")));
    }
    let today = chrono::Local::now().date_naive();
    let dates = [
        (0, "TODAY", data.today_input_wh, data.today_output_wh, Alignment::Start),
        (1, "Y'DAY", data.yesterday_input_wh, data.yesterday_output_wh, Alignment::Center),
        (2, "DAY BEFORE Y'DAY", data.previous_input_wh, data.previous_output_wh, Alignment::End),
    ];
    let mut days = widget::Column::new().spacing(spacing.space_xxs)
        .width(cosmic::iced::Length::Fill);
    let mut heading = widget::Row::new().spacing(spacing.space_xs)
        .width(cosmic::iced::Length::Fill)
        .push(widget::Space::new().width(cosmic::iced::Length::FillPortion(1)));
    for (_, label, _, _, alignment) in dates {
        heading = heading.push(widget::text::caption(crate::i18n::tr(language, label))
            .width(cosmic::iced::Length::FillPortion(1))
            .align_x(alignment));
    }
    days = days.push(heading);
    let labels: &[&str] = if data.has_input_device {
        &["SOLAR", "GRID", "SURPLUS", "SOLAR / GRID"]
    } else {
        &["OUTPUT"]
    };
    for &label in labels {
        let mut row = widget::Row::new().spacing(spacing.space_xs)
            .width(cosmic::iced::Length::Fill)
            .align_y(cosmic::iced::Alignment::Center)
            .push(widget::text::caption(crate::i18n::tr(language, label))
                .width(cosmic::iced::Length::FillPortion(1)));
        for (offset, _, input, output, alignment) in dates {
            let value = match label {
                "SOLAR" => display(input, "Wh"),
                "SURPLUS" => display(data.solar_surplus.as_ref()
                    .and_then(|values| values.get(&(today - chrono::Duration::days(offset))).copied()), "Wh"),
                "SOLAR / GRID" => energy_input_output_ratio_percent(input, output)
                    .map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".into()),
                _ => display(output, "Wh"),
            };
            row = row.push(widget::text::body(keep_value_unit_together(value))
                .width(cosmic::iced::Length::FillPortion(1))
                .align_x(alignment));
        }
        days = days.push(row);
    }
    content.push(days).into()
}

/// Two rows by three columns for the overview's daily energy figures.
pub(super) fn daily_power_metric(language: &str, label: &'static str, value: String) -> cosmic::Element<'static, Message> {
    aligned_daily_power_metric(language, label, value, Alignment::Start)
}

fn aligned_daily_power_metric(
    language: &str,
    label: &'static str,
    value: String,
    alignment: Alignment,
) -> cosmic::Element<'static, Message> {
    widget::container(
        widget::Column::new()
            .spacing(5)
            .width(cosmic::iced::Length::Fill)
            .push(widget::text::caption(crate::i18n::tr(language, label))
                .width(cosmic::iced::Length::Fill)
                .align_x(alignment))
            .push(widget::text::title2(keep_value_unit_together(value))
                .width(cosmic::iced::Length::Fill)
                .align_x(alignment)),
    )
    .width(cosmic::iced::Length::FillPortion(1))
    .padding([6, 4])
    .into()
}

pub(super) fn daily_power_metrics_grid(
    language: &str,
    today_input_wh: Option<f64>,
    today_output_wh: Option<f64>,
    yesterday_input_wh: Option<f64>,
    yesterday_output_wh: Option<f64>,
    has_input_device: bool,
) -> cosmic::Element<'static, Message> {
    let energy_display = |value: Option<f64>| {
        value
            .filter(|value| value.is_finite())
            .map(|value| format!("{value:.0} Wh"))
            .unwrap_or_else(|| "— Wh".to_string())
    };
    if !has_input_device {
        return widget::Column::new()
            .spacing(10)
            .width(cosmic::iced::Length::Fill)
            .push(daily_power_metric(
                language,
                "TODAY OUTPUT",
                energy_display(today_output_wh),
            ))
            .push(widget::divider::horizontal::default())
            .push(daily_power_metric(
                language,
                "Y'DAY OUTPUT",
                energy_display(yesterday_output_wh),
            ))
            .into();
    }
    let percent_display = |input: Option<f64>, output: Option<f64>| {
        energy_input_output_ratio_percent(input, output)
            .map(|value| format!("{value:.1}%"))
            .unwrap_or_else(|| "—".to_string())
    };
    let today = widget::Row::new()
        .spacing(10)
        .width(cosmic::iced::Length::Fill)
        .push(daily_power_metric(
                language,
            "TODAY INPUT",
            energy_display(today_input_wh),
        ))
        .push(daily_power_metric(
                language,
            "TODAY OUTPUT",
            energy_display(today_output_wh),
        ))
        .push(daily_power_metric(
                language,
            "TODAY IN / OUT",
            percent_display(today_input_wh, today_output_wh),
        ));
    let yesterday = widget::Row::new()
        .spacing(10)
        .width(cosmic::iced::Length::Fill)
        .push(daily_power_metric(
                language,
            "Y'DAY INPUT",
            energy_display(yesterday_input_wh),
        ))
        .push(daily_power_metric(
                language,
            "Y'DAY OUTPUT",
            energy_display(yesterday_output_wh),
        ))
        .push(daily_power_metric(
                language,
            "Y'DAY IN / OUT",
            percent_display(yesterday_input_wh, yesterday_output_wh),
        ));
    widget::Column::new()
        .spacing(10)
        .width(cosmic::iced::Length::Fill)
        .push(today)
        .push(widget::divider::horizontal::default())
        .push(yesterday)
        .into()
}

/// Append only live Netatmo values not already present in the OpenWeatherMap weather summary.
/// CO₂ is an indoor ventilation indicator, not a complete air quality index.

/// Input energy as a percentage of measured output energy; absent samples or
/// zero output must not be presented as 0%.
pub(super) fn format_daily_energy_percentage(input_wh: Option<f64>, output_wh: Option<f64>) -> String {
    energy_input_output_ratio_percent(input_wh, output_wh)
        .map(|ratio| format!("{ratio:.1}%"))
        .unwrap_or_else(|| "—".to_string())
}

pub(super) fn daily_energy_history_section(
    language: &str,
    history: DailyEnergy,
    collapsed: bool,
    has_input_device: bool,
    grid_import: Option<&BTreeMap<chrono::NaiveDate, f64>>,
) -> cosmic::Element<'static, Message> {
    // The last entry always represents today, including a missing-data day.
    let today_summary = history
        .last()
        .map(|(_, input, output)| {
            if let Some(import) = grid_import {
                import.get(&chrono::Local::now().date_naive()).map(|wh| format!("{wh:.0} Wh")).unwrap_or_else(|| "—".into())
            } else if has_input_device {
                format_daily_energy_percentage(*input, *output)
            } else {
                output
                    .filter(|wh| wh.is_finite())
                    .map(|wh| format!("{wh:.0} Wh"))
                    .unwrap_or_else(|| "—".to_string())
            }
        })
        .unwrap_or_else(|| "—".to_string());
    let mut heading_content = widget::Row::new()
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .push(widget::text::body(crate::i18n::tr(language, "DAILY ENERGY · LAST 7 DAYS")))
        .push(widget::Space::new().width(cosmic::iced::Length::Fill));
    if collapsed {
        heading_content =
            heading_content.push(widget::text::body(format!("{} · {today_summary}", crate::i18n::tr(language, "Today"))));
    }
    let heading = widget::button::custom(
        heading_content.push(
            widget::icon::from_name(if collapsed {
                "go-next-symbolic"
            } else {
                "go-down-symbolic"
            })
            .size(16),
        ),
    )
    .on_press(Message::ToggleMenuSection("daily-energy-history".into()))
    .width(cosmic::iced::Length::Fill)
    .padding([8, 12])
    .class(cosmic::theme::Button::Text);

    let heading_row = widget::Row::new()
        .width(cosmic::iced::Length::Fill)
        .align_y(cosmic::iced::Alignment::Center)
        .push(heading);
    let mut section = widget::Column::new()
        .spacing(0)
        .width(cosmic::iced::Length::Fill)
        .push(heading_row);
    if !collapsed {
        let value_width = cosmic::iced::Length::FillPortion(2);
        let mut header = widget::Row::new()
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .padding([4, 12])
            .push(widget::text::caption(crate::i18n::tr(language, "DAY")).width(cosmic::iced::Length::FillPortion(3)));
        if has_input_device {
            header = header.push(widget::text::caption(crate::i18n::tr(language, "SOLAR INPUT")).width(value_width).align_x(cosmic::iced::Alignment::End));
        }
        header = header.push(widget::text::caption(crate::i18n::tr(language, if grid_import.is_some() { "HOME USE" } else { "GRID USE" })).width(value_width).align_x(cosmic::iced::Alignment::End));
        if grid_import.is_some() {
            header = header.push(widget::text::caption(crate::i18n::tr(language, "GRID IMPORT")).width(value_width).align_x(cosmic::iced::Alignment::End));
        }
        if has_input_device {
            header = header.push(
                widget::text::caption(crate::i18n::tr(language, "IN / OUT %"))
                    .width(cosmic::iced::Length::FillPortion(2))
                    .align_x(cosmic::iced::Alignment::End),
            );
        }
        let mut rows = widget::Column::new()
            .spacing(2)
            .push(header)
            .push(widget::divider::horizontal::default());
        for (date, solar_wh, grid_wh) in history.into_iter().rev() {
            let date_label = if date == chrono::Local::now().date_naive() {
                crate::i18n::tr(language, "Today").to_string()
            } else {
                crate::i18n::system_date(date)
            };
            let format_wh = |value: Option<f64>| {
                value
                    .map(|wh| format!("{wh:.0} Wh"))
                    .unwrap_or_else(|| "—".into())
            };
            let mut row = widget::Row::new()
                .spacing(8)
                .align_y(cosmic::iced::Alignment::Center)
                .padding([3, 12])
                .push(widget::text::body(date_label).width(cosmic::iced::Length::FillPortion(3)));
            if has_input_device {
                row = row.push(widget::text::body(keep_value_unit_together(format_wh(solar_wh))).width(value_width).align_x(cosmic::iced::Alignment::End));
            }
            row = row.push(widget::text::body(keep_value_unit_together(format_wh(grid_wh))).width(value_width).align_x(cosmic::iced::Alignment::End));
            if let Some(values) = grid_import {
                row = row.push(widget::text::body(keep_value_unit_together(format_wh(values.get(&date).copied()))).width(value_width).align_x(cosmic::iced::Alignment::End));
            }
            if has_input_device {
                row = row.push(
                    widget::text::body(format_daily_energy_percentage(solar_wh, grid_wh))
                        .width(cosmic::iced::Length::FillPortion(2))
                        .align_x(cosmic::iced::Alignment::End),
                );
            }
            rows = rows.push(row);
        }
        section = section.push(rows);

    }
    section.into()
}


pub(super) fn power_metrics_row(
    language: &str,
    low_label: &'static str,
    high_label: &'static str,
    now_label: &'static str,
    low: String,
    high: String,
    now: String,
) -> cosmic::Element<'static, Message> {
    widget::Row::new()
        .spacing(10)
        .width(cosmic::iced::Length::Fill)
        .push(daily_power_metric(language, low_label, low))
        .push(daily_power_metric(language, high_label, high))
        .push(daily_power_metric(language, now_label, now))
        .into()
}

pub(super) fn energy_flow_label(language: &str, label: &'static str) -> &'static str {
    crate::i18n::tr(language, label)
}

pub(super) fn energy_flow_animation_glyph(frame: u8, reverse: bool) -> &'static str {
    const FORWARD: [&str; 4] = ["● · · →", "· ● · →", "· · ● →", "· · · →"];
    const REVERSE: [&str; 4] = ["← · · ●", "← · ● ·", "← ● · ·", "← · · ·"];
    let index = usize::from(frame % 4);
    if reverse {
        REVERSE[index]
    } else {
        FORWARD[index]
    }
}

/// Share of current household demand, not of solar generation.
pub(super) fn home_power_share(value: i64, consumption: i64) -> String {
    if consumption <= 0 {
        return "—".into();
    }
    format!("{:.0}%", 100.0 * value.clamp(0, consumption) as f64 / consumption as f64)
}

pub(super) fn energy_flow_overview(
    flow: Option<EnergyFlow>,
    animation_frame: u8,
    language: &str,
    uncompensated_export: bool,
) -> Option<cosmic::Element<'static, Message>> {
    let flow = flow?;
    let import_active = flow.grid_import_w > 0;
    let export_active = flow.grid_export_w > 0;
    let grid_value = if import_active {
        flow.grid_import_w
    } else {
        flow.grid_export_w
    };

    let node = |icon: widget::icon::Named, label: &'static str, value: i64| {
        widget::Column::new()
            .spacing(3)
            .width(cosmic::iced::Length::Fill)
            .align_x(cosmic::iced::Alignment::Center)
            .push(icon.size(28))
            .push(widget::text::caption(energy_flow_label(language, label)))
            .push(widget::text::body(keep_value_unit_together(format!(
                "{value} W"
            ))))
    };
    let flow_path = |glyph: &'static str, label: &'static str, value: String| {
        widget::Column::new()
            .spacing(2)
            .width(cosmic::iced::Length::Fixed(76.0))
            .align_x(cosmic::iced::Alignment::Center)
            .push(widget::text::body(glyph).size(13))
            .push(widget::text::caption(energy_flow_label(language, label)))
            .push(widget::text::caption(value))
    };

    let solar_glyph = if flow.solar_to_home_w > 0 {
        energy_flow_animation_glyph(animation_frame, false)
    } else {
        "—"
    };
    let grid_glyph = if import_active {
        energy_flow_animation_glyph(animation_frame, true)
    } else if export_active && !uncompensated_export {
        energy_flow_animation_glyph(animation_frame, false)
    } else {
        "—"
    };
    let balance_label = if import_active {
        format!(
            "{}: {} W",
            energy_flow_label(language, "After solar"),
            flow.grid_import_w
        )
    } else if export_active {
        format!(
            "{}: {} W",
            energy_flow_label(language, "Grid export"),
            flow.grid_export_w
        )
    } else {
        format!("{}: 0 W", energy_flow_label(language, "After solar"))
    };

    let content = widget::Column::new()
        .spacing(8)
        .width(cosmic::iced::Length::Fill)
        .push(widget::text::caption(energy_flow_label(
            language,
            "ENERGY FLOW",
        )))
        .push(
            widget::Row::new()
                .spacing(2)
                .width(cosmic::iced::Length::Fill)
                .align_y(cosmic::iced::Alignment::Center)
                .push(node(
                    widget::icon::from_name("weather-clear-symbolic"),
                    "Solar",
                    flow.solar_generation_w,
                ))
                .push(flow_path(
                    solar_glyph,
                    "Self-consumed",
                    home_power_share(flow.solar_to_home_w, flow.consumption_w),
                ))
                .push(node(widget::icon::from_name("go-home-symbolic"), "Home", flow.consumption_w))
                .push(flow_path(grid_glyph, energy_flow_label(language, "Grid import"),
                    home_power_share(flow.grid_import_w, flow.consumption_w)))
                .push(node(widget::icon::from_name("power-plug-symbolic").fallback(Some(widget::icon::IconFallback::Names(vec!["network-server-symbolic".into()]))), "Grid", grid_value)),
        )
        .push(
            widget::container(widget::text::body(balance_label))
                .width(cosmic::iced::Length::Fill)
                .padding([6, 8])
                .class(cosmic::theme::Container::Background),
        );
    Some(surface_card(content.into(), 12))
}

pub(super) struct LivePowerSummaryData {
    pub(super) energy_flow: Option<cosmic::Element<'static, Message>>,
    pub(super) current_output_w: f64,
    pub(super) today_input_wh: Option<f64>,
    pub(super) today_output_wh: Option<f64>,
    pub(super) yesterday_input_wh: Option<f64>,
    pub(super) yesterday_output_wh: Option<f64>,
    pub(super) previous_input_wh: Option<f64>,
    pub(super) previous_output_wh: Option<f64>,
    pub(super) has_input_device: bool,
    pub(super) grid_import: Option<cosmic::Element<'static, Message>>,
    pub(super) solar_surplus: Option<BTreeMap<chrono::NaiveDate, f64>>,
}
pub(super) fn live_power_summary(language: &str, data: LivePowerSummaryData) -> cosmic::Element<'static, Message> {
    let mut content = widget::Column::new().spacing(8).width(cosmic::iced::Length::Fill);
    let mut data = data;
    if let Some(flow) = data.energy_flow.take() { content = content.push(flow); }
    content = content.push(menu_power_flow_summary(language, &data));
    if let Some(grid_import) = data.grid_import { content = content.push(grid_import); }
    surface_card(content.into(), 14)
}

pub(super) fn total_power_overview(
    power: LivePower,
    settings: &FritzSettings,
    collapsed_sections: &HashSet<String>,
    grid_import: Option<&BTreeMap<chrono::NaiveDate, f64>>,
    cache: &MenuEnergyCache,
) -> Vec<(String, cosmic::Element<'static, Message>)> {
    let current_output = if power.has_output { format!("{} W", power.output_w) } else { "— W".into() };
    let current_input = if power.has_input { format!("{} W", input_display_power_w(power.input_w)) } else { "— W".into() };
    // One consistent large-value layout: daily energy first, then two
    // three-column rows combining historical range with current power.
    let collapsed = collapsed_sections.contains("total-power-overview");
    // Only build the expanded overview when visible.
    let has_input = has_input_device(settings);
    let content = (!collapsed).then(|| {
        let (output_low_label, output_high_label, input_low_label, input_high_label) =
            cache.ranges.read("overview").unwrap_or_else(|| ("— W".into(), "— W".into(), "— W".into(), "— W".into()));
        let daily = cache.daily.read("all").unwrap_or_default();
        let today = chrono::Local::now().date_naive();
        let (output_yesterday_wh, output_today_wh) = energy_for_calendar_days(&daily, today, false);
        let (input_yesterday_wh, input_today_wh) = energy_for_calendar_days(&daily, today, true);
        let mut content = widget::Column::new()
            .spacing(10)
            .width(cosmic::iced::Length::Fill)
            .push(daily_power_metrics_grid(
                &settings.language,
                input_today_wh,
                output_today_wh,
                input_yesterday_wh,
                output_yesterday_wh,
                has_input,
            ))
            .push(widget::divider::horizontal::default())
            .push(power_metrics_row(
                &settings.language,
                "OUTPUT LOW",
                "OUTPUT HIGH",
                "NOW OUTPUT",
                output_low_label,
                output_high_label,
                current_output.clone(),
            ));
        if let Some(import) = grid_import {
            content = content.push(widget::divider::horizontal::default()).push(grid_import_summary(&settings.language, import));
        }
        if has_input {
            content = content.push(power_metrics_row(
                &settings.language,
                "INPUT LOW",
                "INPUT HIGH",
                "NOW INPUT",
                input_low_label,
                input_high_label,
                current_input.clone(),
            ));
        }
        content
    });
    // Match the other collapsed popup sections: one full-width disclosure
    // button containing the title, trailing live summary, and chevron.
    let mut heading_content = widget::Row::new()
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .push(widget::text::body(crate::i18n::tr(&settings.language, if has_input {
            "TOTAL POWER INPUT & OUTPUT"
        } else {
            "TOTAL POWER OUTPUT"
        })))
        .push(widget::Space::new().width(cosmic::iced::Length::Fill));
    if collapsed {
        if has_input {
            heading_content = heading_content.push(widget::text::body(format!(
                "IN {}",
                keep_value_unit_together(current_input)
            )));
        }
        heading_content = heading_content.push(widget::text::body(format!(
            "OUT {}",
            keep_value_unit_together(current_output)
        )));
    }
    let heading = widget::button::custom(
        heading_content.push(
            widget::icon::from_name(if collapsed {
                "go-next-symbolic"
            } else {
                "go-down-symbolic"
            })
            .size(16),
        ),
    )
    .on_press(Message::ToggleMenuSection("total-power-overview".into()))
    .width(cosmic::iced::Length::Fill)
    .padding([8, 12])
    .class(cosmic::theme::Button::Text);
    let heading_row = widget::Row::new()
        .width(cosmic::iced::Length::Fill)
        .align_y(cosmic::iced::Alignment::Center)
        .push(heading);
    let mut section = widget::Column::new()
        .spacing(0)
        .width(cosmic::iced::Length::Fill)
        .push(heading_row);
    if let Some(content) = content {
        section = section.push(widget::container(content).padding([8, 12]));
    }
    vec![("3-total-power-overview".to_string(), section.into())]
}
