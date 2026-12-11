mod settings;
mod overview;

use super::{AppModel, Message, refresh_spinner_frame, settings_section_title};
use super::widgets::{countdown_action_button, icon_action_button};
use cosmic::iced::{Limits, window::Id};
use cosmic::prelude::*;
use cosmic::widget;
use std::time::{Duration, Instant};

// Historical dates: Computer History Museum (computerhistory.org/tdih/ and timeline).
// SysAdmin Day: sysadminday.com, last Friday in July.
fn it_trivia(date: chrono::NaiveDate) -> Option<&'static str> {
    use chrono::{Datelike, Weekday};

    if date.month() == 7 && date.day() >= 25 && date.weekday() == Weekday::Fri {
        return Some("Happy SysAdmin Day!");
    }
    if date.ordinal() == 256 {
        return Some("Happy Programmer's Day! It's the 256th day of the year.");
    }
    if date.month() == 10 && (8..=14).contains(&date.day()) && date.weekday() == Weekday::Tue {
        return Some("Happy Ada Lovelace Day!");
    }
    match (date.month(), date.day()) {
        (3, 14) => Some("Happy Pi Day!"),
        (3, 31) => Some("It's World Backup Day. Remember your backups!"),
        (5, 4) => Some("May the Fourth be with you!"),
        (5, 25) => Some("Happy Towel Day! Don't panic, and remember your towel."),
        (7, 22) => Some("Happy Pi Approximation Day (22/7)!"),
        (9, 19) => Some("Happy Talk Like a Pirate Day! Arrr!"),
        (1, 24) => Some("On this day in 1984, Apple launched the Macintosh."),
        (2, 14) => Some("On this day in 1946, ENIAC was unveiled."),
        (5, 12) => Some("On this day in 1941, Konrad Zuse completed the Z3 computer."),
        (6, 21) => Some("On this day in 1948, the Manchester Baby ran its first program."),
        (7, 18) => Some("On this day in 1968, Intel was founded."),
        (8, 12) => Some("On this day in 1981, IBM introduced its first PC."),
        (8, 24) => Some("On this day in 1995, Windows 95 launched."),
        (9, 9) => Some("On this day in 1947, a moth was logged as a computer bug."),
        (10, 29) => Some("On this day in 1969, the first ARPANET message was sent."),
        (11, 15) => Some("On this day in 1971, Intel advertised its 4004 microprocessor."),
        (12, 16) => Some("On this day in 1947, the first working point-contact transistor was achieved."),
        (12, 23) => Some("On this day in 1947, Bell Labs demonstrated the transistor to its leadership."),
        _ => None,
    }
}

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
        let grid_import = (has_input_device && self.settings.solar_uncompensated_export)
            .then(|| cache.totals.read("import").unwrap_or_default());
        let solar_surplus = has_input_device.then(|| cache.totals.read("surplus").unwrap_or_default());
        let tr = |key| crate::i18n::tr(&self.settings.language, key);
        let greeting = tr(match now.hour() {
            5..=11 => "Good morning!",
            12..=17 => "Good afternoon!",
            18..=22 => "Good evening!",
            _ => "Good night!",
        });
        let mut summary = greeting.to_owned();
        let mut append = |sentence: String| {
            if summary.chars().count() + 1 + sentence.chars().count() <= 500 {
                summary.push(' ');
                summary.push_str(&sentence);
            }
        };
        let weather = self.weather.as_ref().filter(|_| self.settings.weather_enabled && self.weather_error.is_none());
        let outdoor = self.live.outdoor_temperature.filter(|value| value.is_finite())
            .or_else(|| weather.and(self.live.weather_temperature).filter(|value| value.is_finite()));
        if let Some(weather) = weather {
            let description = weather.description.trim().trim_end_matches('.');
            if !description.is_empty() {
                append(format!("{} {}.", tr("Current weather:"), description));
            }
        }
        if let Some(value) = outdoor {
            append(format!("{} {}.", tr("Outside:"), super::environment::format_temperature(value, &self.settings.temperature_unit)));
        }
        if let Some(weather) = weather {
            append(format!("{} {}%.", tr("Outdoor humidity:"), weather.humidity_percent));
        }
        for (label, value) in [
            ("Solar generation today:", today_input_wh.filter(|_| has_input_device)),
            ("Energy consumed today:", today_output_wh),
            ("Estimated grid import today:", grid_import.as_ref().and_then(|values| values.get(&today).copied())),
            ("Solar surplus today:", solar_surplus.as_ref().and_then(|values| values.get(&today).copied())),
        ] {
            if let Some(value) = value.filter(|value| value.is_finite()) {
                append(format!("{} {:.0} Wh.", tr(label), value));
            }
        }
        // Use completed recent calendar days, not a 24-hour extrapolation of
        // solar output. A projection must never be below today's accrued total.
        let project = |current: Option<f64>, historical: Vec<f64>| {
            let current = current.filter(|value| value.is_finite() && *value >= 0.0)?;
            let valid: Vec<_> = historical.into_iter()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .collect();
            if valid.is_empty() {
                return None;
            }
            Some(current.max(valid.iter().sum::<f64>() / valid.len() as f64))
        };
        let recent = |date: chrono::NaiveDate| {
            let age = today.signed_duration_since(date).num_days();
            (1..=7).contains(&age)
        };
        let grid_for_day = |date, solar: Option<f64>, home: Option<f64>| {
            if !has_input_device {
                home
            } else if self.settings.solar_uncompensated_export {
                grid_import.as_ref().and_then(|values| values.get(&date).copied())
            } else {
                Some((home? - solar?).max(0.0))
            }
        };
        let solar_estimate = has_input_device.then(|| project(
            today_input_wh,
            days.iter().filter(|(date, _, _)| recent(*date))
                .filter_map(|(_, solar, _)| *solar).collect(),
        )).flatten();
        let grid_estimate = project(
            grid_for_day(today, today_input_wh, today_output_wh),
            days.iter().filter(|(date, _, _)| recent(*date))
                .filter_map(|(date, solar, home)| grid_for_day(*date, *solar, *home)).collect(),
        );
        for (label, estimate) in [
            ("Estimated solar by midnight:", solar_estimate),
            ("Estimated grid by midnight:", grid_estimate),
        ] {
            if let Some(value) = estimate {
                append(format!("{} {:.0} Wh.", tr(label), value));
            }
        }
        if let Some(trivia) = it_trivia(today) {
            append(tr(trivia).to_owned());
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

        let content = if self.settings_open {
            self.settings_content()
        } else {
            self.overview_content()
        };

        // Keep the popup content transparent so COSMIC can render its
        // compositor-backed frosted-glass surface behind the complete menu.
        // Only the main-menu title bar stays outside the scrollable area.
        // This keeps the applet name and toolbar actions visible while the device
        // cards scroll independently beneath it.
        let scrollable_content = widget::scrollable(content)
            .width(cosmic::iced::Length::Fill)
            .height(cosmic::iced::Length::Fill);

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
                            .push(widget::text::caption(format!("v{}", env!("CARGO_PKG_VERSION")))),
                    )
                    .push(if self.refresh_started_at.is_some() {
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
                    .push(icon_action_button(
                        "edit-copy-symbolic",
                        crate::i18n::tr(&self.settings.language, "Copy daily summary"),
                        Message::CopyDailySummary,
                    ))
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
        self.core
            .applet
            .popup_container(
                widget::container(popup_content)
                    .width(cosmic::iced::Length::Fixed(680.0))
                    .height(cosmic::iced::Length::Fixed(popup_height)),
            )
            // libcosmic's popup_container applies a hard-coded 360 px width
            // limit. Override those autosize limits here as well as the
            // Wayland positioner limits, otherwise wider content is still
            // measured and rendered at the original width.
            .limits(
                Limits::NONE
                    .min_width(720.0)
                    .max_width(720.0)
                    .max_height(popup_height),
            )
            .auto_height(false)
            .into()
    }
}
