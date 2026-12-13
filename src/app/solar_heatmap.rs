//! Monthly calendar view of the existing daily solar energy totals.
use super::{Message, cache::{DailyEnergy, DayTotals}};
use chrono::{Datelike, NaiveDate};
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
    if wh > 0.0 && wh < 0.5 { "<1".into() } else { format!("{wh:.0}") }
}

pub(super) fn view(language: &str, today: NaiveDate, history: &DailyEnergy, older: &DayTotals)
    -> cosmic::Element<'static, Message> {
    let first = today.with_day(1).expect("valid month start");
    let next = first.checked_add_months(chrono::Months::new(1)).expect("valid next month");
    let count = next.signed_duration_since(first).num_days() as usize;
    let leading = first.weekday().num_days_from_monday() as usize;
    let value = |date| {
        history.iter().find(|(day, _, _)| *day == date)
            .map_or_else(|| older.get(&date).copied(), |(_, solar, _)| *solar)
            .filter(|wh| wh.is_finite() && *wh >= 0.0)
    };
    let maximum = (0..today.day()).filter_map(|offset| value(first + chrono::Duration::days(i64::from(offset))))
        .fold(0.0, f64::max);
    let tr = |key| crate::i18n::tr(language, key);
    let spacing = cosmic::theme::spacing();
    let mut calendar = widget::Column::new().width(Length::Fill).spacing(spacing.space_xxs)
        .push(widget::text::body(format!("{} · {}", tr("Monthly solar production"), crate::i18n::system_month(today))))
        .push(widget::text::caption("Wh"));

    let mut weekdays = widget::Row::new().width(Length::Fill).spacing(spacing.space_xxs);
    let monday = first - chrono::Duration::days(leading as i64);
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
            let date = first + chrono::Duration::days((slot - leading) as i64);
            let wh = (date <= today).then(|| value(date)).flatten();
            let day = if date == today { format!("{}*", date.day()) } else { date.day().to_string() };
            let label = if date > today { String::new() } else { wh.map(wh_label).unwrap_or_else(|| "—".into()) };
            let color = wh.map_or(Color::TRANSPARENT, |wh| solar_color(wh, maximum));
            row = row.push(widget::Column::new().width(Length::Fill).spacing(2)
                .push(widget::text::caption(day).width(Length::Fill).align_x(Alignment::Center))
                .push(swatch(color))
                .push(widget::text::caption(label).width(Length::Fill).align_x(Alignment::Center)));
        }
        calendar = calendar.push(row);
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
        legend = legend.push(widget::text::caption(format!("{} Wh", wh_label(maximum))));
    }
    calendar = calendar.push(legend)
        .push(widget::text::caption(tr("Colors compare available daily totals with this month's highest recorded production. — means no data, not zero. * marks today's total so far.")));
    widget::container(calendar).width(Length::Fill).padding([spacing.space_xs, spacing.space_s]).into()
}
