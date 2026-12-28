//! Read-only HTTP(S) JSON integration for generic local sensors and meters.
use crate::fritz::{FritzReading, FritzSettings};
use reqwest::{Client, Response, Url};
use serde_json::Value;
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const DEVICE_ID_PREFIX: &str = "GENERIC:HTTP:";

async fn limited_json(mut response: Response) -> Result<Value, String> {
    if let Some(length) = response.content_length()
        && length > MAX_RESPONSE_BYTES as u64
    {
        return Err("Generic HTTP response exceeds the 256 KiB limit".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Generic HTTP response was interrupted")? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("Generic HTTP response exceeds the 256 KiB limit".into());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| "Generic HTTP endpoint returned invalid JSON".into())
}

fn number(value: &Value, pointer: &str) -> Option<f64> {
    let pointer = pointer.trim();
    if pointer.is_empty() { return None; }
    value.pointer(pointer).and_then(|value| {
        value.as_f64().or_else(|| value.as_str().and_then(|value| value.trim().parse().ok()))
    }).filter(|value: &f64| value.is_finite())
}

fn bounded(value: Option<f64>, min: f64, max: f64) -> Option<f64> {
    value.filter(|value| (*value >= min) && (*value <= max))
}

/// Fetch and map one JSON document to the applet's common device measurement.
pub(crate) async fn fetch(settings: &FritzSettings) -> Result<FritzReading, String> {
    fetch_device(&crate::fritz::GenericHttpDevice::from_legacy(settings)).await
}

pub(crate) async fn fetch_device(device: &crate::fritz::GenericHttpDevice) -> Result<FritzReading, String> {
    let url = Url::parse(device.url.trim())
        .map_err(|_| "Enter a valid HTTP(S) endpoint URL")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none()
        || !url.username().is_empty() || url.password().is_some()
    {
        return Err("Generic device URL must use HTTP or HTTPS without embedded credentials".into());
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not create the generic HTTP client")?;
    let response = client.get(url).send().await
        .map_err(|_| "Generic HTTP endpoint is unavailable")?;
    if !response.status().is_success() {
        return Err(format!("Generic HTTP endpoint returned status {}", response.status().as_u16()));
    }
    let json = limited_json(response).await?;

    let power = bounded(number(&json, &device.power_path), -1_000_000.0, 1_000_000.0);
    let temperature = bounded(number(&json, &device.temperature_path), -100.0, 150.0);
    let humidity = bounded(number(&json, &device.humidity_path), 0.0, 100.0);
    let co2 = bounded(number(&json, &device.co2_path), 0.0, 100_000.0);
    let pressure = bounded(number(&json, &device.pressure_path), 100.0, 2_000.0);
    let noise = bounded(number(&json, &device.noise_path), 0.0, 200.0);
    let illuminance = bounded(number(&json, &device.illuminance_path), 0.0, 200_000.0);
    if [power, temperature, humidity, co2, pressure, noise, illuminance].iter().all(Option::is_none) {
        return Err("JSON mapping did not find any supported numeric measurements".into());
    }

    Ok(FritzReading {
        ain: device.device_id(),
        name: if device.name.trim().is_empty() { "Generic HTTP device".into() } else { device.name.trim().to_owned() },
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

pub(crate) const DEVICE_ID_KEY: &str = "GENERIC:HTTP";
