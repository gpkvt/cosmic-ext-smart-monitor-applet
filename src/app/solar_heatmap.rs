//! Rolling calendar view of the existing daily solar energy totals.
use super::{Message, cache::{DailyEnergy, DayTotals}};
use chrono::{Datelike, NaiveDate};
use crate::energy_ledger::SOLAR_HEATMAP_DAYS;
use cosmic::{iced::{Alignment, Color, Length}, widget};

const SOLAR_COLORS: [(u8, u8, u8); 5] = [
    (28, 72, 49), (42, 105, 61), (61, 143, 77), (91, 174, 88), (151, 213, 108),
];
const ZERO_COLOR: Color = Color { r: 0.48, g: 0.50, b: 0.53, a: 1.0 };

fn solar_color(wh: f64, maximum: f64) -> Color {
    if wh == 0.0 { return ZERO_COLOR; }
    let level = ((wh / maximum * 5.0).ceil() as usize).clamp(1, 5) - 1;
    let (r, g, b) = SOLAR_COLORS[level];
    Color::from_rgb8(r, g, b)
}

fn swatch(color: Color) -> cosmic::Element<'static, Message> {
    widget::container(widget::Space::new())
        .width(Length::Fill)
        .height(16)
        .style(move |_| widget::container::Style::default().background(color))
        .into()
}

fn wh_label(wh: f64) -> String {
    if wh > 0.0 && wh < 0.5 { "<1 Wh".into() } else { format!("{wh:.0} Wh") }
}

pub(super) fn view(language: &str, today: NaiveDate, history: &DailyEnergy, older: &DayTotals)
    -> cosmic::Element<'static, Message> {
    let first = today - chrono::Duration::days(SOLAR_HEATMAP_DAYS - 1);
    // Hash the actual measurements, preserving the difference between
    // missing and zero. Date formatting and widget construction run only
    // when the measurements, day, language or spacing change.
    let mut values = [None; SOLAR_HEATMAP_DAYS as usize];
    let mut insert = |date: NaiveDate, wh: Option<f64>| {
        let offset = date.signed_duration_since(first).num_days();
        if (0..SOLAR_HEATMAP_DAYS).contains(&offset) {
            values[offset as usize] = wh.filter(|wh| wh.is_finite() && *wh >= 0.0)
                .map(f64::to_bits);
        }
    };
    for (&date, &wh) in older {
        insert(date, Some(wh));
    }
    for &(date, solar, _) in history {
        insert(date, solar);
    }
    let spacing = cosmic::theme::spacing();
    widget::container(widget::lazy(
        (language.to_owned(), today, values, spacing.space_xxs, spacing.space_xs, spacing.space_s),
        |(language, today, values, _, _, _)| build_calendar(language, *today, values.map(|value| value.map(f64::from_bits))),
    )).width(Length::Fill).into()
}

fn build_calendar(language: &str, today: NaiveDate, values: [Option<f64>; SOLAR_HEATMAP_DAYS as usize])
    -> cosmic::Element<'static, Message> {
    let first = today - chrono::Duration::days(SOLAR_HEATMAP_DAYS - 1);
    let maximum = values.iter().flatten().copied().fold(0.0, f64::max);
    let tr = |key| crate::i18n::tr(language, key);
    let spacing = cosmic::theme::spacing();
    let mut calendar = widget::Column::new().width(Length::Fill).spacing(spacing.space_xxs)
        .push(widget::text::body(tr("Solar production · Last 365 days")))
        .push(widget::text::caption(format!("{} – {}", crate::i18n::system_date(first), crate::i18n::system_date(today))));

    // Show complete month boundaries, newest month first, without changing
    // the shared annual color scale or the seven-column calendar layout.
    let mut month_end = values.len();
    while month_end > 0 {
        let last = first + chrono::Duration::days((month_end - 1) as i64);
        let month_start = month_end.saturating_sub(last.day() as usize);
        let start = first + chrono::Duration::days(month_start as i64);
        let count = month_end - month_start;
        let leading = start.weekday().num_days_from_monday() as usize;
        let monday = start - chrono::Duration::days(leading as i64);

        calendar = calendar.push(widget::text::body(crate::i18n::system_month(start)));
        let mut weekdays = widget::Row::new().width(Length::Fill).spacing(spacing.space_xxs);
        for column in 0..7 {
            weekdays = weekdays.push(widget::text::caption(crate::i18n::system_weekday(monday + chrono::Duration::days(column)))
                .width(Length::Fill).align_x(Alignment::Center));
        }
        calendar = calendar.push(weekdays);

        for week in 0..(leading + count).div_ceil(7) {
            let mut row = widget::Row::new().width(Length::Fill).spacing(spacing.space_xxs);
            for column in 0..7 {
                let slot = week * 7 + column;
                if slot < leading || slot >= leading + count {
                    row = row.push(widget::Space::new().width(Length::Fill));
                    continue;
                }
                let index = month_start + slot - leading;
                let date = first + chrono::Duration::days(index as i64);
                let wh = values[index];
                let day = if date == today { format!("{}*", date.day()) } else { date.day().to_string() };
                let label = wh.map(wh_label).unwrap_or_else(|| "—".into());
                let color = wh.map_or(Color::TRANSPARENT, |wh| solar_color(wh, maximum));
                row = row.push(widget::Column::new().width(Length::Fill).spacing(2)
                    .push(widget::text::caption(day).width(Length::Fill).align_x(Alignment::Center))
                    .push(swatch(color))
                    .push(widget::text::caption(label).width(Length::Fill).align_x(Alignment::Center)));
            }
            calendar = calendar.push(row);
        }
        month_end = month_start;
        if month_end > 0 {
            calendar = calendar.push(widget::divider::horizontal::default());
        }
    }

    let mut legend = widget::Row::new().width(Length::Fill).spacing(spacing.space_xxs).align_y(Alignment::Center)
        .push(widget::container(swatch(ZERO_COLOR)).width(20))
        .push(widget::text::caption("0 Wh"));
    if maximum > 0.0 {
        legend = legend.push(widget::Space::new().width(spacing.space_xs))
            .push(widget::text::caption(tr("Low production")));
        for (r, g, b) in SOLAR_COLORS {
            legend = legend.push(swatch(Color::from_rgb8(r, g, b)));
        }
        legend = legend.push(widget::text::caption(wh_label(maximum)));
    }
    calendar = calendar.push(legend)
        .push(widget::text::caption(tr("Colors compare available daily totals with the highest recorded production in the last 365 days. — means no data, not zero. * marks today's total so far.")));
    widget::container(calendar).width(Length::Fill).padding([spacing.space_xs, spacing.space_s]).into()
}
