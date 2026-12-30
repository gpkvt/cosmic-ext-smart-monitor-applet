mod settings;
mod overview;
mod scroll;

use super::{AppModel, Message, refresh_spinner_frame, settings_section_title};
use super::widgets::{countdown_action_button, icon_action_button};
use cosmic::iced::{Limits, window::Id};
use cosmic::prelude::*;
use cosmic::widget;
use std::time::{Duration, Instant};

impl AppModel {
    pub(super) fn daily_summary(&self) -> String {
        use chrono::Timelike;

        let now = chrono::Local::now();
        let today = now.date_naive();
        let cache = &self.menu_energy_cache;
        let has_input_device = crate::energy::has_input_device(&self.settings);
        let days = cache.daily.read("all").unwrap_or_default();
        let (_, today_input_wh) = crate::energy::energy_for_calendar_days(&days, today, true);
        let (_, today_output_wh) = crate::energy::energy_for_calendar_days(&days, today, false);
        let (grid_import, solar_surplus) = cache.flows.read("all").unwrap_or_default();
        let tr = |key| crate::i18n::tr(&self.settings.language, key);
        let greeting = tr(match now.hour() {
            5..=11 => "Good morning!",
            12..=17 => "Good afternoon!",
            18..=22 => "Good evening!",
            _ => "Good night!",
        });
        let bundle = crate::i18n::summary_bundle(&self.settings.language);
        let mut args = fluent::FluentArgs::new();
        let sentence = |id: &str, args: &fluent::FluentArgs<'_>| {
            let pattern = bundle.get_message(id).and_then(|message| message.value())
                .expect("daily summary message");
            bundle.format_pattern(pattern, Some(args), &mut Vec::new()).into_owned()
        };
        let trivia = crate::i18n::daily_trivia(&self.settings.language, today);
        let trivia = if let Some((year, event)) = trivia.split_once(": ")
            && year.len() == 4 && year.bytes().all(|byte| byte.is_ascii_digit())
        {
            args.set("year", year);
            args.set("event", event);
            sentence("summary-history", &args)
        } else {
            trivia.to_owned()
        };
        let mut summary = format!("{greeting} {trivia}");
        let mut append = |text: String| {
            if summary.chars().count() + 1 + text.chars().count() <= 500 {
                summary.push(' ');
                summary.push_str(&text);
            }
        };
        let weather = self.weather.as_ref().filter(|_| self.settings.weather_enabled && self.weather_error.is_none());
        let outdoor = self.live.outdoor_temperature.filter(|value| value.is_finite())
            .or_else(|| weather.and(self.live.weather_temperature).filter(|value| value.is_finite()));
        let description = weather.map(|w| w.description.trim().trim_end_matches('.'))
            .filter(|value| !value.is_empty());
        if let Some(value) = description {
            args.set("conditions", value);
        }
        if let Some(value) = outdoor {
            args.set("temperature", super::environment::format_temperature(value, &self.settings.temperature_unit));
        }
        if let Some(weather) = weather {
            args.set("humidity", weather.humidity_percent.to_string());
        }
        let weather_id = match (description.is_some(), outdoor.is_some(), weather.is_some()) {
            (true, true, true) => Some("summary-weather-all"),
            (true, false, true) => Some("summary-conditions-humidity"),
            (false, true, true) => Some("summary-temperature-humidity"),
            (_, true, false) => Some("summary-temperature"),
            (false, false, true) => Some("summary-humidity"),
            (false, false, false) => None,
            (true, _, false) => Some("summary-conditions"),
        };
        if let Some(id) = weather_id {
            append(sentence(id, &args));
        }
        // Use completed recent calendar days as a baseline for daily estimates.
        let average = |historical: Vec<f64>| {
            let (sum, count) = historical.into_iter()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .fold((0.0, 0usize), |(sum, count), value| (sum + value, count + 1));
            (count > 0).then(|| sum / count as f64)
        };
        let recent = |date: chrono::NaiveDate| {
            let age = today.signed_duration_since(date).num_days();
            (1..=7).contains(&age)
        };
        let solar_projection = if has_input_device {
            today_input_wh.filter(|value| value.is_finite() && *value >= 0.0).and_then(|current| {
                let historical = average(days.iter().filter(|(date, _, _)| recent(*date))
                    .filter_map(|(_, solar, _)| *solar).collect());
                let daylight = weather.and_then(|weather| {
                    let sunrise = chrono::DateTime::from_timestamp(weather.sunrise_unix, 0)?;
                    let sunset = chrono::DateTime::from_timestamp(weather.sunset_unix, 0)?;
                    if sunrise.with_timezone(&chrono::Local).date_naive() != today
                        || sunset.with_timezone(&chrono::Local).date_naive() != today
                        || sunset <= sunrise {
                        return None;
                    }
                    Some((weather.sunrise_unix, weather.sunset_unix))
                });
                let estimate = if let Some((sunrise, sunset)) = daylight {
                    let at = now.timestamp();
                    if at >= sunset {
                        // No further generation expected after sunset.
                        return Some(current);
                    }
                    if at <= sunrise {
                        historical?
                    } else {
                        // Approximate a daylight generation curve with a half sine.
                        // Estimate remaining production from today's accumulated
                        // energy; use the historical baseline early in the morning
                        // to avoid division by a tiny elapsed generation fraction.
                        let daylight_hours = (sunset - sunrise) as f64 / 3600.0;
                        let phase = (at - sunrise) as f64 / (sunset - sunrise) as f64
                            * std::f64::consts::PI;
                        let fraction = (1.0 - phase.cos()) / 2.0;
                        let live_daily = if self.error.is_none() && self.live.power.has_input {
                            let watts = self.live.power.input_w.saturating_neg().max(0) as f64;
                            Some(watts / phase.sin().max(0.25) * daylight_hours
                                * 2.0 / std::f64::consts::PI)
                        } else {
                            None
                        };
                        let scale = if fraction >= 0.15 && current > 0.0 {
                            current / fraction
                        } else {
                            historical.or(live_daily)?
                        };
                        current + scale * (1.0 - fraction)
                    }
                } else {
                    historical?
                };
                estimate.is_finite().then_some(estimate.max(current))
            })
        } else {
            None
        };
        // Project only the remaining consumption and self-consumed solar.
        // Derive the solar self-consumption share from reconciled historical
        // days; never subtract energy already exported from grid imports.
        let current_grid = if has_input_device {
            grid_import.get(&today).copied()
        } else {
            today_output_wh
        };
        let grid_estimate = (|| {
            let current = current_grid?;
            let start = today.and_hms_opt(0, 0, 0)?.and_local_timezone(chrono::Local).earliest()?;
            let end = today.succ_opt()?.and_hms_opt(0, 0, 0)?.and_local_timezone(chrono::Local).earliest()?;
            let remaining_fraction = ((end - now).num_seconds() as f64 / (end - start).num_seconds() as f64).clamp(0.0, 1.0);
            let remaining_home = average(days.iter().filter(|(date, _, _)| recent(*date))
                .filter_map(|(_, _, home)| *home).collect())? * remaining_fraction;
            let remaining_solar = if has_input_device {
                (solar_projection? - today_input_wh?).max(0.0)
            } else {
                0.0
            };
            let solar_used = if remaining_solar > 0.0 {
                let (generation, used) = days.iter().filter(|(date, _, _)| recent(*date))
                    .filter_map(|(date, solar, _)| {
                        let solar = (*solar).filter(|value| value.is_finite() && *value > 0.0)?;
                        let export = solar_surplus.get(date).copied()?;
                        Some((solar, (solar - export).clamp(0.0, solar)))
                    }).fold((0.0, 0.0), |(generation, used), (solar, consumed)| {
                        (generation + solar, used + consumed)
                    });
                if generation <= 0.0 { return None; }
                (remaining_solar * (used / generation)).min(remaining_home)
            } else {
                0.0
            };
            let estimate = current + remaining_home - solar_used;
            (estimate.is_finite() && estimate.round() > current.round()).then_some(estimate)
        })();
        let solar_estimate = solar_projection.filter(|estimate| today_input_wh.is_some_and(|current| estimate.round() > current.round()));
        let energy = |value: Option<f64>| value.filter(|value| value.is_finite())
            .map(|value| format!("{value:.0} Wh"));
        let solar = energy(today_input_wh.filter(|_| has_input_device));
        let consumption = energy(today_output_wh);
        let grid = energy(current_grid.filter(|_| has_input_device));
        let surplus = energy(solar_surplus.get(&today).copied());
        let solar_estimate = energy(solar_estimate);
        let grid_estimate = energy(grid_estimate);

        for (actual, estimate, actual_id, estimate_id, both_id) in [
            (solar, solar_estimate, "summary-solar", "summary-solar-estimate", "summary-solar-both"),
            (grid, grid_estimate, "summary-grid", "summary-grid-estimate", "summary-grid-both"),
        ] {
            if let Some(ref value) = actual {
                args.set("actual", value.clone());
            }
            if let Some(ref value) = estimate {
                args.set("estimate", value.clone());
            }
            match (actual.is_some(), estimate.is_some()) {
                (true, true) => append(sentence(both_id, &args)),
                (true, false) => append(sentence(actual_id, &args)),
                (false, true) => append(sentence(estimate_id, &args)),
                (false, false) => {}
            }
        }
        if let Some(value) = consumption {
            args.set("actual", value);
            append(sentence("summary-consumption", &args));
        }
        if let Some(value) = surplus {
            args.set("actual", value);
            append(sentence("summary-surplus", &args));
        }
        summary
    }

    pub(super) fn popup_view(&self, id: Id) -> Element<'_, Message> {
        // Only render applet content for the popup we created. Other
        // secondary surfaces (including native text context menus) must not
        // accidentally receive the applet's interactive view.
        if self.popup != Some(id) {
            return widget::text("").into();
        }
        let _timing = crate::diagnostics::Timing::new("popup view construction");

        let light_overlay: Option<Element<'_, Message>> = if let Some((target, brightness)) = &self.hue_controls {
            let tr = |key| crate::i18n::tr(&self.settings.language, key);
            let spacing = cosmic::theme::spacing();
            let lights = self.target_lights(target);
            let title = match target {
                super::LightTarget::Room(name) => name.clone(),
                super::LightTarget::Light(id) => lights.iter().find(|light| &light.id == id).map(|light| light.name.clone()).unwrap_or_default(),
            };
            let mut controls = widget::Column::new().spacing(spacing.space_xs).padding(spacing.space_s)
                .width(cosmic::iced::Length::Fill)
                .push(widget::Row::new().spacing(spacing.space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::text::body(title).width(cosmic::iced::Length::Fill))
                    .push(widget::button::icon(widget::icon::from_name("window-close-symbolic"))
                        .padding(spacing.space_xxs).on_press(Message::CloseLightControls).tooltip(tr("Close"))));
            let enabled = !self.hue_loading && self.hue_pending.is_empty();
            let slider_row = |icon: &'static str, label: &'static str, value: String, slider: Element<'static, Message>| {
                widget::Row::new().spacing(spacing.space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(widget::icon::from_name(icon).size(18))
                    .push(widget::text::caption(tr(label)).width(cosmic::iced::Length::Fixed(88.0)))
                    .push(slider)
                    .push(widget::container(widget::text::caption(value))
                        .width(cosmic::iced::Length::Fixed(44.0))
                        .align_x(cosmic::iced::Alignment::End))
            };
            if lights.iter().any(|light| light.brightness.is_some()) {
                let slider = if enabled {
                    widget::slider(1.0..=100.0, *brightness, Message::LightBrightness).on_release(Message::ApplyLightBrightness)
                } else {
                    widget::slider(1.0..=100.0, *brightness, |_| Message::LightControlsBusy)
                };
                controls = controls.push(slider_row("display-brightness-symbolic", "Brightness", format!("{brightness:.0}%"), slider.into()));
            }
            if lights.iter().any(|light| light.color_supported) {
                let (r, g, b) = crate::hue::hs_to_rgb(self.hue_color_hue, self.hue_color_saturation);
                let preview = cosmic::iced::Color::from_rgb(r as f32, g as f32, b as f32);
                let hue = if enabled {
                    widget::slider(0.0..=360.0, self.hue_color_hue, Message::LightHue).on_release(Message::ApplyLightColor)
                } else {
                    widget::slider(0.0..=360.0, self.hue_color_hue, |_| Message::LightControlsBusy)
                };
                let saturation = if enabled {
                    widget::slider(0.0..=100.0, self.hue_color_saturation, Message::LightSaturation).on_release(Message::ApplyLightColor)
                } else {
                    widget::slider(0.0..=100.0, self.hue_color_saturation, |_| Message::LightControlsBusy)
                };
                controls = controls
                    .push(widget::container(widget::Space::new())
                        .width(cosmic::iced::Length::Fill)
                        .height(24)
                        .style(move |_| widget::container::Style::default().background(preview)))
                    .push(slider_row("applications-graphics-symbolic", "Hue angle", format!("{:.0}°", self.hue_color_hue), hue.into()))
                    .push(slider_row("color-select-symbolic", "Saturation", format!("{:.0}%", self.hue_color_saturation), saturation.into()));
            }
            Some(widget::container(controls)
                .width(cosmic::iced::Length::Fixed(320.0))
                .class(cosmic::theme::Container::Card).into())
        } else { None };
        let content = if self.settings_open {
            self.settings_content()
        } else if let Some(editor) = &self.device_graph_editor {
            self.device_graph_detail(editor)
        } else if let Some(graph) = &self.daily_graph {
            let has_solar = crate::energy::has_input_device(&self.settings);
            if graph.metric == super::daily_graphs::DailyMetric::GroupTemperature {
                let history = self.room_temperature_history(graph.group.as_deref().unwrap_or_default());
                super::temperature_graph::detail(&self.settings.language, &self.settings.temperature_unit, &history)
            } else if let Some(name) = &graph.group {
                let history = self.menu_energy_cache.groups.read(name).unwrap_or_default();
                super::daily_graphs::detail(&self.settings.language, graph, &history, None, None, has_solar)
            } else {
                let history = self.menu_energy_cache.daily.read("all").unwrap_or_default();
                let (imports, exports) = self.menu_energy_cache.flows.read("all").unwrap_or_default();
                super::daily_graphs::detail(&self.settings.language, graph, &history, has_solar.then_some(&imports), has_solar.then_some(&exports), has_solar)
            }
        } else if self.daily_heatmap {
            let history = self.menu_energy_cache.daily.read("all").unwrap_or_default();
            let older = self.menu_energy_cache.older_solar.read("all").unwrap_or_default();
            super::solar_heatmap::detail(&self.settings.language, chrono::Local::now().date_naive(), &history, &older)
        } else {
            self.overview_content()
        };

        let scroll_page = if self.settings_open {
            if self.settings.setup_completed {
                format!("settings:{}", self.settings.settings_section)
            } else {
                format!("setup:{}", self.setup_step)
            }
        } else if let Some(editor) = &self.device_graph_editor {
            format!("device-graph:{}:{:?}", editor.id, editor.index)
        } else if let Some(graph) = &self.daily_graph {
            format!("graph:{graph:?}")
        } else if self.daily_heatmap {
            "graph:solar-heatmap".to_owned()
        } else if self.scroll_to_new_graph {
            "overview:new-graph".to_owned()
        } else {
            "overview".to_owned()
        };
        let scrollable_content = scroll::smooth_wheel(widget::scrollable(content)
            .id(cosmic::iced::widget::Id::new(if self.daily_graph.is_some() || self.device_graph_editor.is_some() || self.daily_heatmap {
                "daily-energy-graph-scroll"
            } else {
                "popup-overview-scroll"
            }))
            .width(cosmic::iced::Length::Fill)
            .height(cosmic::iced::Length::Fill), scroll_page);

        let popup_content = if self.settings_open {
            let (title, back) = if self.settings.setup_completed && !self.settings.settings_section.is_empty() {
                (settings_section_title(&self.settings.settings_section), Message::BackToSettingsCategories)
            } else {
                ("Settings", Message::ToggleSettings)
            };
            let sticky_header = widget::Row::new()
                .spacing(cosmic::theme::spacing().space_xs)
                .align_y(cosmic::iced::Alignment::Center)
                .push(icon_action_button("go-previous-symbolic", crate::i18n::tr(&self.settings.language, "Back"), back))
                .push(widget::text::title3(crate::i18n::tr(&self.settings.language, title)));
            widget::Column::new()
                .width(cosmic::iced::Length::Fill)
                .height(cosmic::iced::Length::Fill)
                .push(widget::container(sticky_header).padding([cosmic::theme::spacing().space_xs, cosmic::theme::spacing().space_s]))
                .push(widget::divider::horizontal::default())
                .push(scrollable_content)
        } else if let Some(editor) = &self.device_graph_editor {
            let spacing = cosmic::theme::spacing();
            let header = widget::Row::new().spacing(spacing.space_xs).align_y(cosmic::iced::Alignment::Center)
                .push(icon_action_button("go-previous-symbolic", crate::i18n::tr(&self.settings.language, "Back"), Message::CloseDeviceGraph))
                .push(widget::text::title3(self.device_graph_title(editor)));
            widget::Column::new().width(cosmic::iced::Length::Fill).height(cosmic::iced::Length::Fill)
                .push(widget::container(header).padding([spacing.space_xs, spacing.space_s]))
                .push(widget::divider::horizontal::default())
                .push(scrollable_content)
        } else if let Some(graph) = &self.daily_graph {
            let spacing = cosmic::theme::spacing();
            let title = graph.title(&self.settings.language, crate::energy::has_input_device(&self.settings));
            let mut header = widget::Row::new().spacing(spacing.space_xs).align_y(cosmic::iced::Alignment::Center)
                .push(icon_action_button("go-previous-symbolic", crate::i18n::tr(&self.settings.language, "Back"), Message::ShowDailyGraph(None)))
                .push(widget::text::title3(title));
            if graph.metric == super::daily_graphs::DailyMetric::GroupTemperature {
                header = header.push(widget::Space::new().width(cosmic::iced::Length::Fill));
                for (label, long_range) in [("24h", false), ("72h", true)] {
                    header = header.push(widget::button::text(label)
                        .class(if self.temperature_graph_72h == long_range { cosmic::theme::Button::Suggested } else { cosmic::theme::Button::Text })
                        .on_press(Message::TemperatureGraphRangeChanged(long_range)));
                }
            }
            widget::Column::new()
                .width(cosmic::iced::Length::Fill)
                .height(cosmic::iced::Length::Fill)
                .push(widget::container(header).padding([spacing.space_xs, spacing.space_s]))
                .push(widget::divider::horizontal::default())
                .push(scrollable_content)
                .push(widget::divider::horizontal::default())
                .push(
                    widget::Column::new()
                        .padding([spacing.space_xs, spacing.space_s])
                        .spacing(spacing.space_xs)
                        .width(cosmic::iced::Length::Fill)
                        .push(widget::text::caption(graph.metric.explanation(
                            &self.settings.language,
                            crate::energy::has_input_device(&self.settings),
                        )))
                        .push_maybe((graph.metric != super::daily_graphs::DailyMetric::GroupTemperature).then(|| widget::text::caption(crate::i18n::tr(
                            &self.settings.language,
                            "The graph covers seven calendar days including today. Today's value is the total or ratio so far, not a forecast. A dash means missing data, not zero. Min and Max are the smallest and largest available daily values, Average is their arithmetic mean, and Last is today's value. Missing values and lower bounds are excluded from Min, Average and Max. If estimates are included, these statistics are marked ≈.",
                        )))),
                )
        } else if self.daily_heatmap {
            let spacing = cosmic::theme::spacing();
            let header = widget::Row::new().spacing(spacing.space_xs).align_y(cosmic::iced::Alignment::Center)
                .push(icon_action_button("go-previous-symbolic", crate::i18n::tr(&self.settings.language, "Back"), Message::ShowDailyHeatmap(false)))
                .push(widget::text::title3(crate::i18n::tr(&self.settings.language, "Solar production · Last 365 days")));
            widget::Column::new().width(cosmic::iced::Length::Fill).height(cosmic::iced::Length::Fill)
                .push(widget::container(header).padding([spacing.space_xs, spacing.space_s]))
                .push(widget::divider::horizontal::default())
                .push(scrollable_content)
        } else {
            let title_bar = widget::container(
                widget::Row::new()
                    .spacing(cosmic::theme::spacing().space_xs)
                    .align_y(cosmic::iced::Alignment::Center)
                    .push(
                        widget::container(
                            widget::icon::from_name("utilities-system-monitor-symbolic").size(20),
                        )
                        .center_x(36)
                        .center_y(36),
                    )
                    .push(
                        widget::Column::new()
                            .spacing(cosmic::theme::spacing().space_xxxs)
                            .width(cosmic::iced::Length::Fill)
                            .push(widget::text::body(crate::i18n::tr(
                                &self.settings.language,
                                "COSMIC SmartEnergy Monitor",
                            )))
                            .push(widget::text::caption(format!("v{}", env!("APP_DISPLAY_VERSION")))),
                    )
                    .push(if self.startup_pending {
                        icon_action_button(
                            self.startup_started_at.map(refresh_spinner_frame).unwrap_or_else(|| "view-refresh-symbolic".to_owned()),
                            crate::i18n::tr(&self.settings.language, "Initializing…"),
                            Message::Refresh,
                        )
                    } else if self.refresh_started_at.is_some() {
                        icon_action_button(
                            self.refresh_started_at
                                .map(refresh_spinner_frame)
                                .unwrap_or_else(|| "view-refresh-symbolic".to_string()),
                            crate::i18n::tr(&self.settings.language, "Refreshing readings"),
                            Message::Refresh,
                        )
                    } else if let Some(remaining) = self
                        .next_refresh_at
                        .map(|deadline| deadline.saturating_duration_since(Instant::now()))
                        .filter(|remaining| *remaining < Duration::from_secs(10))
                    {
                        countdown_action_button(remaining.as_secs(), &self.settings.language)
                    } else {
                        icon_action_button("view-refresh-symbolic", crate::i18n::tr(&self.settings.language, "Reload now"), Message::Refresh)
                    })
                    .push({
                        let (icon, label) = match self.daily_summary_copy {
                            Some((_, None)) => ("document-send-symbolic", "Copying daily summary…"),
                            Some((_, Some(true))) => ("emblem-ok-symbolic", "Copied to clipboard"),
                            Some((_, Some(false))) => ("dialog-warning-symbolic", "Copy failed — try again"),
                            None => ("edit-copy-symbolic", "Copy daily summary"),
                        };
                        let label = crate::i18n::tr(&self.settings.language, label);
                        widget::button::icon(widget::icon::from_name(icon))
                            .id(cosmic::iced::widget::Id::new("daily-summary-copy"))
                            .name(label)
                            .on_press(Message::CopyDailySummary)
                            .tooltip(label)
                            .width(cosmic::iced::Length::Fixed(36.0))
                            .height(cosmic::iced::Length::Fixed(36.0))
                            .padding(8)
                    })
                    .push(icon_action_button(
                        "preferences-system-symbolic",
                        crate::i18n::tr(&self.settings.language, "Settings"),
                        Message::ToggleSettings,
                    )),
            )
            .padding([cosmic::theme::spacing().space_xs, cosmic::theme::spacing().space_s])
            .width(cosmic::iced::Length::Fill);

            widget::Column::new()
                .width(cosmic::iced::Length::Fill)
                .height(cosmic::iced::Length::Fill)
                .push(title_bar)
                .push(widget::divider::horizontal::default())
                .push(scrollable_content)
        };

        // Keep the compositor-configured popup height stable across pages.
        // A fixed preferred height is clamped to the incoming viewport by
        // disabling vertical autosizing; short pages cannot shrink the popup.
        let popup_height = self.popup_max_height.unwrap_or(2160.0);
        let popup_width = if self.device_graph_editor.is_some() || self.daily_graph.is_some() || self.daily_heatmap { 1440.0 } else { 720.0 };
        // Keep the same widget tree and first child even when the overlay is closed.
        let mut stack = cosmic::iced::widget::Stack::new().push(popup_content);
        if let Some(overlay) = light_overlay {
            // The full-size layer consumes pointer events not handled by
            // the controls, without replacing the underlying scrollable tree.
            stack = stack.push(cosmic::iced::widget::opaque(
                cosmic::iced::widget::MouseArea::new(widget::container(overlay)
                    .center_x(cosmic::iced::Length::Fill)
                    .center_y(cosmic::iced::Length::Fill))
                    .on_release(Message::LightControlsBusy)
                    .on_right_release(Message::LightControlsBusy)
                    .on_middle_release(Message::LightControlsBusy)
                    .on_scroll(|_| Message::LightControlsBusy),
            ));
        }
        // Apply a translucent theme-colored glass surface to every popup page.
        // The compositor can show the desktop beneath it while keeping native
        // COSMIC colors and readable content in both light and dark themes.
        let popup_content: Element<'_, Message> = widget::container(stack)
            .width(cosmic::iced::Length::Fill)
            .height(cosmic::iced::Length::Fill)
            .style(|theme| {
                let background: cosmic::iced::Color = theme.cosmic().bg_color().into();
                widget::container::Style::default().background(cosmic::iced::Color { a: f32::from(self.settings.popup_transparency) / 100.0, ..background })
            })
            .into();
        self.core
            .applet
            .popup_container(
                widget::container(popup_content)
                    .width(cosmic::iced::Length::Fixed(popup_width))
                    .height(cosmic::iced::Length::Fixed(popup_height)),
            )
            // libcosmic's popup_container applies a hard-coded 360 px width
            // limit. Override those autosize limits here as well as the
            // Wayland positioner limits, otherwise wider content is still
            // measured and rendered at the original width.
            .limits(
                Limits::NONE
                    .min_width(popup_width)
                    .max_width(popup_width)
                    .max_height(popup_height),
            )
            .auto_height(false)
            .into()
    }
}
