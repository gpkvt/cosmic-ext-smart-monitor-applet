//! Rolling calendar view of the existing daily solar energy totals.
use super::{Message, cache::{DailyEnergy, DayTotals}};
use chrono::{Datelike, NaiveDate};
use crate::energy_ledger::SOLAR_HEATMAP_DAYS;
use cosmic::{iced::{Alignment, Color, Length, Point, Rectangle, Size, mouse}, widget::{self, canvas}};

const SOLAR_COLORS: [(u8, u8, u8); 5] = [
    (28, 72, 49), (42, 105, 61), (61, 143, 77), (91, 174, 88), (151, 213, 108),
];
const ZERO_COLOR: Color = Color { r: 0.48, g: 0.50, b: 0.53, a: 1.0 };

const MISSING_COLOR: Color = Color { a: 0.18, ..ZERO_COLOR };

fn solar_color(wh: f64, maximum: f64) -> Color {
    if wh == 0.0 { return ZERO_COLOR; }
    let level = ((wh / maximum * 5.0).ceil() as usize).clamp(1, 5) - 1;
    let (r, g, b) = SOLAR_COLORS[level];
    Color::from_rgb8(r, g, b)
}

fn swatch(color: Color) -> cosmic::Element<'static, Message> {
    widget::container(widget::Space::new())
        .width(12)
        .height(10)
        .style(move |_| widget::container::Style::default().background(color))
        .into()
}

struct Heatmap {
    leading: usize,
    weeks: usize,
    colors: [Color; SOLAR_HEATMAP_DAYS as usize],
    cache: canvas::Cache<cosmic::Renderer>,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for Heatmap {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &cosmic::Renderer,
        _theme: &cosmic::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        vec![self.cache.draw(renderer, bounds.size(), |frame| {
            let cell_width = frame.width() / self.weeks as f32;
            let cell_height = frame.height() / 7.0;
            let size = Size::new((cell_width - 2.0).max(0.0), (cell_height - 2.0).max(0.0));
            for (offset, &color) in self.colors.iter().enumerate() {
                let slot = self.leading + offset;
                let x = (slot / 7) as f32 * cell_width + 1.0;
                let y = (slot % 7) as f32 * cell_height + 1.0;
                frame.fill_rectangle(Point::new(x, y), size, color);
            }
        })]
    }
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

    let leading = first.weekday().num_days_from_monday() as usize;
    let weeks = (leading + values.len()).div_ceil(7);
    let monday = first - chrono::Duration::days(leading as i64);

    // Label each run of weeks belonging to a month. Omit labels in very
    // short partial months at the edges; the date range remains visible.
    let mut months = widget::Row::new().width(Length::Fill);
    let mut start = 0;
    while start < weeks {
        let week_date = monday + chrono::Duration::weeks(start as i64);
        let date = week_date.max(first);
        let mut end = start + 1;
        while end < weeks {
            let next = monday + chrono::Duration::weeks(end as i64);
            if next.month() != date.month() { break; }
            end += 1;
        }
        let span = end - start;
        let width = Length::FillPortion(span as u16);
        months = if span >= 3 {
            months.push(widget::text::caption(crate::i18n::system_month(date)).width(width))
        } else {
            months.push(widget::Space::new().width(width))
        };
        start = end;
    }

    let colors = values.map(|wh| wh.map_or(MISSING_COLOR, |wh| solar_color(wh, maximum)));
    let image = widget::Canvas::new(Heatmap {
        leading, weeks, colors, cache: canvas::Cache::new(),
    }).width(Length::Fill).height(84);
    let weekdays = widget::Column::new().width(40).height(84)
        .push(widget::text::caption(crate::i18n::system_weekday(monday)))
        .push(widget::Space::new().height(Length::Fill))
        .push(widget::text::caption(crate::i18n::system_weekday(monday + chrono::Duration::days(3))))
        .push(widget::Space::new().height(Length::Fill))
        .push(widget::text::caption(crate::i18n::system_weekday(monday + chrono::Duration::days(6))));
    calendar = calendar.push(widget::Row::new().width(Length::Fill)
        .push(widget::Space::new().width(40)).push(months))
        .push(widget::Row::new().width(Length::Fill).push(weekdays).push(image));

    let mut legend = widget::Row::new().width(Length::Fill).spacing(spacing.space_xxs).align_y(Alignment::Center)
        .push(swatch(MISSING_COLOR))
        .push(widget::text::caption(tr("No data")))
        .push(widget::Space::new().width(spacing.space_xs))
        .push(swatch(ZERO_COLOR))
        .push(widget::text::caption(tr("Zero production")))
        .push(widget::Space::new().width(Length::Fill));
    if maximum > 0.0 {
        legend = legend.push(widget::text::caption(tr("Low production")));
        for (r, g, b) in SOLAR_COLORS {
            legend = legend.push(swatch(Color::from_rgb8(r, g, b)));
        }
        legend = legend.push(widget::text::caption(tr("High production")));
    }
    calendar = calendar.push(legend)
        .push(widget::text::caption(tr("Each tile represents one day, with weeks running left to right and weekdays from Monday to Sunday. Colors compare production with the highest recorded daily total in the last 365 days. Today is included.")));
    widget::container(calendar).width(Length::Fill).padding([spacing.space_xs, spacing.space_s]).into()
}
