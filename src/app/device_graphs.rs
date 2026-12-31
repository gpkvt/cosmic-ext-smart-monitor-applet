//! Configurable device chart previews and their full-size editor.
use super::{AppModel, Message, device_list::hue_device_id, environment::{temperature_in_unit, temperature_unit_label}};
use crate::device_graph::{self, DeviceGraph, Kind, Metric, Values};
use super::daily_graphs::{self, DailyMetric};
use chrono::{Local, TimeZone};
use cosmic::{iced::{Alignment, Color, Length, Pixels, Point, Rectangle, Size, mouse}, widget::{self, canvas}};
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone)]
pub(super) struct Editor {
    pub(super) id: String,
    pub(super) index: Option<usize>,
    pub(super) new_graph: bool,
    config: DeviceGraph,
    templates: Vec<(String, DeviceGraph)>,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Primary(Metric), Value(Metric, bool), Kind(Kind), Stacked(bool), Range(bool), RankingLimit(String), Template(DeviceGraph),
}

impl Editor {
    pub(super) fn uses_device_energy(&self) -> bool {
        self.config.metrics.contains(&Metric::Energy)
    }

    pub(super) fn apply(&mut self, edit: Edit) {
        match edit {
            Edit::Template(config) => self.config = config,
            Edit::Primary(metric) => {
                if self.config.metrics.first() != Some(&metric) {
                    self.config.metrics = vec![metric];
                }
            }
            Edit::Value(metric, true) => {
                if !self.config.metrics.contains(&metric) { self.config.metrics.push(metric); }
            }
            Edit::Value(metric, false) => {
                if self.config.metrics.len() > 1 { self.config.metrics.retain(|&m| m != metric); }
            }
            Edit::Kind(kind) => {
                self.config.kind = kind;
                if kind.ranking() && !ranking_metrics().contains(&self.config.metrics[0]) { self.config.metrics = vec![Metric::Power]; }
                if !kind.ranking() && matches!(self.id.as_str(), device_graph::DEVICES_KEY | device_graph::ROOMS_KEY) && self.config.metrics[0] == Metric::Power { self.config.metrics = vec![Metric::Temperature]; }
            },
            Edit::Stacked(value) => self.config.stacked = value,
            Edit::Range(value) => self.config.long_range = value,
            Edit::RankingLimit(value) => {
                if value.is_empty() { self.config.ranking_limit = 0; }
                else if let Ok(limit) = value.parse::<usize>() { self.config.ranking_limit = limit; }
            },
        }
        self.config.normalize();
    }
}

#[derive(Clone)]
struct Series {
    metric: Metric,
    samples: Vec<Option<f64>>,
    current: Option<f64>,
    estimated: bool,
}

impl Hash for Series {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.metric.hash(state);
        self.estimated.hash(state);
        self.current.map(f64::to_bits).hash(state);
        self.samples.len().hash(state);
        for value in &self.samples { value.map(f64::to_bits).hash(state); }
    }
}

#[derive(Clone, Hash)]
struct Data {
    first: i64,
    stride: usize,
    daily: bool,
    series: Vec<Series>,
    ranking: Vec<(String, u64)>,
}

impl Data {
    fn aggregated(&self, large: bool) -> Self {
        let stride = if self.daily { 1 } else if self.count() > 288 {
            if large { 3 } else { 6 }
        } else if large { 1 } else { 3 };
        if stride == 1 { return self.clone(); }
        let mut data = self.clone();
        let offset = self.first.rem_euclid(stride as i64) as usize;
        data.first -= offset as i64;
        data.stride = stride;
        for series in &mut data.series {
            let aligned: Vec<_> = std::iter::repeat(None).take(offset)
                .chain(series.samples.iter().copied()).collect();
            series.samples = aligned.chunks(stride).map(|bucket| {
                let (sum, count) = bucket.iter().flatten().filter(|v| v.is_finite())
                    .fold((0.0, 0usize), |(sum, count), v| (sum + v, count + 1));
                (count > 0).then(|| sum / count as f64)
            }).collect();
        }
        data
    }

    fn count(&self) -> usize { self.series.first().map_or(0, |s| s.samples.len()) }

    fn timestamp(&self, index: usize, short: bool, axis: bool) -> String {
        if self.daily {
            chrono::NaiveDate::from_num_days_from_ce_opt((self.first + index as i64) as i32)
                .map(|date| date.format(if short { "%d" } else { "%d.%m.%Y" }).to_string()).unwrap_or_default()
        } else {
            Local.timestamp_opt((self.first + (index * self.stride) as i64) * 300, 0).single()
                .map(|date| date.format(if axis && self.count().saturating_sub(1) * self.stride <= 288 { "%H:%M" } else if short { "%d.%m." } else { "%d.%m. %H:%M" }).to_string()).unwrap_or_default()
        }
    }

    fn bounds(&self, config: &DeviceGraph) -> (f64, f64) {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for series in &self.series {
            for value in series.samples.iter().flatten().copied().chain(series.current) {
                min = min.min(value);
                max = max.max(value);
            }
        }
        if config.stacked {
            for i in 0..self.count() {
                if let Some(sum) = self.series.iter().map(|s| s.samples[i]).sum::<Option<f64>>() {
                    max = max.max(sum);
                }
            }
        }
        if !min.is_finite() { return (0.0, 1.0); }
        if self.series.iter().all(|s| s.metric.unit().is_empty()) { return (0.0, 1.0); }
        if self.series.iter().all(|s| s.metric.unit() == "%") { return (0.0, 100.0); }
        let include_zero = matches!(config.kind, Kind::Area | Kind::Bar | Kind::Gauge);
        super::graph_scale::bounds(min, max, include_zero, 0.1)
    }
}

fn label(metric: Metric, value: Option<f64>, unit: &str, currency: &str, language: &str, estimated: bool) -> String {
    let Some(value) = value else { return "—".into(); };
    let tr = |key| crate::i18n::tr(language, key);
    if matches!(metric, Metric::GridCost | Metric::SolarSavings | Metric::SurplusValue) {
        let currency = if currency.trim().is_empty() { "€" } else { currency.trim() };
        return format!("{}{currency}{value:.2}", if estimated { "≈" } else { "" });
    }
    if metric.unit().is_empty() {
        let key = match metric {
            Metric::Online => if value > 0.0 { "Online" } else { "Offline" },
            Metric::BatteryLow => if value > 0.0 { "Low" } else { "OK" },
            Metric::MotionEnabled => if value > 0.0 { "Enabled" } else { "Disabled" },
            Metric::BatteryStatus => if value > 1.5 { "Discharging" } else if value > 0.5 { "Charging" } else { "Idle" },
            _ => if value > 0.0 { "On" } else { "Off" },
        };
        return tr(key).to_owned();
    }
    let unit = if matches!(metric, Metric::Temperature | Metric::FeelsLike) { temperature_unit_label(unit) } else { metric.unit() };
    let prefix = if estimated { "≈" } else { "" };
    if matches!(metric, Metric::Power | Metric::PositivePower | Metric::NegativePower | Metric::Energy | Metric::Co2 | Metric::Battery | Metric::BatteryPower) {
        format!("{prefix}{value:.0} {unit}")
    } else if metric == Metric::BatteryVoltage { format!("{value:.2} {unit}") }
    else { format!("{value:.1} {unit}") }
}

fn color(index: usize) -> Color {
    let (r, g, b) = [(89, 167, 224), (232, 153, 69), (99, 185, 138), (180, 131, 224), (221, 100, 125)][index % 5];
    Color::from_rgb8(r, g, b)
}

struct Plot {
    data: Data,
    config: DeviceGraph,
    language: String,
    unit: String,
    currency: String,
    bounds: (f64, f64),
    cache: canvas::Cache<cosmic::Renderer>,
}

impl Plot {
    fn index(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        if bounds.width <= 0.0 || self.data.count() == 0 { return None; }
        let point = cursor.position_in(bounds)?;
        let plot_width = (bounds.width - 16.0).max(1.0);
        Some((((point.x - 8.0).max(0.0) / plot_width * self.data.count() as f32) as usize).min(self.data.count() - 1))
    }

    fn y(&self, value: f64, height: f32) -> f32 {
        height - 2.0 - (height - 4.0).max(0.0) * ((value - self.bounds.0) / (self.bounds.1 - self.bounds.0)) as f32
    }

    fn base(&self, series: usize, index: usize) -> Option<f64> {
        if !self.config.stacked { return Some(0.0); }
        self.data.series[..series].iter().map(|s| s.samples[index]).sum::<Option<f64>>()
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
            let step = (width - 16.0).max(1.0) / self.data.count().max(1) as f32;
            let grid = Color { a: 0.25, ..Color::from_rgb8(140, 147, 158) };
            for i in 0..=4 {
                let y = 2.0 + (height - 4.0) * i as f32 / 4.0;
                frame.stroke(&canvas::Path::line(Point::new(8.0, y), Point::new(width - 8.0, y)), canvas::Stroke::default().with_color(grid));
            }
            for (s, series) in self.data.series.iter().enumerate() {
                let tint = color(s);
                let mut previous: Option<(Point, f32)> = None;
                for (i, sample) in series.samples.iter().enumerate() {
                    let Some((value, base)) = sample.zip(self.base(s, i)) else { continue; };
                    let x = 8.0 + step * (i as f32 + 0.5);
                    let top = self.y(value + base, height);
                    let bottom = self.y(base, height).clamp(2.0, (height - 2.0).max(2.0));
                    let point = Point::new(x, top);
                    if self.config.kind == Kind::Dot {
                        frame.fill(&canvas::Path::circle(point, 2.0), tint);
                    } else if self.config.kind == Kind::Bar {
                        let group = if self.config.stacked { 1.0 } else { self.data.series.len() as f32 };
                        let bar = step * 0.85 / group;
                        let offset = if self.config.stacked { 0.0 } else { bar * (s as f32 - (group - 1.0) / 2.0) };
                        frame.fill_rectangle(Point::new(x + offset - bar / 2.0, top.min(bottom)), Size::new(bar.max(0.2), (top - bottom).abs().max(0.5)), tint);
                    } else if let Some((last, last_bottom)) = previous {
                        if self.config.kind == Kind::Area {
                            let path = canvas::Path::new(|p| {
                                p.move_to(Point::new(last.x, last_bottom)); p.line_to(last);
                                p.line_to(point); p.line_to(Point::new(x, bottom)); p.close();
                            });
                            frame.fill(&path, Color { a: if self.config.stacked { 0.65 } else { 0.28 }, ..tint });
                        }
                        if self.config.kind == Kind::Step {
                            let corner = Point::new(point.x, last.y);
                            frame.stroke(&canvas::Path::line(last, corner), canvas::Stroke::default().with_color(tint).with_width(1.5));
                            frame.stroke(&canvas::Path::line(corner, point), canvas::Stroke::default().with_color(tint).with_width(1.5));
                        } else {
                            frame.stroke(&canvas::Path::line(last, point), canvas::Stroke::default().with_color(tint).with_width(1.5));
                        }
                    } else {
                        frame.fill(&canvas::Path::circle(point, 1.8), tint);
                    }
                    previous = Some((point, bottom));
                }
            }
        });
        let Some(index) = self.index(bounds, cursor) else { return vec![base]; };
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let fg: Color = theme.cosmic().on_bg_color().into();
        let bg: Color = theme.cosmic().bg_color().into();
        let x = 8.0 + (bounds.width - 16.0).max(1.0) * (index as f32 + 0.5) / self.data.count() as f32;
        frame.stroke(&canvas::Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)), canvas::Stroke::default().with_color(Color { a: 0.6, ..fg }));
        let width = 210.0_f32.min(bounds.width);
        let height = (25.0 + 17.0 * self.data.series.len() as f32).min(bounds.height);
        let left = if x + width + 6.0 <= bounds.width { x + 6.0 } else { (x - width - 6.0).max(0.0) };
        let panel = canvas::Path::rounded_rectangle(Point::new(left, 0.0), Size::new(width, height), 4.0.into());
        frame.fill(&panel, Color { a: 1.0, ..bg });
        frame.stroke(&panel, canvas::Stroke::default().with_color(Color { a: 0.4, ..fg }));
        frame.fill_text(canvas::Text { content: self.data.timestamp(index, false, false), position: Point::new(left + 6.0, 4.0),
            size: Pixels(12.0), color: fg, max_width: (width - 12.0).max(1.0), ..Default::default() });
        for (i, series) in self.data.series.iter().enumerate() {
            let y = 21.0 + 17.0 * i as f32;
            if y + 13.0 > height { break; }
            frame.fill_rectangle(Point::new(left + 6.0, y + 3.0), Size::new(8.0, 8.0), color(i));
            frame.fill_text(canvas::Text { content: format!("{}: {}", crate::i18n::tr(&self.language, series.metric.label()),
                label(series.metric, series.samples[index], &self.unit, &self.currency, &self.language, series.estimated)),
                position: Point::new(left + 19.0, y), size: Pixels(12.0), color: fg,
                max_width: (width - 24.0).max(1.0), ..Default::default() });
        }
        vec![base, frame.into_geometry()]
    }
}

struct SharePlot {
    values: Vec<f64>,
    donut: bool,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for SharePlot {
    type State = ();

    fn draw(&self, _: &(), renderer: &cosmic::Renderer, _: &cosmic::Theme,
        bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0 - 2.0).max(0.0);
        let inner = if self.donut { radius * 0.58 } else { 0.0 };
        let total: f64 = self.values.iter().sum();
        let mut start = -std::f64::consts::FRAC_PI_2;
        for (i, value) in self.values.iter().enumerate() {
            if *value <= 0.0 { continue; }
            let sweep = value / total * std::f64::consts::TAU;
            let steps = ((sweep * 32.0).ceil() as usize).max(1);
            let at = |angle: f64, r: f32| Point::new(center.x + r * angle.cos() as f32, center.y + r * angle.sin() as f32);
            let path = canvas::Path::new(|p| {
                p.move_to(at(start, radius));
                for j in 1..=steps { p.line_to(at(start + sweep * j as f64 / steps as f64, radius)); }
                for j in (0..=steps).rev() { p.line_to(at(start + sweep * j as f64 / steps as f64, inner)); }
                p.close();
            });
            frame.fill(&path, color(i));
            start += sweep;
        }
        vec![frame.into_geometry()]
    }
}

fn share_legend(entries: impl IntoIterator<Item = (String, String)>, large: bool) -> cosmic::Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let columns = if large { 4 } else { 3 };
    let mut grid = widget::Column::new().spacing(spacing.space_xxxs).width(Length::Fill);
    let mut row = widget::Row::new().spacing(spacing.space_xxxs).width(Length::Fill);
    let mut count = 0;
    for (i, (name, value)) in entries.into_iter().enumerate() {
        let marker = widget::Canvas::new(SharePlot {
            values: (0..=i % 5).map(|j| if j == i % 5 { 1.0 } else { 0.0 }).collect(),
            donut: false,
        }).width(12).height(12);
        row = row.push(widget::Row::new().spacing(spacing.space_xxs).width(Length::Fill)
            .push(marker)
            .push(widget::Column::new().spacing(0).width(Length::Fill)
                .push(widget::text::caption(name))
                .push(widget::text::caption(value))));
        count += 1;
        if count == columns {
            grid = grid.push(row);
            row = widget::Row::new().spacing(spacing.space_xxxs).width(Length::Fill);
            count = 0;
        }
    }
    if count > 0 {
        for _ in count..columns { row = row.push(widget::Space::new().width(Length::Fill)); }
        grid = grid.push(row);
    }
    grid.into()
}

fn share_chart(data: &Data, config: &DeviceGraph, language: &str, unit: &str, currency: &str, large: bool) -> cosmic::Element<'static, Message> {
    let values = data.series.iter().map(|s| s.current.filter(|v| v.is_finite() && *v >= 0.0)).collect::<Option<Vec<_>>>();
    let Some(values) = values.filter(|v| Metric::shareable(&config.metrics) && v.iter().sum::<f64>().is_finite() && v.iter().sum::<f64>() > 0.0) else {
        return widget::text::caption(crate::i18n::tr(language, "Select complementary measurements with available nonnegative values.")).into();
    };
    let total: f64 = values.iter().sum();
    let mut column = widget::Column::new().spacing(4).width(Length::Fill)
        .push(widget::Canvas::new(SharePlot { values: values.clone(), donut: config.kind == Kind::Donut })
            .width(Length::Fill).height(if large { 300 } else { 160 }));
    column = column.push(share_legend(data.series.iter().enumerate().map(|(i, series)| (
        crate::i18n::tr(language, series.metric.label()).to_owned(),
        format!("{} ({:.1}%)", label(series.metric, series.current, unit, currency, language, series.estimated), values[i] / total * 100.0)
    )), large));
    column.into()
}

struct HistogramPlot { bins: Vec<usize> }
impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for HistogramPlot {
    type State = ();
    fn draw(&self, _: &(), renderer: &cosmic::Renderer, _: &cosmic::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let max = self.bins.iter().copied().max().unwrap_or(1).max(1) as f32;
        let width = bounds.width / self.bins.len().max(1) as f32;
        for (i, count) in self.bins.iter().enumerate() {
            let height = (bounds.height - 4.0) * (*count as f32 / max);
            frame.fill_rectangle(Point::new(i as f32 * width + 1.0, bounds.height - height - 2.0), Size::new((width - 2.0).max(1.0), height), color(0));
        }
        vec![frame.into_geometry()]
    }
}
fn histogram_chart(data: &Data, language: &str, unit: &str, currency: &str, large: bool) -> cosmic::Element<'static, Message> {
    let values: Vec<f64> = data.series.first().into_iter().flat_map(|s| s.samples.iter().flatten().copied()).filter(|v| v.is_finite()).collect();
    if values.is_empty() { return widget::text::caption(crate::i18n::tr(language, "No data")).into(); }
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut bins = vec![0usize; 12];
    for value in values.iter().copied() {
        let index = if high <= low { 0 } else { (((value-low)/(high-low)*12.0) as usize).min(11) };
        bins[index] += 1;
    }
    let range = if data.series.first().is_some_and(|series| matches!(series.metric, Metric::GridCost | Metric::SolarSavings | Metric::SurplusValue)) {
        let currency = if currency.trim().is_empty() { "€" } else { currency.trim() };
        format!("{currency}{low:.2} – {currency}{high:.2}")
    } else {
        format!("{low:.2} {unit} – {high:.2} {unit}")
    };
    widget::Column::new().spacing(4).width(Length::Fill)
        .push(widget::Canvas::new(HistogramPlot { bins }).width(Length::Fill).height(if large { 260 } else { 92 }))
        .push(widget::text::caption(format!("{range} · {} samples", values.len())))
        .into()
}
fn chart(data: &Data, config: &DeviceGraph, language: &str, unit: &str, currency: &str, large: bool) -> cosmic::Element<'static, Message> {
    if matches!(config.kind, Kind::Pie | Kind::Donut) { return share_chart(data, config, language, unit, currency, large); }
    if config.kind == Kind::Histogram { return histogram_chart(data, language, unit, currency, large); }
    if config.kind.ranking_share() { return ranking_share_chart(data, config, language, unit, currency, large); }
    if config.kind.ranking() { return ranking_chart(data, config, language, unit, currency, large); }
    let aggregated;
    let data = if matches!(config.kind, Kind::Gauge | Kind::Number) { data } else {
        aggregated = data.aggregated(large);
        &aggregated
    };
    let height = if large { 260 } else { 92 };
    let (low, high) = data.bounds(config);
    if matches!(config.kind, Kind::Gauge | Kind::Number) {
        let mut row = widget::Row::new().spacing(8).width(Length::Fill);
        for series in &data.series {
            let mut item = widget::Column::new().spacing(4).width(Length::Fill)
                .push(widget::text::caption(crate::i18n::tr(language, series.metric.label())))
                .push(widget::text::title3(label(series.metric, series.current, unit, currency, language, series.estimated)));
            if config.kind == Kind::Gauge {
                if let Some(value) = series.current {
                    item = item.push(widget::determinate_circular(((value-low)/(high-low)).clamp(0.0, 1.0) as f32).size(if large { 96.0 } else { 44.0 }))
                        .push(widget::text::caption(format!("{low:.1} – {high:.1}")));
                }
            }
            row = row.push(item);
        }
        return row.into();
    }
    let financial = config.metrics.iter().any(|metric| matches!(metric, Metric::GridCost | Metric::SolarSavings | Metric::SurplusValue));
    let mut ticks = widget::Column::new().width(Length::Fixed(if financial { 64.0 } else { 44.0 })).height(height);
    for i in (0..=4).rev() {
        if i != 4 { ticks = ticks.push(widget::Space::new().height(Length::Fill)); }
        let value = low + (high - low) * f64::from(i) / 4.0;
        let tick = if financial || high - low < 1.0 { format!("{value:.2}") } else { format!("{value:.1}") };
        ticks = ticks.push(widget::text::caption(if financial {
            format!("{}{tick}", if currency.trim().is_empty() { "€" } else { currency.trim() })
        } else { tick }));
    }
    let image = widget::Canvas::new(Plot { data: data.clone(), config: config.clone(), language: language.to_owned(),
        unit: unit.to_owned(), currency: currency.to_owned(), bounds: (low, high), cache: canvas::Cache::new() }).width(Length::Fill).height(height);
    let mut times = widget::Row::new().width(Length::Fill);
    for tick in 0..=if large { 4 } else { 2 } {
        let index = tick * data.count().saturating_sub(1) / if large { 4 } else { 2 };
        times = times.push(widget::text::caption(data.timestamp(index, !large, true)).width(Length::Fill).align_x(Alignment::Center));
    }
    widget::Row::new().spacing(4).width(Length::Fill).push(ticks)
        .push(widget::Column::new().spacing(4).width(Length::Fill).push(image).push(times)).into()
}

fn graph_explanation(id: &str, config: &DeviceGraph, data: &Data, language: &str) -> cosmic::Element<'static, Message> {
    let tr = |key| crate::i18n::tr(language, key);
    if config.kind.ranking_share() { return widget::text::caption(tr("Shares of available ranked power readings. Remaining entries are combined as Other.")).into(); }
    if config.kind.ranking() { return widget::text::caption(tr(if id == device_graph::ROOMS_KEY { "Rooms are ranked by current aggregated readings, highest first. Incomplete power totals are excluded." } else { "Devices are ranked by their current available readings, highest first." })).into(); }
    let mut notes = widget::Column::new().spacing(cosmic::theme::spacing().space_xs).width(Length::Fill);
    for &metric in &config.metrics {
        let description = match metric {
            Metric::Download | Metric::Upload => "Recorded internet transfer rate in megabits per second.",
            Metric::Cloudiness => "Cloud cover reported by the weather provider in percent.",
            Metric::Visibility => "Visibility reported by the weather provider in kilometers.",
            Metric::FeelsLike => "Apparent outdoor temperature reported by the weather provider.",
            Metric::Temperature if device_graph::group_name(id).is_some() => "Room temperature is the average of available sensor readings. Historical samples use current room assignments, so past and current values may differ in sensor coverage.",
            Metric::Power => "Instantaneous power reported by the selected device, in watts (W). Negative readings retain their original sign; they may indicate power flowing in the opposite direction.",
            Metric::PositivePower => "Positive portion of measured power in watts. Negative readings contribute zero.",
            Metric::NegativePower => "Magnitude of negative measured power in watts. Positive readings contribute zero.",
            Metric::Energy => "Daily energy of the selected device in watt-hours (Wh), excluding separately measured subdevices according to current parent-child assignments. Native meter totals are preferred; otherwise energy is estimated from sampled power.",
            Metric::Temperature => "Temperature reported by the sensor, in the configured temperature unit.",
            Metric::Humidity => "Relative humidity in percent. It describes how much water vapor the air contains relative to saturation at its current temperature.",
            Metric::Co2 => "Carbon dioxide concentration in parts per million (ppm). Rising indoor values can indicate a need for ventilation.",
            Metric::Pressure => "Atmospheric pressure in hectopascals (hPa), as reported by the sensor.",
            Metric::Noise => "Sound level reported by the sensor in decibels (dB). Decibels use a logarithmic scale.",
            Metric::Rain => "Rainfall reported by the device in millimeters (mm). The accumulation period depends on the provider.",
            Metric::Wind => "Wind speed reported by the sensor in kilometers per hour (km/h).",
            Metric::Illuminance => "Illuminance in lux (lx), describing the light reaching the sensor.",
            Metric::Battery => "Battery charge level reported by the device, in percent.",
            Metric::BatteryVoltage => "Battery voltage reported by the device in volts (V). Voltage is not necessarily proportional to the remaining charge.",
            Metric::On => "Reported power or switch state, represented as 1 for on and 0 for off.",
            Metric::Motion => "Reported motion state, represented as 1 when motion is detected and 0 otherwise. Samples do not count individual motion events.",
            Metric::MotionEnabled => "Whether motion detection is enabled (1) or disabled (0), not whether motion was detected.",
            Metric::Online => "Reported connection state: 1 for online and 0 for offline. Missing data does not establish that the device is offline.",
            Metric::BatteryLow => "Reported low-battery warning: 1 means low battery and 0 means no warning.",
            Metric::SolarEnergy => "Daily solar generation from the configured input devices in watt-hours (Wh), including self-consumed and exported energy.",
            Metric::HomeEnergy => "Daily energy consumption of monitored devices in watt-hours (Wh), regardless of whether the energy came from solar or the grid. Unmonitored devices are not included.",
            Metric::GridEnergy => "Daily estimated grid import in watt-hours (Wh), accounting for simultaneous solar self-consumption. Days with only a lower bound are omitted.",
            Metric::SolarShare => "Solar generation as a percentage of the sum of generation and monitored consumption. This is not the percentage of consumption covered by solar.",
            Metric::SelfConsumption => "Percentage of generated solar energy used at home instead of exported. A value of 100% means all generated solar energy was used at home.",
            Metric::Independence => "Percentage of monitored household energy consumption covered by simultaneous solar generation. A value of 100% means the monitored consumption was fully covered by solar.",
            Metric::GridCost => "Estimated electricity cost of recorded grid imports at the configured flat price per kWh.",
            Metric::SolarSavings => "Estimated value of solar energy consumed at home, using the configured grid electricity price as an avoided-cost estimate.",
            Metric::SurplusValue => "Estimated value of solar surplus not consumed at home. This is not necessarily lost revenue: surplus may be exported, curtailed or compensated.",
            Metric::HomePower => "Total instantaneous power of monitored household devices in watts (W), before deducting solar generation. Unmonitored devices are not included.",
            Metric::SolarPower => "Instantaneous generation of configured solar input devices in watts (W), including power used at home and surplus.",
            Metric::GridImportPower => "Estimated instantaneous grid import in watts (W): monitored consumption minus solar generation, with a minimum of zero. This is not a direct utility-meter reading.",
            Metric::GridExportPower => "Estimated instantaneous solar surplus in watts (W): generation minus monitored consumption, with a minimum of zero.",
            Metric::SelfConsumedPower => "Estimated instantaneous solar power used at home in watts (W), limited to the smaller of generation and monitored consumption.",
            Metric::BatteryLevel => "Simulated state of charge as a percentage of configured battery capacity. This is a model estimate, not a physical battery reading.",
            Metric::BatteryPower => "Simulated battery power in watts (W). Negative values charge the battery; positive values discharge it into the household.",
            Metric::BatteryHealth => "Estimated state of health, linearly reduced from 100% to 80% over the configured equivalent full-cycle life. It is not measured battery health.",
            Metric::BatteryCycles => "Equivalent full cycles calculated from simulated charge and discharge throughput divided by twice the configured capacity.",
            Metric::BatteryStatus => "Simulated operating state: 0 idle, 1 charging, 2 discharging. It is derived from simulated battery power."
        };
        notes = notes.push(widget::text::caption(format!("{}: {}", tr(metric.label()), tr(description))));
    }
    if data.daily && device_graph::group_name(id).is_some() {
        notes = notes.push(widget::text::caption(tr("Room energy totals use current group assignments and count parent and child devices only once. Missing measurements can make totals incomplete.")));
    }
    let kind = match config.kind {
        Kind::RankingPie | Kind::RankingDonut => "Shares of available ranked power readings. Remaining entries are combined as Other.",
        Kind::Ranking => "Devices are ranked by their current available readings, highest first.",
        Kind::Dot => "Dots show individual historical samples.",
        Kind::Step => "Steps show changes between adjacent samples.",
        Kind::Pie | Kind::Donut => "Shares show current complementary measurements.",
        Kind::Line => "The line connects available historical samples to show changes over time.",
        Kind::Bar => "Each bar represents the value of one time interval. Multiple selected measurements are displayed side by side unless stacking is enabled.",
        Kind::Area => "The area below the plotted values emphasizes their development over time.",
        Kind::Gauge => "The gauge displays the current available value relative to its shown scale. The scale may depend on the recorded range; it is not a safety threshold or rated maximum.",
        Kind::Number => "The single-number display shows the current available value of each selected measurement.",
        Kind::Histogram => "The histogram shows how often recent measurement values fall within each value range.",
    };
    notes = notes.push(widget::text::caption(tr(kind)));
    if config.stacked {
        notes = notes.push(widget::text::caption(tr("Stacked values are added together at each time interval. The total height represents their sum, not a percentage.")));
    }
    notes = notes.push(widget::text::caption(tr(if data.daily { "History covers seven calendar days including today. Today's value is the total or ratio so far, not a forecast. Last is today's available value." } else { "History covers the selected 24 or 72 hours in five-minute intervals. Device history uses recorded samples rather than continuous measurements. Last is the current available reading, which may differ from the last recorded interval." })))
        .push(widget::text::caption(tr("Min and Max are the smallest and largest available historical values; Average is their arithmetic mean. A dash means unavailable, not zero. Missing values are excluded from statistics.")));
    if config.metrics.iter().any(|metric| metric.unit().is_empty()) {
        notes = notes.push(widget::text::caption(tr("For on/off measurements, Average is the percentage of available samples in state 1, not the percentage of elapsed time.")));
    }
    if data.series.iter().any(|series| series.estimated) {
        notes = notes.push(widget::text::caption(tr("The ≈ symbol indicates estimated values or statistics based on a series containing estimates.")));
    }
    notes.into()
}

fn add_graph_template(
    templates: &mut Vec<(String, DeviceGraph)>,
    available: &[Metric],
    selected: &[Metric],
    kind: Kind,
    language: &str,
) {
    if selected.len() < 2 || !selected.iter().all(|metric| available.contains(metric) && metric.compatible(selected[0])) {
        return;
    }
    let mut config = DeviceGraph::new(selected[0]);
    config.metrics = selected.to_vec();
    config.kind = kind;
    config.normalize();
    let label = selected.iter().map(|metric| crate::i18n::tr(language, metric.label()))
        .collect::<Vec<_>>().join(" / ");
    if !templates.iter().any(|(_, existing)| existing == &config) {
        templates.push((label, config));
    }
}

fn graph_templates(id: &str, metrics: &[Metric], language: &str) -> Vec<(String, DeviceGraph)> {
    let mut templates = Vec::new();
    for &metric in metrics {
        let mut config = DeviceGraph::new(metric);
        config.kind = if metric.daily() { Kind::Bar } else { Kind::Line };
        templates.push((crate::i18n::tr(language, metric.label()).to_owned(), config));
    }

    if matches!(id, device_graph::DEVICES_KEY | device_graph::ROOMS_KEY) {
        let ranking = ranking_metrics();
        for &metric in metrics.iter().filter(|metric| ranking.contains(*metric)) {
            let mut config = DeviceGraph::new(metric);
            config.kind = Kind::Ranking;
            templates.push((format!("{} · {}", crate::i18n::tr(language, metric.label()),
                crate::i18n::tr(language, Kind::Ranking.label())), config));
        }
    }

    match id {
        device_graph::BANDWIDTH_KEY => add_graph_template(&mut templates, metrics, &[Metric::Download, Metric::Upload], Kind::Area, language),
        device_graph::WEATHER_KEY => add_graph_template(&mut templates, metrics, &[Metric::Temperature, Metric::FeelsLike], Kind::Line, language),
        device_graph::DAILY_KEY => add_graph_template(&mut templates, metrics, &[Metric::SolarEnergy, Metric::HomeEnergy], Kind::Bar, language),
        _ if device_graph::power_section(id) => {
            add_graph_template(&mut templates, metrics, &[Metric::HomePower, Metric::SolarPower], Kind::Line, language);
            add_graph_template(&mut templates, metrics, &[Metric::SelfConsumedPower, Metric::GridImportPower], Kind::Area, language);
        }
        _ => {}
    }
    templates
}

fn title(config: &DeviceGraph, language: &str) -> String {
    config.metrics.iter().map(|metric| crate::i18n::tr(language, metric.label())).collect::<Vec<_>>().join(" / ")
}

fn arrow(language: &str, id: &str, index: usize, up: bool) -> cosmic::Element<'static, Message> {
    let label = crate::i18n::tr(language, if up { "Move up · Hold: toggle graph width" } else { "Move down · Hold: toggle graph width" });
    widget::tooltip(widget::button::custom(widget::icon::from_name(if up { "go-up-symbolic" } else { "go-down-symbolic" }).size(16))
        .width(24).height(24).padding(4).class(cosmic::theme::Button::Icon).name(label)
        .on_press_down(Message::DeviceGraphPressed(id.to_owned(), index, up))
        .on_press(Message::DeviceGraphReleased(id.to_owned(), index, up)),
        widget::text::caption(label), widget::tooltip::Position::Top).into()
}

impl AppModel {
    pub(super) fn graph_device(&self, id: &str) -> (String, Values) {
        if device_graph::measurement_section(id) {
            let (title, values) = match id {
                device_graph::WEATHER_KEY => ("WEATHER", self.weather.as_ref().filter(|_| self.weather_error.is_none()).map(|w| vec![
                    (Metric::Temperature, Some(w.temperature_c)),
                    (Metric::FeelsLike, Some(w.feels_like_c)),
                    (Metric::Humidity, Some(f64::from(w.humidity_percent))),
                    (Metric::Pressure, Some(f64::from(w.pressure_hpa))),
                    (Metric::Wind, Some(w.wind_speed_mps * 3.6)),
                    (Metric::Cloudiness, Some(f64::from(w.cloudiness_percent))),
                    (Metric::Visibility, Some(f64::from(w.visibility_m) / 1000.0)),
                ]).unwrap_or_default()),
                device_graph::BANDWIDTH_KEY => ("INTERNET BANDWIDTH", self.internet_bandwidth.as_ref().map(|b| vec![
                    (Metric::Download, Some(b.download_bits_per_second as f64 / 1_000_000.0)),
                    (Metric::Upload, Some(b.upload_bits_per_second as f64 / 1_000_000.0)),
                ]).unwrap_or_default()),
                _ => {
                    let entries = &self.live.entries;
                    let average = |get: fn(&super::environment::TemperatureEntry) -> Option<f64>| {
                        let (sum, count) = entries.iter().filter_map(get).filter(|v| v.is_finite())
                            .fold((0.0, 0usize), |(sum, n), v| (sum + v, n + 1));
                        (count > 0).then(|| sum / count as f64)
                    };
                    (if id == device_graph::ROOMS_KEY { "GROUPS / ROOMS" } else { "DEVICES" }, vec![
                        (Metric::Temperature, average(|e| Some(e.temperature_c))),
                        (Metric::Humidity, average(|e| e.humidity_percent)),
                        (Metric::Co2, average(|e| e.co2_ppm)),
                        (Metric::Illuminance, average(|e| e.illuminance_lux)),
                        (Metric::Pressure, average(|e| e.pressure_hpa)),
                        (Metric::Noise, average(|e| e.noise_db.map(|v| 10_f64.powf(v / 10.0))).map(|v| 10.0 * v.log10())),
                    ])
                }
            };
            return (crate::i18n::tr(&self.settings.language, title).to_owned(), values);
        }
        if id == device_graph::DAILY_KEY {
            return (crate::i18n::tr(&self.settings.language, "DAILY ENERGY · LAST 7 DAYS").to_owned(), Vec::new());
        }
        if device_graph::power_section(id) {
            let title = if id == device_graph::CURRENT_POWER_KEY { "CURRENT POWER" }
                else if crate::energy::has_input_device(&self.settings) { "HOUSEHOLD CONSUMPTION & SOLAR" }
                else { "HOUSEHOLD CONSUMPTION" };
            let mut values = device_graph::power_values(self.live.power);
            if self.settings.battery_capacity_kwh.trim().parse::<f64>().is_ok_and(|value| value.is_finite() && value > 0.0) {
                values.extend(self.energy_ledger.read().unwrap_or_else(|error| error.into_inner()).battery_values());
            }
            return (crate::i18n::tr(&self.settings.language, title).to_owned(), values);
        }
        if let Some(name) = device_graph::group_name(id) {
            let totals = self.live.groups.iter().find(|group| group.name == name).map(|group| &group.totals);
            let values = totals.map(|t| vec![
                (Metric::Temperature, Some(t.temperature_c).filter(|v| v.is_finite())),
                (Metric::Humidity, t.humidity_percent),
                (Metric::Co2, t.co2_ppm),
                (Metric::Illuminance, t.illuminance_lux),
                (Metric::Noise, t.noise_db),
                (Metric::Pressure, t.pressure_hpa),
            ]).unwrap_or_default();
            let title = if name.is_empty() { crate::i18n::tr(&self.settings.language, "Unassigned") } else { name };
            return (title.to_owned(), values);
        }
        let matches = |raw: &str| crate::fritz::canonical_device_key(raw) == id;
        for r in &self.readings {
            if matches(&r.ain) { return (r.name.clone(), crate::device_graph::meter(r)); }
        }
        for r in &self.hue_lights {
            if matches(&hue_device_id("light", &r.id)) { return (r.name.clone(), crate::device_graph::hue_light(r)); }
        }
        for r in &self.hue_sensors {
            if matches(&hue_device_id("sensor", &r.id)) { return (r.name.clone(), crate::device_graph::hue_sensor(r)); }
        }
        for r in &self.netatmo_sensors {
            if matches(&format!("NETATMO:{}", r.id)) { return (r.name.clone(), crate::device_graph::netatmo(r)); }
        }
        for r in &self.blink_cameras {
            if matches(&r.id) { return (r.name.clone(), crate::device_graph::blink(r)); }
        }
        let name = self.settings.known_devices.iter().find(|r| matches(&r.ain)).map(|r| r.name.clone()).unwrap_or_else(|| id.to_owned());
        (name, Vec::new())
    }

    fn graph_metrics(&self, id: &str) -> Vec<Metric> {
        if matches!(id, device_graph::DEVICES_KEY | device_graph::ROOMS_KEY) { return ranking_metrics().into_iter().filter(|m| *m != Metric::Power).collect(); }
        if device_graph::power_section(id) {
            let mut metrics = vec![Metric::HomePower, Metric::HomeEnergy];
            if crate::energy::has_input_device(&self.settings) {
                metrics.extend([Metric::SolarPower, Metric::GridImportPower, Metric::GridExportPower,
                    Metric::SelfConsumedPower, Metric::SolarEnergy, Metric::GridEnergy,
                    Metric::SelfConsumption, Metric::Independence]);
            }
            if self.settings.battery_capacity_kwh.trim().parse::<f64>().is_ok_and(|value| value.is_finite() && value > 0.0) {
                metrics.extend([Metric::BatteryLevel, Metric::BatteryPower, Metric::BatteryHealth,
                    Metric::BatteryCycles, Metric::BatteryStatus]);
            }
            return metrics;
        }
        if id == device_graph::DAILY_KEY {
            let mut metrics = vec![Metric::HomeEnergy, Metric::GridCost];
            if crate::energy::has_input_device(&self.settings) {
                metrics.extend([Metric::SolarEnergy, Metric::GridEnergy, Metric::SolarShare, Metric::SelfConsumption, Metric::Independence, Metric::SolarSavings, Metric::SurplusValue]);
            }
            return metrics;
        }
        if let Some(name) = device_graph::group_name(id) {
            let mut metrics = Vec::new();
            let (_, values) = self.graph_device(id);
            // Group membership is derived from the current live device list.
            // A refresh can replace that list before all derived group indices
            // are rebuilt, so never index it without checking the current bounds.
            // Read the ledger once rather than reacquiring its lock for every
            // metric/device pair while constructing the graph editor.
            let group_metrics: std::collections::HashSet<_> = self.live.groups.iter()
                .find(|group| group.name == name)
                .map(|group| {
                    let ledger = self.energy_ledger.read().unwrap_or_else(|error| error.into_inner());
                    group.members.iter()
                        .filter_map(|&index| self.live.entries.get(index))
                        .flat_map(|entry| ledger.device_metrics(&entry.id))
                        .collect()
                })
                .unwrap_or_default();
            for metric in [Metric::Temperature, Metric::Humidity, Metric::Co2, Metric::Illuminance, Metric::Noise, Metric::Pressure] {
                if values.iter().any(|(m, v)| *m == metric && v.is_some())
                    || group_metrics.contains(&metric) {
                    metrics.push(metric);
                }
            }
            // Only configured rooms have daily energy history.
            if !name.is_empty() {
                for raw in &self.settings.ains {
                    let key = crate::fritz::canonical_device_key(raw);
                    if self.settings.device_group_assignments.get(&key).is_some_and(|group| group == name) {
                        let metric = if self.settings.input_ains.contains(&crate::device::DeviceId::parse(raw)) {
                            Metric::SolarEnergy
                        } else { Metric::HomeEnergy };
                        if !metrics.contains(&metric) { metrics.push(metric); }
                    }
                }
            }
            return metrics;
        }
        let (_, values) = self.graph_device(id);
        let mut metrics = self.energy_ledger.read().unwrap_or_else(|error| error.into_inner()).device_metrics(id);
        for (metric, value) in values {
            if value.is_some_and(f64::is_finite) && !metrics.contains(&metric) { metrics.push(metric); }
        }
        if metrics.contains(&Metric::Power) && !metrics.contains(&Metric::Energy) { metrics.push(Metric::Energy); }
        metrics.sort_by_key(|metric| metric.label());
        metrics.dedup();
        metrics
    }

    fn graph_data(&self, id: &str, config: &DeviceGraph) -> Data {
        use chrono::Datelike;
        if config.kind.ranking() {
            let metric = config.metrics[0];
            let ranked_value = |name: String, entry: &super::environment::TemperatureEntry| {
                let v = ranking_value(entry, metric)?;
                let v = if metric == Metric::Temperature { temperature_in_unit(v, &self.settings.temperature_unit) } else { v };
                Some((name, v.to_bits()))
            };
            let mut ranking: Vec<_> = if id == device_graph::ROOMS_KEY {
                self.live.groups.iter().filter(|group| metric != Metric::Power || (!group.incomplete_power && !self.startup_power_pending))
                    .filter_map(|group| ranked_value(if group.name.is_empty() {
                        crate::i18n::tr(&self.settings.language, "Unassigned").to_owned()
                    } else { group.name.clone() }, &group.totals)).collect()
            } else {
                self.live.entries.iter().filter_map(|entry| ranked_value(entry.name.clone(), entry)).collect()
            };
            ranking.sort_by(|a,b| f64::from_bits(b.1).total_cmp(&f64::from_bits(a.1)).then_with(|| a.0.cmp(&b.0)));
            return Data { first: 0, stride: 1, daily: false, series: Vec::new(), ranking };
        }
        let (_, live) = self.graph_device(id);
        let daily = config.metrics.first().is_some_and(|metric| metric.daily());
        let today = Local::now().date_naive();
        let count = crate::energy_ledger::TEMPERATURE_BUCKETS_PER_DAY * if config.long_range { 3 } else { 1 };
        let first = if daily { i64::from(today.num_days_from_ce()) - 6 } else { chrono::Utc::now().timestamp().div_euclid(300) - count as i64 + 1 };
        let convert = |metric, value: f64| if matches!(metric, Metric::Temperature | Metric::FeelsLike) { temperature_in_unit(value, &self.settings.temperature_unit) } else { value };
        let group = device_graph::group_name(id);
        let section = id == device_graph::DAILY_KEY || device_graph::power_section(id) || group.is_some();
        let history = if daily && section {
            if let Some(name) = group { self.menu_energy_cache.groups.read(name).unwrap_or_default() }
            else { self.menu_energy_cache.daily.read("all").unwrap_or_default() }
        } else { Vec::new() };
        let (imports, exports) = if daily && (id == device_graph::DAILY_KEY || device_graph::power_section(id)) {
            self.menu_energy_cache.flows.read("all").unwrap_or_default()
        } else { Default::default() };
        let series = config.metrics.iter().map(|&metric| {
            if daily && section {
                if matches!(metric, Metric::GridCost | Metric::SolarSavings | Metric::SurplusValue) {
                    let price = super::energy_view::parse_energy_price(&self.settings.energy_price_per_kwh);
                    let samples: Vec<Option<f64>> = (0..7).map(|offset| {
                        let date = today - chrono::Duration::days(6 - offset as i64);
                        let price = price?;
                        let amount_wh = match metric {
                            Metric::GridCost => imports.get(&date).copied()?,
                            Metric::SolarSavings => {
                                let generation = history.iter().find(|(day, _, _)| *day == date).and_then(|(_, solar, _)| *solar)?;
                                let exported = exports.get(&date).copied()?;
                                (generation - exported).max(0.0)
                            }
                            Metric::SurplusValue => exports.get(&date).copied()?,
                            _ => return None,
                        };
                        Some(amount_wh / 1000.0 * price)
                    }).collect();
                    let samples: [Option<f64>; 7] = samples.try_into().unwrap_or([None; 7]);
                    let current = samples[6];
                    return Series { metric, samples: samples.to_vec(), current, estimated: true };
                }
                let daily_metric = match metric {
                    Metric::SolarEnergy => DailyMetric::Solar,
                    Metric::HomeEnergy => DailyMetric::Home,
                    Metric::GridEnergy => DailyMetric::Grid,
                    Metric::SolarShare => DailyMetric::Ratio,
                    Metric::SelfConsumption => DailyMetric::SelfConsumption,
                    Metric::Independence => DailyMetric::Independence,
                    _ => return Series { metric, samples: vec![None; 7], current: None, estimated: false },
                };
                let (samples, estimated) = daily_graphs::configurable_series(daily_metric, &history,
                    Some(&imports), Some(&exports), today);
                let current = samples.last().copied().flatten();
                return Series { metric, samples, current, estimated };
            }
            if daily {
                let (samples, estimated) = self.menu_energy_cache.device.read(id).unwrap_or_default();
                let current = samples[6];
                return Series { metric, samples: samples.to_vec(), current, estimated };
            }
            let raw = if let Some(name) = group {
                self.energy_ledger.read().unwrap_or_else(|error| error.into_inner()).room_series(name, &self.settings, metric, first, count)
            } else {
                let history_id = if device_graph::power_section(id) { device_graph::CURRENT_POWER_KEY } else { id };
                self.energy_ledger.read().unwrap_or_else(|error| error.into_inner()).device_series(history_id, metric, first, count)
            };
            let samples = raw.into_iter().map(|value| value.map(|v| convert(metric, v))).collect();
            let current = live.iter().find(|(m, _)| *m == metric).and_then(|(_, value)| *value).filter(|v| v.is_finite()).map(|v| convert(metric, v));
            Series { metric, samples, current, estimated: false }
        }).collect();
        Data { first, stride: 1, daily, series, ranking: Vec::new() }
    }

    pub(super) fn open_device_graph(&mut self, raw_id: &str, index: Option<usize>) {
        let id = device_graph::graph_key(raw_id);
        let templates = if index.is_none() {
            graph_templates(&id, &self.graph_metrics(&id), &self.settings.language)
        } else { Vec::new() };
        let config = if let Some(index) = index {
            self.settings.device_graphs.get(&id).and_then(|graphs| graphs.get(index)).cloned()
        } else { templates.first().map(|(_, config)| config.clone()) };
        if let Some(config) = config {
            self.daily_graph = None;
            if id == device_graph::DAILY_KEY {
                self.settings.collapsed_menu_sections.remove("daily-energy-history");
            } else if id == device_graph::CURRENT_POWER_KEY {
                self.settings.collapsed_menu_sections.remove("summary");
            } else if id == device_graph::POWER_OVERVIEW_KEY {
                self.settings.collapsed_menu_sections.remove("total-power-overview");
            } else if let Some(name) = device_graph::group_name(&id) {
                self.settings.collapsed_menu_sections.remove("temperatures");
                self.settings.expanded_groups.insert(name.to_owned());
            } else {
                self.settings.expanded_devices.insert(id.clone());
            }
            self.device_graph_editor = Some(Editor { id, index, new_graph: index.is_none(), config, templates });
            self.scroll_to_new_graph = false;
            if index.is_none() { self.save_device_graph(); }
        }
    }

    pub(super) fn save_device_graph(&mut self) {
        let Some(editor) = self.device_graph_editor.as_mut() else { return; };
        if !editor.config.normalize() { return; }
        let graphs = self.settings.device_graphs.entry(editor.id.clone()).or_default();
        if let Some(index) = editor.index {
            let Some(graph) = graphs.get_mut(index) else { return; };
            if *graph == editor.config { return; }
            *graph = editor.config.clone();
        } else {
            editor.index = Some(graphs.len());
            graphs.push(editor.config.clone());
        }
        self.schedule_settings_save();
    }

    pub(super) fn delete_device_graph(&mut self) {
        let Some(editor) = self.device_graph_editor.take() else { return; };
        if let Some(index) = editor.index {
            if let Some(graphs) = self.settings.device_graphs.get_mut(&editor.id) {
                if index < graphs.len() { graphs.remove(index); }
                if graphs.is_empty() { self.settings.device_graphs.remove(&editor.id); }
            }
            self.schedule_settings_save();
        }
    }

    pub(super) fn device_graph_add_button(&self, id: &str) -> cosmic::Element<'static, Message> {
        let id = device_graph::graph_key(id);
        let label = crate::i18n::tr(&self.settings.language, "Add graph");
        if self.graph_metrics(&id).is_empty() {
            return widget::Space::new().width(24).into();
        }
        widget::button::icon(widget::icon::from_name("list-add-symbolic").size(16))
            .name(label).tooltip(label).width(24).height(24).padding(4)
            .on_press(Message::OpenDeviceGraph(id, None)).into()
    }

    pub(super) fn device_graph_previews(&self, raw_id: &str) -> Option<cosmic::Element<'static, Message>> {
        let id = device_graph::graph_key(raw_id);
        let graphs = self.settings.device_graphs.get(&id)?;
        if graphs.is_empty() { return None; }
        let spacing = cosmic::theme::spacing();
        let section = format!("graphs:{id}");
        let collapsed = self.settings.collapsed_menu_sections.contains(&section);
        let heading = super::widgets::popup_section_heading(
            widget::Row::new().push(widget::text::body(crate::i18n::tr(&self.settings.language, "Graphs").to_owned()).width(Length::Fill)),
            collapsed,
            Message::ToggleMenuSection(section),
        );
        let mut rows = widget::Column::new().spacing(spacing.space_xs).width(Length::Fill).push(heading);
        if collapsed { return Some(rows.into()); }
        let mut index = 0;
        let preview = |index: usize| {
            let config = graphs[index].clone();
            let data = self.graph_data(&id, &config);
            let language = self.settings.language.clone();
            let unit = self.settings.temperature_unit.clone();
            let currency = self.settings.energy_currency.clone();
            widget::container(widget::lazy((id.clone(), index, config, data, language, unit, currency),
                |(id, index, config, data, language, unit, currency)| -> cosmic::Element<'static, Message> {
                    let card = widget::button::custom(widget::Column::new().spacing(4).width(Length::Fill)
                        .push(widget::Row::new().align_y(Alignment::Center)
                            .push(widget::Column::new().spacing(0).width(Length::Fill)
                                .push(widget::text::caption(title(config, language)))
                                .push(widget::Space::new().height(Length::Fixed(16.0))))
                            .push(widget::icon::from_name("view-fullscreen-symbolic").size(16)))
                        .push(chart(data, config, language, unit, currency, false)))
                        .padding(cosmic::theme::spacing().space_xs).width(Length::Fill).class(cosmic::theme::Button::Text)
                        .on_press(Message::OpenDeviceGraph(id.clone(), Some(*index)));
                    widget::Row::new().width(Length::Fill).align_y(Alignment::Start).push(card)
                        .push(widget::Column::new().width(Length::Fixed(24.0)).align_x(Alignment::Center)
                            .padding([cosmic::theme::spacing().space_xs, 0, 0, 0])
                            .push(arrow(language, id, *index, true)).push(arrow(language, id, *index, false))).into()
                })).width(Length::Fill)
        };
        while index < graphs.len() {
            if graphs[index].full_width {
                rows = rows.push(preview(index));
                index += 1;
            } else if index + 1 < graphs.len() && !graphs[index + 1].full_width {
                rows = rows.push(widget::Row::new().spacing(spacing.space_xs).width(Length::Fill).push(preview(index)).push(preview(index + 1)));
                index += 2;
            } else {
                rows = rows.push(widget::Row::new().spacing(spacing.space_xs).width(Length::Fill).push(preview(index)).push(widget::Space::new().width(Length::Fill)));
                index += 1;
            }
        }
        Some(rows.into())
    }

    pub(super) fn device_graph_title(&self, editor: &Editor) -> String {
        self.graph_device(&editor.id).0
    }

    pub(super) fn device_graph_detail(&self, editor: &Editor) -> cosmic::Element<'static, Message> {
        let language = &self.settings.language;
        let unit = &self.settings.temperature_unit;
        let currency = &self.settings.energy_currency;
        let tr = |key| crate::i18n::tr(language, key);
        let spacing = cosmic::theme::spacing();
        let config = &editor.config;
        let data = self.graph_data(&editor.id, config);
        let mut metrics = self.graph_metrics(&editor.id);
        for metric in &config.metrics { if !metrics.contains(metric) { metrics.push(*metric); } }
        if config.kind.ranking_share() { metrics = vec![Metric::Power]; }
        else if config.kind.ranking() { metrics = ranking_metrics(); }
        let primary = config.metrics[0];
        let labels = metrics.iter().map(|m| tr(m.label()).to_owned()).collect::<Vec<_>>();
        let selected = metrics.iter().position(|&m| m == primary);
        let mut kinds = Kind::ALL.to_vec();
        if matches!(editor.id.as_str(), device_graph::DEVICES_KEY | device_graph::ROOMS_KEY) { kinds.extend([Kind::Ranking, Kind::RankingPie, Kind::RankingDonut]); }
        let kind_labels = kinds.iter().map(|kind| tr(if *kind == Kind::Ranking && editor.id == device_graph::ROOMS_KEY { "Room ranking" } else { kind.label() }).to_owned()).collect::<Vec<_>>();
        let kind = kinds.iter().position(|&kind| kind == config.kind);
        let mut controls = widget::Column::new().spacing(spacing.space_xs).width(Length::Fill);
        if editor.new_graph && !editor.templates.is_empty() {
            let template_labels = editor.templates.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
            let selected_template = editor.templates.iter().position(|(_, template)| template == config);
            let templates = editor.templates.clone();
            controls = controls
                .push(widget::text::caption(tr("Graph template")))
                .push(widget::dropdown::dropdown(template_labels, selected_template, move |i| {
                    Message::EditDeviceGraph(Edit::Template(templates[i].1.clone()))
                }));
        }
        controls = controls.push(widget::text::caption(tr("Graph value")))
            .push(widget::dropdown::dropdown(labels, selected, { let metrics = metrics.clone(); move |i| Message::EditDeviceGraph(Edit::Primary(metrics[i])) }))
            .push(widget::text::caption(tr("Graph type")))
            .push(widget::dropdown::dropdown(kind_labels, kind, move |i| Message::EditDeviceGraph(Edit::Kind(kinds[i]))));
        if config.kind.ranking() {
            let value = config.ranking_limit.to_string();
            controls = controls.push(widget::text::caption(tr(if editor.id == device_graph::ROOMS_KEY { "Maximum ranked rooms" } else { "Maximum ranked devices" })))
                .push(widget::Row::new().spacing(spacing.space_xxs).align_y(Alignment::Center)
                    .push(widget::text_input("0", value)
                        .width(Length::Fixed(56.0))
                        .on_input(|value| Message::EditDeviceGraph(Edit::RankingLimit(value))))
                    .push(widget::Column::new().spacing(0)
                        .push(widget::button::text("+").padding(spacing.space_xxxs)
                            .on_press_maybe(config.ranking_limit.checked_add(1).map(|limit| Message::EditDeviceGraph(Edit::RankingLimit(limit.to_string())))))
                        .push(widget::button::text("−").padding(spacing.space_xxxs)
                            .on_press_maybe((config.ranking_limit > 0).then(|| Message::EditDeviceGraph(Edit::RankingLimit(config.ranking_limit.saturating_sub(1).to_string()))))))
                    .push(widget::text::caption(tr("All ranked devices"))));
        }
        if !config.kind.ranking() {
        for metric in metrics.iter().copied().filter(|&m| m != primary && primary.compatible(m)) {
            controls = controls.push(widget::checkbox(config.metrics.contains(&metric)).label(tr(metric.label()))
                .on_toggle(move |checked| Message::EditDeviceGraph(Edit::Value(metric, checked))));
        }
        if matches!(config.kind, Kind::Bar | Kind::Area) && config.metrics.len() > 1 {
            controls = controls.push(widget::checkbox(config.stacked).label(tr("device-graph-stack"))
                .on_toggle(|checked| Message::EditDeviceGraph(Edit::Stacked(checked))));
        }
        if !data.daily && !matches!(config.kind, Kind::Pie | Kind::Donut) {
            let mut range = widget::Row::new().spacing(spacing.space_xs);
            for (label, long) in [("24h", false), ("72h", true)] {
                range = range.push(widget::button::text(label)
                    .class(if config.long_range == long { cosmic::theme::Button::Suggested } else { cosmic::theme::Button::Text })
                    .on_press(Message::EditDeviceGraph(Edit::Range(long))));
            }
            controls = controls.push(range);
        }
        }
        let mut content = widget::Column::new().spacing(spacing.space_s).width(Length::Fill)
            .push(widget::text::title3(title(config, language)))
            .push(widget::container(widget::lazy((data.clone(), config.clone(), language.clone(), unit.clone(), currency.clone()),
                |(data, config, language, unit, currency)| chart(data, config, language, unit, currency, true))).width(Length::Fill));
        for series in &data.series {
            let (min, max, sum, n) = series.samples.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY, 0.0, 0usize),
                |(min,max,sum,n), &v| (min.min(v),max.max(v),sum+v,n+1));
            content = content.push(widget::text::caption(tr(series.metric.label())));
            let mut stats = widget::Row::new().spacing(spacing.space_xs).width(Length::Fill);
            for (key, value) in [("Min", (n>0).then_some(min)), ("Average", (n>0).then(|| sum/n as f64)),
                ("Max", (n>0).then_some(max)), ("Last", series.current)] {
                let display = if key == "Average" && series.metric.unit().is_empty() {
                    value.map(|v| format!("{:.0}%", v * 100.0)).unwrap_or_else(|| "—".into())
                } else { label(series.metric, value, unit, currency, language, series.estimated) };
                stats = stats.push(widget::Column::new().width(Length::Fill)
                    .push(widget::text::caption(tr(key))).push(widget::text::body(display)));
            }
            content = content.push(stats);
        }
        let actions = widget::Row::new().spacing(spacing.space_s).align_y(Alignment::Center)
            .push(widget::button::destructive(tr("Delete graph")).on_press(Message::DeleteDeviceGraph));
        content.push(widget::divider::horizontal::default()).push(controls).push(actions)
            .push(widget::divider::horizontal::default())
            .push(graph_explanation(&editor.id, config, &data, language))
            .padding(spacing.space_s).into()
    }
}


fn ranking_metrics() -> Vec<Metric> {
    vec![Metric::Power, Metric::Temperature, Metric::Humidity, Metric::Co2, Metric::Illuminance, Metric::Noise, Metric::Pressure]
}

fn ranking_value(e: &super::environment::TemperatureEntry, metric: Metric) -> Option<f64> {
    match metric {
        Metric::Power => e.power_w.map(|v| v as f64).filter(|v| *v >= 0.0),
        Metric::Temperature => Some(e.temperature_c),
        Metric::Humidity => e.humidity_percent,
        Metric::Co2 => e.co2_ppm,
        Metric::Illuminance => e.illuminance_lux,
        Metric::Noise => e.noise_db,
        Metric::Pressure => e.pressure_hpa,
        _ => None,
    }.filter(|v| v.is_finite())
}

fn ranking_share_chart(data: &Data, config: &DeviceGraph, language: &str, unit: &str, currency: &str, large: bool) -> cosmic::Element<'static, Message> {
    let mut entries: Vec<(String, f64)> = data.ranking.iter()
        .map(|(name, bits)| (name.clone(), f64::from_bits(*bits)))
        .filter(|(_, value)| value.is_finite() && *value > 0.0).collect();
    let total: f64 = entries.iter().map(|(_, v)| v).sum();
    if !total.is_finite() || total <= 0.0 { return widget::text::caption("—").into(); }
    if config.ranking_limit > 0 && entries.len() > config.ranking_limit {
        let other = entries.drain(config.ranking_limit..).map(|(_, v)| v).sum();
        entries.push((crate::i18n::tr(language, "Other").to_owned(), other));
    }
    let mut column = widget::Column::new().spacing(4).width(Length::Fill)
        .push(widget::Canvas::new(SharePlot { values: entries.iter().map(|(_, v)| *v).collect(), donut: config.kind == Kind::RankingDonut })
            .width(Length::Fill).height(if large { 300 } else { 160 }));
    column = column.push(share_legend(entries.iter().map(|(name, value)| (
        name.clone(), format!("{} ({:.1}%)", label(Metric::Power, Some(*value), unit, currency, language, false), value / total * 100.0)
    )), large));
    column.into()
}

fn ranking_chart(data: &Data, config: &DeviceGraph, language: &str, unit: &str, currency: &str, _large: bool) -> cosmic::Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let mut chart = widget::Column::new().spacing(spacing.space_xxs).width(Length::Fill);
    let low = data.ranking.iter().map(|r| f64::from_bits(r.1)).fold(0.0_f64, f64::min);
    let high = data.ranking.iter().map(|r| f64::from_bits(r.1)).fold(0.0_f64, f64::max);
    for (name, bits) in data.ranking.iter().take(if config.ranking_limit > 0 { config.ranking_limit } else { usize::MAX }) {
        let v = f64::from_bits(*bits);
        let fraction = if high > low { ((v-low)/(high-low)) as f32 } else { 0.0 };
        chart = chart.push(widget::Row::new().spacing(0).align_y(Alignment::Center)
            .push(widget::container(widget::text::caption(name.clone()).wrapping(cosmic::iced::core::text::Wrapping::None))
                .width(Length::FillPortion(2))
                .padding([0, spacing.space_l + spacing.space_xs, 0, 0]))
            .push(cosmic::iced::widget::ProgressBar::new(0.0..=1.0, fraction).length(Length::FillPortion(3)).girth(8))
            .push(widget::container(widget::text::caption(label(config.metrics[0], Some(v), unit, currency, language, false)))
                .width(Length::Shrink).padding([0, 0, 0, spacing.space_xxs])));
    }
    if data.ranking.is_empty() { chart = chart.push(widget::text::caption("—")); }
    chart.into()
}
