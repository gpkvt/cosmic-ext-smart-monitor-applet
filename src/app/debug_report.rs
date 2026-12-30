use super::{AppModel, cpu_temperature_c};
use super::environment::format_temperature;
use std::collections::VecDeque;

pub(super) fn record_diagnostic_event(events: &mut VecDeque<String>, message: impl Into<String>) {
    let timestamp = chrono::Local::now().format("%H:%M:%S");
    events.push_back(format!("{timestamp} · {}", message.into()));
    while events.len() > 60 {
        events.pop_front();
    }
}

pub(super) fn build_debug_report(app: &AppModel, fritzbox_dump: &str) -> String {
    let settings = &app.settings;
    let connection_url = reqwest::Url::parse(&settings.url)
        .map(|mut url| {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.set_query(None);
            url.set_fragment(None);
            url.to_string()
        })
        .unwrap_or_else(|_| "<invalid or unset>".into());
    let os_release = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|contents| {
            contents
                .lines()
                .find(|line| line.starts_with("PRETTY_NAME="))
                .map(|line| {
                    line.trim_start_matches("PRETTY_NAME=")
                        .trim_matches('"')
                        .to_string()
                })
        })
        .unwrap_or_else(|| "Unknown".into());
    let readings = if app.readings.is_empty() {
        "None".to_string()
    } else {
        app.readings
            .iter()
            .map(|reading| {
                let suffix: String = reading
                    .ain
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                let masked_ain = if reading.ain.chars().count() > 4 {
                    format!("…{suffix}")
                } else {
                    "redacted".into()
                };
                format!(
                    "- {} (AIN {masked_ain}): {} W, {}, power state {:?}",
                    reading.name,
                    reading.power_w,
                    format_temperature(reading.temperature_c, &settings.temperature_unit),
                    reading.power_state
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut providers = String::new();
    use std::fmt::Write as _;
    let _ = writeln!(providers, "[FRITZ!Box / Tasmota / Kasa devices]");
    let _ = writeln!(providers, "FRITZ!Box error: {:?}\nTasmota error: {:?}", app.fritz_diagnostic_error, app.tasmota_diagnostic_error);
    for device in &settings.known_devices {
        let provider = crate::device::power_provider_name(&device.ain);
        let reading = app.readings.iter().find(|reading| reading.ain == device.ain);
        let _ = writeln!(providers, "- {provider}: {}: selected={}, missing={}, reading={}, power meter={}",
            device.name, settings.ains.contains(&device.ain), app.missing_device_ains.contains(&device.ain),
            reading.is_some(), reading.is_some_and(|r| r.has_power_meter));
        if let Some(reason) = app.device_diagnostics.get(&crate::fritz::normalize_ain_for_selection(&device.ain)) {
            let _ = writeln!(providers, "  Problem: {reason}");
        }
    }
    let _ = writeln!(providers, "\n[Hue]\nBridge configured: {}\nKey configured: {}\nLoading: {}\nLast error: {}\nSensor warning: {}",
        !settings.hue_bridge_ip.is_empty(), !settings.hue_application_key.is_empty(),
        app.hue_loading, app.hue_error.as_deref().unwrap_or("None"),
        app.hue_sensor_warning.as_deref().unwrap_or("None"));
    for light in &app.hue_lights {
        let _ = writeln!(providers, "- {}: reachable={}, switch state={:?}", light.name, light.reachable, light.on);
    }
    for sensor in &app.hue_sensors {
        let _ = writeln!(providers, "- {}: reachable={}, temperature={:?}, illuminance={:?}, motion={:?}",
            sensor.name, sensor.reachable, sensor.temperature_c, sensor.illuminance_lux, sensor.motion);
        for reason in &sensor.diagnostics {
            let _ = writeln!(providers, "  Problem: {reason}");
        }
    }
    let _ = writeln!(providers, "\n[Netatmo]\nClient ID configured: {}\nClient secret configured: {}\nRefresh token configured: {}\nLoading: {}\nLast error: {}\nModules: {}",
        !settings.netatmo_client_id.is_empty(), !settings.netatmo_client_secret.is_empty(),
        !settings.netatmo_refresh_token.is_empty(), app.netatmo_loading,
        app.netatmo_error.as_deref().unwrap_or("None"), app.netatmo_sensors.len());
    for sensor in &app.netatmo_sensors {
        let _ = writeln!(providers, "- {}: reachable={}, temperature={:?}, humidity={:?}, CO2={:?}, pressure={:?}, noise={:?}, rain={:?}, wind={:?}",
            sensor.name, sensor.reachable, sensor.temperature_c, sensor.humidity_percent,
            sensor.co2_ppm, sensor.pressure_hpa, sensor.noise_db, sensor.rain_mm, sensor.wind_kmh);
        if let Some(reason) = app.netatmo_error.as_ref().or(sensor.diagnostic.as_ref()) {
            let _ = writeln!(providers, "  Problem: {reason}");
        }
    }
    let _ = writeln!(providers, "\n[Blink]\nEnabled: {}\nLoading: {}\nLast error: {}\nCameras: {}",
        settings.blink_enabled, app.blink_loading, app.blink_error.as_deref().unwrap_or("None"), app.blink_cameras.len());
    let requests = crate::fritz::http_request_diagnostics();
    let request_log = if requests.is_empty() {
        "None".to_string()
    } else {
        requests
            .iter()
            .map(|request| {
                format!(
                    "{} · {} · {} {} · {}",
                    request.timestamp,
                    request.method,
                    if request.https { "HTTPS" } else { "HTTP" },
                    request.status,
                    request.path
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let activity = if app.diagnostic_events.is_empty() {
        "None".to_string()
    } else {
        app.diagnostic_events
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    };
    let cpu_temperature = cpu_temperature_c()
        .map(|temperature| format_temperature(temperature, &settings.temperature_unit))
        .unwrap_or_else(|| "Not available".into());
    let daily_energy_diagnostics = serde_json::to_string_pretty(
        &*app.energy_ledger.read().unwrap_or_else(|error| error.into_inner()),
    )
        .unwrap_or_else(|error| format!("Could not serialize daily energy diagnostics: {error}"));
    let fritzbox_system_info = serde_json::from_str::<serde_json::Value>(fritzbox_dump)
        .ok()
        .and_then(|dump| dump.get("system_info").cloned())
        .filter(|value| !value.is_null())
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| "Not available (see FRITZ!Box endpoint errors below)".into());
    let report = format!(
        "COSMIC SmartEnergy Monitor debug report\nGenerated: {}\nApplication version: {}\nOperating system: {}\nCPU temperature: {}\n\n[Connection]\nFRITZ!Box URL: {}\nUsername configured: {}\nPassword configured: {}\nInvalid certificates allowed: {}\nCustom CA configured: {}\nLast FRITZ!Box error: {}\n\n[Weather]\nEnabled: {}\nLast weather error: {}\nForecast error: {}\n\n[Settings]\nRefresh interval: {} seconds\nSelected devices: {}\nDiscovered devices: {}\n\n[Current readings]\n{}\n\n[FRITZ!Box system information]\n{}\n\n[FRITZ!Box endpoint JSON dump]\n{}\n\n[HTTP requests]\n{}\n\n[Diagnostic activity]\n{}\n\n[Daily energy storage diagnostics]\n{}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z"),
        env!("CARGO_PKG_VERSION"),
        os_release,
        cpu_temperature,
        connection_url,
        !settings.username.is_empty(),
        !settings.password.is_empty(),
        settings.allow_invalid_certs,
        !settings.ca_cert_path.is_empty(),
        app.error.as_deref().unwrap_or("None"),
        settings.weather_enabled,
        app.weather_error.as_deref().unwrap_or("None"),
        app.weather_forecast_error.as_deref().unwrap_or("None"),
        settings.refresh_interval_seconds,
        settings.ains.len(),
        app.settings.known_devices.len(),
        readings,
        fritzbox_system_info,
        fritzbox_dump,
        request_log,
        activity,
        daily_energy_diagnostics
    );
    format!("{report}\n{providers}")
}
