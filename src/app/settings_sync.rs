//! Shared settings: one panel (the master) owns the file; other panels send
//! their changes to it and adopt whatever it saved.
use super::{AppModel, Message, set_popup_auto_blur};
use crate::fritz::{FritzSettings, SettingsEntries, changed_entries, fetch_fritz_data};
use cosmic::prelude::*;
use std::time::{Duration, Instant};

impl AppModel {
    /// Whether another applet instance of this user owns monitoring and settings.
    pub(super) fn uses_local_master(&self) -> bool {
        self.remote_client_url.as_deref() == Some(crate::remote::LOCAL_CLIENT_URL)
    }

    /// Send this panel's edits, and nothing else, to the master.
    pub(super) fn send_settings_update(&mut self) -> Task<cosmic::Action<Message>> {
        if self.settings_update_in_flight {
            self.schedule_settings_save();
            return Task::none();
        }
        self.settings_save_at = None;
        let Some(baseline) = &self.settings_baseline else { return Task::none(); };
        let changes = match self.settings.entries() {
            Ok(current) => changed_entries(baseline, &current),
            Err(error) => {
                self.settings_status = Some(format!("{}: {error}",
                    crate::i18n::tr(&self.settings.language, "Settings were not saved")));
                return Task::none();
            }
        };
        if changes.is_empty() { return Task::none(); }
        self.settings_update_in_flight = true;
        Task::perform(
            crate::remote::send_local_command(crate::remote::LocalCommand::UpdateSettings { changes }),
            |result| cosmic::Action::App(Message::SettingsUpdateFinished(result)),
        )
    }

    /// Adopt the saved settings while keeping edits that are still on their way.
    pub(super) fn reconcile_settings(&mut self, saved: FritzSettings) {
        let Ok(entries) = saved.entries() else { return; };
        if self.settings_baseline.as_ref() == Some(&entries) { return; }
        let current = self.settings.entries().ok();
        let merged = match (&self.settings_baseline, &current) {
            // Identical apart from incidental text such as a trailing space
            // still being typed: do not replace the input.
            (Some(_), Some(current)) if changed_entries(&entries, current).is_empty() => None,
            (Some(baseline), Some(current)) => {
                let edits = changed_entries(baseline, current);
                Some(saved.with_changes(&edits).unwrap_or(saved))
            }
            _ => Some(saved),
        };
        self.settings_baseline = Some(entries);
        if let Some(settings) = merged { self.replace_settings(settings); }
    }

    /// Validate, save and apply changes made in another panel. Nothing is
    /// applied unless it could be saved.
    pub(super) fn apply_settings_update(&mut self, changes: &SettingsEntries) -> Result<Task<cosmic::Action<Message>>, String> {
        let before = self.settings.entries()?;
        let updated = self.settings.with_changes(changes)?;
        let changes = changed_entries(&before, &updated.entries()?);
        updated.save()?;
        self.settings_status = None;
        if changes.is_empty() { return Ok(Task::none()); }
        let previous = self.replace_settings(updated);
        Ok(self.react_to_settings(&previous, &changes))
    }

    /// The entered charge level, if the battery limits permit it.
    pub(super) fn entered_battery_level(&self) -> Option<f64> {
        let (low, high) = crate::battery::level_range(
            self.settings.battery_max_charge_percent, self.settings.battery_max_discharge_percent);
        let enabled = self.settings.battery_capacity_kwh.trim().parse::<f64>()
            .is_ok_and(|capacity| capacity.is_finite() && capacity > 0.0);
        self.battery_level_draft.trim().trim_end_matches('%').trim_end().replace(',', ".").parse::<f64>().ok()
            .filter(|percent| enabled && (low..=high).contains(percent))
    }

    pub(super) fn set_battery_level(&mut self, percent: f64) -> Result<(), String> {
        let mut ledger = self.energy_ledger.write().unwrap_or_else(|error| error.into_inner());
        ledger.set_battery_level(percent, &self.settings)?;
        ledger.queue_save();
        Ok(())
    }

    fn replace_settings(&mut self, mut settings: FritzSettings) -> FritzSettings {
        settings.settings_section.clone_from(&self.settings.settings_section);
        if settings.popup_blur != self.settings.popup_blur {
            set_popup_auto_blur(&mut self.core, settings.popup_blur);
        }
        if settings.daily_energy_retention_minutes != self.settings.daily_energy_retention_minutes {
            self.daily_energy_retention_preview = settings.daily_energy_retention_minutes;
        }
        let previous = std::mem::replace(&mut self.settings, settings);
        self.invalidate_energy_cache_if_needed();
        previous
    }

    /// Restart only the sources whose settings changed, as the equivalent
    /// controls in the master panel do.
    fn react_to_settings(&mut self, previous: &FritzSettings, changes: &SettingsEntries) -> Task<cosmic::Action<Message>> {
        let now = Instant::now();
        let changed = |keys: &[&str]| keys.iter().any(|key| changes.contains_key(*key));
        let changed_prefix = |prefixes: &[&str]| changes.keys()
            .any(|key| prefixes.iter().any(|prefix| key.starts_with(prefix)));

        if changed(&["AINS", "KNOWN_DEVICES"]) {
            let selected: std::collections::HashSet<_> = self.settings.ains.iter()
                .map(|id| crate::fritz::canonical_device_key(id)).collect();
            let keep = |id: &str| selected.contains(&crate::fritz::canonical_device_key(id));
            self.readings.retain(|reading| keep(&reading.ain));
            self.missing_device_ains.retain(|id| keep(id));
            self.pending_missing_devices.retain(|id, _| keep(id));
            self.pending_power_targets.retain(|id, _| keep(id));
        }
        if changed(&["INPUT_AINS", "DEVICE_PARENTS", "AINS"]) {
            self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).clear_observation();
        }
        if changed(&["DAILY_ENERGY_RETENTION_MINUTES"]) {
            let mut ledger = self.energy_ledger.write().unwrap_or_else(|error| error.into_inner());
            ledger.prune_to_retention(chrono::Local::now().date_naive(),
                self.settings.daily_energy_retention_minutes, &self.settings.input_ains);
            ledger.queue_save();
        }
        if changed(&["TEMPERATURE_ALERTS"]) {
            let alerts = &self.settings.temperature_alerts;
            self.temperature_alert_state.retain(|id, _| alerts.contains_key(id));
        }
        if changed(&["NETATMO_CO2_ALERTS"]) {
            let alerts = &self.settings.netatmo_co2_alerts;
            self.netatmo_co2_alert_state.retain(|id, _| {
                alerts.get(id).is_some_and(|limit| previous.netatmo_co2_alerts.get(id) == Some(limit))
            });
        }

        if changed(&["REFRESH_INTERVAL_SECONDS"]) && self.next_refresh_at.is_some() {
            self.next_refresh_at = Some(now + crate::monitoring::device_refresh_delay(
                self.settings.refresh_interval_seconds,
                !self.missing_device_ains.is_empty() || self.error.is_some(),
            ));
        }
        if changed_prefix(&["MQTT_"]) || changed(&["AINS"]) {
            crate::mqtt::configure(&self.settings);
        }
        let devices_changed = changed(&["AINS", "FRITZ_URL", "FRITZ_ENABLED", "USERNAME", "PASSWORD",
                "ALLOW_INVALID_CERTS", "CA_CERT_PATH", "KASA_ENABLED"])
            || changed_prefix(&["TASMOTA_", "GENERIC_HTTP_", "HOME_ASSISTANT_", "MQTT_"])
            || self.settings.panel_internet_bandwidth && !previous.panel_internet_bandwidth;

        if changed(&["HUE_ENABLED", "HUE_BRIDGE_IP", "HUE_APPLICATION_KEY"]) {
            self.hue_loading = false;
            self.hue_lights.clear();
            self.hue_sensors.clear();
            self.hue_error = None;
            self.hue_sensor_warning = None;
            self.hue_next_refresh_at = self.settings.hue_enabled.then_some(now);
        } else if changed(&["HUE_REFRESH_INTERVAL_SECONDS"]) && self.hue_next_refresh_at.is_some() {
            self.hue_next_refresh_at = Some(now + crate::monitoring::hue_refresh_delay(self.settings.hue_refresh_interval_seconds));
        }

        if changed(&["NETATMO_ENABLED", "NETATMO_CLIENT_ID", "NETATMO_CLIENT_SECRET", "NETATMO_REFRESH_TOKEN"]) {
            self.netatmo_generation = self.netatmo_generation.wrapping_add(1);
            self.netatmo_loading = false;
            self.netatmo_sensors.clear();
            self.netatmo_error = None;
            self.netatmo_co2_alert_state.clear();
            self.netatmo_battery_alerted.clear();
            self.netatmo_next_refresh_at = self.settings.netatmo_enabled.then_some(now);
        } else if changed(&["NETATMO_REFRESH_INTERVAL_MINUTES"]) && self.netatmo_next_refresh_at.is_some() {
            self.netatmo_next_refresh_at = Some(now + if self.netatmo_error.is_some() { Duration::from_secs(60) }
                else { crate::monitoring::internet_refresh_delay(self.settings.netatmo_refresh_interval_minutes) });
        }

        if changed(&["WEATHER_ENABLED", "OPENWEATHERMAP_API_KEY", "WEATHER_LOCATION"]) {
            self.weather_error = None;
            self.next_weather_refresh_at = None;
            if !self.settings.weather_enabled { self.weather = None; }
            if changed(&["WEATHER_ENABLED", "WEATHER_LOCATION"]) {
                self.weather_forecast = None;
                self.weather_forecast_error = None;
                self.weather_forecast_loading = false;
                self.forecast_next_refresh_at = Some(now);
            }
        } else if changed(&["WEATHER_REFRESH_INTERVAL_MINUTES"]) && self.next_weather_refresh_at.is_some() {
            self.next_weather_refresh_at = Some(now + crate::monitoring::weather_refresh_delay(
                self.settings.weather_refresh_interval_minutes, self.weather_error.is_some()));
        }
        if changed(&["FORECAST_REFRESH_INTERVAL_MINUTES"]) && self.forecast_next_refresh_at.is_some() {
            self.forecast_next_refresh_at = Some(now + crate::monitoring::internet_refresh_delay(self.settings.forecast_refresh_interval_minutes));
        }

        let mut tasks = Vec::new();
        if changed(&["BLINK_ENABLED"]) {
            self.blink_generation = self.blink_generation.wrapping_add(1);
            self.blink_loading = false;
            self.blink_cameras.clear();
            self.blink_error = None;
            self.blink_up = false;
            self.blink_next_refresh_at = None;
            tasks.push(self.blink_refresh_task(true));
        } else if changed(&["BLINK_REFRESH_INTERVAL_MINUTES"]) && self.blink_next_refresh_at.is_some() {
            self.blink_next_refresh_at = Some(now + if self.blink_error.is_some() { Duration::from_secs(60) }
                else { crate::monitoring::internet_refresh_delay(self.settings.blink_refresh_interval_minutes) });
        }
        if devices_changed && !self.settings.ains.is_empty() {
            // The refresh gate queues this behind a request still using the
            // previous settings and keeps the minimum interval between both.
            self.refresh_started_at = Some(now);
            self.next_refresh_at = None;
            tasks.push(Task::perform(fetch_fritz_data(false), |result| {
                cosmic::Action::App(Message::Updated(Box::new(result)))
            }));
        }
        Task::batch(tasks)
    }
}
