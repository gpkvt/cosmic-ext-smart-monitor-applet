//! Read-only Netatmo Weather Station integration (OAuth2 read_station).
//! Netatmo requires an internet connection: unlike Hue this is a cloud API.
//! Never log credentials, bearer tokens or raw server response bodies.

use reqwest::{Client, Response};
use serde_json::Value;
use std::time::Duration;

const NETATMO_TOKEN_URL: &str = "https://api.netatmo.com/oauth2/token";
const NETATMO_STATIONS_URL: &str = "https://api.netatmo.com/api/getstationsdata";
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_READING_AGE_SECONDS: i64 = 30 * 60;
pub const LOW_BATTERY_PERCENT: f64 = 10.0;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NetatmoSensor {
    pub id: String,
    pub name: String,
    /// True only for a Netatmo outdoor module (NAModule1).
    pub is_outdoor: bool,
    pub temperature_c: Option<f64>,
    pub humidity_percent: Option<f64>,
    pub co2_ppm: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub noise_db: Option<f64>,
    pub rain_mm: Option<f64>,
    pub wind_kmh: Option<f64>,
    /// Recent battery percentage reported by the module, not inferred from voltage.
    pub battery_percent: Option<f64>,
    pub reachable: bool,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NetatmoSnapshot {
    /// A refresh token may rotate on every request. Persist it even if the
    /// subsequent getstationsdata request fails.
    pub refresh_token: String,
    pub stations: Result<Vec<NetatmoSensor>, String>,
}

async fn limited_json(mut response: Response) -> Result<Value, String> {
    if let Some(len) = response.content_length()
        && len > MAX_RESPONSE_BYTES as u64
    {
        return Err("Netatmo response exceeds the size limit".into());
    }
    let mut data = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Netatmo response interrupted")?
    {
        if data.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("Netatmo response exceeds the size limit".into());
        }
        data.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&data).map_err(|_| "Netatmo returned malformed JSON".into())
}

fn finite(value: &Value, key: &str) -> Option<f64> {
    value
        .get(key)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
}

fn parse_module(module: &Value, fallback_name: &str, now_epoch: i64) -> Option<NetatmoSensor> {
    let id = module.get("_id")?.as_str()?.trim();
    if id.is_empty() || id.len() > 128 {
        return None;
    }
    let name = module
        .get("module_name")
        .or_else(|| module.get("station_name"))
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(fallback_name)
        .to_owned();
    let dashboard = module.get("dashboard_data").unwrap_or(&Value::Null);
    let time = dashboard.get("time_utc").and_then(Value::as_i64);
    // A malformed or future API timestamp must not overflow arithmetic or
    // turn an old measurement into a seemingly live value.
    let fresh = time
        .and_then(|stamp| now_epoch.checked_sub(stamp))
        .is_some_and(|age| (0..=MAX_READING_AGE_SECONDS).contains(&age));
    // Battery metadata is independent of dashboard measurements. A recent
    // last_seen can still supply a valid battery value without dashboard_data.
    let battery_fresh = module.get("last_seen").and_then(Value::as_i64).or(time)
        .and_then(|stamp| now_epoch.checked_sub(stamp))
        .is_some_and(|age| (0..=MAX_READING_AGE_SECONDS).contains(&age));
    let battery_percent = battery_fresh.then(|| finite(module, "battery_percent"))
        .flatten().filter(|value| (0.0..=100.0).contains(value));
    let reachable = module
        .get("reachable")
        .and_then(Value::as_bool)
        .unwrap_or(true)
        && fresh
        && dashboard.is_object();
    let diagnostic = if !reachable {
        let reason = if module.get("reachable").and_then(Value::as_bool) == Some(false) {
            "module reports unreachable".to_owned()
        } else if !dashboard.is_object() {
            "missing dashboard_data".to_owned()
        } else {
            match time.and_then(|stamp| now_epoch.checked_sub(stamp)) {
                None => "missing or invalid measurement timestamp".to_owned(),
                Some(age) if age < 0 => format!("measurement timestamp is {} seconds in the future", age.unsigned_abs()),
                Some(age) => format!("measurement is stale ({age} seconds old; limit {MAX_READING_AGE_SECONDS})"),
            }
        };
        Some(reason)
    } else if !["Temperature", "Humidity", "CO2", "Pressure", "AbsolutePressure", "Noise", "Rain", "WindStrength"]
        .iter().any(|key| finite(dashboard, key).is_some()) {
        Some("dashboard contains no supported numeric measurements".into())
    } else {
        None
    };
    // Retain measurement-only evidence, never credentials or the full station payload.
    let diagnostic = diagnostic.map(|reason| {
        let evidence = serde_json::json!({
            "reachable": module.get("reachable").and_then(Value::as_bool),
            "time_utc": time,
            "now_utc": now_epoch,
            "last_seen": module.get("last_seen").and_then(Value::as_i64),
            "last_status_store": module.get("last_status_store").and_then(Value::as_i64),
            "dashboard_present": dashboard.is_object(),
            "battery_percent": finite(module, "battery_percent"),
            "Temperature": finite(dashboard, "Temperature"),
            "Humidity": finite(dashboard, "Humidity"),
            "CO2": finite(dashboard, "CO2"),
            "Pressure": finite(dashboard, "Pressure"),
            "Noise": finite(dashboard, "Noise"),
            "Rain": finite(dashboard, "Rain"),
            "WindStrength": finite(dashboard, "WindStrength"),
        });
        format!("{reason}\nAPI measurement fields:\n{evidence:#}")
    });
    if let Some(reason) = &diagnostic {
        crate::diagnostics::warn(format!("Netatmo module {name}: {reason}"));
    }
    let measured = |key: &str| reachable.then(|| finite(dashboard, key)).flatten();
    Some(NetatmoSensor {
        id: id.to_owned(),
        name,
        is_outdoor: module.get("type").and_then(Value::as_str) == Some("NAModule1"),
        temperature_c: measured("Temperature"),
        humidity_percent: measured("Humidity"),
        co2_ppm: measured("CO2"),
        pressure_hpa: measured("Pressure").or_else(|| measured("AbsolutePressure")),
        noise_db: measured("Noise"),
        rain_mm: measured("Rain"),
        wind_kmh: measured("WindStrength"),
        battery_percent,
        reachable,
        diagnostic,
    })
}

pub fn parse_stations(value: &Value, now_epoch: i64) -> Result<Vec<NetatmoSensor>, String> {
    let devices = value
        .pointer("/body/devices")
        .and_then(Value::as_array)
        .ok_or("Netatmo response contains no station inventory")?;
    let mut sensors = Vec::new();
    for device in devices.iter().take(80) {
        let station = device
            .get("station_name")
            .and_then(Value::as_str)
            .unwrap_or("Netatmo");
        if let Some(base) = parse_module(device, station, now_epoch) {
            sensors.push(base);
        }
        if let Some(modules) = device.get("modules").and_then(Value::as_array) {
            for module in modules.iter().take(40) {
                if let Some(sensor) = parse_module(module, station, now_epoch)
                    && !sensors.iter().any(|existing| existing.id == sensor.id)
                {
                    sensors.push(sensor);
                }
            }
        }
    }
    Ok(sensors)
}

pub async fn fetch_stations(
    client_id: String,
    client_secret: String,
    refresh_token: String,
    manual: bool,
) -> Result<NetatmoSnapshot, String> {
    let _refresh_guard = crate::refresh_gate::NETATMO.enter_cloud(Duration::from_secs(300), manual).await;
    if client_id.trim().is_empty()
        || client_secret.trim().is_empty()
        || refresh_token.trim().is_empty()
    {
        return Err("Configure Netatmo client ID, client secret and refresh token".into());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| "Could not create Netatmo HTTPS client")?;
    let response = client
        .post(NETATMO_TOKEN_URL)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("refresh_token", refresh_token.as_str()),
        ])
        .send()
        .await
        .map_err(|_| "Netatmo OAuth service is unavailable")?;
    if !response.status().is_success() {
        return Err(format!(
            "Netatmo OAuth rejected the refresh token (HTTP {})",
            response.status().as_u16()
        ));
    }
    let token = limited_json(response).await?;
    let access = token
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .ok_or("Netatmo OAuth response contains no access token")?;
    let renewed = token
        .get("refresh_token")
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .unwrap_or(&refresh_token)
        .to_owned();
    let stations = match client
        .get(NETATMO_STATIONS_URL)
        .bearer_auth(access)
        .send()
        .await
    {
        Err(_) => Err("Netatmo Weather Station API is unavailable".into()),
        Ok(response) if !response.status().is_success() => Err(format!(
            "Netatmo Weather Station API returned HTTP {}",
            response.status().as_u16()
        )),
        Ok(response) => match limited_json(response).await {
            Ok(json) => parse_stations(&json, chrono::Utc::now().timestamp()),
            Err(error) => Err(error),
        },
    };
    Ok(NetatmoSnapshot {
        refresh_token: renewed,
        stations,
    })
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_'))
}
