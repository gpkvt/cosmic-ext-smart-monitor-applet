//! Rolling room temperature history, drawn in native Iced canvas geometry.
use super::{Message, daily_graphs::{DailyGraph, DailyMetric}, environment::{temperature_in_unit, temperature_unit_label}};
use chrono::{Local, TimeZone};
use cosmic::{iced::{Alignment, Color, Length, Pixels, Point, Rectangle, Size, mouse}, widget::{self, canvas}};
use std::hash::{Hash, Hasher};

#[derive(Clone)]
pub(super) struct History {
    pub(super) first: i64,
    pub(super) samples: Vec<Option<f64>>,
}

impl Hash for History {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.first.hash(state);
        for sample in &self.samples {
            sample.map(f64::to_bits).hash(state);
        }
    }
}

impl History {
    pub(super) fn available(&self) -> bool {
        self.samples.iter().any(Option::is_some)
    }

    fn long_range(&self) -> bool {
        self.samples.len() > crate::energy_ledger::TEMPERATURE_BUCKETS_PER_DAY
    }

    fn title(&self, language: &str) -> &'static str {
        crate::i18n::tr(language, if self.long_range() { "TEMPERATURE · LAST 72 HOURS" } else { "TEMPERATURE · LAST 24 HOURS" })
    }

    fn timestamp(&self, index: usize) -> i64 {
        (self.first + index as i64) * 300
    }

    fn time_label(&self, index: usize, format: &str) -> String {
        Local.timestamp_opt(self.timestamp(index), 0).single()
            .map(|date| date.format(format).to_string()).unwrap_or_default()
    }

    fn label(value: Option<f64>, unit: &str) -> String {
        value.map(|v| super::environment::format_temperature(v, unit)).unwrap_or_else(|| "—".into())
    }
}

struct Plot {
    history: History,
    unit: String,
    minimum: f64,
    maximum: f64,
    no_data: String,
    cache: canvas::Cache<cosmic::Renderer>,
}

const COLOR: Color = Color { r: 1.0, g: 152.0 / 255.0, b: 48.0 / 255.0, a: 1.0 };

impl Plot {
    fn index(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        if bounds.width <= 0.0 || self.history.samples.is_empty() { return None; }
        let point = cursor.position_in(bounds)?;
        let plot_width = (bounds.width - 16.0).max(1.0);
        Some((((point.x - 8.0).max(0.0) / plot_width * self.history.samples.len() as f32) as usize).min(self.history.samples.len() - 1))
    }

    fn point(&self, index: usize, value: f64, width: f32, height: f32) -> Point {
        let x = 8.0 + (width - 16.0).max(1.0) * (index as f32 + 0.5) / self.history.samples.len() as f32;
        let fraction = (temperature_in_unit(value, &self.unit) - self.minimum) / (self.maximum - self.minimum);
        Point::new(x, height - 2.0 - (height - 4.0).max(0.0) * fraction as f32)
    }
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for Plot {
    type State = Option<usize>;

    fn update(&self, state: &mut Self::State, _event: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor)
        -> Option<canvas::Action<Message>> {
        let index = self.index(bounds, cursor);
        if *state == index { return None; }
        *state = index;
        Some(canvas::Action::request_redraw())
    }

    fn draw(&self, _state: &Self::State, renderer: &cosmic::Renderer, theme: &cosmic::Theme,
        bounds: Rectangle, cursor: mouse::Cursor) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let base = self.cache.draw(renderer, bounds.size(), |frame| {
            let width = frame.width();
            let height = frame.height();
            let grid = Color { a: 0.28, ..Color::from_rgb8(140, 147, 158) };
            for i in 0..=4 {
                let y = 2.0 + (height - 4.0) * i as f32 / 4.0;
                frame.stroke(&canvas::Path::line(Point::new(8.0, y), Point::new(width - 8.0, y)),
                    canvas::Stroke::default().with_color(grid));
            }
            // Never connect across intervals without measurements.
            let mut previous = None;
            for (index, sample) in self.history.samples.iter().enumerate() {
                let Some(value) = sample else { previous = None; continue; };
                let point = self.point(index, *value, width, height);
                if let Some(last) = previous {
                    frame.stroke(&canvas::Path::line(last, point), canvas::Stroke::default().with_color(COLOR).with_width(1.5));
                } else {
                    frame.fill(&canvas::Path::circle(point, 2.0), COLOR);
                }
                previous = Some(point);
            }
        });
        let Some(index) = self.index(bounds, cursor) else { return vec![base]; };
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let foreground: Color = theme.cosmic().on_bg_color().into();
        let background: Color = theme.cosmic().bg_color().into();
        let center = 8.0 + (bounds.width - 16.0).max(1.0) * (index as f32 + 0.5) / self.history.samples.len() as f32;
        let mut guide = canvas::Stroke::default().with_color(Color { a: 0.65, ..foreground });
        guide.line_dash = canvas::LineDash { segments: &[4.0, 3.0], offset: 0 };
        frame.stroke(&canvas::Path::line(Point::new(center, 0.0), Point::new(center, bounds.height)), guide);
        if let Some(value) = self.history.samples[index] {
            let point = self.point(index, value, bounds.width, bounds.height);
            frame.fill(&canvas::Path::circle(point, 3.0), COLOR);
            frame.stroke(&canvas::Path::circle(point, 3.0), canvas::Stroke::default().with_color(foreground));
        }
        let width = 168.0_f32.min(bounds.width);
        let height = 50.0_f32.min(bounds.height);
        let x = if center + 8.0 + width <= bounds.width { center + 8.0 } else { (center - 8.0 - width).max(0.0) };
        let y = 4.0_f32.min((bounds.height - height).max(0.0));
        let panel = canvas::Path::rounded_rectangle(Point::new(x, y), Size::new(width, height), 4.0.into());
        frame.fill(&panel, Color { a: 1.0, ..background });
        frame.stroke(&panel, canvas::Stroke::default().with_color(Color { a: 0.4, ..foreground }));
        let label = self.history.samples[index].map(|v| History::label(Some(v), &self.unit)).unwrap_or_else(|| self.no_data.clone());
        frame.fill_rectangle(Point::new(x + 8.0, y + 29.0), Size::new(9.0, 9.0), COLOR);
        for (text, dx, dy) in [(self.history.time_label(index, "%d.%m. %H:%M"), 8.0, 4.0), (label, 23.0, 25.0)] {
            frame.fill_text(canvas::Text {
                content: text, position: Point::new(x + dx, y + dy), size: Pixels(12.0),
                color: foreground, max_width: (width - dx - 5.0).max(1.0), ..Default::default()
            });
        }
        vec![base, frame.into_geometry()]
    }
}

fn graph(history: &History, language: &str, unit: &str, large: bool) -> cosmic::Element<'static, Message> {
    let height = if large { 280 } else { 92 };
    let (min, max) = history.samples.iter().flatten().map(|v| temperature_in_unit(*v, unit))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), v| (min.min(v), max.max(v)));
    let (minimum, maximum) = if min.is_finite() { super::graph_scale::bounds(min, max, false, 0.1) } else { (0.0, 4.0) };
    let mut ticks = widget::Column::new().width(Length::Fixed(44.0)).height(height);
    for i in (0..=4).rev() {
        if i != 4 { ticks = ticks.push(widget::Space::new().height(Length::Fill)); }
        let v = minimum + (maximum - minimum) * f64::from(i) / 4.0;
        ticks = ticks.push(widget::text::caption(if maximum - minimum < 1.0 { format!("{v:.2}") } else { format!("{v:.1}") }));
    }
    let plot = widget::Canvas::new(Plot { history: history.clone(), unit: unit.to_owned(), minimum, maximum,
        no_data: crate::i18n::tr(language, "No data").to_owned(), cache: canvas::Cache::new() })
        .width(Length::Fill).height(height);
    let mut labels = widget::Row::new().width(Length::Fill);
    for tick in 0..=4 {
        let index = tick * history.samples.len().saturating_sub(1) / 4;
        let format = if history.long_range() { if large { "%d.%m. %H:%M" } else { "%d.%m." } } else { "%H:%M" };
        labels = labels.push(widget::text::caption(history.time_label(index, format)).width(Length::Fill).align_x(Alignment::Center));
    }
    widget::Row::new().spacing(4).width(Length::Fill).push(ticks)
        .push(widget::Column::new().spacing(4).width(Length::Fill).push(plot).push(labels)).into()
}

pub(super) fn preview(language: &str, unit: &str, name: &str, history: &History, position: (bool, bool), full_width: bool)
    -> cosmic::Element<'static, Message> {
    widget::container(widget::lazy((language.to_owned(), unit.to_owned(), name.to_owned(), history.clone(), position, full_width),
        |(language, unit, name, history, position, full_width)| -> cosmic::Element<'static, Message> {
            let spacing = cosmic::theme::spacing();
            let header = widget::Row::new().spacing(6).align_y(Alignment::Center)
                .push(widget::text::caption(format!("{} · {}h", crate::i18n::tr(language, "Temperature"), if history.long_range() { 72 } else { 24 })))
                .push(widget::Space::new().width(Length::Fill))
                .push(widget::text::body(History::label(history.samples.last().copied().flatten(), unit)))
                .push(widget::icon::from_name("view-fullscreen-symbolic").size(16));
            let card = widget::button::custom(widget::Column::new().spacing(6).width(Length::Fill)
                .push(header).push(graph(history, language, unit, false)))
                .width(Length::Fill).padding(spacing.space_xs).class(cosmic::theme::Button::Text)
                .on_press(Message::ShowDailyGraph(Some(DailyGraph { metric: DailyMetric::GroupTemperature, group: Some(name.clone()) })));
            use crate::fritz::GraphItem;
            widget::Row::new().align_y(Alignment::Center).width(Length::Fill).push(card)
                .push(widget::Column::new()
                    .push(super::daily_graphs::graph_move_button(language, Some(name), GraphItem::GroupTemperature, true, position.0, *full_width))
                    .push(super::daily_graphs::graph_move_button(language, Some(name), GraphItem::GroupTemperature, false, position.1, *full_width)))
                .into()
        })).width(Length::Fill).into()
}

pub(super) fn detail(language: &str, unit: &str, history: &History) -> cosmic::Element<'static, Message> {
    widget::container(widget::lazy((language.to_owned(), unit.to_owned(), history.clone()), |(language, unit, history)| -> cosmic::Element<'static, Message> {
        let spacing = cosmic::theme::spacing();
        let tr = |key| crate::i18n::tr(language, key);
        let (min, max, sum, count) = history.samples.iter().flatten().fold(
            (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0usize),
            |(min, max, sum, count), &v| (min.min(v), max.max(v), sum + v, count + 1));
        let mut stats = widget::Row::new().spacing(spacing.space_s).width(Length::Fill);
        for (key, value) in [("Min", (count > 0).then_some(min)), ("Average", (count > 0).then(|| sum / count as f64)),
            ("Max", (count > 0).then_some(max)), ("Last", history.samples.last().copied().flatten())] {
            stats = stats.push(widget::Column::new().width(Length::Fill).spacing(4)
                .push(widget::text::caption(tr(key))).push(widget::text::title3(History::label(value, unit))));
        }
        let chart = widget::Column::new().spacing(spacing.space_s).width(Length::Fill)
            .push(widget::text::caption(format!("{} · {}", history.title(language), temperature_unit_label(unit))))
            .push(graph(history, language, unit, true));
        widget::Column::new().spacing(spacing.space_s).width(Length::Fill)
            .push(chart).push(stats).padding(spacing.space_s).into()
    })).width(Length::Fill).into()
}
