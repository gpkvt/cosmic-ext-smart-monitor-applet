//! Read-only client connection to a headless monitor instance.
use crate::fritz::{FritzBoxSystemInfo, FritzDevice, FritzInternetBandwidth, FritzReading};
use crate::hue::{HueLight, HueSensor};
use crate::netatmo::NetatmoSensor;
use crate::weather::WeatherData;
use std::sync::OnceLock;
use std::time::Duration;

static CLIENT_URL: OnceLock<String> = OnceLock::new();
static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub fn set_client_url(url: String) {
    let _ = CLIENT_URL.set(url);
}

pub fn normalize_client_url(value: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(value.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || parsed.path() != "/"
    {
        return None;
    }
    Some(value.trim().trim_end_matches('/').to_owned())
}

pub fn client_url() -> Option<&'static str> {
    CLIENT_URL.get().map(String::as_str)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub timestamp: i64,
    pub devices: Vec<FritzReading>,
    pub known_devices: Vec<FritzDevice>,
    pub ains: Vec<String>,
    pub input_ains: Vec<String>,
    pub hue_lights: Vec<HueLight>,
    pub hue_sensors: Vec<HueSensor>,
    pub blink_cameras: Vec<crate::blink::BlinkCamera>,
    pub blink_up: bool,
    pub netatmo_sensors: Vec<NetatmoSensor>,
    pub weather: Option<WeatherData>,
    pub weather_enabled: bool,
    pub blink_enabled: bool,
    pub weather_temperature_ain: String,
    pub outdoor_temperature_devices: Vec<String>,
    pub bandwidth: Option<FritzInternetBandwidth>,
    pub router: Option<FritzBoxSystemInfo>,
    pub fritz_error: bool,
    pub hue_error: bool,
    pub netatmo_error: bool,
    pub weather_error: bool,
}

pub async fn fetch_snapshot(base_url: String) -> Result<Snapshot, String> {
    let url = format!("{}/snapshot", base_url.trim_end_matches('/'));
    let client = HTTP_CLIENT.get_or_init(reqwest::Client::new);
    let response = client.get(url).timeout(Duration::from_secs(5)).send().await
        .map_err(|error| format!("Cannot reach headless monitor: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("Headless monitor returned HTTP {}", response.status()));
    }
    const MAX_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024;
    if response.content_length().is_some_and(|length| length > MAX_SNAPSHOT_BYTES as u64) {
        return Err("Headless snapshot exceeds the 4 MiB limit".into());
    }
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await
        .map_err(|_| "Cannot read headless snapshot")?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_SNAPSHOT_BYTES {
            return Err("Headless snapshot exceeds the 4 MiB limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| "Headless monitor returned an invalid snapshot".into())
}
