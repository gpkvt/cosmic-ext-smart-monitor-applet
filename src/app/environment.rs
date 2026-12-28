use super::device_list::{hue_device_id, hue_device_is_visible};
use crate::fritz::FritzReading;
use crate::device::{DeviceId, Provider};
use crate::netatmo::NetatmoSensor;
use crate::weather::AirPollutionData;

pub(super) fn selected_weather_temperature(
    readings: &[FritzReading],
    netatmo_sensors: &[NetatmoSensor],
    selected_ain: &str,
    fallback_c: f64,
) -> f64 {
    if selected_ain.trim().is_empty() {
        return fallback_c;
    }
    if let Some(id) = selected_ain.strip_prefix("NETATMO:") {
        return netatmo_sensors
            .iter()
            .find(|sensor| sensor.id == id && sensor.is_outdoor && sensor.reachable)
            .and_then(|sensor| sensor.temperature_c)
            .filter(|temperature| temperature.is_finite())
            .unwrap_or(fallback_c);
    }
    let selected = crate::fritz::normalize_ain_for_selection(selected_ain);
    readings
        .iter()
        .find(|reading| crate::fritz::normalize_ain_for_selection(&reading.ain) == selected)
        .map(|reading| reading.temperature_c)
        .filter(|temperature| temperature.is_finite())
        .unwrap_or(fallback_c)
}

pub(super) fn temperature_in_unit(temperature_c: f64, unit: &str) -> f64 {
    if unit.eq_ignore_ascii_case("F") {
        temperature_c * 9.0 / 5.0 + 32.0
    } else {
        temperature_c
    }
}

pub(super) fn temperature_unit_label(unit: &str) -> &'static str {
    if unit.eq_ignore_ascii_case("F") {
        "°F"
    } else {
        "°C"
    }
}

pub(super) fn format_temperature(temperature_c: f64, unit: &str) -> String {
    if temperature_c.is_finite() {
        format!(
            "{:.1} {}",
            temperature_in_unit(temperature_c, unit),
            temperature_unit_label(unit)
        )
    } else {
        format!("-- {}", temperature_unit_label(unit))
    }
}


pub(super) fn format_illuminance(value: f64) -> String {
    if value >= 100.0 {
        format!("{value:.0} lx")
    } else {
        format!("{value:.1} lx")
    }
}

pub(super) fn co2_ventilation_label(ppm: f64) -> &'static str {
    if ppm < 800.0 {
        "Good"
    } else if ppm < 1200.0 {
        "Moderate"
    } else if ppm < 2000.0 {
        "Elevated"
    } else {
        "Very high"
    }
}

pub(super) fn netatmo_weather_extra_metrics(
    sensors: &[NetatmoSensor],
    hidden_ids: &[String],
) -> Vec<(String, String)> {
    let mut metrics = Vec::new();
    for sensor in sensors
        .iter()
        .filter(|sensor| sensor.reachable && !hidden_ids.contains(&sensor.id))
    {
        if let Some(ppm) = sensor.co2_ppm.filter(|ppm| ppm.is_finite() && *ppm >= 0.0) {
            metrics.push((
                format!("Air quality (CO₂) · {}", sensor.name),
                format!("{} · {ppm:.0} ppm", co2_ventilation_label(ppm)),
            ));
        }
        if let Some(noise) = sensor
            .noise_db
            .filter(|noise| noise.is_finite() && *noise >= 0.0)
        {
            metrics.push((format!("Noise · {}", sensor.name), format!("{noise:.0} dB")));
        }
        if let Some(rain) = sensor
            .rain_mm
            .filter(|rain| rain.is_finite() && *rain >= 0.0)
        {
            metrics.push((format!("Rain · {}", sensor.name), format!("{rain:.1} mm")));
        }
    }
    metrics
}

/// These are actual outdoor air pollutants, not Netatmo CO₂ readings.
/// The OpenWeatherMap AQI uses a 1–5 index and concentrations in µg/m³.
pub(super) fn outdoor_air_pollution_metrics(pollution: &AirPollutionData) -> Vec<(String, String)> {
    let mut metrics = vec![(
        "Outdoor air pollution · OWM".to_string(),
        format!("{} / 5 · {}", pollution.aqi, pollution.quality_label()),
    )];
    for (label, value) in [
        ("PM2.5", pollution.pm2_5),
        ("PM10", pollution.pm10),
        ("NO₂", pollution.no2),
        ("O₃", pollution.o3),
    ] {
        if let Some(value) = value.filter(|v| v.is_finite() && *v >= 0.0) {
            metrics.push((label.to_string(), format!("{value:.1} µg/m³")));
        }
    }
    metrics
}


pub(super) fn panel_sensor_is_selected(settings: &crate::fritz::FritzSettings, entry: &TemperatureEntry) -> bool {
    match DeviceId::parse(&entry.id).provider {
        Provider::Fritz | Provider::Tasmota | Provider::Kasa | Provider::GenericHttp | Provider::HomeAssistant | Provider::Mqtt => settings.ains.iter().any(|id| {
            crate::fritz::canonical_device_key(id) == entry.id
        }),
        Provider::HueLight | Provider::HueSensor => hue_device_is_visible(&settings.hidden_hue_devices, &entry.id),
        Provider::Blink => !settings.hidden_blink_devices.contains(&entry.id),
        Provider::Netatmo => !settings.hidden_netatmo_devices.iter().any(|id| {
            crate::fritz::canonical_device_key(&format!("NETATMO:{id}")) == entry.id
        }),
    }
}

pub(super) fn panel_sensor_value(entry: &TemperatureEntry, metric: &str) -> Option<f64> {
    match metric {
        "humidity" => entry.humidity_percent,
        "temperature" => Some(entry.temperature_c),
        _ => None,
    }.filter(|value| value.is_finite())
}

/// A single reading, an overall mean, or separate indoor and outdoor means.
fn panel_sensor_values<'a>(
    selected: impl Iterator<Item = (&'a TemperatureEntry, bool)> + Clone,
    metric: &str,
    average: bool,
    exclude_outdoor: bool,
    device: &str,
    preferred: Option<&str>,
) -> (Option<f64>, Option<f64>, Option<String>) {
    if !average {
        let reading = |entry: &'a TemperatureEntry| {
            panel_sensor_value(entry, metric).map(|value| (entry, value))
        };
        let single = if !device.is_empty() {
            selected.clone().find(|(entry, _)| entry.id == device).and_then(|(entry, _)| reading(entry))
        } else {
            preferred.and_then(|id| selected.clone().find(|(entry, _)| entry.id == id))
                .and_then(|(entry, _)| reading(entry))
                .or_else(|| selected.clone().find_map(|(entry, _)| reading(entry)))
        };
        return single.map_or((None, None, None), |(entry, value)| {
            (Some(value), None, Some(entry.name.clone()))
        });
    }
    let mut totals = [(0.0, 0usize); 2];
    for (entry, outdoor) in selected {
        if let Some(value) = panel_sensor_value(entry, metric) {
            let (sum, count) = &mut totals[usize::from(exclude_outdoor && outdoor)];
            *sum += value;
            *count += 1;
        }
    }
    let [first, second] = totals.map(|(sum, count)| (count > 0).then(|| sum / count as f64));
    (first, second, None)
}

#[derive(Debug)]
pub(super) struct TemperatureEntry {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) temperature_c: f64,
    pub(super) power_w: Option<i64>,
    pub(super) power_state: Option<bool>,
    pub(super) motion: Option<bool>,
    pub(super) noise_db: Option<f64>,
    pub(super) co2_ppm: Option<f64>,
    pub(super) illuminance_lux: Option<f64>,
    pub(super) humidity_percent: Option<f64>,
    pub(super) pressure_hpa: Option<f64>,
}

impl super::AppModel {
    /// Current observations only; never synthesize temperatures for unsupported devices.
    fn collect_temperature_entries(&self, attributed: &std::collections::HashMap<DeviceId, crate::fritz::Watts>) -> Vec<TemperatureEntry> {
        let mut entries = Vec::new();
        let nonnegative = |value: &f64| value.is_finite() && *value >= 0.0;
        let mut add = |id: &str, name: &str, temperature_c: Option<f64>,
                       noise_db: Option<f64>, co2_ppm: Option<f64>,
                       illuminance_lux: Option<f64>, humidity_percent: Option<f64>, pressure_hpa: Option<f64>, power_w: Option<i64>, power_state: Option<bool>, motion: Option<bool>| {
            let temperature_c = temperature_c.filter(|value| value.is_finite()).unwrap_or(f64::NAN);
            if power_state.is_some() || motion.is_some() || temperature_c.is_finite() || power_w.is_some() || noise_db.is_some_and(|v| nonnegative(&v)) || co2_ppm.is_some_and(|v| nonnegative(&v)) || illuminance_lux.is_some_and(|v| nonnegative(&v)) || humidity_percent.is_some_and(|v| (0.0..=100.0).contains(&v)) || pressure_hpa.is_some_and(|v| v.is_finite() && v > 0.0) {
                entries.push(TemperatureEntry {
                    id: crate::fritz::canonical_device_key(id),
                    name: name.to_owned(),
                    temperature_c,
                    power_w,
                    power_state,
                    motion,
                    noise_db: noise_db.filter(nonnegative),
                    co2_ppm: co2_ppm.filter(nonnegative),
                    illuminance_lux: illuminance_lux.filter(nonnegative),
                    humidity_percent: humidity_percent.filter(|humidity| (0.0..=100.0).contains(humidity)),
                    pressure_hpa: pressure_hpa.filter(|v| v.is_finite() && *v > 0.0),
                });
            }
        };
        if self.error.is_none() {
            for reading in &self.readings {
                add(&reading.ain, &reading.name, Some(reading.temperature_c), reading.noise_db, reading.co2_ppm, reading.illuminance_lux, reading.humidity_percent, reading.pressure_hpa, crate::energy::displayed_watts(reading, attributed, &self.settings.input_ains), reading.power_state, None);
            }
        }
        for light in self.hue_lights.iter().filter(|light| light.reachable) {
            add(&hue_device_id("light", &light.id), &light.name, None, None, None, None, None, None, None, light.on, None);
        }
        for sensor in self.hue_sensors.iter().filter(|sensor| sensor.reachable) {
            add(&hue_device_id("sensor", &sensor.id), &sensor.name, sensor.temperature_c, None, None, sensor.illuminance_lux, None, None, None, None, sensor.motion);
        }
        for camera in &self.blink_cameras {
            add(&camera.id, &camera.name, camera.temperature_c, None, None, None, None, None, None, None, None);
        }
        for sensor in self.netatmo_sensors.iter().filter(|sensor| sensor.reachable) {
            add(&format!("NETATMO:{}", sensor.id), &sensor.name, sensor.temperature_c, sensor.noise_db, sensor.co2_ppm, None, sensor.humidity_percent, sensor.pressure_hpa, None, None, None);
        }
        entries.sort_by(|left, right| {
            let position = |id: &str| self.settings.temperature_order.iter().position(|saved| saved == id).unwrap_or(usize::MAX);
            position(&left.id).cmp(&position(&right.id))
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.id.cmp(&right.id))
        });
        entries
    }
}

#[derive(Debug)]
pub(super) struct GroupEntry {
    pub(super) name: String,
    pub(super) members: Vec<usize>,
    pub(super) hue_lights: Vec<usize>,
    pub(super) totals: TemperatureEntry,
    pub(super) incomplete_power: bool,
}

fn aggregate_groups(
    entries: &[TemperatureEntry],
    lights: &[crate::hue::HueLight],
    settings: &crate::fritz::FritzSettings,
) -> Vec<GroupEntry> {
    let mut groups = std::collections::BTreeMap::<String, (Vec<usize>, Vec<usize>)>::new();
    let group_name = |id: &str| {
        settings.device_group_assignments.get(id)
            .filter(|name| settings.device_groups.contains(name))
            .cloned().unwrap_or_default()
    };
    for (index, entry) in entries.iter().enumerate() {
        groups.entry(group_name(&entry.id)).or_default().0.push(index);
    }
    // Keep known lights in their group even when their live state is unavailable.
    for (index, light) in lights.iter().enumerate() {
        let id = crate::fritz::canonical_device_key(&hue_device_id("light", &light.id));
        groups.entry(group_name(&id)).or_default().1.push(index);
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(name, _)| settings.device_groups.iter().position(|group| group == name).unwrap_or(usize::MAX));
    groups.into_iter().map(|(name, (members, hue_lights))| {
        let average = |metric: fn(&TemperatureEntry) -> Option<f64>| {
            let (sum, count) = members.iter().filter_map(|&i| metric(&entries[i]))
                .filter(|value| value.is_finite()).fold((0.0, 0usize), |(sum, count), value| (sum + value, count + 1));
            (count > 0).then(|| sum / count as f64)
        };
        let mut watts = members.iter().filter_map(|&i| entries[i].power_w);
        let power_w = watts.next().map(|first| watts.fold(first, i64::saturating_add));
        let totals = TemperatureEntry {
            id: String::new(), name: name.clone(), power_w, power_state: None, motion: None,
            temperature_c: average(|e| Some(e.temperature_c)).unwrap_or(f64::NAN),
            noise_db: average(|e| e.noise_db.map(|v| 10_f64.powf(v / 10.0))).map(|v| 10.0 * v.log10()),
            co2_ppm: average(|e| e.co2_ppm),
            illuminance_lux: average(|e| e.illuminance_lux),
            humidity_percent: average(|e| e.humidity_percent),
            pressure_hpa: average(|e| e.pressure_hpa),
        };
        let incomplete_power = settings.known_devices.iter().any(|device| {
            let id = crate::fritz::canonical_device_key(&device.ain);
            let assigned = settings.device_group_assignments.get(&id)
                .filter(|group| settings.device_groups.contains(group))
                .map(String::as_str).unwrap_or_default();
            device.power_meter_capability == Some(true) && assigned == name
                && settings.ains.iter().any(|selected| crate::fritz::canonical_device_key(selected) == id)
                && !entries.iter().any(|entry| entry.id == id && entry.power_w.is_some())
        });
        GroupEntry { name, members, hue_lights, totals, incomplete_power }
    }).collect()
}

/// Derived live UI values, rebuilt on measurement or relevant setting changes.
#[derive(Debug, Default)]
pub(super) struct LiveValues {
    pub(super) power: crate::energy::LivePower,
    pub(super) attributed_power: std::collections::HashMap<DeviceId, crate::fritz::Watts>,
    pub(super) flow: Option<crate::energy::EnergyFlow>,
    pub(super) temperature: Option<f64>,
    pub(super) outdoor_temperature: Option<f64>,
    pub(super) humidity: Option<f64>,
    pub(super) outdoor_humidity: Option<f64>,
    pub(super) humidity_name: Option<String>,
    pub(super) weather_temperature: Option<f64>,
    pub(super) primary_name: Option<String>,
    pub(super) entries: Vec<TemperatureEntry>,
    pub(super) groups: Vec<GroupEntry>,
}

impl super::AppModel {
    pub(super) fn refresh_weather_live_value(&mut self) {
        let readings = if self.error.is_none() { self.readings.as_slice() } else { &[] };
        let external = selected_weather_temperature(readings, &self.netatmo_sensors,
            &self.settings.weather_temperature_ain, f64::NAN);
        self.live.weather_temperature = if external.is_finite() { Some(external) } else {
            self.weather.as_ref().filter(|_| self.weather_error.is_none())
                .map(|w| w.temperature_c).filter(|v| v.is_finite())
        };
    }

    pub(super) fn refresh_live_values(&mut self) {
        let readings = if self.error.is_none() { self.readings.as_slice() } else { &[] };
        let attributed_power = crate::energy::attributed_watts(readings, &self.settings);
        let power = if self.startup_power_pending { crate::energy::LivePower::default() } else { crate::energy::LivePower::from_watts(&attributed_power, &self.settings.input_ains) };
        let primary = self.settings.ains.first().and_then(|id| {
            readings.iter().find(|r| crate::fritz::canonical_device_key(&r.ain) == crate::fritz::canonical_device_key(id))
        }).or_else(|| readings.first());
        let entries = self.collect_temperature_entries(&attributed_power);
        let groups = aggregate_groups(&entries, &self.hue_lights, &self.settings);
        let selected = entries.iter()
            .filter(|entry| panel_sensor_is_selected(&self.settings, entry))
            .map(|entry| (entry, self.settings.temperature_device_is_outdoor(&entry.id)));
        let preferred = primary.map(|r| crate::fritz::canonical_device_key(&r.ain));
        let (temperature, outdoor_temperature, primary_name) = panel_sensor_values(
            selected.clone(), "temperature", self.settings.panel_average_temperature,
            self.settings.panel_exclude_outdoor_temperature, &self.settings.panel_temperature_device,
            preferred.as_deref(),
        );
        let (humidity, outdoor_humidity, humidity_name) = panel_sensor_values(
            selected, "humidity", self.settings.panel_average_humidity,
            self.settings.panel_exclude_outdoor_humidity, &self.settings.panel_humidity_device, None,
        );
        self.live = LiveValues {
            power, attributed_power, flow: power.flow(), temperature, outdoor_temperature, humidity, outdoor_humidity,
            humidity_name, weather_temperature: None,
            primary_name, entries, groups,
        };
        self.refresh_weather_live_value();
    }
}
