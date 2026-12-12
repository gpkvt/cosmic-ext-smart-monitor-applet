//! Seven-day charts use the same calendar totals as the energy table.
use super::{Message, cache::DailyEnergy, widgets::surface_card};
use chrono::{Local, NaiveDate};
use cosmic::{iced::{Alignment, Length}, widget};
use std::{cell::RefCell, collections::{BTreeMap, HashMap}, fmt::Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DailyMetric {
    Solar,
    Home,
    Grid,
    Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DayValue {
    value: f64,
    minimum: bool,
    estimated: bool,
}

impl DayValue {
    fn known(value: f64) -> Self {
        Self { value, minimum: false, estimated: false }
    }

    pub(super) fn label(self, ratio: bool) -> String {
        let prefix = if self.minimum { "≥" } else if self.estimated { "≈" } else { "" };
        if ratio {
            format!("{prefix}{:.1}%", self.value)
        } else {
            let value = if self.minimum { self.value.floor() } else { self.value.round() };
            format!("{prefix}{value:.0} Wh")
        }
    }
}

pub(super) fn grid_value(
    solar: Option<f64>,
    home: Option<f64>,
    import: Option<f64>,
) -> Option<DayValue> {
    let solar = solar.filter(|v| v.is_finite() && *v >= 0.0);
    let home = home.filter(|v| v.is_finite() && *v >= 0.0);
    if let (Some(solar), Some(home)) = (solar, home) {
        if solar == 0.0 || home == 0.0 {
            return Some(DayValue::known(home));
        }
    }
    if let Some(value) = import.filter(|v| v.is_finite() && *v >= 0.0) {
        return Some(DayValue { value, minimum: false, estimated: true });
    }
    Some(DayValue { value: (home? - solar?).max(0.0), minimum: true, estimated: false })
}

impl DailyMetric {
    pub(super) fn title(self, language: &str, has_solar: bool) -> &'static str {
        crate::i18n::tr(language, match self {
            Self::Solar => "SOLAR INPUT",
            Self::Home if has_solar => "HOME USE",
            Self::Home => "GRID USE",
            Self::Grid => "GRID IMPORT",
            Self::Ratio => "IN / OUT %",
        })
    }

    fn color(self) -> &'static str {
        match self {
            Self::Solar => "#73bf69",
            Self::Home => "#5794f2",
            Self::Grid => "#ff9830",
            Self::Ratio => "#b877d9",
        }
    }

    fn label(self, value: Option<DayValue>) -> String {
        value.map(|v| v.label(self == Self::Ratio)).unwrap_or_else(|| "—".into())
    }

    fn unit(self) -> &'static str {
        if self == Self::Ratio { "%" } else { "Wh" }
    }
}

type Series = [Option<DayValue>; 7];

fn dates(today: NaiveDate) -> [NaiveDate; 7] {
    std::array::from_fn(|i| today - chrono::Duration::days(6 - i as i64))
}

fn series(metric: DailyMetric, history: &DailyEnergy, imports: Option<&BTreeMap<NaiveDate, f64>>, today: NaiveDate) -> Series {
    dates(today).map(|date| {
        let (solar, home) = history.iter().find(|(day, _, _)| *day == date)
            .map(|(_, input, output)| (*input, *output)).unwrap_or_default();
        match metric {
            DailyMetric::Grid => grid_value(solar, home, imports.and_then(|m| m.get(&date).copied())),
            DailyMetric::Solar => solar.map(DayValue::known),
            DailyMetric::Home => home.map(DayValue::known),
            DailyMetric::Ratio => crate::energy::energy_input_output_ratio_percent(solar, home).map(DayValue::known),
        }.filter(|v| v.value.is_finite() && v.value >= 0.0)
    })
}

fn ceiling(values: &Series) -> f64 {
    let max = values.iter().flatten().map(|v| v.value).fold(0.0, f64::max);
    if max <= 0.0 { return 1.0; }
    let magnitude = 10_f64.powf(max.log10().floor());
    (max / magnitude).ceil() * magnitude
}

thread_local! {
    // At most eight handles (four metrics, preview and detail). Regenerate
    // only when the seven-day snapshot changes, not for panel animation frames.
    static PLOTS: RefCell<HashMap<(DailyMetric, bool), (Series, widget::svg::Handle)>> =
        RefCell::new(HashMap::new());
}

fn plot(metric: DailyMetric, values: Series, large: bool) -> widget::svg::Handle {
    PLOTS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (metric, large);
        if let Some((old, handle)) = cache.get(&key) {
            if *old == values { return handle.clone(); }
        }
        let (width, height) = if large { (560.0, 280.0) } else { (280.0, 92.0) };
        let color = metric.color();
        let limit = ceiling(&values);
        let mut svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#);
        for tick in 0..=4 {
            let y = height - 1.0 - (height - 2.0) * f64::from(tick) / 4.0;
            let _ = write!(svg, r##"<path d="M0 {y:.2}H{width}" stroke="#8c939e" stroke-opacity=".28" stroke-width="1"/>"##);
        }
        let cell = width / 7.0;
        for (i, sample) in values.iter().enumerate() {
            let Some(sample) = sample else { continue; };
            let bar_width = cell * 0.64;
            let bar_height = (sample.value / limit * (height - 2.0)).clamp(1.0, height - 2.0);
            let x = cell * (i as f64 + 0.5) - bar_width / 2.0;
            let y = height - 1.0 - bar_height;
            let (fill, dash) = if sample.minimum { ("none", "4 3") } else { (color, "none") };
            let opacity = if sample.estimated { 0.45 } else { 0.72 };
            let _ = write!(svg, r#"<rect x="{x:.2}" y="{y:.2}" width="{bar_width:.2}" height="{bar_height:.2}" rx="1" fill="{fill}" fill-opacity="{opacity}" stroke="{color}" stroke-width="1" stroke-dasharray="{dash}"/>"#);
        }
        svg.push_str("</svg>");
        let handle = widget::svg::Handle::from_memory(svg.into_bytes());
        cache.insert(key, (values, handle.clone()));
        handle
    })
}

fn legend(metric: DailyMetric, language: &str, has_solar: bool) -> cosmic::Element<'static, Message> {
    let color = metric.color();
    let rgb = u32::from_str_radix(&color[1..], 16).unwrap_or_default();
    let swatch = widget::container(widget::Space::new())
        .width(12)
        .height(8)
        .style(move |_| widget::container::Style::default().background(cosmic::iced::Color::from_rgb8(
            (rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8,
        )));
    widget::Row::new().spacing(6).align_y(Alignment::Center)
        .push(swatch)
        .push(widget::text::caption(metric.title(language, has_solar)))
        .into()
}

fn graph(metric: DailyMetric, values: Series, language: &str, today: NaiveDate, large: bool) -> cosmic::Element<'static, Message> {
    let height = if large { 280 } else { 92 };
    let limit = ceiling(&values);
    let mut ticks = widget::Column::new().width(Length::Fixed(if large { 62.0 } else { 40.0 })).height(height);
    for i in (0..=4).rev() {
        let value = limit * f64::from(i) / 4.0;
        if i != 4 { ticks = ticks.push(widget::Space::new().height(Length::Fill)); }
        ticks = ticks.push(widget::text::caption(if limit < 10.0 { format!("{value:.1}") } else { format!("{value:.0}") }));
    }
    let image = widget::svg(plot(metric, values, large))
        .width(Length::Fill)
        .height(height)
        .content_fit(cosmic::iced::ContentFit::Fill);
    let mut labels = widget::Row::new().width(Length::Fill);
    for date in dates(today) {
        let label = if large {
            if date == today { crate::i18n::tr(language, "Today").to_owned() } else { crate::i18n::system_date(date) }
        } else {
            date.format("%d").to_string()
        };
        labels = labels.push(widget::text::caption(label).width(Length::Fill).align_x(Alignment::Center));
    }
    widget::Row::new().spacing(4).width(Length::Fill)
        .push(ticks)
        .push(widget::Column::new().spacing(4).width(Length::Fill)
            .push(image)
            .push(labels))
        .into()
}

pub(super) fn previews(language: &str, history: &DailyEnergy, imports: Option<&BTreeMap<NaiveDate, f64>>, has_solar: bool, today: NaiveDate) -> cosmic::Element<'static, Message> {
    let metrics: &[DailyMetric] = if has_solar {
        &[DailyMetric::Solar, DailyMetric::Home, DailyMetric::Grid, DailyMetric::Ratio]
    } else {
        &[DailyMetric::Home]
    };
    let spacing = cosmic::theme::spacing();
    let mut cards = widget::Column::new().spacing(spacing.space_xs).width(Length::Fill);
    for pair in metrics.chunks(2) {
        let mut row = widget::Row::new().spacing(spacing.space_xs).width(Length::Fill);
        for &metric in pair {
            let values = series(metric, history, imports, today);
            let header = widget::Row::new().spacing(6).align_y(Alignment::Center)
                .push(legend(metric, language, has_solar))
                .push(widget::Space::new().width(Length::Fill))
                .push(widget::text::body(metric.label(values[6])))
                .push(widget::icon::from_name("view-fullscreen-symbolic").size(16));
            let card = widget::Column::new().spacing(6).width(Length::Fill)
                .push(header)
                .push(graph(metric, values, language, today, false));
            row = row.push(widget::button::custom(card)
                .width(Length::Fill)
                .padding(spacing.space_xs)
                .class(cosmic::theme::Button::Text)
                .on_press(Message::ShowDailyGraph(Some(metric))));
        }
        cards = cards.push(row);
    }
    widget::container(cards).width(Length::Fill).padding([spacing.space_xs, spacing.space_s]).into()
}

pub(super) fn detail(language: &str, metric: DailyMetric, history: &DailyEnergy, imports: Option<&BTreeMap<NaiveDate, f64>>, has_solar: bool) -> cosmic::Element<'static, Message> {
    let today = Local::now().date_naive();
    let values = series(metric, history, imports, today);
    let mut count = 0;
    let mut sum = 0.0;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut estimated = false;
    for value in values.iter().flatten().filter(|v| !v.minimum) {
        count += 1;
        sum += value.value;
        min = min.min(value.value);
        max = max.max(value.value);
        estimated |= value.estimated;
    }
    let aggregate = |value| (count > 0).then_some(DayValue { value, estimated, minimum: false });
    let tr = |key| crate::i18n::tr(language, key);
    let spacing = cosmic::theme::spacing();
    let mut stats = widget::Row::new().spacing(spacing.space_s).width(Length::Fill);
    for (name, value) in [("Min", aggregate(min)), ("Average", aggregate(sum / f64::from(count.max(1)))), ("Max", aggregate(max)), ("Last", values[6])] {
        stats = stats.push(widget::Column::new().width(Length::Fill).spacing(4)
            .push(widget::text::caption(tr(name)))
            .push(widget::text::title3(metric.label(value))));
    }
    let mut content = widget::Column::new().spacing(spacing.space_s).width(Length::Fill)
        .push(widget::text::caption(format!("{} · {}", tr("DAILY ENERGY · LAST 7 DAYS"), metric.unit())))
        .push(graph(metric, values, language, today, true))
        .push(legend(metric, language, has_solar))
        .push(stats);
    if values.iter().flatten().any(|v| v.estimated || v.minimum) {
        content = content.push(widget::text::caption(tr("≈ Estimated · ≥ Minimum only (excluded from statistics)")));
    }
    let mut rows = widget::Column::new().spacing(6).width(Length::Fill)
        .push(widget::divider::horizontal::default());
    for (date, value) in dates(today).into_iter().zip(values).rev() {
        let label = if date == today { tr("Today").to_owned() } else { crate::i18n::system_date(date) };
        rows = rows.push(widget::Row::new().spacing(8).width(Length::Fill)
            .push(widget::text::body(label).width(Length::Fill))
            .push(widget::text::body(metric.label(value)).align_x(Alignment::End)));
    }
    surface_card(content.push(rows).into(), spacing.space_s)
}
