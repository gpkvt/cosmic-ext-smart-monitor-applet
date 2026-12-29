//! Rolling calendar view of the existing daily solar energy totals.
use super::{Message, cache::{DailyEnergy, DayTotals}};
use chrono::{Datelike, NaiveDate};
use crate::energy_ledger::SOLAR_HEATMAP_DAYS;
use crate::fritz::GraphItem;
use cosmic::{iced::{Alignment, Color, Length, Pixels, Point, Rectangle, Size, mouse}, widget::{self, canvas}};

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
    first: NaiveDate,
    values: [Option<f64>; SOLAR_HEATMAP_DAYS as usize],
    no_data: String,
    cache: canvas::Cache<cosmic::Renderer>,
}

impl Heatmap {
    fn hovered_day(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let point = cursor.position_in(bounds)?;
        if bounds.width <= 0.0 || bounds.height <= 0.0 { return None; }
        let column = (point.x / (bounds.width / self.weeks as f32)) as usize;
        let row = (point.y / (bounds.height / 7.0)) as usize;
        if column >= self.weeks || row >= 7 { return None; }
        let offset = (column * 7 + row).checked_sub(self.leading)?;
        (offset < self.values.len()).then_some(offset)
    }
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for Heatmap {
    type State = Option<usize>;

    fn update(
        &self,
        state: &mut Self::State,
        _event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let hovered = self.hovered_day(bounds, cursor);
        if *state == hovered { return None; }
        *state = hovered;
        // Only redraw locally when entering, leaving or changing a day.
        Some(canvas::Action::request_redraw())
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &cosmic::Renderer,
        theme: &cosmic::Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let base = self.cache.draw(renderer, bounds.size(), |frame| {
            let cell_width = frame.width() / self.weeks as f32;
            let cell_height = frame.height() / 7.0;
            let size = Size::new((cell_width - 2.0).max(0.0), (cell_height - 2.0).max(0.0));
            for (offset, &color) in self.colors.iter().enumerate() {
                let slot = self.leading + offset;
                let x = (slot / 7) as f32 * cell_width + 1.0;
                let y = (slot % 7) as f32 * cell_height + 1.0;
                frame.fill_rectangle(Point::new(x, y), size, color);
            }
        });

        let Some(offset) = self.hovered_day(bounds, cursor) else { return vec![base]; };
        // Keep hover geometry separate from the cached annual grid. Place
        // the tooltip beside the hovered tile, within the canvas bounds.
        let mut hover = canvas::Frame::new(renderer, bounds.size());
        let cell_width = bounds.width / self.weeks as f32;
        let cell_height = bounds.height / 7.0;
        let slot = self.leading + offset;
        let tile_x = (slot / 7) as f32 * cell_width;
        let tile_y = (slot % 7) as f32 * cell_height;
        let width = 156.0_f32.min(bounds.width);
        let height = 42.0_f32.min(bounds.height);
        let x = if tile_x + cell_width + 4.0 + width <= bounds.width {
            tile_x + cell_width + 4.0
        } else {
            (tile_x - width - 4.0).max(0.0)
        };
        let y = (tile_y + cell_height / 2.0 - height / 2.0).clamp(0.0, bounds.height - height);
        let background: Color = theme.cosmic().bg_color().into();
        let foreground: Color = theme.cosmic().on_bg_color().into();
        let border = Color { a: 0.5, ..foreground };
        let path = canvas::Path::rounded_rectangle(Point::new(x, y), Size::new(width, height), 4.0.into());
        hover.fill(&path, Color { a: 1.0, ..background });
        hover.stroke(&path, canvas::Stroke::default().with_color(border));
        hover.stroke_rectangle(
            Point::new(tile_x + 1.0, tile_y + 1.0),
            Size::new((cell_width - 2.0).max(0.0), (cell_height - 2.0).max(0.0)),
            canvas::Stroke::default().with_color(foreground),
        );

        let date = self.first + chrono::Duration::days(offset as i64);
        let value = match self.values[offset] {
            Some(wh) if wh > 0.0 && wh < 0.5 => "<1 Wh".to_owned(),
            Some(wh) => format!("{wh:.0} Wh"),
            None => self.no_data.clone(),
        };
        for (line, content) in [crate::i18n::system_date(date), value].into_iter().enumerate() {
            hover.fill_text(canvas::Text {
                content,
                position: Point::new(x + 8.0, y + 4.0 + line as f32 * 17.0),
                size: Pixels(13.0),
                color: foreground,
                max_width: (width - 16.0).max(1.0),
                ..Default::default()
            });
        }
        vec![base, hover.into_geometry()]
    }
}

pub(super) fn view(language: &str, today: NaiveDate, history: &DailyEnergy, older: &DayTotals, position: (bool, bool))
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
        (language.to_owned(), today, values, position, spacing.space_xxs, spacing.space_xs, spacing.space_s),
        |(language, today, values, position, _, _, _)| build_calendar(language, *today, values.map(|value| value.map(f64::from_bits)), *position, false),
    )).width(Length::Fill).into()
}


pub(super) fn detail(language: &str, today: NaiveDate, history: &DailyEnergy, older: &DayTotals)
    -> cosmic::Element<'static, Message> {
    let first = today - chrono::Duration::days(SOLAR_HEATMAP_DAYS - 1);
    let mut values = [None; SOLAR_HEATMAP_DAYS as usize];
    let mut insert = |date: NaiveDate, wh: Option<f64>| {
        let offset = date.signed_duration_since(first).num_days();
        if (0..SOLAR_HEATMAP_DAYS).contains(&offset) {
            values[offset as usize] = wh.filter(|wh| wh.is_finite() && *wh >= 0.0);
        }
    };
    for (&date, &wh) in older { insert(date, Some(wh)); }
    for &(date, solar, _) in history { insert(date, solar); }
    widget::container(widget::lazy(
        (language.to_owned(), today, values.map(|value| value.map(f64::to_bits))),
        |(language, today, values)| build_calendar(language, *today,
            values.map(|value| value.map(f64::from_bits)), (false, false), true),
    )).width(Length::Fill).into()
}

fn build_calendar(language: &str, today: NaiveDate, values: [Option<f64>; SOLAR_HEATMAP_DAYS as usize], position: (bool, bool), large: bool)
    -> cosmic::Element<'static, Message> {
    let first = today - chrono::Duration::days(SOLAR_HEATMAP_DAYS - 1);
    let maximum = values.iter().flatten().copied().fold(0.0, f64::max);
    let tr = |key| crate::i18n::tr(language, key);
    let spacing = cosmic::theme::spacing();
    let mut heading = widget::Row::new().width(Length::Fill).align_y(Alignment::Center)
        .push(widget::text::body(tr("Solar production · Last 365 days")).width(Length::Fill));
    if large {
        heading = heading.push(widget::Space::new().width(Length::Fill));
    } else {
        heading = heading
            .push(widget::button::icon(widget::icon::from_name("view-fullscreen-symbolic").size(16))
                .name(tr("Open large view")).tooltip(tr("Open large view"))
                .on_press(Message::ShowDailyHeatmap(true)))
            .push(super::daily_graphs::move_button(language, None, GraphItem::Heatmap, true, position.0))
            .push(super::daily_graphs::move_button(language, None, GraphItem::Heatmap, false, position.1));
    }
    let mut calendar = widget::Column::new().width(Length::Fill).spacing(spacing.space_xxs)
        .push(heading)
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
        leading, weeks, colors, first, values, no_data: tr("No data").to_owned(),
        cache: canvas::Cache::new(),
    }).width(Length::Fill).height(if large { 420 } else { 84 });
    let calendar_height = if large { 420 } else { 84 };
    let weekdays = widget::Column::new().width(40).height(calendar_height)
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
    widget::container(calendar).width(Length::Fill).into()
}
