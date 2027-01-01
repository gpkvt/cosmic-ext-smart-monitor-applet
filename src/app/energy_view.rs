use super::{Message, keep_value_unit_together};
use super::widgets::{graph_section_heading, device_detail_grid, popup_section_content};
use super::cache::{DailyEnergy, MenuEnergyCache};
use crate::energy::{EnergyFlow, LivePower, energy_input_output_ratio_percent, has_input_device, input_display_power_w};
use crate::fritz::FritzSettings;
use cosmic::iced::{Alignment, Color, Length, Point, Rectangle, mouse};
use cosmic::widget::{self, canvas};
use std::collections::HashSet;
use std::collections::BTreeMap;
use chrono::Datelike;

pub(super) fn parse_energy_price(value: &str) -> Option<f64> {
    let normalized = value.trim().replace(',', ".");
    let price = normalized.parse::<f64>().ok()?;
    (price.is_finite() && (0.0..=10_000.0).contains(&price)).then_some(price)
}

fn format_energy_cost(value: Option<f64>, currency: &str) -> String {
    value.filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| format!("{}{value:.2}", if currency.trim().is_empty() { "€" } else { currency.trim() }))
        .unwrap_or_else(|| "—".into())
}

pub(super) fn seven_day_average(values: &BTreeMap<chrono::NaiveDate, f64>, today: chrono::NaiveDate) -> Option<f64> {
    let known: Vec<_> = (0..7)
        .filter_map(|offset| values.get(&(today - chrono::Duration::days(offset))))
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

pub(super) fn grid_import_summary(language: &str, values: &BTreeMap<chrono::NaiveDate, f64>) -> cosmic::Element<'static, Message> {
    let today = chrono::Local::now().date_naive();
    let display = |date| values.get(&date).map(|wh| format!("{wh:.0} Wh")).unwrap_or_else(|| "—".into());
    let average = seven_day_average(values, today).map(|wh| format!("{wh:.0} Wh")).unwrap_or_else(|| "—".into());
    widget::Column::new().spacing(4).width(cosmic::iced::Length::Fill)
        .push(widget::Row::new().spacing(10).width(cosmic::iced::Length::Fill)
            .push(aligned_daily_power_metric(language, "TODAY GRID IMPORT", display(today), Alignment::Start))
            .push(aligned_daily_power_metric(language, "Y'DAY GRID IMPORT", display(today - chrono::Duration::days(1)), Alignment::Center))
            .push(aligned_daily_power_metric(language, "7-DAY AVERAGE GRID IMPORT", average, Alignment::End)))
        .into()
}

pub(super) fn financial_period_summary(
    language: &str,
    price: Option<f64>,
    currency: &str,
    imports: &BTreeMap<chrono::NaiveDate, f64>,
    surplus: &BTreeMap<chrono::NaiveDate, f64>,
    solar: &BTreeMap<chrono::NaiveDate, f64>,
) -> cosmic::Element<'static, Message> {
    let Some(price) = price else { return widget::Space::new().into(); };
    let today = chrono::Local::now().date_naive();
    let periods = [
        ("TODAY", today),
        ("THIS MONTH", today.with_day(1).unwrap_or(today)),
        ("THIS YEAR", today.with_ordinal(1).unwrap_or(today)),
    ];
    let money = |wh: Option<f64>| wh.map(|value| format!("≈{}{:.2}", currency, value / 1000.0 * price)).unwrap_or_else(|| "—".into());
    let spacing = cosmic::theme::spacing();
    let mut rows = widget::Column::new().spacing(spacing.space_xs).width(Length::Fill);
    rows = rows.push(widget::text::caption(crate::i18n::tr(language, "FINANCIAL SUMMARY")))
        .push(widget::Row::new().spacing(spacing.space_xs).width(Length::Fill)
            .push(widget::Space::new().width(Length::FillPortion(1)))
            .push(widget::text::caption(crate::i18n::tr(language, "GRID COST")).width(Length::FillPortion(1)).align_x(Alignment::End))
            .push(widget::text::caption(crate::i18n::tr(language, "SOLAR SAVINGS")).width(Length::FillPortion(1)).align_x(Alignment::End))
            .push(widget::text::caption(crate::i18n::tr(language, "SURPLUS VALUE")).width(Length::FillPortion(1)).align_x(Alignment::End)));
    for (label, first) in periods {
        let dates = (0..=today.signed_duration_since(first).num_days()).map(|offset| first + chrono::Duration::days(offset)).collect::<Vec<_>>();
        let sum = |values: &BTreeMap<chrono::NaiveDate, f64>| {
            let known: Vec<_> = dates.iter().filter_map(|date| values.get(date).copied()).collect();
            (!known.is_empty()).then(|| known.into_iter().sum::<f64>())
        };
        let cost = money(sum(imports));
        let self_consumed = {
            let known: Vec<_> = dates.iter().filter_map(|date| Some((*solar.get(date)?, *surplus.get(date)?))).collect();
            (!known.is_empty()).then(|| known.into_iter().map(|(generation, exported)| (generation - exported).max(0.0)).sum::<f64>())
        };
        let saved = money(self_consumed);
        let wasted = money(sum(surplus));
        rows = rows.push(widget::Row::new().spacing(spacing.space_xs).width(Length::Fill)
            .push(widget::text::caption(crate::i18n::tr(language, label)).width(Length::FillPortion(1)))
            .push(widget::text::body(cost).width(Length::FillPortion(1)).align_x(Alignment::End))
            .push(widget::text::body(saved).width(Length::FillPortion(1)).align_x(Alignment::End))
            .push(widget::text::body(wasted).width(Length::FillPortion(1)).align_x(Alignment::End)));
    }
    popup_section_content(rows)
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
    let metric = |label: &'static str, value: Option<f64>, unit: &'static str| {
        let display = value
            .filter(|value| value.is_finite())
            .map(|value| format!("{value:.0} {unit}"))
            .unwrap_or_else(|| format!("— {unit}"));
        (crate::i18n::tr(language, label).to_string(), keep_value_unit_together(display))
    };
    device_detail_grid(vec![
        metric("CURRENT", current_power_w, "W"),
        metric("Y'DAY", yesterday_wh, "Wh"),
        metric("TODAY", today_wh, "Wh"),
    ])
}

fn menu_power_flow_summary(
    language: &str,
    data: &LivePowerSummaryData,
) -> cosmic::Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let mut content = widget::Column::new().spacing(spacing.space_xs)
        .width(cosmic::iced::Length::Fill);
    if !data.has_input_device {
        let current = if data.current_output_w.is_finite() {
            format!("{:.0} W", data.current_output_w)
        } else {
            "—".into()
        };
        content = content.push(daily_power_metric(language, "CURRENT", current));
    }
    let today = chrono::Local::now().date_naive();
    let surplus = data.has_input_device.then(|| {
        let values = data.solar_surplus.as_ref();
        [
            values.and_then(|values| values.get(&today).copied()),
            values.and_then(|values| values.get(&(today - chrono::Duration::days(1))).copied()),
            values.and_then(|values| seven_day_average(values, today)),
        ]
    });
    let grid_cost = data.energy_price_per_kwh.and_then(|price| data.grid_import_wh.map(|imports| {
        imports.map(|wh| wh.map(|wh| wh / 1000.0 * price))
    }));
    content.push(daily_power_metrics_grid(
        language,
        [
            (data.today_input_wh, data.today_output_wh),
            (data.yesterday_input_wh, data.yesterday_output_wh),
            (data.average_input_wh, data.average_output_wh),
        ],
        data.has_input_device,
        surplus,
        grid_cost,
        &data.energy_currency,
    )).into()
}

fn daily_power_metrics_grid(
    language: &str,
    dates: [(Option<f64>, Option<f64>); 3],
    has_input_device: bool,
    solar_surplus: Option<[Option<f64>; 3]>,
    grid_cost: Option<[Option<f64>; 3]>,
    currency: &str,
) -> cosmic::Element<'static, Message> {
    let columns = ["TODAY", "Y'DAY", "7-DAY AVERAGE"];
    let display = |value: Option<f64>| {
        value.filter(|v| v.is_finite())
            .map(|v| format!("{v:.0} Wh"))
            .unwrap_or_else(|| "—".into())
    };
    let spacing = cosmic::theme::spacing();
    let mut heading = widget::Row::new().spacing(spacing.space_xs)
        .width(cosmic::iced::Length::Fill)
        .push(widget::Space::new().width(cosmic::iced::Length::FillPortion(1)));
    for label in columns {
        heading = heading.push(widget::text::caption(crate::i18n::tr(language, label))
            .width(cosmic::iced::Length::FillPortion(1))
            .align_x(Alignment::End));
    }
    let mut days = widget::Column::new().spacing(spacing.space_xxs)
        .width(cosmic::iced::Length::Fill)
        .push(heading);
    let value_row = |label: &'static str, values: [String; 3]| {
        let mut row = widget::Row::new().spacing(spacing.space_xs)
            .width(cosmic::iced::Length::Fill)
            .align_y(Alignment::Center)
            .push(widget::text::caption(crate::i18n::tr(language, label))
                .width(cosmic::iced::Length::FillPortion(1)));
        for value in values {
            row = row.push(widget::text::body(keep_value_unit_together(value))
                .width(cosmic::iced::Length::FillPortion(1))
                .align_x(Alignment::End));
        }
        row
    };
    if has_input_device {
        days = days.push(value_row("SOLAR", dates.map(|(input, _)| display(input))));
    }
    days = days.push(value_row(
        if has_input_device { "GRID" } else { "OUTPUT" },
        dates.map(|(_, output)| display(output)),
    ));
    if let Some(surplus) = solar_surplus {
        days = days.push(value_row("SURPLUS", surplus.map(display)));
    }
    if let Some(costs) = grid_cost {
        days = days.push(value_row("GRID COST", costs.map(|cost| format_energy_cost(cost, currency))));
    }
    if has_input_device {
        days = days.push(value_row("SOLAR / GRID", dates.map(|(input, output)| {
            format_daily_energy_percentage(input, output)
        })));
    }
    days.into()
}

/// A metric tile with the default leading alignment.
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
    settings: &FritzSettings,
    history: DailyEnergy,
    sort: (&str, bool),
    collapsed: bool,
    has_input_device: bool,
    grid_import: Option<&BTreeMap<chrono::NaiveDate, f64>>,
    solar_surplus: Option<&BTreeMap<chrono::NaiveDate, f64>>,
    older_solar: &BTreeMap<chrono::NaiveDate, f64>,
    graph_button: cosmic::Element<'static, Message>,
    group_history: Vec<(String, Vec<(chrono::NaiveDate, Option<f64>, Option<f64>)>)>,
    selected_date: Option<chrono::NaiveDate>,
    custom_graphs: Option<cosmic::Element<'static, Message>>,
) -> cosmic::Element<'static, Message> {
    let language = &settings.language;
    let today = chrono::Local::now().date_naive();
    let totals = |date| history.iter().find(|(day, _, _)| *day == date)
        .map(|(_, input, output)| (*input, *output)).unwrap_or_default();
    let import_label = |date, solar, home| {
        super::daily_graphs::grid_value(solar, home, grid_import.and_then(|values| values.get(&date).copied()))
            .map(|value| value.label(false)).unwrap_or_else(|| "—".into())
    };
    let (today_input, today_output) = totals(today);
    let today_summary = {
            let input = today_input;
            let output = today_output;
            if grid_import.is_some() {
                import_label(today, input, output)
            } else if has_input_device {
                format_daily_energy_percentage(input, output)
            } else {
                output
                    .filter(|wh| wh.is_finite())
                    .map(|wh| format!("{wh:.0} Wh"))
                    .unwrap_or_else(|| "—".to_string())
            }
        };
    let mut heading_content = widget::Row::new()
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .push(widget::text::body(crate::i18n::tr(language, "DAILY ENERGY · LAST 7 DAYS")))
        .push(widget::Space::new().width(cosmic::iced::Length::Fill));
    if collapsed {
        heading_content =
            heading_content.push(widget::text::body(format!("{} · {today_summary}", crate::i18n::tr(language, "Today"))));
    }
    let mut section = widget::Column::new()
        .spacing(0)
        .width(cosmic::iced::Length::Fill)
        .push(graph_section_heading(graph_button, heading_content, collapsed,
            Message::ToggleMenuSection("daily-energy-history".into()),
        ));
    if !collapsed {
        let value_width = cosmic::iced::Length::FillPortion(2);
        let sort_button = |label, column, width, left| super::widgets::table_sort_button(
            crate::i18n::tr(language, label), column, sort, width, left, Message::SortTable("daily", column));
        let mut header = widget::Row::new()
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .padding([2, 0])
            .push(sort_button("DAY", "date", cosmic::iced::Length::FillPortion(3), true));
        if has_input_device {
            header = header.push(sort_button("SOLAR INPUT", "solar", value_width, false));
        }
        header = header.push(sort_button(if grid_import.is_some() { "HOME USE" } else { "GRID USE" }, "home", value_width, false));
        if grid_import.is_some() {
            header = header.push(sort_button("GRID IMPORT", "grid", value_width, false));
        }
        if has_input_device {
            header = header.push(
                sort_button("IN / OUT %", "ratio", value_width, false),
            );
        }
        let mut rows = widget::Column::new()
            .spacing(2)
            .push(header)
            .push(widget::divider::horizontal::default());
        let mut dates: Vec<_> = (0..7).map(|offset| today - chrono::Duration::days(offset)).collect();
        if sort.0 == "date" {
            dates.sort_by(|a, b| if sort.1 { b.cmp(a) } else { a.cmp(b) });
        } else if !sort.0.is_empty() {
            let value = |date| {
                let (solar, home) = totals(date);
                match sort.0 {
                    "solar" => solar,
                    "home" => home,
                    "grid" => super::daily_graphs::grid_value(solar, home, grid_import.and_then(|v| v.get(&date).copied())).map(|v| v.value),
                    "ratio" => energy_input_output_ratio_percent(solar, home),
                    _ => None,
                }
            };
            dates.sort_by(|a, b| super::device_list::compare_optional_device_values(value(*a), value(*b), sort.1));
        }
        for date in dates {
            let (solar_wh, grid_wh) = totals(date);
            let date_label = if date == today {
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
                .padding([3, 0])
                .push(widget::text::body(date_label).width(cosmic::iced::Length::FillPortion(3)));
            if has_input_device {
                row = row.push(widget::text::body(keep_value_unit_together(format_wh(solar_wh))).width(value_width).align_x(cosmic::iced::Alignment::End));
            }
            row = row.push(widget::text::body(keep_value_unit_together(format_wh(grid_wh))).width(value_width).align_x(cosmic::iced::Alignment::End));
            if grid_import.is_some() {
                row = row.push(widget::text::body(keep_value_unit_together(import_label(date, solar_wh, grid_wh))).width(value_width).align_x(cosmic::iced::Alignment::End));
            }
            if has_input_device {
                row = row.push(
                    widget::text::body(format_daily_energy_percentage(solar_wh, grid_wh))
                        .width(cosmic::iced::Length::FillPortion(2))
                        .align_x(cosmic::iced::Alignment::End),
                );
            }
            rows = rows.push(
                widget::button::custom(row)
                    .on_press(Message::SelectDailyEnergyDate(date))
                    .width(cosmic::iced::Length::Fill)
                    .padding([3, 0])
                    .class(cosmic::theme::Button::Text),
            );
            if selected_date == Some(date) {
                let mut detail_rows = widget::Column::new().spacing(2)
                    .padding([2, 8])
                    .push(widget::text::caption(crate::i18n::tr(language, "ROOM / GROUP ENERGY")));
                let mut any_group = false;
                for (name, days) in &group_history {
                    let Some((_, input, output)) = days.iter().find(|(day, _, _)| *day == date) else { continue; };
                    let total = input.unwrap_or(0.0) + output.unwrap_or(0.0);
                    if total <= 0.0 || !total.is_finite() { continue; }
                    any_group = true;
                    detail_rows = detail_rows.push(widget::Row::new().spacing(8)
                        .push(widget::text::body(name.clone()).width(cosmic::iced::Length::Fill))
                        .push(widget::text::body(keep_value_unit_together(format!("{total:.0} Wh")))
                            .align_x(cosmic::iced::Alignment::End)));
                }
                if !any_group {
                    detail_rows = detail_rows.push(widget::text::caption(crate::i18n::tr(language, "No room/group energy recorded for this day")));
                }
                rows = rows.push(detail_rows);
            }
        }
        section = section.push(super::daily_graphs::daily_items(
            settings, &history, grid_import, solar_surplus, has_input_device, today, older_solar, rows.into(),
        ));
        if let Some(graphs) = custom_graphs { section = section.push(graphs); }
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
        .push(aligned_daily_power_metric(language, low_label, low, Alignment::Start))
        .push(aligned_daily_power_metric(language, high_label, high, Alignment::Center))
        .push(aligned_daily_power_metric(language, now_label, now, Alignment::End))
        .into()
}

// Match the solar, import and export colors in the daily flow chart.
const SOLAR_FLOW: Color = Color { r: 115.0 / 255.0, g: 191.0 / 255.0, b: 105.0 / 255.0, a: 1.0 };
const IMPORT_FLOW: Color = Color { r: 1.0, g: 152.0 / 255.0, b: 48.0 / 255.0, a: 1.0 };
const EXPORT_FLOW: Color = Color { r: 184.0 / 255.0, g: 119.0 / 255.0, b: 217.0 / 255.0, a: 1.0 };
const BATTERY_FLOW: Color = Color { r: 78.0 / 255.0, g: 154.0 / 255.0, b: 210.0 / 255.0, a: 1.0 };

pub(super) const FLOW_ANIMATION_FRAMES: u8 = 8;

/// A fixed-width, direction-aware connector. Only its moving particles
/// change between animation frames; layout and labels remain stationary.
struct FlowConnector {
    frame: u8,
    active: bool,
    reverse: bool,
    color: Color,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for FlowConnector {
    type State = ();

    fn draw(
        &self, _state: &(), renderer: &cosmic::Renderer, theme: &cosmic::Theme,
        bounds: Rectangle, _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let y = bounds.height / 2.0;
        let left = 5.0;
        let right = bounds.width - 5.0;
        if right <= left { return vec![]; }
        let foreground: Color = theme.cosmic().on_bg_color().into();
        let track = if self.active { Color { a: 0.45, ..self.color } }
            else { Color { a: 0.18, ..foreground } };
        frame.stroke(&canvas::Path::line(Point::new(left, y), Point::new(right, y)),
            canvas::Stroke::default().with_color(track).with_width(2.0));
        if self.active {
            let (start, end) = if self.reverse { (right, left) } else { (left, right) };
            let direction = (end - start).signum();
            let tip = end;
            let arrow = canvas::Path::new(|path| {
                path.move_to(Point::new(tip - direction * 5.0, y - 4.0));
                path.line_to(Point::new(tip, y));
                path.line_to(Point::new(tip - direction * 5.0, y + 4.0));
            });
            frame.stroke(&arrow, canvas::Stroke::default().with_color(self.color).with_width(2.0));
            let distance = (end - start).abs() - 8.0;
            if distance > 0.0 {
                let phase = f32::from(self.frame % FLOW_ANIMATION_FRAMES) / f32::from(FLOW_ANIMATION_FRAMES);
                for i in 0..3 {
                    let progress = (phase + i as f32 / 3.0).fract();
                    let x = start + direction * (3.0 + progress * distance);
                    frame.fill(&canvas::Path::circle(Point::new(x, y), 2.5), self.color);
                }
            }
        }
        vec![frame.into_geometry()]
    }
}

fn flow_connector(frame: u8, active: bool, reverse: bool, color: Color) -> cosmic::Element<'static, Message> {
    widget::Canvas::new(FlowConnector { frame, active, reverse, color })
        .width(Length::Fill).height(16).into()
}

/// Share of current household demand, not of solar generation.
fn home_power_share(value: i64, consumption: i64) -> String {
    if consumption <= 0 {
        return "—".into();
    }
    format!("{:.0}%", 100.0 * value.clamp(0, consumption) as f64 / consumption as f64)
}

pub(super) fn energy_flow_overview(
    flow: Option<EnergyFlow>,
    animation_frame: u8,
    language: &str,
    waiting_status: Option<String>,
    battery_enabled: bool,
    battery_step: Option<crate::battery::BatteryStep>,
) -> Option<cosmic::Element<'static, Message>> {
    let tr = |key| crate::i18n::tr(language, key);
    let spacing = cosmic::theme::spacing();
    // Battery charge/discharge is simulated from the previous measurement
    // interval. Reflect that power in the remaining grid flow so the diagram
    // does not show energy being exported/imported and stored/used twice.
    let flow = flow.map(|mut flow| {
        if let Some(power_w) = battery_step.map(|step| step.power_w).filter(|power| power.is_finite()) {
            if power_w < -1.0 {
                flow.grid_export_w = flow.grid_export_w
                    .saturating_sub((-power_w).round() as i64).max(0);
            } else if power_w > 1.0 {
                flow.grid_import_w = flow.grid_import_w
                    .saturating_sub(power_w.round() as i64).max(0);
            }
        }
        flow
    });
    let import_active = flow.as_ref().is_some_and(|f| f.grid_import_w > 0);
    let export_active = flow.as_ref().is_some_and(|f| f.grid_export_w > 0);
    let grid_value = flow.as_ref().map(|f| if import_active { f.grid_import_w } else { f.grid_export_w });

    let node = |icon: widget::icon::Named, label: &'static str, value: Option<i64>| {
        widget::Column::new()
            .spacing(3)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .push(icon.size(28))
            .push(widget::text::caption(tr(label)))
            .push(widget::text::body(keep_value_unit_together(value.map_or_else(|| "— W".to_owned(), |v| format!("{v} W")))))
    };
    let flow_path = |power: Option<i64>, reverse: bool, color: Color, label: &'static str| {
        widget::Column::new()
            .spacing(2)
            .width(Length::Fixed(100.0))
            .align_x(Alignment::Center)
            .push(flow_connector(animation_frame, power.is_some_and(|v| v > 0), reverse, color))
            .push(widget::text::caption(tr(label)))
            .push(widget::text::caption(power.zip(flow.as_ref().map(|f| f.consumption_w)).map_or_else(|| "—".to_owned(), |(p, c)| home_power_share(p, c))))
    };

    let mut content = widget::Column::new()
        .spacing(spacing.space_xs)
        .width(Length::Fill)
        .push(widget::text::caption(tr("ENERGY FLOW")))
        .push(widget::Row::new()
            .spacing(2)
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .push(node(widget::icon::from_name("weather-clear-symbolic"), "Solar", flow.as_ref().map(|f| f.solar_generation_w)))
            .push(flow_path(flow.as_ref().map(|f| f.solar_to_home_w), false, SOLAR_FLOW, "Self-consumed"))
            .push(node(widget::icon::from_name("go-home-symbolic"), "Home", flow.as_ref().map(|f| f.consumption_w)))
            .push(flow_path(flow.as_ref().map(|f| f.grid_import_w), true, IMPORT_FLOW, "Grid import"))
            .push(node(widget::icon::from_name("power-plug-symbolic")
                .fallback(Some(widget::icon::IconFallback::Names(vec!["network-server-symbolic".into()]))), "Grid", grid_value)));
    // Show the simulated battery as a real branch in the live flow:
    // solar surplus enters it while charging; stored energy leaves for the
    // household while discharging. An enabled but not-yet-initialized battery
    // remains visible without inventing a level or power reading.
    if battery_enabled {
        let power_w = battery_step.map(|step| step.power_w)
            .filter(|power| power.is_finite());
        let charging = power_w.is_some_and(|power| power < -1.0);
        let discharging = power_w.is_some_and(|power| power > 1.0);
        let status = if charging {
            crate::i18n::tr(language, "Charging")
        } else if discharging {
            crate::i18n::tr(language, "Discharging")
        } else {
            crate::i18n::tr(language, "Idle")
        };
        let level = battery_step
            .map(|step| step.level_percent)
            .filter(|level| level.is_finite())
            .map(|level| format!("{level:.0}%"))
            .unwrap_or_else(|| "—".into());
        let power = power_w.map(|power| format!("{:.0} W", power.abs()))
            .unwrap_or_else(|| "— W".into());
        let battery_node = || widget::Column::new()
            .spacing(3)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .push(widget::icon::from_name("battery-symbolic").size(28))
            .push(widget::text::caption(tr("Simulated battery")))
            .push(widget::text::body(level.clone()))
            .push(widget::text::caption(format!("{status} · {power}")));

        if charging {
            content = content.push(widget::Row::new()
                .spacing(spacing.space_xs)
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .push(node(widget::icon::from_name("weather-clear-symbolic"), "Solar", flow.as_ref().map(|f| f.solar_generation_w)))
                .push(flow_connector(animation_frame, true, false, BATTERY_FLOW))
                .push(battery_node()));
        } else if discharging {
            content = content.push(widget::Row::new()
                .spacing(spacing.space_xs)
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .push(battery_node())
                .push(flow_connector(animation_frame, true, false, BATTERY_FLOW))
                .push(node(widget::icon::from_name("go-home-symbolic"), "Home", flow.as_ref().map(|f| f.consumption_w))));
        } else {
            content = content.push(widget::Row::new()
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .push(battery_node()));
        }
    }

    // Surplus comes from solar, not the home. The compensation setting
    // affects energy accounting, not the physical direction of live flow.
    if let Some(status) = waiting_status {
        content = content.push(widget::text::caption(status));
    } else if export_active {
        content = content.push(widget::Row::new()
            .spacing(spacing.space_xs)
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .push(widget::text::caption(tr("Solar")))
            .push(flow_connector(animation_frame, true, false, EXPORT_FLOW))
            .push(widget::text::caption(keep_value_unit_together(format!("{}: {} W", tr("Grid export"), flow.as_ref().map_or(0, |f| f.grid_export_w))))));
    } else {
        content = content.push(widget::text::caption(format!("{}: {}", tr("After solar"), flow.as_ref().map_or_else(|| "— W".to_owned(), |f| format!("{} W", f.grid_import_w)))));
    }
    Some(content.into())
}

pub(super) struct LivePowerSummaryData {
    pub(super) energy_flow: Option<cosmic::Element<'static, Message>>,
    pub(super) current_output_w: f64,
    pub(super) today_input_wh: Option<f64>,
    pub(super) today_output_wh: Option<f64>,
    pub(super) yesterday_input_wh: Option<f64>,
    pub(super) yesterday_output_wh: Option<f64>,
    pub(super) average_input_wh: Option<f64>,
    pub(super) average_output_wh: Option<f64>,
    pub(super) has_input_device: bool,
    pub(super) solar_surplus: Option<BTreeMap<chrono::NaiveDate, f64>>,
    pub(super) grid_import_wh: Option<[Option<f64>; 3]>,
    pub(super) energy_price_per_kwh: Option<f64>,
    pub(super) energy_currency: String,
}
pub(super) fn live_power_summary(language: &str, data: LivePowerSummaryData) -> cosmic::Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let mut content = widget::Column::new()
        .spacing(spacing.space_xs)
        .width(cosmic::iced::Length::Fill);
    let mut data = data;
    if let Some(flow) = data.energy_flow.take() { content = content.push(flow); }
    popup_section_content(content.push(menu_power_flow_summary(language, &data)))
}

pub(super) fn total_power_overview(
    power: LivePower,
    settings: &FritzSettings,
    collapsed_sections: &HashSet<String>,
    grid_import: Option<&BTreeMap<chrono::NaiveDate, f64>>,
    cache: &MenuEnergyCache,
    graph_button: cosmic::Element<'static, Message>,
    custom_graphs: Option<cosmic::Element<'static, Message>>,
) -> Vec<(String, cosmic::Element<'static, Message>)> {
    let current_output = if power.has_output { format!("{} W", power.output_w) } else { "— W".into() };
    let current_input = if power.has_input { format!("{} W", input_display_power_w(power.input_w)) } else { "— W".into() };
    // Show historical ranges and live power without duplicating the daily summary.
    let collapsed = collapsed_sections.contains("total-power-overview");
    // Only build the expanded overview when visible.
    let has_input = has_input_device(settings);
    let content = (!collapsed).then(|| {
        let (output_low_label, output_high_label, input_low_label, input_high_label) =
            cache.ranges.read("overview").unwrap_or_else(|| ("— W".into(), "— W".into(), "— W".into(), "— W".into()));
        let mut content = widget::Column::new()
            .spacing(10)
            .width(cosmic::iced::Length::Fill)
            .push(power_metrics_row(
                &settings.language,
                "CONSUMPTION LOW",
                "CONSUMPTION HIGH",
                "CONSUMPTION NOW",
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
                "SOLAR LOW",
                "SOLAR HIGH",
                "SOLAR NOW",
                input_low_label,
                input_high_label,
                current_input.clone(),
            ));
        }
        content
    });
    let mut heading_content = widget::Row::new()
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center)
        .push(widget::text::body(crate::i18n::tr(&settings.language, if has_input {
            "HOUSEHOLD CONSUMPTION & SOLAR"
        } else {
            "HOUSEHOLD CONSUMPTION"
        })))
        .push(widget::Space::new().width(cosmic::iced::Length::Fill));
    if collapsed {
        if has_input {
            heading_content = heading_content.push(widget::text::body(format!(
                "{} {}",
                crate::i18n::tr(&settings.language, "Solar"),
                keep_value_unit_together(current_input)
            )));
        }
        heading_content = heading_content.push(widget::text::body(format!(
            "{} {}",
            crate::i18n::tr(&settings.language, "Consumption"),
            keep_value_unit_together(current_output)
        )));
    }
    let mut section = widget::Column::new()
        .spacing(0)
        .width(cosmic::iced::Length::Fill)
        .push(graph_section_heading(graph_button, heading_content, collapsed,
            Message::ToggleMenuSection("total-power-overview".into()),
        ));
    if let Some(content) = content {
        let spacing = cosmic::theme::spacing();
        section = section.push(widget::container(content).padding([spacing.space_xs, spacing.space_s]));
        if let Some(graphs) = custom_graphs { section = section.push(graphs); }
    }
    vec![("3-total-power-overview".to_string(), section.into())]
}
