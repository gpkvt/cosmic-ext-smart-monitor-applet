//! Read-only Home Assistant REST API integration for headless and desktop monitoring.
use crate::fritz::{FritzReading, FritzSettings};
use reqwest::{header::HeaderValue, Client, Url};
use serde_json::Value;
use std::time::Duration;

const DEVICE_ID: &str = "HOMEASSISTANT";
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

fn entity_value<'a>(states: &'a [Value], entity_id: &str) -> Option<(f64, &'a str)> {
    let entity_id = entity_id.trim();
    if entity_id.is_empty() || !entity_id.contains('.') {
        return None;
    }
    let entity = states.iter().find(|state| state.get("entity_id").and_then(Value::as_str) == Some(entity_id))?;
    let raw = entity.get("state")?.as_str()?;
    if matches!(raw, "unknown" | "unavailable" | "") {
        return None;
    }
    let value = raw.parse::<f64>().ok().filter(|value| value.is_finite())?;
    let unit = entity.get("attributes")?.get("unit_of_measurement")?.as_str().unwrap_or("");
    Some((value, unit))
}

fn mapped(states: &[Value], entity_id: &str, convert: impl FnOnce(f64, &str) -> Option<f64>) -> Option<f64> {
    let (value, unit) = entity_value(states, entity_id)?;
    convert(value, unit).filter(|value| value.is_finite())
}

fn power(value: f64, unit: &str) -> Option<f64> {
    match unit.trim().to_ascii_lowercase().as_str() {
        "w" | "watt" | "watts" => Some(value),
        "kw" | "kilowatt" | "kilowatts" => Some(value * 1000.0),
        "mw" => Some(value / 1000.0),
        _ => None,
    }
}

fn temperature(value: f64, unit: &str) -> Option<f64> {
    match unit.trim().to_ascii_lowercase().as_str() {
        "°c" | "c" | "°celsius" => Some(value),
        "°f" | "f" | "°fahrenheit" => Some((value - 32.0) * 5.0 / 9.0),
        "k" => Some(value - 273.15),
        _ => None,
    }
}

fn humidity(value: f64, unit: &str) -> Option<f64> {
    (unit.trim() == "%").then_some(value).filter(|v| (0.0..=100.0).contains(v))
}

fn co2(value: f64, unit: &str) -> Option<f64> {
    (unit.trim().eq_ignore_ascii_case("ppm")).then_some(value)
        .filter(|v| (0.0..=100_000.0).contains(v))
}

fn pressure(value: f64, unit: &str) -> Option<f64> {
    let hpa = match unit.trim().to_ascii_lowercase().as_str() {
        "hpa" | "mbar" => value,
        "pa" => value / 100.0,
        "kpa" => value * 10.0,
        _ => return None,
    };
    (100.0..=2_000.0).contains(&hpa).then_some(hpa)
}

fn noise(value: f64, unit: &str) -> Option<f64> {
    matches!(unit.trim().to_ascii_lowercase().as_str(), "db" | "dba" | "db(a)")
        .then_some(value).filter(|v| (0.0..=200.0).contains(v))
}

fn illuminance(value: f64, unit: &str) -> Option<f64> {
    matches!(unit.trim().to_ascii_lowercase().as_str(), "lx" | "lux")
        .then_some(value).filter(|v| (0.0..=200_000.0).contains(v))
}


/// A Home Assistant sensor entity available for settings mapping.
#[derive(Debug, Clone)]
pub(crate) struct Entity {
    pub entity_id: String,
    pub name: String,
}

/// Fetch the sensor entity catalog using the same read-only authenticated API
/// and response-size limits as normal measurement polling.
pub(crate) async fn fetch_entities(settings: &FritzSettings) -> Result<Vec<Entity>, String> {
    let url = Url::parse(settings.home_assistant_url.trim())
        .map_err(|_| "Enter a valid Home Assistant URL")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none()
        || !url.username().is_empty() || url.password().is_some()
    {
        return Err("Home Assistant URL must use HTTP or HTTPS without embedded credentials".into());
    }
    let token = settings.home_assistant_token.trim();
    if token.is_empty() {
        return Err("Enter a Home Assistant long-lived access token".into());
    }
    let mut authorization = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|_| "Home Assistant access token contains invalid header characters")?;
    authorization.set_sensitive(true);
    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not create the Home Assistant client")?;
    let endpoint = url.join("/api/states").map_err(|_| "Invalid Home Assistant URL")?;
    let mut response = client.get(endpoint)
        .header(reqwest::header::AUTHORIZATION, authorization)
        .send().await.map_err(|_| "Home Assistant is unavailable")?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            401 | 403 => "Home Assistant rejected the access token".to_owned(),
            status => format!("Home Assistant returned HTTP status {status}"),
        });
    }
    if response.content_length().is_some_and(|length| length > MAX_RESPONSE_BYTES as u64) {
        return Err("Home Assistant state response exceeds the 4 MiB limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Home Assistant response was interrupted")? {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("Home Assistant state response exceeds the 4 MiB limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let states: Vec<Value> = serde_json::from_slice(&bytes)
        .map_err(|_| "Home Assistant returned invalid state JSON")?;
    let mut entities: Vec<Entity> = states.iter().filter_map(|state| {
        let entity_id = state.get("entity_id")?.as_str()?;
        if !entity_id.starts_with("sensor.") { return None; }
        let name = state.get("attributes").and_then(|attributes| attributes.get("friendly_name"))
            .and_then(Value::as_str).unwrap_or(entity_id).to_owned();
        Some(Entity { entity_id: entity_id.to_owned(), name })
    }).collect();
    entities.sort_by(|a, b| a.entity_id.cmp(&b.entity_id));
    entities.dedup_by(|a, b| a.entity_id == b.entity_id);
    if entities.is_empty() {
        return Err("Home Assistant returned no sensor entities".into());
    }
    Ok(entities)
}

pub(crate) async fn fetch(settings: &FritzSettings) -> Result<FritzReading, String> {
    let url = Url::parse(settings.home_assistant_url.trim())
        .map_err(|_| "Enter a valid Home Assistant URL")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none()
        || !url.username().is_empty() || url.password().is_some()
    {
        return Err("Home Assistant URL must use HTTP or HTTPS without embedded credentials".into());
    }
    let token = settings.home_assistant_token.trim();
    if token.is_empty() {
        return Err("Enter a Home Assistant long-lived access token".into());
    }
    let mut authorization = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|_| "Home Assistant access token contains invalid header characters")?;
    authorization.set_sensitive(true);

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not create the Home Assistant client")?;
    let endpoint = url.join("/api/states").map_err(|_| "Invalid Home Assistant URL")?;
    let mut response = client.get(endpoint)
        .header(reqwest::header::AUTHORIZATION, authorization)
        .send().await.map_err(|_| "Home Assistant is unavailable")?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            401 | 403 => "Home Assistant rejected the access token".to_owned(),
            status => format!("Home Assistant returned HTTP status {status}"),
        });
    }
    if response.content_length().is_some_and(|length| length > MAX_RESPONSE_BYTES as u64) {
        return Err("Home Assistant state response exceeds the 4 MiB limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Home Assistant response was interrupted")? {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("Home Assistant state response exceeds the 4 MiB limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let states: Vec<Value> = serde_json::from_slice(&bytes)
        .map_err(|_| "Home Assistant returned invalid state JSON")?;

    let power = mapped(&states, &settings.home_assistant_power_entity, power)
        .filter(|value| (-1_000_000.0..=1_000_000.0).contains(value));
    let temperature = mapped(&states, &settings.home_assistant_temperature_entity, temperature)
        .filter(|value| (-100.0..=150.0).contains(value));
    let humidity = mapped(&states, &settings.home_assistant_humidity_entity, humidity);
    let co2 = mapped(&states, &settings.home_assistant_co2_entity, co2);
    let pressure = mapped(&states, &settings.home_assistant_pressure_entity, pressure);
    let noise = mapped(&states, &settings.home_assistant_noise_entity, noise);
    let illuminance = mapped(&states, &settings.home_assistant_illuminance_entity, illuminance);

    if [power, temperature, humidity, co2, pressure, noise, illuminance].iter().all(Option::is_none) {
        return Err("No configured Home Assistant entities returned supported numeric measurements and units".into());
    }

    Ok(FritzReading {
        ain: DEVICE_ID.into(),
        name: "Home Assistant".into(),
        power_w: power.unwrap_or_default().round() as i64,
        has_power_meter: power.is_some(),
        temperature_c: temperature.unwrap_or(f64::NAN),
        humidity_percent: humidity,
        co2_ppm: co2,
        pressure_hpa: pressure,
        noise_db: noise,
        illuminance_lux: illuminance,
        power_state: None,
        power_controllable: false,
        power_toggle_allowed: false,
    })
}

pub(crate) fn configured(settings: &FritzSettings) -> bool {
    settings.home_assistant_enabled
        && !settings.home_assistant_url.trim().is_empty()
        && !settings.home_assistant_token.trim().is_empty()
        && [
            &settings.home_assistant_power_entity,
            &settings.home_assistant_temperature_entity,
            &settings.home_assistant_humidity_entity,
            &settings.home_assistant_co2_entity,
            &settings.home_assistant_pressure_entity,
            &settings.home_assistant_noise_entity,
            &settings.home_assistant_illuminance_entity,
        ].iter().any(|entity| !entity.trim().is_empty())
}

pub(crate) const DEVICE_ID_KEY: &str = DEVICE_ID;
