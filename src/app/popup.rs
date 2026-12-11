mod settings;
mod overview;

use super::{AppModel, Message, refresh_spinner_frame, settings_section_title};
use super::widgets::{countdown_action_button, icon_action_button};
use cosmic::iced::{Limits, window::Id};
use cosmic::prelude::*;
use cosmic::widget;
use std::time::{Duration, Instant};

impl AppModel {
    fn daily_summary(&self) -> String {
        let today = chrono::Local::now().date_naive();
        let cache = &self.menu_energy_cache;
        let has_input_device = crate::energy::has_input_device(&self.settings);
        let days = cache.daily.read("all").unwrap_or_default();
        let (_, today_input_wh) = crate::energy::energy_for_calendar_days(&days, today, true);
        let (_, today_output_wh) = crate::energy::energy_for_calendar_days(&days, today, false);
        let grid_import = (has_input_device && self.settings.solar_uncompensated_export)
            .then(|| cache.totals.read("import").unwrap_or_default());
        let solar_surplus = has_input_device.then(|| cache.totals.read("surplus").unwrap_or_default());
        let tr = |key| crate::i18n::tr(&self.settings.language, key);
        let mut lines = vec![format!("{} · {}", tr("Today"), crate::i18n::system_date(today))];
        if let Some(weather) = self.weather.as_ref().filter(|_| self.settings.weather_enabled && self.weather_error.is_none()) {
            let temperature = self.live.weather_temperature
                .filter(|value| value.is_finite())
                .map(|value| format!(" · {}", super::environment::format_temperature(value, &self.settings.temperature_unit)))
                .unwrap_or_default();
            lines.push(format!("{}: {}{}", tr("Current weather"), weather.description, temperature));
            lines.push(format!("{}: {}%", tr("Humidity"), weather.humidity_percent));
        }
        if let Some(value) = self.live.temperature.filter(|value| value.is_finite()) {
            lines.push(format!("{}: {}", tr("Temperature"), super::environment::format_temperature(value, &self.settings.temperature_unit)));
        }
        for (label, value) in [
            ("Solar", today_input_wh.filter(|_| has_input_device)),
            ("Power consumption", today_output_wh),
            ("Estimated grid import", grid_import.as_ref().and_then(|values| values.get(&today).copied())),
            ("SURPLUS", solar_surplus.as_ref().and_then(|values| values.get(&today).copied())),
        ] {
            if let Some(value) = value.filter(|value| value.is_finite()) {
                lines.push(format!("{}: {:.0} Wh", tr(label), value));
            }
        }
        // Keep complete lines and enforce the limit even for localized text.
        let mut daily_summary = String::new();
        for line in lines {
            if daily_summary.chars().count() + 1 + line.chars().count() <= 500 {
                if !daily_summary.is_empty() {
                    daily_summary.push('\n');
                }
                daily_summary.push_str(&line);
            }
        }
        daily_summary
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
                        Message::CopyDiagnostic(self.daily_summary()),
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
