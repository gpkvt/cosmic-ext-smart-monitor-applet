use super::{AppModel, Message, APPLET_UPDATE_COUNT, solar_input_ains, popup_available_height, fetch_latest_release_version};
use super::device_list::{toggle_collapsible_state, hue_device_id};
use super::panel_layout::{move_panel_order, set_panel_item_visibility};
use super::lifecycle::{netatmo_co2_alert_state, notify_netatmo_co2_alert, allow_notification, should_notify_temperature_alert, update_missing_device_state, expire_missing_devices, inactive_saved_device_ids, clear_confirmed_power_changes, notify_new_devices, notify_missing_devices, notify_recovered_devices, refresh_interval_with_inactive_devices, OFFLINE_GRACE_PERIOD};
use super::debug_report::{record_diagnostic_event, build_debug_report};
use crate::device::DeviceId;
use crate::fritz::{FritzDevice, collect_fritzbox_debug_dump, discover_devices, fetch_fritz_data};
use std::collections::HashSet;
use crate::weather::{fetch_weather, fetch_weather_forecast};
use cosmic::iced::{Limits, window::Id, platform_specific::shell::wayland::commands::popup::get_popup};
use cosmic::prelude::*;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

async fn pair_hue_with_notification(address: String, language: String) -> Result<String, String> {
    let _ = tokio::task::spawn_blocking(move || {
        crate::notifications::show(
            &crate::i18n::tr(&language, "Pair Hue Bridge"),
            &crate::i18n::tr(&language, "Press the physical link button on the Hue Bridge now. Pairing waits for up to 30 seconds."),
        );
    }).await;
    crate::hue::pair(address).await
}

// The native clipboard write has no success result. Read it back after
// giving the Wayland selection a moment to settle, and retry at most once.
fn copy_and_check_summary(started: Instant, text: String, retried: bool) -> Task<cosmic::Action<Message>> {
    cosmic::iced::clipboard::write(text.clone()).chain(
        Task::perform(tokio::time::sleep(Duration::from_millis(80)), |_| ())
            .then(move |_| {
                let expected = text.clone();
                cosmic::iced::clipboard::read().map(move |actual| {
                    let matches = actual.as_deref() == Some(expected.as_str());
                    cosmic::Action::App(Message::DailySummaryCopyChecked(started, expected.clone(), matches, retried))
                })
            }),
    )
}

// The native Wayland provider silently drops writes without keyboard focus.
// On failure, use the installed Wayland clipboard tools if available. Keep
// the payload off the command line and bound the subprocess lifetime.
async fn copy_summary_with_wayland_tools(text: &str) -> bool {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    use tokio::process::Command;

    let result = tokio::time::timeout(Duration::from_secs(2), async {
        let mut child = Command::new("wl-copy")
            .args(["--type", "text/plain;charset=utf-8"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("clipboard stdin unavailable"))?;
        stdin.write_all(text.as_bytes()).await?;
        drop(stdin);
        if !child.wait().await?.success() {
            return Ok::<bool, std::io::Error>(false);
        }
        let output = Command::new("wl-paste")
            .args(["--no-newline", "--type", "text"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output()
            .await?;
        Ok(output.status.success() && output.stdout == text.as_bytes())
    }).await;
    match result {
        Ok(Ok(matches)) => matches,
        Ok(Err(error)) => {
            crate::diagnostics::debug(format!("Wayland clipboard helper unavailable: {error}"));
            false
        }
        Err(_) => {
            crate::diagnostics::debug("Wayland clipboard helper timed out");
            false
        }
    }
}

impl AppModel {
    fn sync_home_assistant_device(&mut self) {
        let id = crate::home_assistant::DEVICE_ID_KEY;
        if crate::home_assistant::configured(&self.settings) {
            let capability = Some(!self.settings.home_assistant_power_entity.trim().is_empty());
            if let Some(device) = self.settings.known_devices.iter_mut().find(|device| {
                crate::fritz::canonical_device_key(&device.ain) == crate::fritz::canonical_device_key(id)
            }) {
                device.name = "Home Assistant".into();
                device.power_meter_capability = capability;
            } else {
                self.settings.known_devices.push(FritzDevice {
                    name: "Home Assistant".into(),
                    ain: id.into(),
                    power_meter_capability: capability,
                });
            }
        } else {
            self.settings.ains.retain(|ain| !crate::device::is_home_assistant(ain));
            self.readings.retain(|reading| !crate::device::is_home_assistant(&reading.ain));
            self.missing_device_ains.retain(|ain| !crate::device::is_home_assistant(ain));
            let key = crate::fritz::canonical_device_key(id);
            self.pending_missing_devices.remove(&key);
            self.pending_integration_notifications.remove(&key);
            self.temperature_alert_state.remove(&DeviceId::parse(id));
            self.next_refresh_at = if self.settings.ains.is_empty() { None } else { Some(Instant::now() + Duration::from_secs(1)) };
        }
    }

    fn home_assistant_configuration_changed(&mut self, was_configured: bool) {
        let configured = crate::home_assistant::configured(&self.settings);
        self.sync_home_assistant_device();
        if configured && !was_configured
            && !self.settings.ains.iter().any(|ain| crate::device::is_home_assistant(ain))
        {
            self.settings.ains.push(crate::home_assistant::DEVICE_ID_KEY.into());
        }
        self.home_assistant_test = None;
        self.schedule_settings_save();
        if configured {
            self.next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
        }
    }

    fn sync_mqtt_device(&mut self) {
        let id = crate::mqtt::DEVICE_ID_KEY;
        if crate::mqtt::configured(&self.settings) {
            let name = if self.settings.mqtt_name.trim().is_empty() { "MQTT sensors" } else { self.settings.mqtt_name.trim() };
            let capability = Some(!self.settings.mqtt_power_topic.trim().is_empty());
            if let Some(device) = self.settings.known_devices.iter_mut().find(|device| {
                crate::fritz::canonical_device_key(&device.ain) == crate::fritz::canonical_device_key(id)
            }) {
                device.name = name.to_owned();
                device.power_meter_capability = capability;
            } else {
                self.settings.known_devices.push(FritzDevice {
                    name: name.to_owned(),
                    ain: id.into(),
                    power_meter_capability: capability,
                });
            }
        } else {
            self.settings.ains.retain(|ain| !crate::device::is_mqtt(ain));
            self.readings.retain(|reading| !crate::device::is_mqtt(&reading.ain));
            self.missing_device_ains.retain(|ain| !crate::device::is_mqtt(ain));
            let key = crate::fritz::canonical_device_key(id);
            self.pending_missing_devices.remove(&key);
            self.pending_integration_notifications.remove(&key);
            self.temperature_alert_state.remove(&DeviceId::parse(id));
            self.next_refresh_at = if self.settings.ains.is_empty() { None } else { Some(Instant::now() + Duration::from_secs(1)) };
        }
    }

    fn mqtt_configuration_changed(&mut self, was_configured: bool) {
        let configured = crate::mqtt::configured(&self.settings);
        self.sync_mqtt_device();
        if configured && !was_configured
            && !self.settings.ains.iter().any(|ain| crate::device::is_mqtt(ain))
        {
            self.settings.ains.push(crate::mqtt::DEVICE_ID_KEY.into());
        }
        self.mqtt_test = None;
        if self.remote_client_url.is_none() { crate::mqtt::configure(&self.settings); }
        self.schedule_settings_save();
        if configured {
            self.next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
        }
    }

    fn finish_daily_summary_copy(&mut self, started: Instant, matches: bool) -> Task<cosmic::Action<Message>> {
        if self.daily_summary_copy != Some((started, None)) {
            return Task::none();
        }
        crate::diagnostics::debug(if matches {
            "Daily summary clipboard verified"
        } else {
            "Daily summary clipboard verification failed"
        });
        self.daily_summary_copy = Some((started, Some(matches)));
        Task::perform(
            tokio::time::sleep(Duration::from_millis(1200)),
            move |_| cosmic::Action::App(Message::DailySummaryCopyReset(started)),
        )
    }

    fn blink_needed(&self) -> bool {
        self.settings.blink_enabled && (self.popup.is_some() || self.settings.prometheus_enabled
            || super::panel_layout::panel_item_is_enabled(&self.settings, "temperature")
                && (self.settings.panel_average_temperature || self.settings.panel_temperature_device.is_empty()
                    || self.settings.panel_temperature_device.starts_with("BLINK"))
            || !self.settings.notifications_muted && self.settings.temperature_alerts.keys().any(|id| id.provider == crate::device::Provider::Blink))
    }

    pub(super) fn blink_refresh_task(&mut self, manual: bool) -> Task<cosmic::Action<Message>> {
        if self.remote_client_url.is_some() || self.blink_loading || !self.settings.blink_enabled { return Task::none(); }
        self.blink_loading = true;
        self.blink_next_refresh_at = None;
        let generation = self.blink_generation;
        Task::perform(crate::blink::fetch_cameras(self.settings.blink_refresh_interval_minutes, manual),
            move |result| cosmic::Action::App(Message::BlinkLoaded(generation, result)))
    }

    pub(super) fn handle_message(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        let task = self.handle_message_inner(message);
        let now = Instant::now();
        let errors = [("FRITZ!Box / Tasmota", self.error.is_some()), ("OpenWeatherMap", self.weather_error.is_some()), ("Open-Meteo", self.weather_forecast_error.is_some()), ("Philips Hue", self.hue_error.is_some()), ("Philips Hue sensors", self.hue_sensor_warning.is_some()), ("Netatmo", self.netatmo_error.is_some()), ("Blink", self.blink_error.is_some())];
        for (source, failed) in errors {
            if !failed {
                self.pending_integration_notifications.remove(source);
                continue;
            }
            let pending = self.pending_integration_notifications
                .entry(source.to_owned())
                .or_insert((now, false));
            if !pending.1
                && now.saturating_duration_since(pending.0) >= OFFLINE_GRACE_PERIOD
                && allow_notification(self.settings.notifications_muted, &mut self.notification_times, format!("integration:{source}"), now)
            {
                pending.1 = true;
                let body = crate::i18n::tr(&self.settings.language, "An integration needs attention. See Settings → Diagnostics for details.").to_owned();
                tokio::task::spawn_blocking(move || {
                    crate::notifications::show(&source, &body);
                });
            }
        }
        task
    }

    fn handle_message_inner(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        if let Message::SetDevicePower(ain, on) = &message
            && self.remote_client_url.as_deref() == Some(crate::remote::LOCAL_CLIENT_URL)
        {
            let key = crate::fritz::normalize_ain_for_selection(ain);
            if key.is_empty() || self.pending_power_targets.contains_key(&key) {
                return Task::none();
            }
            self.pending_power_targets.insert(key, *on);
            let ain = ain.clone();
            let on = *on;
            let command = crate::remote::LocalCommand::SetDevicePower { ain: ain.clone(), on };
            return Task::perform(crate::remote::send_local_command(command), move |result| {
                cosmic::Action::App(Message::LocalCommandFinished(ain, on, result))
            });
        }
        if self.remote_client_url.as_deref() == Some(crate::remote::LOCAL_CLIENT_URL) {
            if matches!(&message, Message::ApplyLightBrightness | Message::ApplyLightColor) {
                let Some((target, brightness)) = &self.hue_controls else { return Task::none(); };
                let (brightness, color) = match &message {
                    Message::ApplyLightBrightness => (Some((*brightness).clamp(0.0, 100.0)), None),
                    Message::ApplyLightColor => (None, Some(crate::hue::hs_to_xy(
                        self.hue_color_hue.clamp(0.0, 360.0),
                        self.hue_color_saturation.clamp(0.0, 100.0),
                    ))),
                    _ => unreachable!(),
                };
                let ids: Vec<_> = self.target_lights(target).into_iter()
                    .filter(|light| if color.is_some() { light.color_supported } else { light.brightness.is_some() })
                    .map(|light| light.id.clone()).collect();
                if ids.is_empty() { return Task::none(); }
                let expected_brightness = brightness.map(|value| f64::from(value.clamp(1.0, 100.0)));
                let pending_ids: Vec<_> = ids.iter()
                    .filter(|id| {
                        self.hue_lights.iter()
                            .find(|light| light.id.as_str() == id.as_str())
                            .is_some_and(|light| match (expected_brightness, color) {
                                (Some(expected), _) => light.brightness
                                    .is_none_or(|actual| (actual - expected).abs() > 0.5),
                                (None, Some((x, y))) => light.color_xy
                                    .is_none_or(|(actual_x, actual_y)| {
                                        (actual_x - x).abs() > 0.002
                                            || (actual_y - y).abs() > 0.002
                                    }),
                                (None, None) => false,
                            })
                    })
                    .cloned()
                    .collect();
                if pending_ids.iter().any(|id| self.pending_hue_attribute_targets.contains_key(id)) {
                    return Task::none();
                }
                let command = crate::remote::LocalCommand::SetHueLightAttributes { ids, brightness, color };
                if !pending_ids.is_empty() {
                    for id in &pending_ids {
                        self.pending_hue_attribute_targets.insert(
                            id.clone(),
                            (expected_brightness, color),
                        );
                    }
                    return Task::perform(
                        crate::remote::send_local_command(command),
                        move |result| cosmic::Action::App(Message::LocalHueAttributesCommandFinished(
                            pending_ids, expected_brightness, color, result
                        )),
                    );
                }
                return Task::perform(crate::remote::send_local_command(command), |result| {
                    if let Err(error) = &result {
                        crate::diagnostics::warn(format!("Could not forward Hue attributes to master: {error}"));
                    }
                    cosmic::Action::App(Message::LocalCommandFinished(String::new(), false, result))
                });
            }
            let motion_target = match &message {
                Message::SetHueMotionEnabled(id, enabled) => self.hue_sensors.iter()
                    .find(|sensor| sensor.motion_id.as_deref() == Some(id.as_str()))
                    .filter(|sensor| sensor.motion_enabled != Some(*enabled))
                    .map(|_| (id.clone(), *enabled)),
                _ => None,
            };
            let power_target = match &message {
                Message::SetHueLightPower(id, on) => Some((vec![id.clone()], *on)),
                Message::LightOff(super::LightTarget::Light(id)) => Some((vec![id.clone()], false)),
                Message::SetGroupLightsPower(name, on) => {
                    let ids = self.target_lights(&super::LightTarget::Room(name.clone()))
                        .into_iter().map(|light| light.id.clone()).collect();
                    Some((ids, *on))
                }
                Message::LightOff(super::LightTarget::Room(name)) => {
                    let ids = self.target_lights(&super::LightTarget::Room(name.clone()))
                        .into_iter().map(|light| light.id.clone()).collect();
                    Some((ids, false))
                }
                _ => None,
            };
            let command = match &message {
                Message::SetHueLightPower(id, on) => Some(crate::remote::LocalCommand::SetHueLightPower { id: id.clone(), on: *on }),
                Message::SetHueMotionEnabled(id, enabled) => Some(crate::remote::LocalCommand::SetHueMotionEnabled { id: id.clone(), enabled: *enabled }),
                Message::SetGroupLightsPower(name, on) => Some(crate::remote::LocalCommand::SetGroupLightsPower { name: name.clone(), on: *on }),
                Message::CycleGroupLightScene(name) => Some(crate::remote::LocalCommand::CycleGroupLightScene { name: name.clone() }),
                Message::LightOff(super::LightTarget::Light(id)) => Some(crate::remote::LocalCommand::SetHueLightPower { id: id.clone(), on: false }),
                Message::LightOff(super::LightTarget::Room(name)) => Some(crate::remote::LocalCommand::SetGroupLightsPower { name: name.clone(), on: false }),
                _ => None,
            };
            if let Some(command) = command {
                if let Message::CycleGroupLightScene(name) = &message {
                    if self.pending_hue_scene_revisions.contains_key(name) {
                        return Task::none();
                    }
                    let baseline = self.hue_room_scene_revision.get(name).copied().unwrap_or(0);
                    self.pending_hue_scene_revisions.insert(name.clone(), baseline);
                    let name = name.clone();
                    return Task::perform(crate::remote::send_local_command(command), move |result| {
                        cosmic::Action::App(Message::LocalHueSceneCommandFinished(name, baseline, result))
                    });
                }
                if let Some((id, enabled)) = motion_target {
                    if self.pending_hue_motion_targets.contains_key(&id) {
                        return Task::none();
                    }
                    self.pending_hue_motion_targets.insert(id.clone(), enabled);
                    return Task::perform(
                        crate::remote::send_local_command(command),
                        move |result| cosmic::Action::App(
                            Message::LocalHueMotionCommandFinished(id, enabled, result)
                        ),
                    );
                }
                if let Some((mut ids, on)) = power_target {
                    // Only wait for a state transition. If the current snapshot
                    // already shows the requested state, an older snapshot cannot
                    // be mistaken for confirmation of this command.
                    ids.retain(|id| self.hue_lights.iter().any(|light| {
                        light.id == *id && light.on != Some(on)
                    }));
                    if !ids.is_empty() {
                        if ids.iter().any(|id| self.pending_hue_power_targets.contains_key(id)) {
                            return Task::none();
                        }
                        for id in &ids {
                            self.pending_hue_power_targets.insert(id.clone(), on);
                        }
                        return Task::perform(crate::remote::send_local_command(command), move |result| {
                            cosmic::Action::App(Message::LocalHueCommandFinished(ids, on, result))
                        });
                    }
                }
                return Task::perform(crate::remote::send_local_command(command), |result| {
                    if let Err(error) = &result {
                        crate::diagnostics::warn(format!("Could not forward local device action to master: {error}"));
                    }
                    cosmic::Action::App(Message::LocalCommandFinished(String::new(), false, result))
                });
            }
        }
        if self.remote_client_url.is_some() && matches!(&message,
            Message::SetDevicePower(..) | Message::SetHueLightPower(..) | Message::LightOff(..)
            | Message::ApplyLightBrightness | Message::ApplyLightColor | Message::SetGroupLightsPower(..)
            | Message::CycleGroupLightScene(..) | Message::SetHueMotionEnabled(..)
            | Message::DiscoverDevices | Message::DiscoverTasmota | Message::DiscoverHueBridges
            | Message::PairHueBridge | Message::RefreshHueLights | Message::RefreshBlink
            | Message::RefreshNetatmo | Message::TestGenericHttpDevice(..) | Message::TestHomeAssistant
            | Message::TestMqttConnection | Message::FetchHomeAssistantEntities | Message::ToggleWeatherForecast | Message::FetchForecastFromDiagnostics
        ) {
            return Task::none();
        }
        if crate::diagnostics::enabled() {
            APPLET_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        match message {
            Message::OpenWeatherImageSource(original) => {
                return Task::perform(async move {
                    let url = format!("https://github.com/Gabboxl/FluentWeather/blob/4e5f4dcf9a1ec7b8d0ab9df64ef42eea4e63559a/FluentWeather/Assets/livetilesbgs/{original}.jpg");
                    let status = tokio::process::Command::new("xdg-open")
                        .arg(url)
                        .status()
                        .await
                        .map_err(|error| error.to_string())?;
                    if status.success() {
                        Ok(())
                    } else {
                        Err(format!("xdg-open exited with {status}"))
                    }
                }, |result| cosmic::Action::App(Message::WeatherImageSourceOpened(result)));
            }
            Message::WeatherImageSourceOpened(result) => {
                if let Err(error) = result {
                    crate::diagnostics::warn(format!("Could not open weather image source: {error}"));
                }
            }
            Message::SliderHovered(target) => {
                self.hovered_slider = Some(target);
            }
            Message::SliderExited(target) => {
                if self.hovered_slider.as_ref() == Some(&target) {
                    self.hovered_slider = None;
                }
                if target == super::SliderTarget::DailyEnergyRetention && self.retention_keyboard_pending {
                    self.retention_keyboard_pending = false;
                    return self.handle_message(Message::CommitDailyEnergyRetention);
                }
            }
            Message::SliderArrow(id, increase) => {
                if self.popup != Some(id) || !self.settings_open { return Task::none(); }
                let Some(target) = self.hovered_slider.clone() else { return Task::none(); };
                use super::SliderTarget;
                let direction = if increase { 1 } else { -1 };
                let nudge = |value: i32, step: i32, min: i32, max: i32| {
                    let next = (value + direction * step).clamp(min, max);
                    (next != value).then_some(next)
                };
                let message = match target {
                    SliderTarget::PanelTextSize => nudge(i32::from(self.settings.panel_text_size), 1, 10, 24).map(|v| Message::PanelTextSizeChanged(v as u8)),
                    SliderTarget::PanelItemSpacing => nudge(i32::from(self.settings.panel_item_spacing), 1, 0, 16).map(|v| Message::PanelItemSpacingChanged(v as u8)),
                    SliderTarget::DeviceRefresh => nudge(self.settings.refresh_interval_seconds as i32, 10, 10, 1800).map(|v| Message::RefreshIntervalChanged(v as u32)),
                    SliderTarget::HueRefresh => nudge(self.settings.hue_refresh_interval_seconds as i32, 10, 10, 1800).map(|v| Message::HueRefreshIntervalChanged(v as u32)),
                    SliderTarget::RouterInfoRefresh => nudge(i32::from(self.settings.router_info_refresh_interval_minutes), 5, 5, 1440).map(|v| Message::RouterInfoRefreshIntervalChanged(v as u16)),
                    SliderTarget::ForecastRefresh => nudge(i32::from(self.settings.forecast_refresh_interval_minutes), 5, 5, 1440).map(|v| Message::ForecastRefreshIntervalChanged(v as u16)),
                    SliderTarget::BlinkRefresh => nudge(i32::from(self.settings.blink_refresh_interval_minutes), 5, 5, 1440).map(|v| Message::BlinkRefreshIntervalChanged(v as u16)),
                    SliderTarget::NetatmoRefresh => nudge(i32::from(self.settings.netatmo_refresh_interval_minutes), 5, 5, 1440).map(|v| Message::NetatmoRefreshIntervalChanged(v as u16)),
                    SliderTarget::WeatherRefresh => nudge(i32::from(self.settings.weather_refresh_interval_minutes), 5, 5, 1440).map(|v| Message::WeatherRefreshIntervalChanged(v as u16)),
                    SliderTarget::DailyEnergyRetention => {
                        let next = nudge(self.daily_energy_retention_preview as i32, 60, crate::energy_ledger::MIN_RETENTION_MINUTES as i32, crate::energy_ledger::MAX_RETENTION_MINUTES as i32);
                        if next.is_some() { self.retention_keyboard_pending = true; }
                        next.map(|v| Message::DailyEnergyRetentionPreview(v as u32))
                    }
                    SliderTarget::Co2(id) => self.settings.netatmo_co2_alerts.get(&id).and_then(|v| nudge(i32::from(*v), 100, 600, 5000)).map(|v| Message::NetatmoCo2ThresholdChanged(id, v as u16)),
                    SliderTarget::TemperatureHigh(id) => self.settings.temperature_alerts.get(&DeviceId::parse(&crate::fritz::normalize_ain_for_selection(&id)))
                        .and_then(|v| nudge(i32::from(v.high_c), 1, i32::from(v.low_c + 1).max(0), 40))
                        .map(|v| Message::TemperatureAlertHighChanged(id, v as i16)),
                    SliderTarget::TemperatureLow(id) => self.settings.temperature_alerts.get(&DeviceId::parse(&crate::fritz::normalize_ain_for_selection(&id)))
                        .and_then(|v| nudge(i32::from(v.low_c), 1, -10, i32::from(v.high_c - 1).min(30)))
                        .map(|v| Message::TemperatureAlertLowChanged(id, v as i16)),
                };
                if let Some(message) = message { return self.handle_message(message); }
            }
            Message::SliderArrowReleased(id) => {
                if self.popup == Some(id) && self.retention_keyboard_pending {
                    self.retention_keyboard_pending = false;
                    return self.handle_message(Message::CommitDailyEnergyRetention);
                }
            }
            Message::Refresh => {
                if let Some(url) = self.remote_client_url.clone() {
                    if self.remote_loading { return Task::none(); }
                    self.remote_loading = true;
                    self.remote_next_refresh_at = None;
                    return Task::perform(crate::remote::fetch_snapshot(url), |result| {
                        cosmic::Action::App(Message::RemoteSnapshotLoaded(result))
                    });
                }
                // Explicit reload bypasses deadlines, but never duplicates in-flight requests.
                let mut tasks = Vec::new();
                if self.settings.blink_enabled && !self.blink_loading { tasks.push(self.blink_refresh_task(true)); }
                if self.refresh_started_at.is_none() && !self.settings.ains.is_empty()
                {
                    self.refresh_started_at = Some(Instant::now());
                    self.next_refresh_at = None;
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        "FRITZ!Box refresh started: requesting live readings for the saved device selection.",
                    );
                    tasks.push(Task::perform(fetch_fritz_data(true), |result| {
                        cosmic::Action::App(Message::Updated(Box::new(result)))
                    }));
                }

                if !self.netatmo_loading
                    && self.settings.netatmo_enabled
                    && crate::monitoring::netatmo_configured(&self.settings)
                {
                    self.netatmo_loading = true;
                    self.netatmo_next_refresh_at = None;
                    let generation = self.netatmo_generation;
                    tasks.push(Task::perform(
                        crate::netatmo::fetch_stations(
                            self.settings.netatmo_client_id.clone(),
                            self.settings.netatmo_client_secret.clone(),
                            self.settings.netatmo_refresh_token.clone(),
                            true,
                        ),
                        move |result| {
                            cosmic::Action::App(Message::NetatmoLoaded(generation, result))
                        },
                    ));
                }
                if crate::monitoring::hue_configured(&self.settings)
                    && !self.hue_loading
                {
                    self.hue_loading = true;
                    self.hue_next_refresh_at = None;
                    tasks.push(Task::perform(
                        crate::hue::fetch_snapshot(
                            self.settings.hue_bridge_ip.clone(),
                            self.settings.hue_application_key.clone(),
                            true,
                        ),
                        |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                    ));
                }

                // Device discovery is deliberately separate from normal refreshes
                // and is available through Settings → Devices or the Tasmota diagnostics.

                if self.settings.weather_enabled
                    && !self.weather_request_in_flight
                    && !self.settings.openweathermap_api_key.trim().is_empty()
                    && !self.settings.weather_location.trim().is_empty()
                {
                    self.weather_request_in_flight = true;
                    self.next_weather_refresh_at = None;
                    let api_key = self.settings.openweathermap_api_key.clone();
                    let location = self.settings.weather_location.clone();
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!("Manual OpenWeatherMap refresh started for {location}."),
                    );
                    tasks.push(Task::perform(
                        fetch_weather(api_key, location, true),
                        |result| cosmic::Action::App(Message::WeatherUpdated(Box::new(result))),
                    ));
                }
                return Task::batch(tasks);
            }

            Message::StartupPanelCacheLoaded(snapshot) => {
                if self.startup_pending {
                    self.startup_panel_cache = snapshot.map(|snapshot| *snapshot)
                        .filter(|snapshot| snapshot.matches(&self.settings));
                }
                return Task::none();
            }
            Message::PanelCacheSaved => {
                self.panel_cache_saving = false;
                return Task::none();
            }
            Message::EnergySnapshotReady(generation, snapshot) => {
                self.energy_cache_running = false;
                self.invalidate_energy_cache_if_needed();
                if generation == self.energy_cache_generation {
                    if let Some(snapshot) = snapshot {
                        self.menu_energy_cache = *snapshot;
                    } else {
                        crate::diagnostics::warn("Background energy calculation failed");
                        return Task::none();
                    }
                }
            }
            Message::FlowAnimationTick => {
                self.flow_animation_frame = (self.flow_animation_frame + 1) % super::energy_view::FLOW_ANIMATION_FRAMES;
                return Task::none();
            }
            Message::ClockTick => {
                let now = Instant::now();
                let newly_inactive = expire_missing_devices(
                    &mut self.pending_missing_devices,
                    &mut self.missing_device_ains,
                    now,
                );
                if !newly_inactive.is_empty()
                    && allow_notification(self.settings.notifications_muted, &mut self.notification_times, "device-missing".into(), now)
                {
                    notify_missing_devices(&newly_inactive, &self.settings.language);
                }
                if crate::diagnostics::enabled() && self.last_liveness_logged_at.is_none_or(|previous| {
                    now.saturating_duration_since(previous) >= Duration::from_secs(60)
                }) {
                    self.last_liveness_logged_at = Some(now);
                    crate::diagnostics::debug(format!(
                        "applet event loop alive (readings: {}, Hue lights: {}, Hue sensors: {}, menu open: {}, connection error: {})",
                        self.readings.len(),
                        self.hue_lights.len(),
                        self.hue_sensors.len(),
                        self.popup.is_some(),
                        self.error.is_some()
                    ));
                }
                if self.devices_loading || self.tasmota_discovering {
                    for diagnostic in crate::tasmota::take_discovery_diagnostics() {
                        let progress = diagnostic.contains("IP scan: scanning ")
                            || diagnostic.contains("IP scan prepared ")
                            || diagnostic.contains("probing ")
                            || diagnostic.contains("scan progress: completed ")
                            || diagnostic.contains("discovery complete:");
                        if progress {
                            if self.tasmota_discovering {
                                self.tasmota_discovery_status = Some(diagnostic.clone());
                            } else {
                                self.settings_status = Some(diagnostic.clone());
                            }
                        }
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!("Tasmota discovery: {diagnostic}"),
                        );
                    }
                }
                if self
                    .settings_save_at
                    .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    if self.uses_local_master() { return self.send_settings_update(); }
                    self.persist_settings();
                }
                if let Some(url) = self.remote_client_url.clone() {
                    if !self.remote_loading && self.remote_next_refresh_at.is_some_and(|deadline| now >= deadline) {
                        self.remote_loading = true;
                        self.remote_next_refresh_at = None;
                        return Task::perform(crate::remote::fetch_snapshot(url), |result| {
                            cosmic::Action::App(Message::RemoteSnapshotLoaded(result))
                        });
                    }
                    return Task::none();
                }
                if self.popup.is_some() && self.settings.weather_enabled && self.settings.weather_forecast_expanded
                    && !self.weather_forecast_loading && self.forecast_next_refresh_at.is_some_and(|at| now >= at)
                    && !self.settings.weather_location.trim().is_empty()
                {
                    self.weather_forecast_loading = true;
                    self.forecast_next_refresh_at = None;
                    let location = self.settings.weather_location.clone();
                    let days = self.weather_forecast_days.unwrap_or(7);
                    return Task::perform(fetch_weather_forecast(location, days), move |result| {
                        cosmic::Action::App(Message::WeatherForecastUpdated(days, result))
                    });
                }
                if !self.blink_loading && self.blink_needed() && self.blink_next_refresh_at.is_some_and(|at| now >= at) {
                    return self.blink_refresh_task(false);
                }
                if !self.netatmo_loading
                    && self.settings.netatmo_enabled
                    && self.netatmo_next_refresh_at.is_some_and(|at| now >= at)
                    && crate::monitoring::netatmo_configured(&self.settings)
                {
                    self.netatmo_loading = true;
                    self.netatmo_next_refresh_at = None;
                    let generation = self.netatmo_generation;
                    return Task::perform(
                        crate::netatmo::fetch_stations(
                            self.settings.netatmo_client_id.clone(),
                            self.settings.netatmo_client_secret.clone(),
                            self.settings.netatmo_refresh_token.clone(),
                            false,
                        ),
                        move |result| {
                            cosmic::Action::App(Message::NetatmoLoaded(generation, result))
                        },
                    );
                }
                if !self.hue_loading
                    && self.settings.hue_enabled
                    && !self.settings.hue_application_key.trim().is_empty()
                    && !self.settings.hue_bridge_ip.trim().is_empty()
                    && self
                        .hue_next_refresh_at
                        .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    self.hue_loading = true;
                    self.hue_next_refresh_at = None;
                    return Task::perform(
                        crate::hue::fetch_snapshot(
                            self.settings.hue_bridge_ip.clone(),
                            self.settings.hue_application_key.clone(),
                            false,
                        ),
                        |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                    );
                }
                if self.settings.weather_enabled
                    && !self.weather_request_in_flight
                    && self.next_weather_refresh_at.is_none()
                    && !self.settings.openweathermap_api_key.trim().is_empty()
                    && !self.settings.weather_location.trim().is_empty()
                {
                    self.next_weather_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                }
                if self.settings.weather_enabled
                    && !self.weather_request_in_flight
                    && self
                        .next_weather_refresh_at
                        .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    self.weather_request_in_flight = true;
                    self.next_weather_refresh_at = None;
                    let api_key = self.settings.openweathermap_api_key.clone();
                    let location = self.settings.weather_location.clone();
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!("Scheduled OpenWeatherMap refresh started for {location}."),
                    );
                    return Task::perform(fetch_weather(api_key, location, false), move |result| {
                        cosmic::Action::App(Message::WeatherUpdated(Box::new(result)))
                    });
                }
                if self
                    .next_refresh_at
                    .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    self.refresh_started_at = Some(Instant::now());
                    self.next_refresh_at = None;
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        "Scheduled FRITZ!Box refresh started.",
                    );
                    return Task::perform(fetch_fritz_data(false), |result| {
                        cosmic::Action::App(Message::Updated(Box::new(result)))
                    });
                }
            }
            Message::SetDevicePower(ain, on) => {
                if self.remote_client_url.is_some() { return Task::none(); }
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                if key.is_empty() || self.tasmota_discovering || self.pending_power_targets.contains_key(&key) {
                    return Task::none();
                }
                if !self.readings.iter().any(|reading| {
                    crate::fritz::normalize_ain_for_selection(&reading.ain) == key
                        && reading.power_state.is_some()
                }) {
                    return Task::none();
                }
                self.pending_power_targets.insert(key, on);
                return Task::perform(
                    crate::fritz::set_device_power(ain.clone(), on),
                    move |result| {
                        cosmic::Action::App(Message::PowerCommandFinished(ain, on, result))
                    },
                );
            }
            Message::LocalCommandFinished(ain, on, result) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                match result {
                    Ok(()) => {
                        self.error = None;
                        self.remote_loading = false;
                        self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                        if key.is_empty() {
                            self.pending_power_targets.remove(&key);
                        } else {
                            // Socket acceptance only means the master queued the
                            // operation. Keep the control pending until a master
                            // snapshot reports the requested device state.
                            return Task::perform(
                                tokio::time::sleep(Duration::from_secs(8)),
                                move |_| cosmic::Action::App(
                                    Message::LocalPowerConfirmationTimedOut(ain, on)
                                ),
                            );
                        }
                    }
                    Err(error) => {
                        self.pending_power_targets.remove(&key);
                        self.error = Some(format!(
                            "Could not send power command to monitoring master: {error}"
                        ));
                    }
                }
            }
            Message::LocalPowerConfirmationTimedOut(ain, on) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                if self.pending_power_targets.get(&key) == Some(&on) {
                    self.pending_power_targets.remove(&key);
                    let another_command_pending = !self.pending_power_targets.is_empty()
                        || !self.pending_hue_power_targets.is_empty()
                        || !self.pending_hue_motion_targets.is_empty()
                        || !self.pending_hue_attribute_targets.is_empty()
                        || !self.pending_hue_scene_revisions.is_empty();
                    self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(
                        if another_command_pending { 1 } else { 10 },
                    ));
                    self.error = Some(crate::i18n::tr(
                        &self.settings.language,
                        "Power command accepted, but device state was not confirmed",
                    ).to_owned());
                }
            }
            Message::LocalHueCommandFinished(ids, on, result) => {
                match result {
                    Ok(()) => {
                        self.error = None;
                        self.remote_loading = false;
                        self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                        return Task::perform(
                            tokio::time::sleep(Duration::from_secs(8)),
                            move |_| cosmic::Action::App(
                                Message::LocalHuePowerConfirmationTimedOut(ids, on)
                            ),
                        );
                    }
                    Err(error) => {
                        for id in &ids {
                            if self.pending_hue_power_targets.get(id) == Some(&on) {
                                self.pending_hue_power_targets.remove(id);
                            }
                        }
                        self.error = Some(format!(
                            "Could not send Hue power command to monitoring master: {error}"
                        ));
                    }
                }
            }
            Message::LocalHuePowerConfirmationTimedOut(ids, on) => {
                let unconfirmed = ids.iter().any(|id| self.pending_hue_power_targets.get(id) == Some(&on));
                for id in &ids {
                    if self.pending_hue_power_targets.get(id) == Some(&on) {
                        self.pending_hue_power_targets.remove(id);
                    }
                }
                if unconfirmed {
                    let another_command_pending = !self.pending_power_targets.is_empty()
                        || !self.pending_hue_power_targets.is_empty()
                        || !self.pending_hue_motion_targets.is_empty()
                        || !self.pending_hue_attribute_targets.is_empty()
                        || !self.pending_hue_scene_revisions.is_empty();
                    self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(
                        if another_command_pending { 1 } else { 10 },
                    ));
                    self.error = Some(crate::i18n::tr(
                        &self.settings.language,
                        "Power command accepted, but device state was not confirmed",
                    ).to_owned());
                }
            }
            Message::LocalHueMotionCommandFinished(id, enabled, result) => {
                match result {
                    Ok(()) => {
                        self.error = None;
                        self.remote_loading = false;
                        self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                        return Task::perform(
                            tokio::time::sleep(Duration::from_secs(8)),
                            move |_| cosmic::Action::App(
                                Message::LocalHueMotionConfirmationTimedOut(id, enabled)
                            ),
                        );
                    }
                    Err(error) => {
                        if self.pending_hue_motion_targets.get(&id) == Some(&enabled) {
                            self.pending_hue_motion_targets.remove(&id);
                        }
                        self.error = Some(format!(
                            "Could not send Hue motion command to monitoring master: {error}"
                        ));
                    }
                }
            }
            Message::LocalHueMotionConfirmationTimedOut(id, enabled) => {
                let unconfirmed = self.pending_hue_motion_targets.get(&id) == Some(&enabled);
                if unconfirmed {
                    self.pending_hue_motion_targets.remove(&id);
                    let another_command_pending = !self.pending_power_targets.is_empty()
                        || !self.pending_hue_power_targets.is_empty()
                        || !self.pending_hue_motion_targets.is_empty()
                        || !self.pending_hue_attribute_targets.is_empty()
                        || !self.pending_hue_scene_revisions.is_empty();
                    self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(
                        if another_command_pending { 1 } else { 10 },
                    ));
                    self.error = Some(crate::i18n::tr(
                        &self.settings.language,
                        "Motion command accepted, but sensor state was not confirmed",
                    ).to_owned());
                }
            }
            Message::LocalHueAttributesCommandFinished(ids, brightness, color, result) => {
                match result {
                    Ok(()) => {
                        self.error = None;
                        self.remote_loading = false;
                        self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                        return Task::perform(
                            tokio::time::sleep(Duration::from_secs(8)),
                            move |_| cosmic::Action::App(
                                Message::LocalHueAttributesConfirmationTimedOut(ids, brightness, color)
                            ),
                        );
                    }
                    Err(error) => {
                        for id in &ids {
                            if self.pending_hue_attribute_targets.get(id) == Some(&(brightness, color)) {
                                self.pending_hue_attribute_targets.remove(id);
                            }
                        }
                        self.error = Some(format!(
                            "Could not send Hue light settings to monitoring master: {error}"
                        ));
                    }
                }
            }
            Message::LocalHueSceneCommandFinished(name, baseline, result) => {
                match result {
                    Ok(()) => {
                        self.error = None;
                        self.remote_loading = false;
                        self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                        return Task::perform(
                            tokio::time::sleep(Duration::from_secs(8)),
                            move |_| cosmic::Action::App(Message::LocalHueSceneConfirmationTimedOut(name, baseline)),
                        );
                    }
                    Err(error) => {
                        if self.pending_hue_scene_revisions.get(&name) == Some(&baseline) {
                            self.pending_hue_scene_revisions.remove(&name);
                        }
                        self.error = Some(format!("Could not send Hue scene command to monitoring master: {error}"));
                    }
                }
            }
            Message::LocalHueSceneConfirmationTimedOut(name, baseline) => {
                if self.pending_hue_scene_revisions.get(&name) == Some(&baseline) {
                    self.pending_hue_scene_revisions.remove(&name);
                    let another_command_pending = !self.pending_power_targets.is_empty()
                        || !self.pending_hue_power_targets.is_empty()
                        || !self.pending_hue_motion_targets.is_empty()
                        || !self.pending_hue_attribute_targets.is_empty()
                        || !self.pending_hue_scene_revisions.is_empty();
                    self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(
                        if another_command_pending { 1 } else { 10 },
                    ));
                    self.error = Some(crate::i18n::tr(
                        &self.settings.language,
                        "Scene change accepted, but the new scene was not confirmed",
                    ).to_owned());
                }
            }
            Message::LocalHueAttributesConfirmationTimedOut(ids, brightness, color) => {
                let unconfirmed = ids.iter().any(|id| {
                    self.pending_hue_attribute_targets.get(id) == Some(&(brightness, color))
                });
                for id in &ids {
                    if self.pending_hue_attribute_targets.get(id) == Some(&(brightness, color)) {
                        self.pending_hue_attribute_targets.remove(id);
                    }
                }
                if unconfirmed {
                    let another_command_pending = !self.pending_power_targets.is_empty()
                        || !self.pending_hue_power_targets.is_empty()
                        || !self.pending_hue_motion_targets.is_empty()
                        || !self.pending_hue_attribute_targets.is_empty()
                        || !self.pending_hue_scene_revisions.is_empty();
                    self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(
                        if another_command_pending { 1 } else { 10 },
                    ));
                    self.error = Some(crate::i18n::tr(
                        &self.settings.language,
                        "Light settings accepted, but device state was not confirmed",
                    ).to_owned());
                }
            }
            Message::PowerCommandFinished(ain, on, result) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                match result {
                    Ok(()) => {
                        // Keep the control pending until a subsequent full refresh
                        // supplies the confirmed state and fresh meter readings.
                        self.error = None;
                        self.refresh_started_at = Some(Instant::now());
                        self.next_refresh_at = None;
                        return Task::perform(fetch_fritz_data(false), |result| {
                            cosmic::Action::App(Message::Updated(Box::new(result)))
                        });
                    }
                    Err(error) => {
                        self.pending_power_targets.remove(&key);
                        let device_name = self
                            .readings
                            .iter()
                            .find(|reading| {
                                crate::fritz::normalize_ain_for_selection(&reading.ain)
                                    == crate::fritz::normalize_ain_for_selection(&ain)
                            })
                            .map(|reading| reading.name.as_str())
                            .unwrap_or("device");
                        self.error = Some(format!(
                            "Could not turn {} {device_name}: {error}",
                            if on { "on" } else { "off" },
                        ));
                    }
                }
            }
            Message::StartupReadings(readings) => {
                if self.startup_power_pending {
                    self.readings.extend(readings.into_iter().filter(|reading| self.settings.ains.contains(&reading.ain)));
                }
            }
            Message::LocalSnapshotPublished(result) => {
                if let Err(error) = result {
                    crate::diagnostics::warn(format!("Could not publish local monitoring snapshot: {error}"));
                }
            }
            Message::UpdateSettingsFromPanel(changes, reply) => {
                let (result, task) = match self.apply_settings_update(&changes) {
                    Ok(task) => (Ok(()), task),
                    Err(error) => {
                        crate::diagnostics::warn(format!("Settings from another panel were rejected: {error}"));
                        (Err(error), Task::none())
                    }
                };
                reply.send(result);
                return task;
            }
            Message::BatteryLevelDraftChanged(value) => {
                self.battery_level_draft = value.chars().take(8).collect();
                self.battery_level_result = None;
            }
            Message::SetBatteryLevel => {
                let Some(percent) = self.entered_battery_level() else { return Task::none(); };
                if self.uses_local_master() {
                    return Task::perform(
                        crate::remote::send_local_command(crate::remote::LocalCommand::SetBatteryLevel { percent }),
                        |result| cosmic::Action::App(Message::BatteryLevelSet(result)),
                    );
                }
                let result = self.set_battery_level(percent);
                return self.handle_message(Message::BatteryLevelSet(result));
            }
            Message::SetBatteryLevelFromPanel(percent, reply) => {
                reply.send(self.set_battery_level(percent));
            }
            Message::BatteryLevelSet(result) => {
                if result.is_ok() { self.battery_level_draft.clear(); }
                self.battery_level_result = Some(result);
                if self.uses_local_master() { self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(1)); }
            }
            Message::SettingsUpdateFinished(result) => {
                self.settings_update_in_flight = false;
                if let Err(error) = result {
                    crate::diagnostics::warn(format!("Settings update failed: {error}"));
                    // Show what is really saved instead of an unsaved edit.
                    self.settings_baseline = None;
                    self.settings_save_at = None;
                    self.settings_status = Some(format!("{}: {error}",
                        crate::i18n::tr(&self.settings.language, "Settings were not saved")));
                }
                self.remote_next_refresh_at = Some(Instant::now());
            }
            Message::RemoteSnapshotLoaded(result) => {
                self.remote_loading = false;
                self.remote_next_refresh_at = Some(Instant::now() + Duration::from_secs(
                    if self.pending_power_targets.is_empty()
                        && self.pending_hue_power_targets.is_empty()
                        && self.pending_hue_motion_targets.is_empty()
                        && self.pending_hue_attribute_targets.is_empty()
                        && self.pending_hue_scene_revisions.is_empty() { 10 } else { 1 },
                ));
                match result {
                    Ok(snapshot) => {
                        let local_master = self.remote_client_url.as_deref() == Some(crate::remote::LOCAL_CLIENT_URL);
                        let snapshot_stale = snapshot.is_stale(chrono::Utc::now().timestamp());
                        if let Some(settings) = snapshot.settings {
                            self.reconcile_settings(*settings);
                        } else if !local_master {
                            self.settings.ains = snapshot.ains;
                            self.settings.known_devices = snapshot.known_devices;
                            self.settings.input_ains = snapshot.input_ains.iter()
                                .map(|id| crate::device::DeviceId::parse(id))
                                .collect();
                            self.settings.weather_enabled = snapshot.weather_enabled;
                            self.settings.blink_enabled = snapshot.blink_enabled;
                            self.settings.weather_temperature_ain = snapshot.weather_temperature_ain;
                            self.settings.outdoor_temperature_devices = snapshot.outdoor_temperature_devices;
                        }
                        clear_confirmed_power_changes(
                            &mut self.pending_power_targets,
                            &snapshot.devices,
                        );
                        self.readings = snapshot.devices;
                        clear_confirmed_hue_power_changes(
                            &mut self.pending_hue_power_targets,
                            &snapshot.hue_lights,
                        );
                        clear_confirmed_hue_attribute_changes(
                            &mut self.pending_hue_attribute_targets,
                            &snapshot.hue_lights,
                        );
                        clear_confirmed_hue_scene_changes(
                            &mut self.pending_hue_scene_revisions,
                            &snapshot.hue_room_scene_revision,
                        );
                        self.hue_room_scene_revision = snapshot.hue_room_scene_revision;
                        self.hue_lights = snapshot.hue_lights;
                        clear_confirmed_hue_motion_changes(
                            &mut self.pending_hue_motion_targets,
                            &snapshot.hue_sensors,
                        );
                        self.hue_sensors = snapshot.hue_sensors;
                        self.blink_cameras = snapshot.blink_cameras;
                        self.blink_up = snapshot.blink_up;
                        self.netatmo_sensors = snapshot.netatmo_sensors;
                        self.weather = snapshot.weather;
                        self.internet_bandwidth = snapshot.bandwidth;
                        self.fritzbox_system_info = snapshot.router;
                        self.error = (snapshot.fritz_error || snapshot_stale).then(|| {
                            if snapshot_stale {
                                if local_master { crate::i18n::tr(&self.settings.language, "Monitoring master snapshot is stale") }
                                else { "Headless snapshot is stale" }
                            } else if local_master {
                                crate::i18n::tr(&self.settings.language, "Monitoring master reports a device integration error")
                            } else {
                                "Headless source reports a device integration error"
                            }
                        }).map(str::to_owned);
                        self.hue_error = snapshot.hue_error.then(|| if local_master {
                            crate::i18n::tr(&self.settings.language, "Monitoring master reports a Hue integration error")
                        } else {
                            "Headless source reports a Hue integration error"
                        }).map(str::to_owned);
                        self.netatmo_error = snapshot.netatmo_error.then(|| if local_master {
                            crate::i18n::tr(&self.settings.language, "Monitoring master reports a Netatmo integration error")
                        } else {
                            "Headless source reports a Netatmo integration error"
                        }).map(str::to_owned);
                        self.weather_error = snapshot.weather_error.then(|| if local_master {
                            crate::i18n::tr(&self.settings.language, "Monitoring master reports a weather integration error")
                        } else {
                            "Headless source reports a weather integration error"
                        }).map(str::to_owned);
                        if let Some(ledger) = snapshot.energy_ledger {
                            *self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()) = ledger;
                            self.menu_energy_cache.expire(self.settings.refresh_interval_seconds);
                            self.energy_cache_generation = self.energy_cache_generation.wrapping_add(1);
                        }
                        self.startup_pending = false;
                        self.startup_power_pending = false;
                        self.refresh_started_at = None;
                        self.devices_loaded = true;
                    }
                    Err(error) => {
                        let source = if self.remote_client_url.as_deref() == Some(crate::remote::LOCAL_CLIENT_URL) {
                            crate::i18n::tr(&self.settings.language, "Monitoring master")
                        } else {
                            "Headless client"
                        };
                        self.error = Some(format!("{source}: {error}"));
                        crate::diagnostics::warn(format!("{source} refresh failed: {error}"));
                    }
                }
            }
            Message::Updated(result) => {
                if !self.devices_loading {
                    for diagnostic in crate::tasmota::take_discovery_diagnostics() {
                        if diagnostic.contains("discovery complete:") || diagnostic.contains("IP range scan skipped:") {
                            self.tasmota_discovery_status = Some(diagnostic.clone());
                        }
                        record_diagnostic_event(&mut self.diagnostic_events, format!("Tasmota discovery: {diagnostic}"));
                    }
                }
                crate::diagnostics::debug(format!(
                    "FRITZ/Tasmota device refresh returned ({})",
                    if result.is_ok() { "success" } else { "error" }
                ));
                self.refresh_started_at = None;
                match *result {
                    Ok(result) => {
                        self.device_diagnostics = result.device_diagnostics;
                        self.fritz_diagnostic_error = result.fritz_error;
                        self.tasmota_diagnostic_error = result.tasmota_error;
                        let generic_is_selected = |id: &str| self.settings.generic_http_devices.iter().any(|device| {
                            device.enabled && !device.url.trim().is_empty()
                                && crate::device::selection_key(&device.device_id()) == crate::device::selection_key(id)
                                && self.settings.ains.iter().any(|selected| crate::device::selection_key(selected) == crate::device::selection_key(id))
                        });
                        let home_assistant_selected = crate::home_assistant::configured(&self.settings)
                            && self.settings.ains.iter().any(|id| crate::device::is_home_assistant(id));
                        let readings: Vec<_> = result.readings.into_iter()
                            .filter(|reading| (!crate::device::is_generic_http(&reading.ain) || generic_is_selected(&reading.ain))
                                && (!crate::device::is_home_assistant(&reading.ain) || home_assistant_selected)
                                && (!crate::device::is_mqtt(&reading.ain) || (crate::mqtt::configured(&self.settings)
                                    && self.settings.ains.iter().any(|selected| crate::device::is_mqtt(selected)))))
                            .collect();
                        let missing_devices: Vec<_> = result.missing_devices.into_iter()
                            .filter(|(id, _)| (!crate::device::is_generic_http(id) || generic_is_selected(id))
                                && (!crate::device::is_home_assistant(id) || home_assistant_selected)
                                && (!crate::device::is_mqtt(id) || (crate::mqtt::configured(&self.settings)
                                    && self.settings.ains.iter().any(|selected| crate::device::is_mqtt(selected)))))
                            .collect();
                        let (newly_inactive, recovered) = update_missing_device_state(
                            &mut self.pending_missing_devices,
                            &mut self.missing_device_ains,
                            &missing_devices,
                            &readings,
                            &self.pending_power_targets,
                            Instant::now(),
                        );
                        if !newly_inactive.is_empty() && allow_notification(self.settings.notifications_muted, &mut self.notification_times, "device-missing".into(), Instant::now()) {
                            notify_missing_devices(&newly_inactive, &self.settings.language);
                        }
                        if !recovered.is_empty() && allow_notification(self.settings.notifications_muted, &mut self.notification_times, "device-recovered".into(), Instant::now()) {
                            notify_recovered_devices(&recovered, &self.settings.language);
                        }
                        self.internet_bandwidth = result.internet_bandwidth;
                        self.fritzbox_system_info = result.system_info;
                        let mut capabilities_changed = false;
                        for reading in &readings {
                            if reading.has_power_meter {
                                if let Some(device) = self.settings.known_devices.iter_mut().find(|device| {
                                    crate::fritz::canonical_device_key(&device.ain) == crate::fritz::canonical_device_key(&reading.ain)
                                }) {
                                    if device.power_meter_capability != Some(true) {
                                        device.power_meter_capability = Some(true);
                                        capabilities_changed = true;
                                    }
                                }
                            }
                        }
                        if capabilities_changed { self.schedule_settings_save(); }

                        let router_history = result.native_history;
                        clear_confirmed_power_changes(
                            &mut self.pending_power_targets,
                            &readings,
                        );
                        if readings.is_empty() {
                            self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).clear_observation();
                            // No usable readings: never present old values as live data.
                            // Address-resolution failures do not establish device reachability.
                            self.readings.clear();
                            // Individual reachability failures belong to the
                            // inactive list rather than a global connection error.
                            self.error = if self.settings.ains.is_empty() || !self.missing_device_ains.is_empty() {
                                None
                            } else {
                                self.tasmota_diagnostic_error.clone().or_else(|| Some("No selected devices returned usable readings".into()))
                            };
                            record_diagnostic_event(
                                &mut self.diagnostic_events,
                                "Refresh completed, but no device supplied a live reading.",
                            );
                        } else {
                            let observed_at = chrono::Local::now();
                            if missing_devices.is_empty() && self.tasmota_diagnostic_error.is_none() {
                                self.energy_ledger.write().unwrap_or_else(|error| error.into_inner())
                                    .recover_flow_history(&readings, &router_history, &self.settings.input_ains, &self.settings.device_parents, self.settings.refresh_interval_seconds, observed_at);
                            }
                            self.energy_ledger.write().unwrap_or_else(|error| error.into_inner())
                                .observe(&readings, &self.settings.input_ains, &self.settings.device_parents, self.settings.refresh_interval_seconds, observed_at, self.settings.battery_capacity_kwh.trim().parse::<f64>().ok().filter(|value| value.is_finite() && *value > 0.0), self.settings.battery_max_charge_percent, self.settings.battery_max_discharge_percent, self.settings.battery_cycle_life);
                            for reading in &readings {
                                self.observe_temperature(&reading.ain, &reading.name, Some(reading.temperature_c));
                                self.observe_device_graph_values(&reading.ain, crate::device_graph::meter(reading));
                            }
                            // Refresh authoritative energy for each device.
                            // Keep previously retrieved days if a device is
                            // temporarily offline or does not support stats.
                            for source in &router_history {
                                let key = crate::fritz::normalize_ain_for_selection(&source.ain);
                                if key.is_empty() {
                                    continue;
                                }
                                for (date, wh) in &source.daily_wh {
                                    self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).native_day(&key, *date, *wh);
                                }
                            }
                            self.readings = readings;
                            self.energy_ledger.write().unwrap_or_else(|error| error.into_inner())
                                .prune_to_retention(chrono::Local::now().date_naive(), self.settings.daily_energy_retention_minutes, &self.settings.input_ains);
                            // Persist once after the derived power sample has been recorded.
                            self.temperature_history_dirty = true;
                            // Recalculate from this new ledger snapshot, not from
                            // the previous polling cycle. Discard in-flight older
                            // results without clearing the last visible totals.
                            self.menu_energy_cache.expire(self.settings.refresh_interval_seconds);
                            self.energy_cache_generation = self.energy_cache_generation.wrapping_add(1);

                            self.error = None;
                            record_diagnostic_event(
                                &mut self.diagnostic_events,
                                format!(
                                    "FRITZ!Box refresh succeeded: {} reading(s) loaded; {} configured device(s) unavailable.",
                                    self.readings.len(),
                                    missing_devices.len()
                                ),
                            );
                        }
                    }
                    Err(error) => {
                        self.device_diagnostics.clear();
                        self.fritz_diagnostic_error = None;
                        self.tasmota_diagnostic_error = None;
                        self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).clear_observation();
                        self.internet_bandwidth = None;
                        self.fritzbox_system_info = None;
                        // A failed global refresh must not leave old measurements
                        // visible as if they were live readings.
                        self.readings.clear();
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!("FRITZ!Box refresh failed: {error}"),
                        );
                        self.error = if self.settings.ains.is_empty()
                            && ((!self.settings.hue_application_key.is_empty()
                                && !self.settings.hue_bridge_ip.is_empty())
                                || (!self.settings.netatmo_client_id.is_empty()
                                    && !self.settings.netatmo_client_secret.is_empty()
                                    && !self.settings.netatmo_refresh_token.is_empty()) || self.settings.blink_enabled)
                        {
                            None
                        } else {
                            Some(error)
                        };
                    }
                }
                self.next_refresh_at = Some(
                    Instant::now()
                        + Duration::from_secs(refresh_interval_with_inactive_devices(
                            self.settings.refresh_interval_seconds,
                            !self.missing_device_ains.is_empty() || !self.pending_missing_devices.is_empty() || self.error.is_some() || self.tasmota_diagnostic_error.is_some(),
                        )),
                );
                crate::diagnostics::debug(format!(
                    "FRITZ/Tasmota state applied (readings: {}, inactive: {})",
                    self.readings.len(),
                    self.missing_device_ains.len()
                ));
            }
            Message::CopyDailySummary => {
                if self.daily_summary_copy.is_some_and(|(_, result)| result.is_none()) {
                    return Task::none();
                }
                let started = Instant::now();
                crate::diagnostics::debug("Daily summary copy requested");
                self.daily_summary_copy = Some((started, None));
                return copy_and_check_summary(started, self.daily_summary(), false);
            }
            Message::DailySummaryCopyChecked(started, text, matches, retried) => {
                if self.daily_summary_copy != Some((started, None)) {
                    return Task::none();
                }
                if !matches && !retried && self.popup.is_some() && !self.settings_open {
                    crate::diagnostics::debug("Native clipboard verification failed; trying once more");
                    return copy_and_check_summary(started, text, true);
                }
                if !matches && self.popup.is_some() && !self.settings_open {
                    crate::diagnostics::debug("Native clipboard verification failed; trying optional Wayland clipboard tools");
                    return Task::perform(
                        async move { copy_summary_with_wayland_tools(&text).await },
                        move |matches| cosmic::Action::App(Message::DailySummaryCopyFallbackFinished(started, matches)),
                    );
                }
                return self.finish_daily_summary_copy(started, matches);
            }
            Message::DailySummaryCopyFallbackFinished(started, matches) => {
                return self.finish_daily_summary_copy(started, matches);
            }
            Message::DailySummaryCopyReset(started) => {
                if self.daily_summary_copy.is_some_and(|(current, _)| current == started) {
                    self.daily_summary_copy = None;
                }
                return Task::none();
            }
            Message::CopyDiagnostic(text) => {
                return cosmic::iced::clipboard::write(text);
            }
            Message::WriteDebugFile => {
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    "Debug report export requested; collecting a fresh FRITZ!Box endpoint dump.",
                );
                let settings = self.settings.clone();
                return Task::perform(
                    async move {
                        let dump = collect_fritzbox_debug_dump(settings).await;
                        serde_json::to_string_pretty(&dump).unwrap_or_else(|error| {
                            format!("Could not serialize FRITZ!Box dump: {error}")
                        })
                    },
                    |dump| cosmic::Action::App(Message::DebugDumpGenerated(dump)),
                );
            }
            Message::DebugDumpGenerated(fritzbox_dump) => {
                let report = build_debug_report(self, &fritzbox_dump);
                let path = std::env::var_os("HOME")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
                    .join("debug.txt");
                match std::fs::write(&path, report) {
                    Ok(()) => record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!(
                            "Debug report with FRITZ!Box endpoint dump written to {}.",
                            path.display()
                        ),
                    ),
                    Err(error) => record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!(
                            "Could not write debug report to {}: {error}",
                            path.display()
                        ),
                    ),
                }
            }
            Message::NotificationsMutedChanged(muted) => {
                self.settings.notifications_muted = muted;
                self.persist_settings();
            }
            Message::TestNotification => {
                if self.settings.notifications_muted { return Task::none(); }
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    "Desktop notification test requested.",
                );
                crate::notifications::show(
                    &crate::i18n::tr(&self.settings.language, "COSMIC SmartEnergy Monitor notification test"),
                    &crate::i18n::tr(&self.settings.language, "Notifications are working correctly."),
                );
            }
            Message::CheckLatestVersion => {
                if self.latest_version_loading {
                    return Task::none();
                }
                self.latest_version_loading = true;
                self.latest_version = None;
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    "Release check started: querying the latest stable GitHub release.",
                );
                return Task::perform(fetch_latest_release_version(), |result| {
                    cosmic::Action::App(Message::LatestVersionChecked(result))
                });
            }
            Message::LatestVersionChecked(result) => {
                self.latest_version_loading = false;
                match &result {
                    Ok(version) => record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!(
                            "Release check succeeded: latest stable version is {version}; installed version is {}.",
                            env!("CARGO_PKG_VERSION")
                        ),
                    ),
                    Err(error) => record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!("Release check failed: {error}"),
                    ),
                }
                self.latest_version = Some(result);
                self.update_status = None;
            }
            Message::InstallLatestUpdate => {
                if self.update_installing {
                    return Task::none();
                }
                let Some(Ok(version)) = self.latest_version.as_ref() else {
                    return Task::none();
                };
                self.update_installing = true;
                self.update_status = None;
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    format!("Update installation started for version {version}."),
                );
                let version = version.clone();
                return Task::perform(crate::updater::install_update(version), |result| {
                    cosmic::Action::App(Message::LatestUpdateInstalled(result))
                });
            }
            Message::LatestUpdateInstalled(result) => {
                self.update_installing = false;
                match &result {
                    Ok(message) => record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!("Update installation completed: {message}"),
                    ),
                    Err(error) => record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!("Update installation failed: {error}"),
                    ),
                }
                self.update_status = Some(match result {
                    Ok(message) => message,
                    Err(error) => format!(
                        "{}: {error}",
                        crate::i18n::tr(&self.settings.language, "Update installation failed")
                    ),
                });
            }
            Message::FetchForecastFromDiagnostics => {
                let days = 7;
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    format!(
                        "Open-Meteo forecast check started: resolving {} for {days} days.",
                        self.settings.weather_location
                    ),
                );
                self.weather_forecast_days = Some(days);
                self.weather_forecast = None;
                self.weather_forecast_error = None;
                self.weather_forecast_loading = true;
                let location = self.settings.weather_location.clone();
                return Task::perform(fetch_weather_forecast(location, days), move |result| {
                    cosmic::Action::App(Message::WeatherForecastUpdated(days, result))
                });
            }
            Message::ToggleWeatherForecast => {
                self.settings.weather_forecast_expanded = !self.settings.weather_forecast_expanded;
                self.schedule_settings_save();
                if self.settings.weather_forecast_expanded
                    && self.weather_forecast.is_none()
                    && !self.weather_forecast_loading
                {
                    self.weather_forecast_loading = true;
                    self.weather_forecast_error = None;
                    let location = self.settings.weather_location.clone();
                    let days = self.weather_forecast_days.unwrap_or(7);
                    self.weather_forecast_days = Some(days);
                    return Task::perform(fetch_weather_forecast(location, days), move |result| {
                        cosmic::Action::App(Message::WeatherForecastUpdated(days, result))
                    });
                }
            }
            Message::SelectWeatherForecast(requested_days) => {
                let days = if requested_days == 14 { 14 } else { 7 };
                if self.weather_forecast_days != Some(days)
                    || (self.weather_forecast.is_none() && !self.weather_forecast_loading)
                {
                    self.weather_forecast_days = Some(days);
                    self.weather_forecast = None;
                    self.weather_forecast_error = None;
                    self.weather_forecast_loading = true;
                    let location = self.settings.weather_location.clone();
                    return Task::perform(fetch_weather_forecast(location, days), move |result| {
                        cosmic::Action::App(Message::WeatherForecastUpdated(days, result))
                    });
                }
            }
            Message::WeatherForecastUpdated(days, result) => {
                let retry_delay = if result.is_err() {
                    Duration::from_secs(60)
                } else {
                    crate::monitoring::internet_refresh_delay(self.settings.forecast_refresh_interval_minutes)
                };
                self.forecast_next_refresh_at = Some(Instant::now() + retry_delay);
                if self.weather_forecast_days.unwrap_or(7) != days {
                    return Task::none();
                }
                self.weather_forecast_loading = false;
                match result {
                    Ok(forecast) => {
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!(
                                "Open-Meteo forecast succeeded: {} day(s) received.",
                                forecast.days.len()
                            ),
                        );
                        self.weather_forecast = Some(forecast);
                        self.weather_forecast_error = None;
                    }
                    Err(error) => {
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!("Open-Meteo forecast failed: {error}"),
                        );
                        self.weather_forecast_error = Some(error);
                    }
                }
            }
            Message::AddDashboardRow => {
                self.settings.dashboard_rows.push(Vec::new());
                self.schedule_settings_save();
            }
            Message::RemoveDashboardRow(index) => {
                if index < self.settings.dashboard_rows.len() {
                    self.settings.dashboard_rows.remove(index);
                    self.schedule_settings_save();
                }
            }
            Message::MoveDashboardRow(index, move_up) => {
                let target = if move_up { index.checked_sub(1) }
                    else if index + 1 < self.settings.dashboard_rows.len() { Some(index + 1) }
                    else { None };
                if let Some(target) = target.filter(|_| index < self.settings.dashboard_rows.len()) {
                    self.settings.dashboard_rows.swap(index, target);
                    self.schedule_settings_save();
                }
            }
            Message::AddDashboardItem(row, item) => {
                if row < self.settings.dashboard_rows.len()
                    && crate::fritz::DASHBOARD_ITEM_IDS.contains(&item)
                    && !self.settings.dashboard_rows.iter().flatten().any(|existing| existing == item)
                {
                    self.settings.dashboard_rows[row].push(item.to_string());
                    self.schedule_settings_save();
                }
            }
            Message::RemoveDashboardItem(row, item) => {
                if let Some(items) = self.settings.dashboard_rows.get_mut(row) {
                    items.retain(|existing| existing != item);
                    self.schedule_settings_save();
                }
            }
            Message::MoveDashboardItem(row, item, move_up) => {
                if let Some(items) = self.settings.dashboard_rows.get_mut(row) {
                    if let Some(index) = items.iter().position(|existing| existing == item) {
                        let target = if move_up { index.checked_sub(1) }
                            else if index + 1 < items.len() { Some(index + 1) }
                            else { None };
                        if let Some(target) = target {
                            items.swap(index, target);
                            self.schedule_settings_save();
                        }
                    }
                }
            }
            Message::TogglePanelItemVisibility(item, visible) => {
                set_panel_item_visibility(&mut self.settings.hidden_panel_items, item, visible);
                if item == "internet-bandwidth" {
                    self.settings.panel_internet_bandwidth = visible;
                }
                self.persist_settings();
                if item == "internet-bandwidth" && visible
                    && self.remote_client_url.is_none()
                    && self.refresh_started_at.is_none()
                    && self.next_refresh_at.is_none_or(|at| at <= Instant::now())
                {
                    self.refresh_started_at = Some(Instant::now());
                    self.next_refresh_at = None;
                    return Task::perform(fetch_fritz_data(false), |result| {
                        cosmic::Action::App(Message::Updated(Box::new(result)))
                    });
                }
            }
            Message::MovePanelItem(item, move_up) => {
                if move_panel_order(
                    &mut self.settings.panel_order,
                    item,
                    move_up,
                    self.settings.panel_multiline,
                ) {
                    self.schedule_settings_save();
                }
            }
            Message::SelectDailyEnergyDate(date) => {
                self.selected_daily_energy_date = (self.selected_daily_energy_date != Some(date)).then_some(date);
            }
            Message::SortTable(table, column) => {
                let state = self.table_sorts.entry(table).or_insert(if table == "daily" { ("date", true) } else { ("", false) });
                *state = (column, state.0 == column && !state.1);
            }
            Message::SortDeviceList(column) => {
                if self.settings.device_sort == column && column != "saved" {
                    self.settings.device_sort_descending = !self.settings.device_sort_descending;
                } else {
                    self.settings.device_sort = column.to_string();
                    self.settings.device_sort_descending = false;
                }
                self.schedule_settings_save();
            }
            Message::GroupNameChanged(name) => self.new_group_name = name,
            Message::AddGroup => {
                let name = self.new_group_name.trim().to_owned();
                if !name.is_empty() && !self.settings.device_groups.contains(&name) {
                    self.settings.device_groups.push(name);
                    self.new_group_name.clear();
                    self.schedule_settings_save();
                }
            }
            Message::GroupRenameChanged(old, new) => {
                self.group_rename_drafts.insert(old, new);
            }
            Message::RenameGroup(old) => {
                let new = self.group_rename_drafts.get(&old).map(|name| name.trim().to_owned()).unwrap_or_default();
                if !new.is_empty() && !self.settings.device_groups.contains(&new) {
                    if let Some(name) = self.settings.device_groups.iter_mut().find(|name| **name == old) {
                        *name = new.clone();
                        self.group_rename_drafts.remove(&old);
                        for group in self.settings.device_group_assignments.values_mut() {
                            if *group == old { *group = new.clone(); }
                        }
                        if let Some(order) = self.settings.group_graph_orders.remove(&old) {
                            self.settings.group_graph_orders.insert(new.clone(), order);
                        }
                        if let Some(widths) = self.settings.group_graph_widths.remove(&old) {
                            self.settings.group_graph_widths.insert(new.clone(), widths);
                        }
                        if let Some(graphs) = self.settings.device_graphs.remove(&crate::device_graph::group_key(&old)) {
                            self.settings.device_graphs.insert(crate::device_graph::group_key(&new), graphs);
                        }
                        if self.settings.expanded_groups.remove(&old) { self.settings.expanded_groups.insert(new); }
                        self.schedule_settings_save();
                    }
                }
            }
            Message::DeleteGroup(name) => {
                self.settings.device_groups.retain(|group| group != &name);
                self.settings.device_group_assignments.retain(|_, group| group != &name);
                self.settings.expanded_groups.remove(&name);
                self.settings.group_graph_orders.remove(&name);
                self.settings.group_graph_widths.remove(&name);
                self.settings.device_graphs.remove(&crate::device_graph::group_key(&name));
                self.group_rename_drafts.remove(&name);
                self.schedule_settings_save();
            }
            Message::AssignGroup(id, name) => {
                let id = crate::fritz::canonical_device_key(&id);
                if self.settings.device_groups.contains(&name) {
                    self.settings.device_group_assignments.insert(id, name);
                } else {
                    self.settings.device_group_assignments.remove(&id);
                }
                self.schedule_settings_save();
            }
            Message::AssignDeviceParent(child, parent) => {
                let child = crate::fritz::canonical_device_key(&child);
                let parent = crate::fritz::canonical_device_key(&parent);
                if parent.is_empty() {
                    self.settings.device_parents.remove(&child);
                } else if self.settings.can_assign_parent(&child, &parent) {
                    self.settings.device_parents.insert(child, parent);
                } else {
                    return Task::none();
                }
                self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).clear_observation();
                self.invalidate_energy_cache_if_needed();
                self.schedule_settings_save();
            }
            Message::ToggleGroup(name) => {
                if !self.settings.expanded_groups.remove(&name) { self.settings.expanded_groups.insert(name); }
                self.persist_settings();
            }
            Message::SetTemperatureDeviceOutdoor(id, outdoor) => {
                self.settings.set_temperature_device_outdoor(&id, outdoor);
                self.schedule_settings_save();
            }
            Message::MoveGroup(name, up) => {
                if let Some(index) = self.settings.device_groups.iter().position(|group| group == &name) {
                    let target = if up { index.checked_sub(1) } else { (index + 1 < self.settings.device_groups.len()).then_some(index + 1) };
                    if let Some(target) = target {
                        self.settings.device_groups.swap(index, target);
                        self.schedule_settings_save();
                    }
                }
            }
            Message::MoveTemperatureDevice(id, up) => {
                let mut order: Vec<_> = self.ordered_group_devices().into_iter().map(|(id, _)| id).collect();
                if let Some(index) = order.iter().position(|saved| saved == &id) {
                    let target = if up { index.checked_sub(1) } else { (index + 1 < order.len()).then_some(index + 1) };
                    if let Some(target) = target {
                        order.swap(index, target);
                        // Preserve saved positions for temporarily unavailable devices.
                        let mut saved = self.settings.temperature_order.clone();
                        for id in &order {
                            if !saved.contains(id) { saved.push(id.clone()); }
                        }
                        let mut reordered = order.iter();
                        for id in &mut saved {
                            if order.contains(id) {
                                *id = reordered.next().expect("one entry per position").clone();
                            }
                        }
                        self.settings.temperature_order = saved;
                        self.schedule_settings_save();
                    }
                }
            }
            Message::MoveDevice(ain, move_up) => {
                // One saved ordering for FRITZ!Box, Tasmota and Hue.
                let mut order = self.ordered_device_ids();
                let normalized = crate::fritz::canonical_device_key(&ain);
                let Some(index) = order.iter().position(|device_ain| {
                    crate::fritz::canonical_device_key(device_ain) == normalized
                }) else {
                    return Task::none();
                };
                let target = if move_up {
                    index.checked_sub(1)
                } else if index + 1 < order.len() {
                    Some(index + 1)
                } else {
                    None
                };
                if let Some(target) = target {
                    order.swap(index, target);
                    self.settings.device_order = order;
                    self.settings.device_sort = "saved".into();
                    self.settings.device_sort_descending = false;
                    self.schedule_settings_save();
                }
            }
            Message::OpenDeviceGraph(id, index) => {
                self.open_device_graph(&id, index);
                return self.refresh_menu_energy();
            }
            Message::EditDeviceGraph(edit) => {
                if let Some(editor) = &mut self.device_graph_editor { editor.apply(edit); }
                self.save_device_graph();
                return self.refresh_menu_energy();
            }
            Message::DeleteDeviceGraph => {
                self.delete_device_graph();
            }
            Message::CloseDeviceGraph => {
                self.scroll_to_new_graph = self.device_graph_editor.as_ref().is_some_and(|editor| editor.new_graph);
                self.device_graph_editor = None;
            }
            Message::DeviceGraphPressed(id, index, up) => {
                self.device_graph_press = Some((id, index, up, Instant::now()));
                return Task::none();
            }
            Message::DeviceGraphReleased(id, index, up) => {
                let long = self.device_graph_press.take().is_some_and(|(pressed, i, direction, at)| {
                    pressed == id && i == index && direction == up && at.elapsed() >= Duration::from_millis(600)
                });
                if let Some(graphs) = self.settings.device_graphs.get_mut(&id) {
                    if index < graphs.len() {
                        if long {
                            graphs[index].full_width = !graphs[index].full_width;
                            self.schedule_settings_save();
                        } else if let Some(target) = if up { index.checked_sub(1) } else { (index + 1 < graphs.len()).then_some(index + 1) } {
                            graphs.swap(index, target);
                            self.schedule_settings_save();
                        }
                    }
                }
            }
            Message::ToggleDeviceDetails(ain) => {
                toggle_collapsible_state(
                    &mut self.settings.expanded_devices,
                    crate::fritz::canonical_device_key(&ain),
                );
                self.persist_settings();
            }
            Message::GraphPositionPressed(group, item, up) => {
                self.graph_position_press = Some((group, item, up, Instant::now()));
                return Task::none();
            }
            Message::GraphPositionReleased(group, item, up, can_move, full_width) => {
                let long = self.graph_position_press.take().is_some_and(|(pressed_group, pressed_item, pressed_up, at)| {
                    pressed_group == group && pressed_item == item && pressed_up == up
                        && at.elapsed() >= Duration::from_millis(600)
                });
                if long {
                    self.settings.set_graph_width(group.as_deref(), item, !full_width);
                    self.schedule_settings_save();
                } else if can_move && self.settings.move_graph_item(group.as_deref(), item, up) {
                    self.schedule_settings_save();
                }
            }
            Message::MoveGraph(group, item, up) => {
                if self.settings.move_graph_item(group.as_deref(), item, up) {
                    self.schedule_settings_save();
                }
            }
            Message::ShowDailyHeatmap(open) => {
                self.daily_heatmap = open;
                if open {
                    self.daily_graph = None;
                    return Task::batch([
                        cosmic::iced::widget::scrollable::snap_to(
                            cosmic::iced::widget::Id::new("daily-energy-graph-scroll"),
                            cosmic::iced::widget::scrollable::RelativeOffset { x: Some(0.0), y: Some(0.0) },
                        ),
                        self.refresh_menu_energy(),
                    ]);
                }
            }
            Message::TemperatureGraphRangeChanged(long_range) => {
                self.temperature_graph_72h = long_range;
                return Task::none();
            }
            Message::ShowDailyGraph(metric) => {
                let opening = metric.is_some();
                self.daily_heatmap = false;
                self.daily_graph = metric;
                if opening {
                    return Task::batch([
                        cosmic::iced::widget::scrollable::snap_to(
                            cosmic::iced::widget::Id::new("daily-energy-graph-scroll"),
                            cosmic::iced::widget::scrollable::RelativeOffset { x: Some(0.0), y: Some(0.0) },
                        ),
                        self.refresh_menu_energy(),
                    ]);
                }
            }
            Message::ToggleMenuSection(section) => {
                const CONNECTION_SECTIONS: &[&str] = &[
                    "connection-fritz",
                    "connection-tasmota",
                    "connection-kasa",
                    "connection-hue",
                    "connection-netatmo",
                    "connection-blink",
                    "connection-generic-http",
                    "connection-home-assistant",
                    "connection-mqtt",
                    "connection-prometheus",
                    "connection-client",
                ];
                if CONNECTION_SECTIONS.contains(&section.as_str())
                    && self.settings.collapsed_menu_sections.contains(&section)
                {
                    // Opening a connection section closes every other connection section.
                    for other in CONNECTION_SECTIONS {
                        if *other == section {
                            self.settings.collapsed_menu_sections.remove(*other);
                        } else {
                            self.settings.collapsed_menu_sections.insert((*other).to_string());
                        }
                    }
                } else {
                    toggle_collapsible_state(&mut self.settings.collapsed_menu_sections, section);
                }
                self.persist_settings();
            }
            Message::WeatherUpdated(result) => {
                self.weather_request_in_flight = false;
                match *result {
                    Ok(weather) => {
                        record_diagnostic_event(&mut self.diagnostic_events, "OpenWeatherMap refresh succeeded.");
                        self.weather = Some(weather);
                        self.weather_error = None;
                    }
                    Err(error) => {
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!("OpenWeatherMap refresh failed: {error}"),
                        );
                        self.weather_error = Some(error);
                    }
                }
                if self.settings.weather_enabled {
                    self.next_weather_refresh_at = Some(
                        Instant::now()
                            + crate::monitoring::weather_refresh_delay(self.settings.weather_refresh_interval_minutes, self.weather_error.is_some()),
                    );
                }
            }
            Message::PrometheusEnabledChanged(enabled) => {
                // Never enable the persisted exporter with a malformed
                // address, which might otherwise revert to loopback on restart.
                self.settings.prometheus_enabled = enabled
                    && crate::prometheus::parse_bind_address(
                        &self.settings.prometheus_bind_address,
                    )
                    .is_some();
                self.persist_settings();
            }
            Message::PrometheusBindChanged(bind_address) => {
                self.settings.prometheus_bind_address = bind_address;
                // Permit partial text while editing, but never persist an
                // invalid socket address. The worker closes its old listener
                // until the configured address becomes valid again.
                if crate::prometheus::parse_bind_address(&self.settings.prometheus_bind_address)
                    .is_some()
                {
                    self.persist_settings();
                }
            }
            Message::ClientModeEnabledChanged(enabled) => {
                self.settings.client_mode_enabled = enabled
                    && crate::remote::normalize_client_url(&self.settings.client_mode_url).is_some();
                self.persist_settings();
            }
            Message::ClientModeUrlChanged(url) => {
                let was_enabled = self.settings.client_mode_enabled;
                self.settings.client_mode_url = url;
                let normalized = crate::remote::normalize_client_url(&self.settings.client_mode_url);
                if normalized.is_none() {
                    self.settings.client_mode_enabled = false;
                }
                if self.settings.client_mode_url.trim().is_empty() || normalized.is_some() {
                    self.persist_settings();
                } else if was_enabled {
                    self.settings.client_mode_enabled = false;
                    let entered = std::mem::replace(&mut self.settings.client_mode_url, String::new());
                    self.persist_settings();
                    self.settings.client_mode_url = entered;
                }
            }
            Message::WeatherNetatmoExtraMetricsChanged(enabled) => {
                self.settings.weather_netatmo_extra_metrics = enabled;
                self.persist_settings();
            }
            Message::WeatherEnabledChanged(enabled) => {
                self.settings.weather_enabled = enabled;
                self.next_weather_refresh_at = None;
                if !enabled {
                    self.weather = None;
                    self.weather_error = None;
                    self.weather_forecast = None;
                    self.weather_forecast_error = None;
                    self.weather_forecast_loading = false;
                    self.settings.weather_forecast_expanded = false;
                }
                self.persist_settings();
            }
            Message::OpenWeatherMapApiKeyChanged(value) => {
                self.settings.openweathermap_api_key = value;
                self.weather_error = None;
                self.next_weather_refresh_at = None;
                self.persist_settings();
            }
            Message::WeatherLocationChanged(value) => {
                self.settings.weather_location = value;
                self.weather_forecast = None;
                self.weather_forecast_error = None;
                self.weather_forecast_loading = false;
                self.weather_error = None;
                self.next_weather_refresh_at = None;
                self.persist_settings();
            }
            Message::WeatherRefreshIntervalChanged(value) => {
                self.settings.weather_refresh_interval_minutes = value.clamp(5, 1440);
                self.next_weather_refresh_at = Some(
                    Instant::now() + crate::monitoring::weather_refresh_delay(
                        self.settings.weather_refresh_interval_minutes,
                        self.weather_error.is_some(),
                    ),
                );
                self.settings_save_at = Some(Instant::now() + Duration::from_millis(500));
            }
            Message::LanguageChanged(language) => {
                self.settings.language = crate::i18n::language_setting(&language).to_string();
                self.persist_settings();
            }
            Message::EnergyPricePerKwhChanged(value) => {
                self.settings.energy_price_per_kwh = value;
                self.schedule_settings_save();
            }
            Message::EnergyCurrencyChanged(value) => {
                self.settings.energy_currency = value.chars().take(8).collect();
                self.schedule_settings_save();
            }
            Message::BatteryCapacityChanged(value) => {
                self.settings.battery_capacity_kwh = value.chars().take(16).collect();
                self.schedule_settings_save();
            }
            Message::BatteryMaxChargeChanged(value) => {
                if let Ok(value) = value.parse::<u8>() {
                    self.settings.battery_max_charge_percent = value.min(100);
                    self.schedule_settings_save();
                }
            }
            Message::BatteryMaxDischargeChanged(value) => {
                if let Ok(value) = value.parse::<u8>() {
                    self.settings.battery_max_discharge_percent = value.min(100);
                    self.schedule_settings_save();
                }
            }
            Message::BatteryCycleLifeChanged(value) => {
                if let Ok(value) = value.parse::<u32>() {
                    self.settings.battery_cycle_life = value.clamp(100, 100000);
                    self.schedule_settings_save();
                }
            }
            Message::ToggleSettings => {
                self.device_graph_editor = None;
                self.daily_graph = None;
                self.daily_heatmap = false;
                self.expanded_device_settings.clear();
                self.settings_open = !self.settings_open;
                self.settings_status = None;
            }
            Message::SetupNext => {
                self.setup_step = self.setup_step.saturating_add(1).min(12);
                // Device discovery is started explicitly from Settings → Devices.
            }
            Message::SetupBack => {
                self.setup_step = self.setup_step.saturating_sub(1);
            }
            Message::SetupFinish => {
                self.settings.setup_completed = true;
                self.setup_step = 0;
                self.settings_open = true;
                self.settings.settings_section.clear();
                self.persist_settings();
            }
            Message::ToggleDeviceSettings(id) => {
                super::device_list::toggle_collapsible_state(&mut self.expanded_device_settings, id);
            }
            Message::ToggleDiagnosticReadings(provider) => {
                if !self.expanded_diagnostic_readings.remove(provider) {
                    self.expanded_diagnostic_readings.insert(provider);
                }
            }
            Message::ToggleSettingsSection(section) => {
                self.expanded_device_settings.clear();
                self.settings.settings_section = section.into();
                self.schedule_settings_save();
                if section == "connection" && self.settings.hue_enabled && !self.hue_discovering {
                    self.hue_discovering = true;
                    self.hue_discovery_note = None;
                    return Task::perform(crate::hue::discover_bridges(), |result| {
                        cosmic::Action::App(Message::HueBridgesDiscovered(result))
                    });
                }
                if section == "diagnostics" {
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        "Diagnostics opened: showing the latest recorded service states; no automatic network probes are started.",
                    );
                }
                if section == "diagnostics"
                    && self.latest_version.is_none()
                    && !self.latest_version_loading
                {
                    self.latest_version_loading = true;
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        "Initial release check started while opening Diagnostics.",
                    );
                    return Task::perform(fetch_latest_release_version(), |result| {
                        cosmic::Action::App(Message::LatestVersionChecked(result))
                    });
                }
            }
            Message::BackToSettingsCategories => {
                self.expanded_device_settings.clear();
                self.settings.settings_section.clear();
                self.schedule_settings_save();
            }
            Message::FritzEnabledChanged(enabled) => { self.settings.fritz_enabled = enabled; self.next_refresh_at = Some(Instant::now()); self.schedule_settings_save(); }
            Message::TasmotaEnabledChanged(enabled) => { self.settings.tasmota_enabled = enabled; self.next_refresh_at = Some(Instant::now()); self.schedule_settings_save(); }
            Message::HueEnabledChanged(enabled) => { self.settings.hue_enabled = enabled; self.hue_loading = false; self.hue_lights.clear(); self.hue_sensors.clear(); self.hue_error = None; self.hue_sensor_warning = None; self.hue_next_refresh_at = enabled.then(|| Instant::now()); self.schedule_settings_save(); }
            Message::NetatmoEnabledChanged(enabled) => { self.settings.netatmo_enabled = enabled; self.netatmo_generation = self.netatmo_generation.wrapping_add(1); self.netatmo_loading = false; self.netatmo_sensors.clear(); self.netatmo_error = None; self.netatmo_co2_alert_state.clear(); self.netatmo_battery_alerted.clear(); self.netatmo_next_refresh_at = enabled.then(|| Instant::now()); self.schedule_settings_save(); }
            Message::GenericHttpSourceEnabledChanged(enabled) => { self.settings.generic_http_enabled = enabled; self.next_refresh_at = Some(Instant::now()); self.schedule_settings_save(); }
            Message::UrlChanged(value) => {
                self.settings.url = value;
                self.persist_settings();
            }
            Message::UsernameChanged(value) => {
                self.settings.username = value;
                self.persist_settings();
            }
            Message::PasswordChanged(value) => {
                self.settings.password = value;
                self.persist_settings();
            }
            Message::BlinkEnabledChanged(enabled) => {
                self.settings.blink_enabled = enabled;
                self.blink_generation = self.blink_generation.wrapping_add(1);
                self.blink_loading = false;
                self.blink_cameras.clear();
                self.blink_error = None;
                self.blink_up = false;
                self.blink_next_refresh_at = None;
                self.schedule_settings_save();
                if enabled { return self.blink_refresh_task(true); }
            }
            Message::BlinkRefreshIntervalChanged(value) => {
                self.settings.blink_refresh_interval_minutes = value.clamp(5, 1440);
                if self.settings.blink_enabled {
                    let retry_delay = if self.blink_error.is_some() {
                        Duration::from_secs(60)
                    } else {
                        crate::monitoring::internet_refresh_delay(self.settings.blink_refresh_interval_minutes)
                    };
                    self.blink_next_refresh_at = Some(Instant::now() + retry_delay);
                }
                self.schedule_settings_save();
            }
            Message::RefreshBlink => { return self.blink_refresh_task(true); }
            Message::BlinkLoaded(generation, result) => {
                if generation != self.blink_generation { return Task::none(); }
                self.blink_loading = false;
                let retry_delay = if result.is_err() {
                    Duration::from_secs(60)
                } else {
                    crate::monitoring::internet_refresh_delay(self.settings.blink_refresh_interval_minutes)
                };
                self.blink_next_refresh_at = Some(Instant::now() + retry_delay);
                match result {
                    Ok(cameras) => {
                        for camera in &cameras {
                            self.observe_temperature(&camera.id, &camera.name, camera.temperature_c);
                            self.observe_device_graph_values(&camera.id, crate::device_graph::blink(camera));
                        }
                        self.blink_cameras = cameras;
                        self.blink_up = true;
                        self.blink_error = None;
                    }
                    Err(error) => {
                        for camera in &mut self.blink_cameras { camera.clear_readings(); }
                        crate::diagnostics::warn(format!("Blink refresh failed: {error}"));
                        self.blink_up = false;
                        self.blink_error = Some(error);
                    }
                }
            }
            Message::ToggleBlinkVisible(id, visible) => {
                self.settings.hidden_blink_devices.retain(|saved| saved != &id);
                if !visible { self.settings.hidden_blink_devices.push(id); }
                self.schedule_settings_save();
            }
            Message::NetatmoRefreshIntervalChanged(value) => {
                self.settings.netatmo_refresh_interval_minutes = value.clamp(5, 1440);
                let retry_delay = if self.netatmo_error.is_some() {
                    Duration::from_secs(60)
                } else {
                    crate::monitoring::internet_refresh_delay(self.settings.netatmo_refresh_interval_minutes)
                };
                self.netatmo_next_refresh_at = Some(Instant::now() + retry_delay);
                self.settings_save_at = Some(Instant::now() + Duration::from_millis(500));
            }
            Message::NetatmoClientIdChanged(value) => {
                self.settings.netatmo_client_id = value;
                self.netatmo_generation = self.netatmo_generation.wrapping_add(1);
                self.netatmo_loading = false;
                self.netatmo_sensors.clear();
                self.netatmo_error = None;
                self.netatmo_next_refresh_at = None;
                self.persist_settings();
            }
            Message::NetatmoClientSecretChanged(value) => {
                self.settings.netatmo_client_secret = value;
                self.netatmo_generation = self.netatmo_generation.wrapping_add(1);
                self.netatmo_loading = false;
                self.netatmo_sensors.clear();
                self.netatmo_error = None;
                self.netatmo_next_refresh_at = None;
                self.persist_settings();
            }
            Message::NetatmoRefreshTokenChanged(value) => {
                self.settings.netatmo_refresh_token = value;
                self.netatmo_generation = self.netatmo_generation.wrapping_add(1);
                self.netatmo_loading = false;
                self.netatmo_sensors.clear();
                self.netatmo_error = None;
                self.netatmo_next_refresh_at = None;
                self.persist_settings();
            }
            Message::RefreshNetatmo => {
                if !self.settings.netatmo_enabled || self.netatmo_loading || self.netatmo_next_refresh_at.is_some_and(|at| at > Instant::now()) {
                    return Task::none();
                }
                if self.settings.netatmo_client_id.trim().is_empty()
                    || self.settings.netatmo_client_secret.trim().is_empty()
                    || self.settings.netatmo_refresh_token.trim().is_empty()
                {
                    self.netatmo_error = Some(
                        "Enter the Netatmo client ID, client secret and refresh token first".into(),
                    );
                    return Task::none();
                }
                self.netatmo_loading = true;
                self.netatmo_next_refresh_at = None;
                let generation = self.netatmo_generation;
                return Task::perform(
                    crate::netatmo::fetch_stations(
                        self.settings.netatmo_client_id.clone(),
                        self.settings.netatmo_client_secret.clone(),
                        self.settings.netatmo_refresh_token.clone(),
                        false,
                    ),
                    move |result| cosmic::Action::App(Message::NetatmoLoaded(generation, result)),
                );
            }
            Message::NetatmoLoaded(generation, result) => {
                if generation != self.netatmo_generation || !self.settings.netatmo_enabled {
                    return Task::none();
                }
                self.netatmo_loading = false;
                // Slow down cloud polling to a five-minute interval.
                let retry_delay = if result.as_ref().map_or(true, |snapshot| snapshot.stations.is_err()) {
                    Duration::from_secs(60)
                } else {
                    crate::monitoring::internet_refresh_delay(self.settings.netatmo_refresh_interval_minutes)
                };
                self.netatmo_next_refresh_at = Some(Instant::now() + retry_delay);
                match result {
                    Ok(snapshot) => {
                        // Netatmo rotates refresh tokens. Save a newly returned
                        // token even when the separate station request fails.
                        if snapshot.refresh_token != self.settings.netatmo_refresh_token {
                            self.settings.netatmo_refresh_token = snapshot.refresh_token;
                            self.persist_settings();
                        }
                        match snapshot.stations {
                            Ok(sensors) => {
                                for sensor in &sensors {
                                    if let Some(percent) = sensor.battery_percent {
                                        if percent > crate::netatmo::LOW_BATTERY_PERCENT {
                                            self.netatmo_battery_alerted.remove(&sensor.id);
                                        } else if !self.netatmo_battery_alerted.contains(&sensor.id)
                                            && allow_notification(self.settings.notifications_muted, &mut self.notification_times, format!("netatmo-battery:{}", sensor.id), Instant::now())
                                        {
                                            let tr = |key| crate::i18n::tr(&self.settings.language, key);
                                            crate::notifications::show(
                                                &format!("{}: {}", tr("Low battery"), sensor.name),
                                                &format!("Netatmo · {}: {percent:.0}% · {}", tr("Battery"), tr("Replace batteries")),
                                            );
                                            self.netatmo_battery_alerted.insert(sensor.id.clone());
                                        }
                                    }
                                    if let Some(threshold) =
                                        self.settings.netatmo_co2_alerts.get(&sensor.id).copied()
                                    {
                                        let previous = self.netatmo_co2_alert_state.get(&sensor.id).copied();
                                        if let Some(above) = netatmo_co2_alert_state(
                                            previous,
                                            sensor.reachable.then_some(sensor.co2_ppm).flatten(),
                                            threshold,
                                        ) {
                                            if should_notify_temperature_alert(previous, above)
                                                && allow_notification(self.settings.notifications_muted, &mut self.notification_times, format!("co2:{}", sensor.id), Instant::now())
                                                && let Some(ppm) = sensor.co2_ppm
                                            {
                                                notify_netatmo_co2_alert(&sensor.name, ppm, threshold);
                                            }
                                            self.netatmo_co2_alert_state.insert(sensor.id.clone(), above);
                                        }
                                    } else {
                                        self.netatmo_co2_alert_state.remove(&sensor.id);
                                    }
                                    self.observe_device_graph_values(&format!("NETATMO:{}", sensor.id), crate::device_graph::netatmo(sensor));
                                    self.observe_temperature(
                                        &format!("NETATMO:{}", sensor.id),
                                        &sensor.name,
                                        sensor.temperature_c.filter(|_| sensor.reachable),
                                    );
                                }
                                self.netatmo_sensors = sensors;
                                self.netatmo_error = None;
                            }
                            Err(error) => {
                                for sensor in &mut self.netatmo_sensors {
                                    sensor.reachable = false;
                                    sensor.temperature_c = None;
                                    sensor.humidity_percent = None;
                                    sensor.co2_ppm = None;
                                    sensor.pressure_hpa = None;
                                    sensor.noise_db = None;
                                    sensor.rain_mm = None;
                                    sensor.wind_kmh = None;
                                    sensor.battery_percent = None;
                                }
                                self.netatmo_error = Some(error);
                            }
                        }
                    }
                    Err(error) => {
                        for sensor in &mut self.netatmo_sensors {
                            sensor.reachable = false;
                            sensor.temperature_c = None;
                            sensor.humidity_percent = None;
                            sensor.co2_ppm = None;
                            sensor.pressure_hpa = None;
                            sensor.noise_db = None;
                            sensor.rain_mm = None;
                            sensor.wind_kmh = None;
                            sensor.battery_percent = None;
                        }
                        self.netatmo_error = Some(error);
                    }
                }
                crate::diagnostics::debug(format!(
                    "Netatmo station refresh finished (modules: {}, available: {}, failed: {})",
                    self.netatmo_sensors.len(),
                    self.netatmo_sensors
                        .iter()
                        .filter(|sensor| sensor.reachable && sensor.diagnostic.is_none())
                        .count(),
                    self.netatmo_error.is_some()
                ));
            }
            Message::ToggleNetatmoOutdoorTemperature(id, enabled) => {
                if !self
                    .netatmo_sensors
                    .iter()
                    .any(|sensor| sensor.id == id && sensor.is_outdoor)
                {
                    return Task::none();
                }
                let source = format!("NETATMO:{id}");
                if enabled {
                    self.settings.set_weather_temperature_source(source.clone());
                    self.settings
                        .hidden_netatmo_devices
                        .retain(|entry| entry != &id);
                } else if self.settings.weather_temperature_ain == source {
                    self.settings.set_weather_temperature_source(String::new());
                }
                self.settings.weather_temperature_source_initialized = true;
                self.persist_settings();
            }
            Message::ToggleNetatmoCo2Alert(id, enabled) => {
                if !self.netatmo_sensors.iter().any(|sensor| {
                    sensor.id == id
                        && (sensor.co2_ppm.is_some()
                            || self.settings.netatmo_co2_alerts.contains_key(&id))
                }) {
                    return Task::none();
                }
                self.netatmo_co2_alert_state.remove(&id);
                if enabled {
                    self.settings.netatmo_co2_alerts.entry(id).or_insert(1200);
                } else {
                    self.settings.netatmo_co2_alerts.remove(&id);
                }
                self.persist_settings();
            }
            Message::NetatmoCo2ThresholdChanged(id, threshold) => {
                if let Some(saved) = self.settings.netatmo_co2_alerts.get_mut(&id) {
                    *saved = threshold.clamp(600, 5000);
                    self.netatmo_co2_alert_state.remove(&id);
                    self.schedule_settings_save();
                }
            }
            Message::ToggleNetatmoVisible(id, visible) => {
                if !self.netatmo_sensors.iter().any(|sensor| sensor.id == id) {
                    return Task::none();
                }
                self.settings
                    .hidden_netatmo_devices
                    .retain(|entry| entry != &id);
                if !visible {
                    self.settings.hidden_netatmo_devices.push(id);
                }
                self.persist_settings();
            }
            Message::HueBridgeIpChanged(value) => {
                if self.hue_pairing {
                    return Task::none();
                }
                self.hue_pair_after_discovery = false;
                if self.settings.hue_bridge_ip != value {
                    // A Hue application key is bound to one physical bridge.
                    self.settings.hue_application_key.clear();
                    self.hue_lights.clear();
                    self.hue_sensors.clear();
                    self.hue_sensor_warning = None;
                    self.hue_next_refresh_at = None;
                }
                self.settings.hue_bridge_ip = value;
                self.hue_error = None;
                self.persist_settings();
            }
            Message::DiscoverHueBridges => {
                if !self.settings.hue_enabled { return Task::none(); }
                if self.hue_discovering || self.hue_pairing {
                    return Task::none();
                }
                self.hue_discovering = true;
                self.hue_discovery_note = None;
                return Task::perform(crate::hue::discover_bridges(), |result| {
                    cosmic::Action::App(Message::HueBridgesDiscovered(result))
                });
            }
            Message::HueBridgesDiscovered(result) => {
                self.hue_discovering = false;
                match result {
                    Ok(bridges) => {
                        self.hue_discovery_note = Some(if bridges.is_empty() {
                            "No Hue Bridge advertised itself via mDNS. Check the same local network, multicast DNS and the bridge's network connection; you can still enter an IP manually.".into()
                        } else if bridges.len() == 1 {
                            format!("Hue Bridge found at {}.", bridges[0])
                        } else {
                            format!(
                                "{} Hue Bridges found. Select the correct one.",
                                bridges.len()
                            )
                        });
                        if self.settings.hue_bridge_ip.trim().is_empty() && bridges.len() == 1 {
                            self.settings.hue_bridge_ip = bridges[0].clone();
                            self.persist_settings();
                        }
                        self.hue_bridges = bridges;
                        if self.hue_pair_after_discovery {
                            self.hue_pair_after_discovery = false;
                            if self.settings.hue_bridge_ip.trim().is_empty() {
                                self.hue_error = Some(if self.hue_bridges.is_empty() {
                                    "No Hue Bridge found via mDNS. Enter its local IP in Connection settings and press Pair.".into()
                                } else {
                                    "More than one Hue Bridge found. Select the correct bridge and press Pair again.".into()
                                });
                            } else {
                                self.hue_pairing = true;
                                self.hue_error = None;
                                self.hue_discovery_note = None;
                                return Task::perform(
                                    pair_hue_with_notification(self.settings.hue_bridge_ip.clone(), self.settings.language.clone()),
                                    |result| cosmic::Action::App(Message::HueBridgePaired(result)),
                                );
                            }
                        }
                    }
                    Err(error) => {
                        self.hue_pair_after_discovery = false;
                        self.hue_bridges.clear();
                        self.hue_discovery_note = Some(format!(
                            "Hue discovery failed: {error}. Enter the bridge IP manually if needed."
                        ));
                    }
                }
            }
            Message::UseHueBridge(ip) => {
                if self.hue_pairing || !self.hue_bridges.contains(&ip) {
                    return Task::none();
                }
                if self.settings.hue_bridge_ip != ip {
                    self.settings.hue_application_key.clear();
                    self.hue_lights.clear();
                    self.hue_sensors.clear();
                    self.hue_sensor_warning = None;
                    self.hue_next_refresh_at = None;
                }
                self.settings.hue_bridge_ip = ip.clone();
                self.hue_error = None;
                self.hue_discovery_note = Some(format!(
                    "Using Hue Bridge {ip}."
                ));
                self.persist_settings();
            }
            Message::HueApplicationKeyChanged(value) => {
                self.settings.hue_application_key = value;
                self.hue_lights.clear();
                self.hue_sensors.clear();
                self.hue_sensor_warning = None;
                self.hue_error = None;
                self.hue_next_refresh_at = None;
                self.persist_settings();
            }
            Message::PairHueBridge => {
                if !self.settings.hue_enabled || self.hue_pairing {
                    return Task::none();
                }
                if self.settings.hue_bridge_ip.trim().is_empty() {
                    if self.hue_bridges.len() == 1 {
                        self.settings.hue_bridge_ip = self.hue_bridges[0].clone();
                        self.persist_settings();
                    } else {
                        // The user may click Pair before the startup discovery
                        // finishes. Complete the same action after a single
                        // bridge is found, instead of silently doing nothing.
                        self.hue_pair_after_discovery = true;
                        self.hue_error = None;
                        self.hue_discovery_note = Some(
                            "Finding a Hue Bridge, then pairing automatically.".into()
                        );
                        if !self.hue_discovering {
                            self.hue_discovering = true;
                            return Task::perform(crate::hue::discover_bridges(), |result| {
                                cosmic::Action::App(Message::HueBridgesDiscovered(result))
                            });
                        }
                        return Task::none();
                    }
                }
                self.hue_pair_after_discovery = false;
                self.hue_pairing = true;
                self.hue_error = None;
                self.hue_discovery_note = None;
                return Task::perform(
                    pair_hue_with_notification(self.settings.hue_bridge_ip.clone(), self.settings.language.clone()),
                    |result| cosmic::Action::App(Message::HueBridgePaired(result)),
                );
            }
            Message::HueBridgePaired(result) => {
                self.hue_pairing = false;
                match result {
                    Ok(key) => {
                        // Never put the secret in status messages or diagnostics.
                        self.settings.hue_application_key = key;
                        self.persist_settings();
                        self.hue_loading = true;
                        self.hue_next_refresh_at = None;
                        self.hue_error = None;
                        self.hue_discovery_note = Some(
                            "Hue Bridge paired successfully. Loading lights and sensors…".into(),
                        );
                        return Task::perform(
                            crate::hue::fetch_snapshot(
                                self.settings.hue_bridge_ip.clone(),
                                self.settings.hue_application_key.clone(),
                                false,
                            ),
                            |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                        );
                    }
                    Err(error) => self.hue_error = Some(error),
                }
            }
            Message::RefreshHueLights => {
                if !self.settings.hue_enabled || self.hue_loading || self.hue_next_refresh_at.is_some_and(|at| at > Instant::now()) {
                    return Task::none();
                }
                if self.settings.hue_bridge_ip.trim().is_empty()
                    || self.settings.hue_application_key.trim().is_empty()
                {
                    self.hue_error = Some("Configure the bridge IP and pair it first".into());
                    return Task::none();
                }
                self.hue_loading = true;
                self.hue_next_refresh_at = None;
                return Task::perform(
                    crate::hue::fetch_snapshot(
                        self.settings.hue_bridge_ip.clone(),
                        self.settings.hue_application_key.clone(),
                        false,
                    ),
                    |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                );
            }
            Message::HueSnapshotLoaded(result) => {
                if !self.settings.hue_enabled { self.hue_loading = false; return Task::none(); }
                crate::diagnostics::debug(format!(
                    "Hue device refresh returned ({})",
                    if result.is_ok() { "success" } else { "error" }
                ));
                self.hue_loading = false;
                let retry_delay = if result.as_ref().map_or(true, |snapshot| snapshot.sensor_warning.is_some()) {
                    Duration::from_secs(60)
                } else {
                    crate::monitoring::hue_refresh_delay(self.settings.hue_refresh_interval_seconds)
                };
                self.hue_next_refresh_at = Some(Instant::now() + retry_delay);
                match result {
                    Ok(snapshot) => {
                        for light in &snapshot.lights {
                            self.observe_device_graph_values(&hue_device_id("light", &light.id), crate::device_graph::hue_light(light));
                        }
                        for sensor in &snapshot.sensors {
                            self.observe_device_graph_values(&hue_device_id("sensor", &sensor.id), crate::device_graph::hue_sensor(sensor));
                            self.observe_temperature(
                                &hue_device_id("sensor", &sensor.id),
                                &sensor.name,
                                sensor.temperature_c.filter(|_| sensor.reachable),
                            );
                        }
                        self.hue_lights = snapshot.lights;
                        self.hue_sensors = snapshot.sensors;
                        self.hue_sensor_warning = snapshot.sensor_warning;
                        self.hue_error = None;
                        crate::diagnostics::debug(format!(
                            "Hue state applied (lights: {}, sensors: {})",
                            self.hue_lights.len(),
                            self.hue_sensors.len()
                        ));
                    }
                    Err(error) => {
                        // Keep known Hue identities visible as unavailable in
                        // Devices, but discard every stale sensor/switch value.
                        // FRITZ!/Tasmota power monitoring stays independent.
                        for light in &mut self.hue_lights {
                            light.reachable = false;
                            light.on = None;
                        }
                        for sensor in &mut self.hue_sensors {
                            sensor.reachable = false;
                            sensor.temperature_c = None;
                            sensor.illuminance_lux = None;
                            sensor.motion = None;
                            sensor.motion_enabled = None;
                        }
                        self.hue_sensor_warning = None;
                        self.hue_error = Some(error);
                    }
                }
            }
            Message::RoomLightPressed(name) => {
                self.hue_room_press = Some((name, Instant::now()));
                return Task::none();
            }
            Message::RoomLightReleased(target) => {
                let long = self.hue_room_press.take().is_some_and(|(pressed, at)| {
                    pressed == target && at.elapsed() >= Duration::from_millis(600)
                });
                let lights = self.target_lights(&target);
                let on = lights.iter().any(|light| light.on == Some(true));
                if long {
                    let values: Vec<_> = lights.iter().filter_map(|light| light.brightness).collect();
                    let brightness = if values.is_empty() { 100.0 } else { (values.iter().sum::<f64>() / values.len() as f64) as f32 };
                    let (hue, saturation) = lights.iter().find_map(|light| light.color_xy)
                        .map(|(x, y)| crate::hue::xy_to_hs(x, y)).unwrap_or((0.0, 0.0));
                    self.hue_color_hue = hue;
                    self.hue_color_saturation = saturation;
                    self.hue_controls = Some((target, brightness));
                    return Task::none();
                }
                return self.handle_message(match target {
                    super::LightTarget::Room(name) if on => Message::CycleGroupLightScene(name),
                    super::LightTarget::Room(name) => Message::SetGroupLightsPower(name, true),
                    super::LightTarget::Light(id) => Message::SetHueLightPower(id, true),
                });
            }
            Message::LightOff(target) => {
                self.hue_room_press = None;
                return self.handle_message(match target {
                    super::LightTarget::Room(name) => Message::SetGroupLightsPower(name, false),
                    super::LightTarget::Light(id) => Message::SetHueLightPower(id, false),
                });
            }
            Message::LightHue(value) => { self.hue_color_hue = value; }
            Message::LightSaturation(value) => { self.hue_color_saturation = value; }
            Message::CloseLightControls => { self.hue_controls = None; }
            Message::LightBrightness(value) => {
                if let Some((_, brightness)) = &mut self.hue_controls { *brightness = value; }
            }
            Message::LightControlsBusy => {}
            action @ (Message::ApplyLightBrightness | Message::ApplyLightColor) => {
                if self.hue_loading || !self.hue_pending.is_empty() { return Task::none(); }
                let Some((target, brightness)) = &self.hue_controls else { return Task::none(); };
                let (brightness, color) = match action {
                    Message::ApplyLightColor => (None, Some(crate::hue::hs_to_xy(self.hue_color_hue, self.hue_color_saturation))),
                    _ => (Some(*brightness), None),
                };
                let ids: Vec<_> = self.target_lights(target).into_iter()
                    .filter(|light| if color.is_some() { light.color_supported } else { light.brightness.is_some() })
                    .map(|light| light.id.clone()).collect();
                if ids.is_empty() { return Task::none(); }
                self.hue_pending.extend(ids.iter().cloned());
                self.hue_loading = true;
                self.hue_next_refresh_at = None;
                let address = self.settings.hue_bridge_ip.clone();
                let key = self.settings.hue_application_key.clone();
                let pending = ids.clone();
                return Task::perform(async move {
                    let mut errors = Vec::new();
                    for id in ids {
                        if let Err(error) = crate::hue::set_light_attributes(address.clone(), key.clone(), id, brightness, color).await { errors.push(error); }
                    }
                    let snapshot = crate::hue::fetch_snapshot(address, key, true).await;
                    ((!errors.is_empty()).then(|| errors.join("; ")), snapshot)
                }, move |(error, snapshot)| cosmic::Action::App(Message::HueGroupSwitchFinished(pending, error, snapshot)));
            }
            Message::CycleGroupLightScene(name) => {
                if self.hue_loading || !self.hue_pending.is_empty() {
                    return Task::none();
                }
                let Some(group) = self.live.groups.iter().find(|group| group.name == name) else {
                    return Task::none();
                };
                let ids: Vec<_> = group.hue_lights.iter()
                    .filter_map(|&index| self.hue_lights.get(index))
                    .map(|light| light.id.clone()).collect();
                if ids.is_empty() { return Task::none(); }
                self.hue_pending.extend(ids.iter().cloned());
                self.hue_loading = true;
                self.hue_next_refresh_at = None;
                let address = self.settings.hue_bridge_ip.clone();
                let key = self.settings.hue_application_key.clone();
                let pending = ids.clone();
                let last_scene = self.hue_last_room_scene.get(&name).cloned();
                return Task::perform(async move {
                    let result = crate::hue::cycle_room_scene(address.clone(), key.clone(), ids, last_scene).await;
                    let snapshot = crate::hue::fetch_snapshot(address, key, true).await;
                    (result, snapshot)
                }, move |(result, snapshot)| cosmic::Action::App(
                    Message::HueSceneCycleFinished(name, pending, result, snapshot)
                ));
            }
            Message::HueSceneCycleFinished(name, ids, result, snapshot) => {
                let error = match result {
                    Ok(id) => {
                        self.hue_last_room_scene.insert(name.clone(), id);
                        let revision = self.hue_room_scene_revision.entry(name).or_default();
                        *revision = revision.saturating_add(1).max(
                            chrono::Utc::now().timestamp_millis().max(0) as u64,
                        );
                        None
                    }
                    Err(error) => Some(error),
                };
                return self.handle_message(Message::HueGroupSwitchFinished(ids, error, snapshot));
            }
            Message::SetGroupLightsPower(name, on) => {
                if self.hue_loading || !self.hue_pending.is_empty() {
                    return Task::none();
                }
                let Some(group) = self.live.groups.iter().find(|group| group.name == name) else {
                    return Task::none();
                };
                let ids: Vec<_> = group.hue_lights.iter()
                    .filter_map(|&index| self.hue_lights.get(index))
                    .filter(|light| light.reachable && light.on.is_some() && light.on != Some(on))
                    .map(|light| light.id.clone())
                    .collect();
                if ids.is_empty() {
                    return Task::none();
                }
                self.hue_pending.extend(ids.iter().cloned());
                self.hue_loading = true;
                self.hue_next_refresh_at = None;
                let address = self.settings.hue_bridge_ip.clone();
                let key = self.settings.hue_application_key.clone();
                let pending = ids.clone();
                return Task::perform(
                    async move {
                        let mut errors = Vec::new();
                        for id in ids {
                            if let Err(error) = crate::hue::set_light_power(address.clone(), key.clone(), id, on).await {
                                errors.push(error);
                            }
                        }
                        // Refresh once, including after a partially successful command.
                        let snapshot = crate::hue::fetch_snapshot(address, key, true).await;
                        ((!errors.is_empty()).then(|| errors.join("; ")), snapshot)
                    },
                    move |(error, snapshot)| cosmic::Action::App(
                        Message::HueGroupSwitchFinished(pending, error, snapshot)
                    ),
                );
            }
            Message::HueGroupSwitchFinished(ids, error, snapshot) => {
                for id in ids {
                    self.hue_pending.remove(&id);
                }
                let task = self.handle_message(Message::HueSnapshotLoaded(snapshot));
                if let Some(error) = error {
                    crate::diagnostics::debug(format!("Hue room command failed: {error}"));
                    if self.hue_error.is_none() {
                        self.hue_error = Some(error);
                    }
                }
                return task;
            }
            Message::SetHueLightAttributes(ids, brightness, color) => {
                if self.hue_loading || !self.hue_pending.is_empty()
                    || brightness.is_some() == color.is_some()
                    || brightness.is_some_and(|value| !value.is_finite() || !(0.0..=100.0).contains(&value))
                    || color.is_some_and(|(x, y)| !x.is_finite() || !y.is_finite() || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y))
                {
                    return Task::none();
                }
                let mut ids: Vec<_> = ids.into_iter().filter(|id| {
                    self.hue_lights.iter().any(|light| light.id == *id && light.reachable
                        && if color.is_some() { light.color_supported } else { light.brightness.is_some() })
                }).collect();
                ids.sort();
                ids.dedup();
                if ids.is_empty() { return Task::none(); }
                self.hue_pending.extend(ids.iter().cloned());
                self.hue_loading = true;
                self.hue_next_refresh_at = None;
                let address = self.settings.hue_bridge_ip.clone();
                let key = self.settings.hue_application_key.clone();
                let pending = ids.clone();
                return Task::perform(async move {
                    let mut errors = Vec::new();
                    for id in ids {
                        if let Err(error) = crate::hue::set_light_attributes(address.clone(), key.clone(), id, brightness, color).await {
                            errors.push(error);
                        }
                    }
                    let snapshot = crate::hue::fetch_snapshot(address, key, true).await;
                    ((!errors.is_empty()).then(|| errors.join("; ")), snapshot)
                }, move |(error, snapshot)| cosmic::Action::App(
                    Message::HueGroupSwitchFinished(pending, error, snapshot)
                ));
            }
            Message::SetHueLightPower(id, on) => {
                if self.hue_loading || self.hue_pending.contains(&id)
                    || !self
                        .hue_lights
                        .iter()
                        .any(|light| light.id == id && light.reachable && light.on.is_some())
                {
                    return Task::none();
                }
                self.hue_pending.insert(id.clone());
                return Task::perform(
                    crate::hue::set_light_power(
                        self.settings.hue_bridge_ip.clone(),
                        self.settings.hue_application_key.clone(),
                        id.clone(),
                        on,
                    ),
                    move |result| cosmic::Action::App(Message::HueSwitchFinished(id, result)),
                );
            }
            Message::SetHueMotionEnabled(id, enabled) => {
                if self.hue_loading || self.hue_pending.contains(&id)
                    || !self.hue_sensors.iter().any(|sensor| {
                        sensor.motion_id.as_deref() == Some(id.as_str())
                            && sensor.reachable && sensor.motion_enabled.is_some()
                    })
                {
                    return Task::none();
                }
                self.hue_pending.insert(id.clone());
                return Task::perform(
                    crate::hue::set_motion_enabled(
                        self.settings.hue_bridge_ip.clone(),
                        self.settings.hue_application_key.clone(),
                        id.clone(),
                        enabled,
                    ),
                    move |result| cosmic::Action::App(Message::HueSwitchFinished(id, result)),
                );
            }
            Message::HueSwitchFinished(id, result) => {
                self.hue_pending.remove(&id);
                match result {
                    Ok(()) => {
                        self.hue_loading = true;
                        self.hue_next_refresh_at = None;
                        return Task::perform(
                            crate::hue::fetch_snapshot(
                                self.settings.hue_bridge_ip.clone(),
                                self.settings.hue_application_key.clone(),
                                true,
                            ),
                            |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                        );
                    }
                    Err(error) => self.hue_error = Some(error),
                }
            }
            Message::TasmotaUsernameChanged(value) => {
                self.settings.tasmota_username = value;
                self.persist_settings();
            }
            Message::TasmotaPasswordChanged(value) => {
                self.settings.tasmota_password = value;
                self.persist_settings();
            }
            Message::KasaEnabledChanged(value) => {
                self.settings.kasa_enabled = value;
                self.persist_settings();
            }
            Message::GenericHttpDeviceAdded => {
                let next_id = self.settings.generic_http_devices.iter()
                    .filter_map(|device| device.id.parse::<u64>().ok()).max().unwrap_or(0) + 1;
                self.settings.generic_http_devices.push(crate::fritz::GenericHttpDevice {
                    id: next_id.to_string(), enabled: true, name: format!("HTTP sensor {next_id}"),
                    url: String::new(), power_path: String::new(), temperature_path: String::new(),
                    humidity_path: String::new(), co2_path: String::new(), pressure_path: String::new(),
                    noise_path: String::new(), illuminance_path: String::new(),
                });
                self.schedule_settings_save();
            }
            Message::GenericHttpDeviceRemoved(id) => {
                if let Some(device) = self.settings.generic_http_devices.iter().find(|device| device.id == id) {
                    let key = device.device_id();
                    self.settings.ains.retain(|ain| crate::device::selection_key(ain) != crate::device::selection_key(&key));
                }
                self.settings.generic_http_devices.retain(|device| device.id != id);
                self.generic_http_test = None;
                self.schedule_settings_save();
            }
            Message::GenericHttpDeviceEnabledChanged(id, enabled) => {
                if let Some(device) = self.settings.generic_http_devices.iter_mut().find(|device| device.id == id) {
                    device.enabled = enabled;
                    let key = device.device_id();
                    if enabled && !device.url.trim().is_empty() {
                        if !self.settings.ains.iter().any(|ain| crate::device::selection_key(ain) == crate::device::selection_key(&key)) {
                            self.settings.ains.push(key);
                        }
                        self.next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                    } else {
                        self.settings.ains.retain(|ain| crate::device::selection_key(ain) != crate::device::selection_key(&key));
                    }
                }
                self.generic_http_test = None;
                self.schedule_settings_save();
            }
            Message::GenericHttpDeviceFieldChanged(id, field, value) => {
                if let Some(device) = self.settings.generic_http_devices.iter_mut().find(|device| device.id == id) {
                    match field {
                        "name" => device.name = value,
                        "url" => device.url = value,
                        "power" => device.power_path = value,
                        "temperature" => device.temperature_path = value,
                        "humidity" => device.humidity_path = value,
                        "co2" => device.co2_path = value,
                        "pressure" => device.pressure_path = value,
                        "noise" => device.noise_path = value,
                        "illuminance" => device.illuminance_path = value,
                        _ => return Task::none(),
                    }
                    let key = device.device_id();
                    if device.enabled && !device.url.trim().is_empty() {
                        if !self.settings.ains.iter().any(|ain| crate::device::selection_key(ain) == crate::device::selection_key(&key)) {
                            self.settings.ains.push(key);
                        }
                        self.next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                    } else {
                        self.settings.ains.retain(|ain| crate::device::selection_key(ain) != crate::device::selection_key(&key));
                    }
                }
                if let Some(device) = self.settings.generic_http_devices.iter().find(|device| device.id == id && device.enabled && !device.url.trim().is_empty()) {
                    let key = device.device_id();
                    let name = if device.name.trim().is_empty() { "Generic HTTP device" } else { device.name.trim() };
                    let capability = Some(!device.power_path.trim().is_empty());
                    if let Some(known) = self.settings.known_devices.iter_mut().find(|known| crate::device::selection_key(&known.ain) == crate::device::selection_key(&key)) {
                        known.name = name.to_owned();
                        known.power_meter_capability = capability;
                    } else {
                        self.settings.known_devices.push(crate::fritz::FritzDevice {
                            name: name.to_owned(), ain: key, power_meter_capability: capability,
                        });
                    }
                }
                self.generic_http_test = None;
                self.schedule_settings_save();
            }
            Message::TestGenericHttpDevice(id) => {
                let Some(device) = self.settings.generic_http_devices.iter().find(|device| device.id == id).cloned() else {
                    return Task::none();
                };
                return Task::perform(async move { crate::generic_http::fetch_device(&device).await },
                    move |result| cosmic::Action::App(Message::GenericHttpDeviceTested(id, result)));
            }
            Message::GenericHttpDeviceTested(_id, result) => {
                self.generic_http_test = Some(result);
            }
            Message::HomeAssistantEnabledChanged(value) => {
                let was_configured = crate::home_assistant::configured(&self.settings);
                self.settings.home_assistant_enabled = value;
                self.home_assistant_configuration_changed(was_configured);
            }
            Message::HomeAssistantUrlChanged(value) => {
                let was_configured = crate::home_assistant::configured(&self.settings);
                self.settings.home_assistant_url = value;
                self.home_assistant_configuration_changed(was_configured);
            }
            Message::HomeAssistantTokenChanged(value) => {
                let was_configured = crate::home_assistant::configured(&self.settings);
                self.settings.home_assistant_token = value;
                self.home_assistant_configuration_changed(was_configured);
            }
            Message::HomeAssistantEntityChanged(field, value) => {
                let was_configured = crate::home_assistant::configured(&self.settings);
                match field {
                    "power" => self.settings.home_assistant_power_entity = value,
                    "temperature" => self.settings.home_assistant_temperature_entity = value,
                    "humidity" => self.settings.home_assistant_humidity_entity = value,
                    "co2" => self.settings.home_assistant_co2_entity = value,
                    "pressure" => self.settings.home_assistant_pressure_entity = value,
                    "noise" => self.settings.home_assistant_noise_entity = value,
                    "illuminance" => self.settings.home_assistant_illuminance_entity = value,
                    _ => return Task::none(),
                }
                self.home_assistant_configuration_changed(was_configured);
            }
            Message::FetchHomeAssistantEntities => {
                self.home_assistant_entities_loading = true;
                self.home_assistant_entities_error = None;
                self.home_assistant_entities.clear();
                let settings = self.settings.clone();
                return Task::perform(
                    async move { crate::home_assistant::fetch_entities(&settings).await },
                    |result| cosmic::Action::App(Message::HomeAssistantEntitiesFetched(result)),
                );
            }
            Message::HomeAssistantEntitiesFetched(result) => {
                self.home_assistant_entities_loading = false;
                match result {
                    Ok(entities) => {
                        self.home_assistant_entities = entities;
                        self.home_assistant_entities_error = None;
                    }
                    Err(error) => {
                        self.home_assistant_entities.clear();
                        self.home_assistant_entities_error = Some(error);
                    }
                }
            }
            Message::TestHomeAssistant => {
                self.home_assistant_test = None;
                let settings = self.settings.clone();
                return Task::perform(async move { crate::home_assistant::fetch(&settings).await }, |result| {
                    cosmic::Action::App(Message::HomeAssistantTested(result))
                });
            }
            Message::HomeAssistantTested(result) => {
                self.home_assistant_test = Some(result);
            }
            Message::MqttEnabledChanged(value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                self.settings.mqtt_enabled = value;
                self.mqtt_configuration_changed(was_configured);
            }
            Message::MqttNameChanged(value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                self.settings.mqtt_name = value;
                self.mqtt_configuration_changed(was_configured);
            }
            Message::MqttBrokerUrlChanged(value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                self.settings.mqtt_broker_url = value;
                self.mqtt_configuration_changed(was_configured);
            }
            Message::MqttUsernameChanged(value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                self.settings.mqtt_username = value;
                self.mqtt_configuration_changed(was_configured);
            }
            Message::MqttPasswordChanged(value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                self.settings.mqtt_password = value;
                self.mqtt_configuration_changed(was_configured);
            }
            Message::MqttClientIdChanged(value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                self.settings.mqtt_client_id = value;
                self.mqtt_configuration_changed(was_configured);
            }
            Message::MqttTopicChanged(field, value) => {
                let was_configured = crate::mqtt::configured(&self.settings);
                match field {
                    "power" => self.settings.mqtt_power_topic = value,
                    "temperature" => self.settings.mqtt_temperature_topic = value,
                    "humidity" => self.settings.mqtt_humidity_topic = value,
                    "co2" => self.settings.mqtt_co2_topic = value,
                    "pressure" => self.settings.mqtt_pressure_topic = value,
                    "noise" => self.settings.mqtt_noise_topic = value,
                    "illuminance" => self.settings.mqtt_illuminance_topic = value,
                    _ => return Task::none(),
                }
                self.mqtt_configuration_changed(was_configured);
            }
            Message::TestMqttConnection => {
                self.mqtt_test = None;
                let settings = self.settings.clone();
                return Task::perform(async move { crate::mqtt::test_connection(&settings).await }, |result| {
                    cosmic::Action::App(Message::MqttConnectionTested(result))
                });
            }
            Message::MqttConnectionTested(result) => {
                self.mqtt_test = Some(result);
            }
            Message::TasmotaSubnetScanChanged(value) => {
                self.settings.tasmota_subnet_scan = value;
                self.persist_settings();
            }
            Message::AllowInvalidCertsChanged(value) => {
                self.settings.allow_invalid_certs = value;
                self.persist_settings();
            }
            Message::CaCertPathChanged(value) => {
                self.settings.ca_cert_path = value;
                self.persist_settings();
            }
            Message::PanelTextSizeChanged(value) => {
                self.settings.panel_text_size = value.clamp(10, 24);
                self.schedule_settings_save();
            }
            Message::PanelItemSpacingChanged(value) => {
                self.settings.panel_item_spacing = value.clamp(0, 16);
                self.schedule_settings_save();
            }
            Message::PopupTransparencyChanged(value) => {
                self.settings.popup_transparency = value.clamp(0, 100);
                self.schedule_settings_save();
            }
            Message::PopupBlurChanged(value) => {
                self.settings.popup_blur = value.clamp(0, 10);
                super::set_popup_auto_blur(&mut self.core, self.settings.popup_blur);
                self.schedule_settings_save();
                #[cfg(wayland_platform)]
                if let Some(id) = self.popup {
                    let blur = if self.popup_blur_enabled() {
                        cosmic::iced::window::enable_blur(id)
                    } else {
                        cosmic::iced::window::disable_blur(id)
                    };
                    return blur.discard();
                }
            }
            Message::PanelMultilineChanged(value) => {
                self.settings.panel_multiline = value;
                self.persist_settings();
            }
            Message::PanelRefreshButtonChanged(value) => {
                self.settings.panel_refresh_button = value;
                self.persist_settings();
            }
            Message::PanelAverageSensorReadingsChanged(metric, value) => {
                match metric {
                    "humidity" => self.settings.panel_average_humidity = value,
                    "temperature" => self.settings.panel_average_temperature = value,
                    _ => return Task::none(),
                }
                self.persist_settings();
            }
            Message::PanelExcludeOutdoorSensorsChanged(metric, value) => {
                match metric {
                    "humidity" => self.settings.panel_exclude_outdoor_humidity = value,
                    "temperature" => self.settings.panel_exclude_outdoor_temperature = value,
                    _ => return Task::none(),
                }
                self.persist_settings();
            }
            Message::PanelSensorDeviceChanged(metric, device) => {
                match metric {
                    "humidity" => self.settings.panel_humidity_device = device,
                    "temperature" => self.settings.panel_temperature_device = device,
                    _ => return Task::none(),
                }
                self.persist_settings();
            }
            Message::SolarUncompensatedExportChanged(value) => {
                self.settings.solar_uncompensated_export = value;
                self.persist_settings();
            }
            Message::PanelNetPowerChanged(value) => {
                self.settings.panel_net_power = value;
                self.persist_settings();
            }
            Message::DailyEnergyRetentionPreview(value) => {
                self.daily_energy_retention_preview = crate::energy_ledger::clamp_retention_minutes(value);
            }
            Message::CommitDailyEnergyRetention => {
                let minutes = crate::energy_ledger::clamp_retention_minutes(self.daily_energy_retention_preview);
                if self.settings.daily_energy_retention_minutes != minutes {
                    self.settings.daily_energy_retention_minutes = minutes;
                    self.energy_ledger.write().unwrap_or_else(|error| error.into_inner())
                        .prune_to_retention(chrono::Local::now().date_naive(), minutes, &self.settings.input_ains);
                    if !self.uses_local_master() {
                        self.energy_ledger.read().unwrap_or_else(|error| error.into_inner()).queue_save();
                    }
                    self.persist_settings();
                }
            }
            Message::TemperatureUnitChanged(value) => {
                self.settings.temperature_unit = if value.eq_ignore_ascii_case("F") {
                    "F".into()
                } else {
                    "C".into()
                };
                self.persist_settings();
            }
            Message::HueRefreshIntervalChanged(value) => {
                self.settings.hue_refresh_interval_seconds = value.clamp(10, 1800);
                if self.hue_next_refresh_at.is_some() {
                    self.hue_next_refresh_at = Some(Instant::now() + crate::monitoring::hue_refresh_delay(self.settings.hue_refresh_interval_seconds));
                }
                self.schedule_settings_save();
            }
            Message::ForecastRefreshIntervalChanged(value) => {
                self.settings.forecast_refresh_interval_minutes = value.clamp(5, 1440);
                self.forecast_next_refresh_at = Some(Instant::now() + crate::monitoring::internet_refresh_delay(self.settings.forecast_refresh_interval_minutes));
                self.schedule_settings_save();
            }
            Message::RouterInfoRefreshIntervalChanged(value) => {
                self.settings.router_info_refresh_interval_minutes = value.clamp(5, 1440);
                self.schedule_settings_save();
            }
            Message::RefreshIntervalChanged(value) => {
                self.settings.refresh_interval_seconds = value.clamp(10, 1800);
                if self.next_refresh_at.is_some() {
                    self.next_refresh_at = Some(
                        Instant::now()
                            + crate::monitoring::device_refresh_delay(self.settings.refresh_interval_seconds, !self.missing_device_ains.is_empty() || self.error.is_some()),
                    );
                }
                self.settings_save_at = Some(Instant::now() + Duration::from_millis(500));
            }
            Message::DiscoverTasmota => {
                if !self.settings.tasmota_enabled { return Task::none(); }
                if self.tasmota_discovering || self.devices_loading || self.refresh_started_at.is_some()
                    || !self.pending_power_targets.is_empty()
                {
                    return Task::none();
                }
                self.tasmota_discovering = true;
                self.tasmota_discovery_status = Some(crate::i18n::tr(&self.settings.language, "Searching Tasmota devices…").to_owned());
                self.refresh_started_at = Some(Instant::now());
                self.next_refresh_at = None;
                // Enable subnet discovery persistently for subsequent recovery scans.
                self.settings.tasmota_subnet_scan = true;
                self.persist_settings();
                let _ = crate::tasmota::take_discovery_diagnostics();
                record_diagnostic_event(&mut self.diagnostic_events, "Manual Tasmota discovery: mDNS and configured router subnet.");
                return Task::perform(crate::tasmota::discover_devices(
                    self.settings.tasmota_username.clone(),
                    self.settings.tasmota_password.clone(),
                    self.settings.url.clone(),
                    true,
                ), |result| cosmic::Action::App(Message::TasmotaDiscovered(result)));
            }
            Message::TasmotaDiscovered(result) => {
                self.tasmota_discovering = false;
                for diagnostic in crate::tasmota::take_discovery_diagnostics() {
                    record_diagnostic_event(&mut self.diagnostic_events, format!("Tasmota discovery: {diagnostic}"));
                }
                match result {
                    Ok(devices) => {
                        let selected: HashSet<_> = self.settings.ains.iter()
                            .filter(|id| crate::device::is_tasmota(id))
                            .map(|id| DeviceId::parse(id)).collect();
                        let matched = devices.iter().filter(|device| selected.contains(&DeviceId::parse(&device.id))).count();
                        let tr = |key| crate::i18n::tr(&self.settings.language, key);
                        let summary = format!("{}: {} · {}: {matched}/{}", tr("Discovered Tasmota devices"), devices.len(),
                            tr("Configured devices found"), selected.len());
                        self.tasmota_discovery_status = Some(summary.clone());
                        record_diagnostic_event(&mut self.diagnostic_events, summary);
                        let mut inventory_changed = false;
                        for device in devices {
                            if !self.settings.known_devices.iter().any(|known| DeviceId::parse(&known.ain) == DeviceId::parse(&device.id)) {
                                self.settings.known_devices.push(FritzDevice {
                                    name: device.name,
                                    ain: device.id,
                                    power_meter_capability: Some(true),
                                });
                                inventory_changed = true;
                            }
                        }
                        if inventory_changed || self.settings_save_at.is_some() {
                            self.persist_settings();
                        }
                    }
                    Err(error) => {
                        self.tasmota_discovery_status = Some(error.clone());
                        record_diagnostic_event(&mut self.diagnostic_events, format!("Manual Tasmota discovery failed: {error}"));
                    }
                }
                if self.settings.ains.is_empty() {
                    self.refresh_started_at = None;
                    self.next_refresh_at = None;
                    return Task::none();
                }
                return Task::perform(crate::fritz::fetch_after_tasmota_discovery(), |result| {
                    cosmic::Action::App(Message::Updated(Box::new(result)))
                });
            }
            Message::DeviceScanTypeChanged(value) => {
                self.device_scan_type = value.min(6);
            }
            Message::DiscoverDevices => {
                if !self.settings.fritz_enabled && !self.settings.tasmota_enabled && !self.settings.kasa_enabled && !self.settings.hue_enabled && !self.settings.netatmo_enabled && !self.settings.blink_enabled && !self.settings.generic_http_enabled && !self.settings.home_assistant_enabled && !self.settings.mqtt_enabled { return Task::none(); }
                if self.devices_loading || self.tasmota_discovering {
                    return Task::none();
                }
                match self.device_scan_type {
                    2 => return self.handle_message(Message::DiscoverTasmota),
                    4 => {
                        if self.hue_loading { return Task::none(); }
                        if !crate::monitoring::hue_configured(&self.settings) {
                            self.hue_error = Some("Configure the Hue Bridge IP and application key first".into());
                            return Task::none();
                        }
                        self.hue_loading = true;
                        self.hue_next_refresh_at = None;
                        return Task::perform(
                            crate::hue::fetch_snapshot(
                                self.settings.hue_bridge_ip.clone(),
                                self.settings.hue_application_key.clone(),
                                false,
                            ),
                            |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                        );
                    }
                    5 => {
                        if self.netatmo_loading { return Task::none(); }
                        if !crate::monitoring::netatmo_configured(&self.settings) {
                            self.netatmo_error = Some("Enter the Netatmo client ID, client secret and refresh token first".into());
                            return Task::none();
                        }
                        self.netatmo_loading = true;
                        self.netatmo_next_refresh_at = None;
                        let generation = self.netatmo_generation;
                        return Task::perform(
                            crate::netatmo::fetch_stations(
                                self.settings.netatmo_client_id.clone(),
                                self.settings.netatmo_client_secret.clone(),
                                self.settings.netatmo_refresh_token.clone(),
                                false,
                            ),
                            move |result| cosmic::Action::App(Message::NetatmoLoaded(generation, result)),
                        );
                    }
                    6 => return self.handle_message(Message::RefreshBlink),
                    _ => {}
                }
                crate::diagnostics::info("manual device discovery started");
                self.devices_loading = true;
                let settings = self.settings.clone();
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    format!("Device discovery started against {}.", self.settings.url),
                );
                self.settings_status = Some("Connecting and loading devices…".into());
                let scan_type = self.device_scan_type;
                let scan = async move {
                    match scan_type {
                        1 => crate::fritz::discover_fritz_devices(settings.clone()).await,
                        3 => crate::kasa::discover(&settings).await,
                        _ => discover_devices(settings).await,
                    }
                };
                let mut tasks = vec![Task::perform(scan, |result| {
                    cosmic::Action::App(Message::DevicesLoaded(result))
                })];
                if self.device_scan_type == 0 {
                    if self.settings.blink_enabled && !self.blink_loading { tasks.push(self.blink_refresh_task(true)); }
                    if !self.netatmo_loading
                        && crate::monitoring::netatmo_configured(&self.settings)
                    {
                        self.netatmo_loading = true;
                        self.netatmo_next_refresh_at = None;
                        let generation = self.netatmo_generation;
                        tasks.push(Task::perform(
                            crate::netatmo::fetch_stations(
                                self.settings.netatmo_client_id.clone(),
                                self.settings.netatmo_client_secret.clone(),
                                self.settings.netatmo_refresh_token.clone(),
                                false,
                            ),
                            move |result| {
                                cosmic::Action::App(Message::NetatmoLoaded(generation, result))
                            },
                        ));
                    }
                    if !self.hue_loading
                        && crate::monitoring::hue_configured(&self.settings)
                    {
                        self.hue_loading = true;
                        tasks.push(Task::perform(
                            crate::hue::fetch_snapshot(
                                self.settings.hue_bridge_ip.clone(),
                                self.settings.hue_application_key.clone(),
                                false,
                            ),
                            |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
                        ));
                    }
                }
                return Task::batch(tasks);
            }
            Message::DeviceSearchChanged(value) => {
                self.device_search = value;
            }
            Message::DevicesLoaded(result) => {
                crate::diagnostics::debug(format!(
                    "device discovery returned ({})",
                    if result.is_ok() { "success" } else { "error" }
                ));
                if self.device_scan_type == 0 {
                    let tasmota_diagnostics = crate::tasmota::take_discovery_diagnostics();
                    if tasmota_diagnostics.is_empty() {
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            "Tasmota discovery returned no diagnostic details; check whether the discovery routine was reached.",
                        );
                    } else {
                        for diagnostic in tasmota_diagnostics {
                            record_diagnostic_event(
                                &mut self.diagnostic_events,
                                format!("Tasmota discovery: {diagnostic}"),
                            );
                        }
                    }
                }
                self.devices_loading = false;
                self.devices_loaded = result.is_ok();
                match result {
                    Ok(devices) => {
                        let tasmota_count = devices
                            .iter()
                            .filter(|device| {
                                crate::device::is_tasmota(&device.ain)
                            })
                            .count();
                        let kasa_count = devices.iter().filter(|device| crate::device::is_kasa(&device.ain)).count();
                        let fritz_count = devices.len().saturating_sub(tasmota_count + kasa_count);
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!(
                                "Combined inventory: {fritz_count} FRITZ!Box device(s), {tasmota_count} Tasmota device(s), {kasa_count} Kasa device(s), {} total.",
                                devices.len()
                            ),
                        );
                        // The inventory is durable user data, not a cache of the latest
                        // discovery response. Merge discoveries into it and never prune entries
                        // just because a device is temporarily offline or undiscoverable.
                        let mut inventory_changed = false;
                        let mut newly_discovered = Vec::new();
                        for discovered in devices {
                            let key = crate::fritz::normalize_ain_for_selection(&discovered.ain);
                            if let Some(existing) = self.settings.known_devices.iter_mut().find(|device| {
                                crate::fritz::normalize_ain_for_selection(&device.ain) == key
                            }) {
                                if existing.name != discovered.name
                                    || existing.ain != discovered.ain
                                    || existing.power_meter_capability != discovered.power_meter_capability
                                {
                                    existing.name = discovered.name;
                                    existing.ain = discovered.ain;
                                    existing.power_meter_capability = discovered.power_meter_capability;
                                    inventory_changed = true;
                                }
                            } else {
                                let device_type = crate::device::power_provider_name(&key);
                                newly_discovered
                                    .push(format!("{device_type}: {}", discovered.name));
                                self.settings.known_devices.push(discovered);
                                inventory_changed = true;
                            }
                        }
                        if !newly_discovered.is_empty() {
                            record_diagnostic_event(
                                &mut self.diagnostic_events,
                                format!("New devices discovered: {}.", newly_discovered.join(", ")),
                            );
                            if allow_notification(self.settings.notifications_muted, &mut self.notification_times, "device-discovered".into(), Instant::now()) { notify_new_devices(&newly_discovered); }
                        }
                        let mut settings_changed = false;
                        if !self.settings.input_defaults_initialized {
                            // Suggest input roles only once on initial discovery.
                            // Saved choices, including later user removals, win.
                            self.settings
                                .input_ains
                                .extend(solar_input_ains(&self.settings.known_devices));
                            self.settings.input_defaults_initialized = true;
                            settings_changed = true;
                        }
                        if !self.settings.weather_temperature_source_initialized
                            && let Some(ain) =
                                crate::fritz::default_external_temperature_ain(&self.settings.known_devices)
                        {
                            self.settings.set_weather_temperature_source(ain);
                            self.settings.weather_temperature_source_initialized = true;
                            settings_changed = true;
                        }
                        if self.settings.ains.is_empty() && !self.settings.device_selection_initialized {
                            self.settings.ains = self.settings.known_devices.iter().map(|device| device.ain.clone()).collect();
                        }
                        // Keep selected IDs even while their devices are offline or a
                        // discovery pass cannot currently see them. Only explicit removal
                        // in the device settings may remove a configured device.
                        if !self.settings.weather_temperature_ain.is_empty()
                            && self.settings.known_devices.iter().any(|device| {
                                crate::fritz::normalize_ain_for_selection(&device.ain)
                                    == crate::fritz::normalize_ain_for_selection(
                                        &self.settings.weather_temperature_ain,
                                    )
                            })
                            && !self.settings.ains.iter().any(|selected| {
                                crate::fritz::normalize_ain_for_selection(selected)
                                    == crate::fritz::normalize_ain_for_selection(
                                        &self.settings.weather_temperature_ain,
                                    )
                            })
                        {
                            self.settings.ains
                                .push(self.settings.weather_temperature_ain.clone());
                            settings_changed = true;
                        }
                        if settings_changed
                            || inventory_changed
                            || !self.settings.device_selection_initialized
                        {
                            self.settings.device_selection_initialized = true;
                            self.persist_settings();
                        }
                        self.settings_status = Some(format!(
                            "Found {} compatible power-meter device(s)",
                            self.settings.known_devices.len()
                        ));
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!(
                                "Device discovery succeeded: {} compatible power-meter device(s) found.",
                                self.settings.known_devices.len()
                            ),
                        );
                    }
                    Err(error) => {
                        record_diagnostic_event(
                            &mut self.diagnostic_events,
                            format!("Device discovery failed: {error}"),
                        );
                        self.settings_status = Some(format!("Connection failed: {error}"))
                    }
                }
            }
            Message::RemoveDevice(ain) => {
                self.forget_saved_device(&ain);
                self.schedule_settings_save();
                self.persist_settings();
                record_diagnostic_event(
                    &mut self.diagnostic_events,
                    format!("Device removed from saved inventory by user: {ain}."),
                );
            }
            Message::RemoveInactiveDevices => {
                if self.devices_loading {
                    return Task::none();
                }
                let ids = inactive_saved_device_ids(
                    &self.settings.known_devices,
                    &self.settings.ains,
                    &self.missing_device_ains,
                    &self.readings,
                );
                if !ids.is_empty() {
                    for ain in &ids {
                        self.forget_saved_device(ain);
                    }
                    // Save once so selected devices, inventory and ordering are
                    // persisted together; retain daily energy records.
                    self.persist_settings();
                    record_diagnostic_event(
                        &mut self.diagnostic_events,
                        format!("Removed {} confirmed inactive saved device(s).", ids.len()),
                    );
                }
            }
            Message::ToggleHueDeviceVisible(id, visible) => {
                let known = self
                    .hue_lights
                    .iter()
                    .any(|light| hue_device_id("light", &light.id) == id)
                    || self
                        .hue_sensors
                        .iter()
                        .any(|sensor| hue_device_id("sensor", &sensor.id) == id);
                if !known {
                    return Task::none();
                }
                self.settings.hidden_hue_devices.retain(|hidden| {
                    crate::fritz::canonical_device_key(hidden)
                        != crate::fritz::canonical_device_key(&id)
                });
                if !visible {
                    self.settings.hidden_hue_devices.push(id);
                }
                self.persist_settings();
            }
            Message::ToggleDevice(ain, selected) => {
                let normalized = crate::fritz::normalize_ain_for_selection(&ain);
                let canonical = crate::fritz::canonical_device_key(&ain);
                let mqtt_device = crate::device::is_mqtt(&ain);
                let device_identity = DeviceId::parse(&ain);
                self.settings.ains.retain(|existing| {
                    crate::fritz::normalize_ain_for_selection(existing) != normalized
                });
                if selected {
                    self.settings.ains.push(ain);
                } else if crate::fritz::normalize_ain_for_selection(
                    &self.settings.weather_temperature_ain,
                ) == normalized
                {
                    self.settings.weather_temperature_ain.clear();
                    self.settings.weather_temperature_source_initialized = true;
                }
                if !selected {
                    self.missing_device_ains.remove(&canonical);
                }
                if mqtt_device {
                    if self.remote_client_url.is_none() { crate::mqtt::configure(&self.settings); }
                    if selected {
                        self.next_refresh_at = Some(Instant::now() + Duration::from_secs(1));
                    } else {
                        self.readings.retain(|reading| !crate::device::is_mqtt(&reading.ain));
                        self.pending_missing_devices.remove(&canonical);
                        self.pending_integration_notifications.remove(&canonical);
                        self.temperature_alert_state.remove(&device_identity);
                        self.next_refresh_at = if self.settings.ains.is_empty() { None } else { Some(Instant::now() + Duration::from_secs(1)) };
                    }
                }
                self.settings.device_selection_initialized = true;
                self.persist_settings();
            }
            Message::ToggleExternalTemperature(ain, enabled) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                if enabled {
                    self.settings.set_weather_temperature_source(ain.clone());
                    if !self
                        .settings.ains
                        .iter()
                        .any(|selected| crate::fritz::normalize_ain_for_selection(selected) == key)
                    {
                        self.settings.ains.push(ain);
                    }
                } else if crate::fritz::normalize_ain_for_selection(
                    &self.settings.weather_temperature_ain,
                ) == key
                {
                    self.settings.set_weather_temperature_source(String::new());
                }
                self.settings.weather_temperature_source_initialized = true;
                self.persist_settings();
            }
            Message::ToggleDeviceInput(ain, enabled) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                if enabled {
                    self.settings.input_ains.insert(DeviceId::parse(&key));
                } else {
                    self.settings.input_ains.remove(&DeviceId::parse(&key));
                }
                self.settings.input_defaults_initialized = true;
                self.persist_settings();
                self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).clear_observation();
            }
            Message::ToggleTemperatureAlert(ain, enabled) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                if enabled {
                    self.settings.temperature_alerts.entry(DeviceId::parse(&key)).or_default();
                } else {
                    self.settings.temperature_alerts.remove(&DeviceId::parse(&key));
                    self.temperature_alert_state.remove(&DeviceId::parse(&key));
                }
                self.persist_settings();
            }
            Message::TemperatureAlertHighChanged(ain, high_c) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                let thresholds = self.settings.temperature_alerts.entry(DeviceId::parse(&key)).or_default();
                thresholds.high_c = high_c.clamp(0, 40).max(thresholds.low_c + 1);
                self.schedule_settings_save();
            }
            Message::TemperatureAlertLowChanged(ain, low_c) => {
                let key = crate::fritz::normalize_ain_for_selection(&ain);
                let thresholds = self.settings.temperature_alerts.entry(DeviceId::parse(&key)).or_default();
                thresholds.low_c = low_c.clamp(-10, 30).min(thresholds.high_c - 1);
                self.schedule_settings_save();
            }
            Message::OpenPopup => {
                // A compositor-dismissed XDG popup may already be gone even if
                // its close notification was not delivered to the applet.
                // Treat a panel press as an unconditional open request and
                // replace the tracked ID so a stale ID cannot block reopening.
                crate::diagnostics::popup("popup open requested");
                self.device_graph_editor = None;
                self.device_graph_press = None;
                self.graph_position_press = None;
                self.hue_room_press = None;
                self.hue_controls = None;
                self.daily_graph = None;
                self.daily_heatmap = false;
                let id = Id::unique();
                self.popup = Some(id);
                let Some(main_window_id) = self.core.main_window_id() else {
                    crate::diagnostics::popup("popup open aborted: applet main window is unavailable");
                    self.popup = None;
                    return Task::none();
                };
                // Applet windows use libcosmic's reserved parent ID. Querying
                // that window's monitor works only for one output in a
                // multi-monitor panel setup and can leave other applets
                // waiting forever without ever creating their popup.
                // Let the Wayland popup positioner constrain the surface to
                // the source output instead of querying the parent window.
                let mut settings =
                    self.core
                        .applet
                        .get_popup_settings(main_window_id, id, None, None, None);
                let source_panel_height = if self.core.applet.is_horizontal() {
                    (settings.positioner.anchor_rect.height.max(0)
                        + settings.positioner.offset.1.abs()) as f32
                } else {
                    0.0
                };
                let max_height = popup_available_height(None, source_panel_height);
                self.popup_max_height = Some(max_height);
                let width = 720;
                crate::diagnostics::popup(format!(
                    "creating popup on output {:?}: monitor_height=unknown, horizontal_panel={}, anchor=({}, {}, {}x{}), offset=({}, {}), size={}x{:.0}",
                    self.core.applet.output_name,
                    self.core.applet.is_horizontal(),
                    settings.positioner.anchor_rect.x, settings.positioner.anchor_rect.y,
                    settings.positioner.anchor_rect.width, settings.positioner.anchor_rect.height,
                    settings.positioner.offset.0, settings.positioner.offset.1, width, max_height
                ));
                settings.positioner.size =
                    Some((width, max_height.ceil().clamp(1.0, u32::MAX as f32) as u32));
                settings.positioner.size_limits = Limits::NONE
                    .max_width(width as f32)
                    .min_width(width as f32)
                    .max_height(max_height);
                // libcosmic defaults to slide/flip only (bits 0..3). ResizeY
                // (bit 5) is necessary when a dock or another panel reduces
                // the compositor's usable popup rectangle. This lets Wayland
                // fit the menu to the actual available space rather than
                // guessing the dock's height from its configuration.
                settings.positioner.constraint_adjustment |= (1 << 4) | (1 << 5);
                // XDG popup grabs let the compositor dismiss the menu on
                // an actual pointer click outside its surface. Panel hover
                // is deliberately not an opening/closing event.
                settings.grab = true;
                crate::diagnostics::popup("dispatching native popup creation");
                let popup = get_popup(settings);
                #[cfg(wayland_platform)]
                let popup = if self.popup_blur_enabled() {
                    // This is the same native blur command used by libcosmic.
                    // The popup is created first so the compositor can apply
                    // the effect to its already-created surface.
                    popup.chain(cosmic::iced::window::enable_blur(id).discard())
                } else {
                    popup
                };
                return Task::batch([popup, self.refresh_menu_energy()]);
            }
            Message::PopupClosed(id) => {
                crate::diagnostics::popup(format!("popup close notification (active={})", self.popup == Some(id)));
                self.graph_position_press = None;
                self.hue_room_press = None;
                if self.popup == Some(id) {
                    self.device_graph_editor = None;
                    self.device_graph_press = None;
                    self.daily_graph = None;
                    self.daily_heatmap = false;
                    self.expanded_device_settings.clear();
                    self.popup = None;
                }
            }
        }
        self.refresh_menu_energy()
    }
}


fn clear_confirmed_hue_power_changes(
    pending: &mut std::collections::HashMap<String, bool>,
    lights: &[crate::hue::HueLight],
) {
    pending.retain(|id, expected| {
        !lights.iter().any(|light| {
            light.id == *id && light.on == Some(*expected)
        })
    });
}


fn clear_confirmed_hue_motion_changes(
    pending: &mut std::collections::HashMap<String, bool>,
    sensors: &[crate::hue::HueSensor],
) {
    pending.retain(|motion_id, expected| {
        !sensors.iter().any(|sensor| {
            sensor.motion_id.as_deref() == Some(motion_id.as_str())
                && sensor.motion_enabled == Some(*expected)
        })
    });
}


fn clear_confirmed_hue_scene_changes(
    pending: &mut std::collections::HashMap<String, u64>,
    revisions: &std::collections::HashMap<String, u64>,
) {
    pending.retain(|name, baseline| revisions.get(name).is_none_or(|revision| revision == baseline));
}

fn clear_confirmed_hue_attribute_changes(
    pending: &mut std::collections::HashMap<String, (Option<f64>, Option<(f64, f64)>)>,
    lights: &[crate::hue::HueLight],
) {
    pending.retain(|id, (brightness, color)| {
        !lights.iter().any(|light| {
            if light.id != *id {
                return false;
            }
            match (*brightness, *color) {
                (Some(expected), _) => light.brightness
                    .is_some_and(|actual| (actual - expected).abs() <= 0.5),
                (None, Some((x, y))) => light.color_xy
                    .is_some_and(|(actual_x, actual_y)| {
                        (actual_x - x).abs() <= 0.002 && (actual_y - y).abs() <= 0.002
                    }),
                (None, None) => false,
            }
        })
    });
}
