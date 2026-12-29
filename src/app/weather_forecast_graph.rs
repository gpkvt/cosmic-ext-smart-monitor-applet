//! Compact graphs for the existing Open-Meteo daily forecast.
use super::Message;
use crate::weather::{WeatherForecast, WeatherForecastDay};
use cosmic::{
    iced::{Alignment, Color, Length, Pixels, Point, Rectangle, Size, mouse},
    widget::{self, canvas},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Metric { Temperature, Wind, Rain, Snow }

struct Plot {
    days: Vec<WeatherForecastDay>,
    metric: Metric,
    temperature_unit: String,
    cache: canvas::Cache<cosmic::Renderer>,
}

impl Plot {
    fn values(&self) -> Vec<Option<f64>> {
        self.days.iter().map(|day| match self.metric {
            Metric::Temperature => Some(day.max_temperature_c),
            Metric::Wind => Some(day.wind_speed_kmh),
            Metric::Rain => day.rain_mm,
            Metric::Snow => day.snowfall_cm,
        }).collect()
    }

    fn bounds(&self) -> (f64, f64) {
        let values = self.values();
        let mut minimum = values.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let mut maximum = values.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
        if self.metric == Metric::Temperature {
            for day in &self.days {
                minimum = minimum.min(day.min_temperature_c);
                maximum = maximum.max(day.max_temperature_c);
            }
        }
        if !minimum.is_finite() || !maximum.is_finite() { return (0.0, 1.0); }
        if (maximum - minimum).abs() < f64::EPSILON {
            maximum += 1.0;
            minimum = if self.metric == Metric::Temperature { minimum - 1.0 } else { (minimum - 1.0).max(0.0) };
        } else if self.metric != Metric::Temperature {
            minimum = 0.0;
        } else {
            let padding = (maximum - minimum) * 0.12;
            minimum -= padding;
            maximum += padding;
        }
        (minimum, maximum)
    }

    fn y(value: f64, minimum: f64, maximum: f64, top: f32, bottom: f32) -> f32 {
        bottom - ((value - minimum) / (maximum - minimum)).clamp(0.0, 1.0) as f32 * (bottom - top)
    }
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for Plot {
    type State = ();

    fn draw(&self, _state: &Self::State, renderer: &cosmic::Renderer, _theme: &cosmic::Theme,
        bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let geometry = self.cache.draw(renderer, bounds.size(), |frame| {
            let (minimum, maximum) = self.bounds();
            let left = 34.0;
            let right = (frame.width() - 8.0).max(left + 1.0);
            let top = 7.0;
            let bottom = (frame.height() - 7.0).max(top + 1.0);
            let grid = Color { a: 0.28, ..Color::from_rgb8(140, 147, 158) };
            for tick in 0..=3 {
                let fraction = tick as f64 / 3.0;
                let value = minimum + (maximum - minimum) * fraction;
                let y = bottom - (bottom - top) * fraction as f32;
                frame.stroke(&canvas::Path::line(Point::new(left, y), Point::new(right, y)),
                    canvas::Stroke::default().with_color(grid));
                let label_value = if self.metric == Metric::Temperature {
                    super::environment::temperature_in_unit(value, &self.temperature_unit)
                } else { value };
                frame.fill_text(canvas::Text {
                    content: format!("{label_value:.0}"), position: Point::new(0.0, y - 6.0),
                    size: Pixels(9.0), color: Color::from_rgb8(150, 155, 164),
                    max_width: 30.0, ..Default::default()
                });
            }
            let count = self.days.len().max(1);
            let slot = (right - left) / count as f32;
            let x = |index: usize| left + slot * (index as f32 + 0.5);
            let y = |value: f64| Self::y(value, minimum, maximum, top, bottom);
            let color = match self.metric {
                Metric::Temperature => Color::from_rgb8(245, 158, 66),
                Metric::Wind => Color::from_rgb8(70, 166, 220),
                Metric::Rain => Color::from_rgb8(75, 145, 225),
                Metric::Snow => Color::from_rgb8(165, 205, 235),
            };
            match self.metric {
                Metric::Temperature => {
                    let mut previous_high = None;
                    let mut previous_low = None;
                    for (index, day) in self.days.iter().enumerate() {
                        let high = Point::new(x(index), y(day.max_temperature_c));
                        let low = Point::new(x(index), y(day.min_temperature_c));
                        frame.stroke(&canvas::Path::line(high, low),
                            canvas::Stroke::default().with_color(color).with_width(2.0));
                        if let Some(last) = previous_high {
                            frame.stroke(&canvas::Path::line(last, high),
                                canvas::Stroke::default().with_color(color).with_width(1.5));
                        }
                        if let Some(last) = previous_low {
                            frame.stroke(&canvas::Path::line(last, low),
                                canvas::Stroke::default().with_color(Color { a: 0.65, ..color }).with_width(1.0));
                        }
                        previous_high = Some(high);
                        previous_low = Some(low);
                    }
                }
                Metric::Wind => {
                    let mut previous = None;
                    for (index, value) in self.values().into_iter().enumerate() {
                        let Some(value) = value else { previous = None; continue; };
                        let point = Point::new(x(index), y(value));
                        if let Some(last) = previous {
                            frame.stroke(&canvas::Path::line(last, point),
                                canvas::Stroke::default().with_color(color).with_width(2.0));
                        } else { frame.fill(&canvas::Path::circle(point, 2.5), color); }
                        previous = Some(point);
                    }
                }
                Metric::Rain | Metric::Snow => {
                    let bar_width = (slot * 0.48).clamp(2.0, 18.0);
                    for (index, value) in self.values().into_iter().enumerate() {
                        if let Some(value) = value {
                            let bar_top = y(value);
                            let bar = canvas::Path::rectangle(Point::new(x(index) - bar_width / 2.0, bar_top),
                                Size::new(bar_width, (bottom - bar_top).max(1.0)));
                            frame.fill(&bar, color);
                        }
                    }
                }
            }
        });
        vec![geometry]
    }
}

fn chart(language: &str, forecast: &WeatherForecast, temperature_unit: &str, metric: Metric)
    -> cosmic::Element<'static, Message> {
    widget::lazy((forecast.days.clone(), language.to_owned(), temperature_unit.to_owned(), metric),
        |(days, language, unit, metric)| {
            let (title, suffix) = match metric {
                Metric::Temperature => (crate::i18n::tr(&language, "Temperature forecast"), if unit.eq_ignore_ascii_case("F") { "°F" } else { "°C" }),
                Metric::Wind => (crate::i18n::tr(&language, "Wind speed forecast"), "km/h"),
                Metric::Rain => (crate::i18n::tr(&language, "Rainfall forecast"), "mm"),
                Metric::Snow => (crate::i18n::tr(&language, "Snowfall forecast"), "cm"),
            };
            let plot = widget::Canvas::new(Plot { days: days.clone(), metric, temperature_unit: unit,
                cache: canvas::Cache::new() }).width(Length::Fill).height(104);
            let mut labels = widget::Row::new().width(Length::Fill);
            for day in &days {
                let label = chrono::NaiveDate::parse_from_str(&day.date, "%Y-%m-%d")
                    .map(crate::i18n::system_weekday).unwrap_or_else(|_| day.date.clone());
                labels = labels.push(widget::text::caption(label).width(Length::Fill).align_x(Alignment::Center));
            }
            widget::Column::new().spacing(4).width(Length::Fill)
                .push(widget::text::caption(format!("{title} · {suffix}")))
                .push(plot).push(labels).into()
        }).into()
}

pub(super) fn charts(language: &str, forecast: &WeatherForecast, temperature_unit: &str)
    -> cosmic::Element<'static, Message> {
    let spacing = cosmic::theme::spacing();
    let mut graphs = widget::Column::new().spacing(spacing.space_s).width(Length::Fill)
        .push(chart(language, forecast, temperature_unit, Metric::Temperature))
        .push(chart(language, forecast, temperature_unit, Metric::Wind));
    if forecast.days.iter().any(|day| day.rain_mm.is_some()) {
        graphs = graphs.push(chart(language, forecast, temperature_unit, Metric::Rain));
    }
    if forecast.days.iter().any(|day| day.snowfall_cm.is_some()) {
        graphs = graphs.push(chart(language, forecast, temperature_unit, Metric::Snow));
    }
    graphs.into()
}
