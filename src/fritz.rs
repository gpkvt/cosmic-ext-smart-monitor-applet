use reqwest::Client;
use roxmltree::{Document, Node};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FritzReading {
    pub ain: String,
    pub name: String,
    pub power_w: i64,
    /// Whether the device actually reports watts; a missing meter is not 0 W.
    pub has_power_meter: bool,
    /// NaN when unavailable. JSON encodes NaN as null, so null must read back as NaN.
    #[serde(deserialize_with = "nan_when_null")]
    pub temperature_c: f64,
    pub humidity_percent: Option<f64>,
    pub co2_ppm: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub noise_db: Option<f64>,
    pub illuminance_lux: Option<f64>,
    pub power_state: Option<bool>,
    pub power_controllable: bool,
    pub power_toggle_allowed: bool,
}

fn nan_when_null<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    <Option<f64> as serde::Deserialize>::deserialize(deserializer).map(|value| value.unwrap_or(f64::NAN))
}

/// A validated power measurement, distinct from an unavailable meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Watts(pub(crate) i64);

impl FritzReading {
    pub(crate) fn identity(&self) -> crate::device::DeviceId {
        crate::device::DeviceId::parse(&self.ain)
    }

    pub(crate) fn measured_power(&self) -> Option<Watts> {
        self.has_power_meter.then_some(Watts(self.power_w))
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FritzInternetBandwidth {
    pub download_bits_per_second: u64,
    pub upload_bits_per_second: u64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FritzWanLinkInfo {
    pub access_type: Option<String>,
    pub physical_link_status: Option<String>,
    pub download_bits_per_second: Option<u64>,
    pub upload_bits_per_second: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FritzBoxSystemInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub product_class: Option<String>,
    pub hardware_version: Option<String>,
    pub software_version: Option<String>,
    pub uptime_seconds: Option<u64>,
    pub wan: Option<FritzWanLinkInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FritzFetchResult {
    pub readings: Vec<FritzReading>,
    pub missing_devices: Vec<(String, String)>,
    pub device_diagnostics: HashMap<String, String>,
    pub fritz_error: Option<String>,
    pub tasmota_error: Option<String>,
    pub internet_bandwidth: Option<FritzInternetBandwidth>,
    pub system_info: Option<FritzBoxSystemInfo>,
    /// Authoritative device-side daily Wh totals.
    pub native_history: Vec<FritzNativeHistory>,
}

/// Native history is sourced from FRITZ!Box, Tasmota or Kasa rather than from
/// the notebook's polling clock.
#[derive(Debug, Clone, PartialEq)]
pub struct FritzNativeHistory {
    pub ain: String,
    pub daily_wh: Vec<(chrono::NaiveDate, f64)>,
    /// Recent FRITZ!Box power history at 10-second resolution (Unix seconds, W).
    pub power_history: Vec<(i64, f64)>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FritzDevice {
    pub name: String,
    pub ain: String,
    /// None means the saved inventory predates capability discovery.
    #[serde(default)]
    pub power_meter_capability: Option<bool>,
}

pub fn default_external_temperature_ain(devices: &[FritzDevice]) -> Option<String> {
    devices
        .iter()
        .find(|device| {
            crate::device::is_fritz(&device.ain)
                && device.name.to_lowercase().contains("solar")
        })
        .map(|device| device.ain.clone())
        .filter(|ain| !normalize_ain_for_selection(ain).is_empty())
}

mod settings;
mod transport;
mod soap;
mod diagnostics;
pub use diagnostics::{collect_fritzbox_debug_dump, http_request_diagnostics};
use diagnostics::record_http_response_with_method;
use transport::{read_xml_response, authenticated_client};
use soap::{fetch_box_info, FritzSoapClient};
pub use settings::{FritzSettings, GenericHttpDevice, GraphItem, TemperatureAlertThresholds, DASHBOARD_ITEM_IDS};
pub(crate) use settings::{changed_entries, SettingsEntries};

fn validate_settings(settings: &FritzSettings, require_ain: bool) -> Result<(), String> {
    if !(settings.url.starts_with("http://") || settings.url.starts_with("https://")) {
        return Err("FRITZ!Box URL must use http:// or https://".into());
    }
    if settings.username.trim().is_empty() || settings.password.is_empty() {
        return Err("Enter the FRITZ!Box username and password".into());
    }
    if require_ain
        && settings
            .ains
            .iter()
            .all(|ain| normalize_ain_for_selection(ain).is_empty())
    {
        return Err("Select at least one FRITZ!Box device".into());
    }
    Ok(())
}

pub fn normalize_ain_for_selection(value: &str) -> String {
    crate::device::selection_key(value)
}

/// Stable, case-insensitive identity for saved device disclosure state and ordering.
pub fn canonical_device_key(value: &str) -> String {
    crate::device::DeviceId::parse(value).into_key()
}

fn find_text<'a>(document: &'a Document<'a>, tag: &str) -> Option<&'a str> {
    document
        .descendants()
        .find(|node| node.has_tag_name(tag))?
        .text()
}

fn child_text<'a>(node: Node<'a, 'a>, parent: &str, child: &str) -> Option<&'a str> {
    node.descendants()
        .find(|candidate| candidate.has_tag_name(parent))?
        .children()
        .find(|candidate| candidate.has_tag_name(child))?
        .text()
}

pub async fn discover_fritz_devices(settings: FritzSettings) -> Result<Vec<FritzDevice>, String> {
    let (client, sid) = authenticated_client(&settings).await?;
    let base = settings.url.trim_end_matches('/');
    let response = client
        .get(format!("{base}/webservices/homeautoswitch.lua"))
        .query(&[("sid", sid.as_str()), ("switchcmd", "getdevicelistinfos")])
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box device request failed: {error}"))?;
    let xml = read_xml_response(response, "FRITZ!Box device request failed").await?;
    parse_devices_xml(&xml)
}

pub async fn discover_devices(settings: FritzSettings) -> Result<Vec<FritzDevice>, String> {
    let fritz_result = if settings.fritz_enabled { discover_fritz_devices(settings.clone()).await } else { Ok(Vec::new()) };

    // Tasmota discovery is independent of FRITZ!Box availability and uses the
    // same credentials configured for the FRITZ!Box connection.
    let tasmota_result = if settings.tasmota_enabled { crate::tasmota::discover_devices(
        settings.tasmota_username.clone(),
        settings.tasmota_password.clone(),
        settings.url.clone(),
        settings.tasmota_subnet_scan,
    )
    .await } else { Ok(Vec::new()) };
    let mut devices = fritz_result.unwrap_or_default();
    if let Ok(tasmota_devices) = tasmota_result {
        devices.extend(tasmota_devices.into_iter().map(|device| FritzDevice {
            name: device.name,
            ain: device.id,
            power_meter_capability: Some(true),
        }));
    }
    let mut kasa_error = None;
    if settings.kasa_enabled {
        match crate::kasa::discover(&settings).await {
            Ok(found) => devices.extend(found),
            Err(error) => {
                crate::diagnostics::warn(format!("Kasa discovery: {error}"));
                kasa_error = Some(error);
            }
        }
    }
    devices.sort_by_key(|device| device.name.to_lowercase());
    devices.dedup_by(|left, right| {
        normalize_ain_for_selection(&left.ain) == normalize_ain_for_selection(&right.ain)
    });
    if devices.is_empty() {
        return Err(kasa_error.unwrap_or_else(|| "No compatible FRITZ!Box Smart Home, Tasmota or Kasa devices were discovered".into()));
    }
    Ok(devices)
}

fn parse_devices_xml(xml: &str) -> Result<Vec<FritzDevice>, String> {
    let document = Document::parse(xml).map_err(|error| format!("Invalid device XML: {error}"))?;
    let mut devices = Vec::new();
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("device"))
    {
        let Some(ain) = node.attribute("identifier") else {
            continue;
        };
        let has_power_meter = node.children().any(|child| child.has_tag_name("powermeter"))
            || node.attribute("functionbitmask").and_then(|value| value.parse::<u32>().ok())
                .is_some_and(|mask| mask & (1 << 7) != 0);
        let has_temperature = child_text(node, "temperature", "celsius")
            .and_then(|value| value.parse::<i64>().ok())
            .is_some()
            || child_text(node, "hkr", "tist")
                .and_then(|value| value.parse::<u16>().ok())
                .is_some_and(|value| (16..=56).contains(&value));
        let has_switch = node
            .children()
            .any(|child| child.has_tag_name("switch") || child.has_tag_name("simpleonoff"));
        let has_thermostat = node.children().any(|child| child.has_tag_name("hkr"));
        if !has_power_meter && !has_temperature && !has_switch && !has_thermostat {
            continue;
        }
        let child_name = node
            .children()
            .find(|child| child.has_tag_name("name"))
            .and_then(|child| child.text())
            .filter(|name| !name.trim().is_empty());
        let name = child_name
            .or_else(|| node.attribute("name"))
            .map(str::trim)
            .unwrap_or("Unnamed device")
            .to_string();
        devices.push(FritzDevice {
            name,
            ain: ain.to_string(),
            power_meter_capability: Some(has_power_meter),
        });
    }
    devices.sort_by_key(|device| device.name.to_lowercase());
    if devices.is_empty() {
        return Err("No supported FRITZ!Box Smart Home devices were found".into());
    }
    Ok(devices)
}

fn parse_device_reading(device: Node<'_, '_>) -> Result<FritzReading, String> {
    let ain = device
        .attribute("identifier")
        .ok_or_else(|| "Device is missing an identifier".to_string())?;
    let power_mw = child_text(device, "powermeter", "power")
        .map(|power| {
            power
                .parse::<i64>()
                .map_err(|_| format!("Device {ain} returned an invalid power measurement"))
        })
        .transpose()?;
    let temperature_c = child_text(device, "temperature", "celsius")
        .and_then(|celsius| celsius.parse::<i64>().ok())
        .map(|celsius| celsius as f64 / 10.0)
        // Thermostats can expose the current temperature in half-degree units.
        .or_else(|| {
            child_text(device, "hkr", "tist")
                .and_then(|tist| tist.parse::<u16>().ok())
                .filter(|tist| (16..=56).contains(tist))
                .map(|tist| f64::from(tist) / 2.0)
        })
        .unwrap_or(f64::NAN);
    if power_mw.is_none()
        && !temperature_c.is_finite()
        && !device.children().any(|node| {
            node.has_tag_name("switch")
                || node.has_tag_name("simpleonoff")
                || node.has_tag_name("hkr")
        })
    {
        return Err(format!("Device {ain} has no supported Smart Home readings"));
    }
    let name = device
        .children()
        .find(|child| child.has_tag_name("name"))
        .and_then(|child| child.text())
        .filter(|name| !name.trim().is_empty())
        .or_else(|| device.attribute("name"))
        .unwrap_or("FRITZ!Box device")
        .trim()
        .to_string();
    let switch_node = device.children().find(|child| child.has_tag_name("switch"));
    let power_controllable = switch_node.is_some();
    // AVM exposes the switch key lock as <switch><lock>0|1</lock>.
    // Only explicitly unlocked devices may be controlled.
    let power_toggle_allowed = switch_node
        .and_then(|switch| switch.children().find(|child| child.has_tag_name("lock")))
        .and_then(|lock| lock.text())
        .is_some_and(|lock| lock.trim() == "0");
    let power_state = child_text(device, "switch", "state")
        .or_else(|| child_text(device, "simpleonoff", "state"))
        .and_then(|state| match state.trim() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        });
    Ok(FritzReading {
        ain: ain.to_string(),
        name,
        power_w: power_mw.unwrap_or(0) / 1000,
        has_power_meter: power_mw.is_some(),
        temperature_c,
        humidity_percent: None,
        co2_ppm: None,
        pressure_hpa: None,
        noise_db: None,
        illuminance_lux: None,
        power_state,
        power_controllable,
        power_toggle_allowed,
    })
}

/// AVM AHA-HTTP `getbasicdevicestats` returns newest values first:
/// energy totals in Wh for each local calendar day.
/// Each <stats> element has its own timestamp and grid resolution.
fn parse_native_device_history(xml: &str, ain: &str) -> Result<FritzNativeHistory, String> {
    use chrono::TimeZone;

    let document = Document::parse(xml)
        .map_err(|error| format!("Invalid FRITZ!Box historical statistics: {error}"))?;
    let root = document.root_element();
    if !root.has_tag_name("devicestats") {
        return Err("FRITZ!Box returned no device statistics".into());
    }
    let mut result = FritzNativeHistory {
        ain: normalize_ain_for_selection(ain),
        daily_wh: Vec::new(),
        power_history: Vec::new(),
    };
    for actor in root.children().filter(|node| node.is_element()) {
        let is_power = actor.has_tag_name("power");
        if !is_power && !actor.has_tag_name("energy") {
            continue;
        }
        for stats in actor.children().filter(|node| node.has_tag_name("stats")) {
            let Some(grid) = stats
                .attribute("grid")
                .and_then(|value| value.parse::<i64>().ok())
            else {
                continue;
            };
            let Some(newest) = stats
                .attribute("datatime")
                .and_then(|value| value.parse::<i64>().ok())
            else {
                continue;
            };
            let Some(expected) = stats
                .attribute("count")
                .and_then(|value| value.parse::<usize>().ok())
            else {
                continue;
            };
            if expected == 0 || expected > 50_000 {
                continue;
            }
            let values: Vec<_> = stats.text().unwrap_or_default().split(',').collect();
            if values.len() != expected {
                continue;
            }
            if is_power {
                if grid != 10 { continue; }
                for (index, value) in values.into_iter().enumerate() {
                    let Some(timestamp) = newest.checked_sub(index as i64 * grid) else { break; };
                    if let Ok(raw) = value.trim().parse::<f64>() && raw.is_finite() {
                        // AHA statistics power units are hundredths of a watt.
                        result.power_history.push((timestamp.div_euclid(grid) * grid, raw / 100.0));
                    }
                }
            } else if grid == 86_400 {
                let Some(latest_day) = chrono::Local
                    .timestamp_opt(newest, 0)
                    .single()
                    .map(|timestamp| timestamp.date_naive())
                else {
                    continue;
                };
                for (index, value) in values.into_iter().enumerate() {
                    let Some(day) = latest_day.checked_sub_days(chrono::Days::new(index as u64))
                    else {
                        break;
                    };
                    if let Ok(wh) = value.trim().parse::<f64>()
                        && wh.is_finite() && wh >= 0.0
                    {
                        result.daily_wh.push((day, wh));
                    }
                }
            }
        }
    }
    result.power_history.sort_unstable_by_key(|(at, _)| *at);
    result.power_history.dedup_by_key(|(at, _)| *at);
    result.daily_wh.sort_unstable_by_key(|(day, _)| *day);
    result.daily_wh.dedup_by_key(|(day, _)| *day);
    Ok(result)
}

async fn fetch_native_device_history(
    client: &Client,
    base: &str,
    sid: &str,
    ain: &str,
) -> Result<FritzNativeHistory, String> {
    let response = client
        .get(format!("{base}/webservices/homeautoswitch.lua"))
        .query(&[("sid", sid), ("switchcmd", "getbasicdevicestats"), ("ain", ain)])
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box history request failed: {error}"))?;
    let xml = read_xml_response(response, "FRITZ!Box history request failed").await?;
    parse_native_device_history(&xml, ain)
}

async fn fetch_device_list_xml(client: &Client, base: &str, sid: &str) -> Result<String, String> {
    let response = client
        .get(format!("{base}/webservices/homeautoswitch.lua"))
        .query(&[("sid", sid), ("switchcmd", "getdevicelistinfos")])
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box device request failed: {error}"))?;
    read_xml_response(response, "FRITZ!Box device request failed").await
}

fn parse_switch_state_response(body: &str) -> Option<bool> {
    match body.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn switch_command_response_matches(body: &str, on: bool) -> bool {
    body.trim() == if on { "1" } else { "0" }
}

async fn fetch_switch_state(
    client: &Client,
    base: &str,
    sid: &str,
    ain: &str,
) -> Result<Option<bool>, String> {
    let response = client
        .get(format!("{base}/webservices/homeautoswitch.lua"))
        .query(&[("sid", sid), ("switchcmd", "getswitchstate"), ("ain", ain)])
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box switch-state request failed: {}", error.without_url()))?;
    let body = read_xml_response(response, "FRITZ!Box switch-state request failed").await?;
    Ok(parse_switch_state_response(&body))
}

fn parse_fetch_result_xml(xml: &str, selected_ains: &[String]) -> Result<FritzFetchResult, String> {
    let document = Document::parse(xml).map_err(|error| format!("Invalid device XML: {error}"))?;
    // Parse the returned document exactly once, regardless of how many
    // devices are selected. Bad individual readings stay on the missing list.
    let mut devices_by_key: HashMap<String, Node<'_, '_>> = HashMap::new();
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("device"))
    {
        if let Some(ain) = node.attribute("identifier") {
            let key = normalize_ain_for_selection(ain);
            if !key.is_empty() {
                devices_by_key.entry(key).or_insert(node);
            }
        }
    }
    let mut readings = Vec::new();
    let mut missing_devices = Vec::new();
    let mut device_diagnostics = HashMap::new();
    for ain in selected_ains {
        let key = normalize_ain_for_selection(ain);
        let parsed = devices_by_key.get(&key)
            .ok_or_else(|| "Device absent from FRITZ!Box API response".to_owned())
            .and_then(|node| parse_device_reading(*node));
        match parsed {
            Ok(reading) => readings.push(reading),
            Err(error) => {
            let name = devices_by_key
                .get(&key)
                .and_then(|node| {
                    node.children()
                        .find(|child| child.has_tag_name("name"))
                        .and_then(|child| child.text())
                        .or_else(|| node.attribute("name"))
                })
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(ain)
                .to_string();
            device_diagnostics.insert(key, error);
            missing_devices.push((ain.clone(), name));
            }
        }
    }
    // Keep an empty reading set when every selected device is missing. The
    // app layer uses missing_devices to notify once per outage and displays
    // the existing connection/error state without retaining stale readings.
    Ok(FritzFetchResult {
        readings,
        missing_devices,
        device_diagnostics,
        fritz_error: None,
        tasmota_error: None,
        internet_bandwidth: None,
        system_info: None,
        native_history: Vec::new(),
    })
}

// The refresh gate serializes device polling; cache slow router metadata separately.
static ROUTER_INFO_CACHE: std::sync::LazyLock<tokio::sync::Mutex<Option<(String, Instant, FritzBoxSystemInfo)>>> =
    std::sync::LazyLock::new(|| tokio::sync::Mutex::new(None));

pub async fn fetch_fritz_data(manual: bool) -> Result<FritzFetchResult, String> {
    fetch_fritz_data_inner(manual, true, |_| {}).await
}

/// The diagnostic scan has just refreshed the address cache. Do not scan twice.
pub async fn fetch_after_tasmota_discovery() -> Result<FritzFetchResult, String> {
    fetch_fritz_data_inner(true, false, |_| {}).await
}

pub async fn fetch_fritz_progressive(progress: impl Fn(&[FritzReading]) + Send + Sync) -> Result<FritzFetchResult, String> {
    fetch_fritz_data_inner(false, true, progress).await
}

async fn fetch_fritz_data_inner(manual: bool, recover_tasmota: bool, progress: impl Fn(&[FritzReading]) + Send + Sync) -> Result<FritzFetchResult, String> {
    let _refresh_guard = crate::refresh_gate::FRITZ.enter_device(Duration::from_secs(10), manual).await;
    let settings = FritzSettings::load()?;
    let selected_ains = settings.ains.clone();
    let selected_kasa: Vec<_> = selected_ains.iter().filter(|id| settings.kasa_enabled && crate::device::is_kasa(id)).cloned().collect();
    let selected_tasmota: Vec<_> = selected_ains.iter().filter(|id| settings.tasmota_enabled && crate::device::is_tasmota(id)).cloned().collect();
    let selected_fritz: Vec<_> = selected_ains.iter().filter(|id| settings.fritz_enabled && crate::device::is_fritz(id)).cloned().collect();
    let selected_generic: Vec<_> = selected_ains.iter().filter(|id| settings.generic_http_enabled && crate::device::is_generic_http(id)).cloned().collect();
    let selected_home_assistant: Vec<_> = selected_ains.iter().filter(|id| settings.home_assistant_enabled && crate::device::is_home_assistant(id)).cloned().collect();
    let selected_mqtt: Vec<_> = selected_ains.iter().filter(|id| settings.mqtt_enabled && crate::device::is_mqtt(id)).cloned().collect();
    crate::mqtt::configure(&settings);
    // Preserve the first configured position and existing case-sensitive
    // selection keys while avoiding repeated normalization during polling.
    let mut selected_positions = std::collections::HashMap::new();
    for (position, id) in selected_ains.iter().enumerate() {
        selected_positions.entry(normalize_ain_for_selection(id)).or_insert(position);
    }
    if !selected_home_assistant.is_empty() {
        selected_positions.entry(normalize_ain_for_selection(crate::home_assistant::DEVICE_ID_KEY)).or_insert(selected_ains.len());
    }
    if !selected_mqtt.is_empty() {
        selected_positions.entry(normalize_ain_for_selection(crate::mqtt::DEVICE_ID_KEY)).or_insert(selected_ains.len());
    }

    crate::diagnostics::debug(format!(
        "reading refresh started (FRITZ: {}, Tasmota: {})",
        selected_fritz.len(),
        selected_tasmota.len()
    ));
    let empty_result = || FritzFetchResult {
        readings: Vec::new(),
        missing_devices: Vec::new(),
        device_diagnostics: HashMap::new(),
        fritz_error: None,
        tasmota_error: None,
        internet_bandwidth: None,
        system_info: None,
        native_history: Vec::new(),
    };
    if !selected_fritz.is_empty() {
        validate_settings(&settings, true)?;
    } else if selected_tasmota.is_empty() && selected_kasa.is_empty() && selected_generic.is_empty() && selected_home_assistant.is_empty() && selected_mqtt.is_empty() {
        if selected_ains.is_empty() {
            return Err("Select at least one device to monitor".into());
        }
        return Ok(empty_result());
    }
    let (mut result, tasmota, kasa) = tokio::join!(
        async {
            let mut result = empty_result();
            let mut fritz_error = None;
            if !selected_fritz.is_empty() {
                let fritz_result = async {
                    let (client, sid) = authenticated_client(&settings).await?;
                    let base = settings.url.trim_end_matches('/');
                    let mut devices_xml = fetch_device_list_xml(&client, base, &sid).await;
                    // Retry transport failures as well as absent individual readings.
                    for _retry in 1..3 {
                        if devices_xml.is_ok() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(350)).await;
                        devices_xml = fetch_device_list_xml(&client, base, &sid).await;
                    }
                    let mut fetched = parse_fetch_result_xml(&devices_xml?, &selected_fritz)?;
                    crate::diagnostics::debug(format!(
                        "FRITZ device list parsed (readings: {}, missing: {})",
                        fetched.readings.len(),
                        fetched.missing_devices.len()
                    ));
                    // Re-read only absent devices (two retries after the first check).
                    // Healthy readings remain valid even if a subsequent request fails.
                    for _retry in 1..3 {
                        if fetched.missing_devices.is_empty() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(350)).await;
                        if let Ok(xml) = fetch_device_list_xml(&client, base, &sid).await {
                            let absent_ids: Vec<String> = fetched
                                .missing_devices
                                .iter()
                                .map(|(ain, _)| ain.clone())
                                .collect();
                            if let Ok(retried) = parse_fetch_result_xml(&xml, &absent_ids) {
                                for id in &absent_ids {
                                    fetched.device_diagnostics.remove(&normalize_ain_for_selection(id));
                                }
                                fetched.device_diagnostics.extend(retried.device_diagnostics);
                                fetched.readings.extend(retried.readings);
                                fetched.missing_devices = retried.missing_devices;
                            }
                        }
                    }
                    // The router retains measurements while the notebook is asleep.
                    // Fetch per-device history independently; unsupported devices
                    // must not block fresh readings or the other devices' statistics.
                    let (histories, (device_info, wan_info), states) = tokio::join!(
                        async { futures::future::join_all(
                        fetched
                            .readings
                            .iter()
                            .filter(|reading| reading.has_power_meter)
                            .map(|reading| async {
                                tokio::time::timeout(
                                    Duration::from_secs(5),
                                    fetch_native_device_history(&client, base, &sid, &reading.ain),
                                )
                                .await
                            }),
                    )
                    .await },
                        async { crate::diagnostics::debug("loading FRITZ system and WAN device information");
                    let soap = FritzSoapClient::new(&client, &settings).await;
                    tokio::join!(
                        async {
                            let cache_key = format!("{}:{}", settings.url, settings.username);
                            let mut cache = ROUTER_INFO_CACHE.lock().await;
                            if !manual {
                                if let Some((key, fetched_at, info)) = cache.as_ref() {
                                    if key == &cache_key && fetched_at.elapsed() < crate::monitoring::cloud_refresh_delay(settings.router_info_refresh_interval_minutes) {
                                        return Some(info.clone());
                                    }
                                }
                            }
                            let mut info = tokio::time::timeout(Duration::from_secs(6), soap.device_info()).await.ok().flatten();
                            if info.as_ref().is_none_or(|value| value.model.is_none() || value.software_version.is_none()) {
                                let fallback = tokio::time::timeout(Duration::from_secs(3), fetch_box_info(&client, base)).await.ok().flatten();
                                if let Some(fallback) = fallback {
                                    if let Some(current) = info.as_mut() {
                                        current.model = current.model.take().or(fallback.model);
                                        current.software_version = current.software_version.take().or(fallback.software_version);
                                    } else {
                                        info = Some(fallback);
                                    }
                                }
                            }
                            if info.as_ref().is_none_or(|value| value.uptime_seconds.is_none()) {
                                crate::diagnostics::debug("FRITZ DeviceInfo did not provide router uptime; no uptime inferred");
                            }
                            if let Some(info) = &info {
                                *cache = Some((cache_key, Instant::now(), info.clone()));
                            } else {
                                *cache = None;
                            }
                            info
                        },
                        tokio::time::timeout(Duration::from_secs(6), soap.wan_info()),
                    ) },
                        async { futures::future::join_all(fetched.readings.iter().map(|reading| async {
                        if reading.power_controllable {
                            fetch_switch_state(&client, base, &sid, &reading.ain).await
                        } else {
                            Ok(None)
                        }
                    }))
                    .await },
                    );
                    fetched.native_history = histories
                        .into_iter()
                        .filter_map(|result| result.ok().and_then(Result::ok))
                        .collect();
                    let wan_info = wan_info.ok().flatten();
                    crate::diagnostics::debug("FRITZ system and WAN information request finished");
                    fetched.internet_bandwidth = wan_info.as_ref().and_then(|wan| {
                        Some(FritzInternetBandwidth {
                            download_bits_per_second: wan.download_bits_per_second?,
                            upload_bits_per_second: wan.upload_bits_per_second?,
                        })
                    });
                    fetched.system_info = match (device_info, wan_info) {
                        (Some(mut info), wan) => {
                            info.wan = wan;
                            Some(info)
                        }
                        (None, Some(wan)) => Some(FritzBoxSystemInfo {
                            manufacturer: None,
                            model: None,
                            product_class: None,
                            hardware_version: None,
                            software_version: None,
                            uptime_seconds: None,
                            wan: Some(wan),
                        }),
                        (None, None) => None,
                    };
                    for (reading, state) in fetched.readings.iter_mut().zip(states) {
                        if reading.power_controllable {
                            if let Err(error) = &state {
                                fetched.device_diagnostics.insert(normalize_ain_for_selection(&reading.ain), error.clone());
                            }
                            reading.power_state = state.unwrap_or(None);
                        }
                    }
                    Ok::<FritzFetchResult, String>(fetched)
                }
                .await;
                match fritz_result {
                    Ok(fetched) => result = fetched,
                    Err(error) => {
                        crate::diagnostics::warn("FRITZ device request failed; see applet diagnostics");
                        fritz_error = Some(error);
                    }
                }
            }
            result.fritz_error = fritz_error;
            progress(&result.readings);
            result
        },
        async {
            let mut result = empty_result();
            if !selected_tasmota.is_empty() {
                // Periodic discovery also refreshes healthy address mappings after DHCP changes.
                let scanned = if recover_tasmota && settings.tasmota_subnet_scan {
                    match crate::tasmota::refresh_subnet_if_due(
                        settings.tasmota_username.clone(), settings.tasmota_password.clone(), settings.url.clone(),
                    ).await {
                        Ok(scanned) => scanned,
                        Err(error) => {
                            crate::diagnostics::warn(format!("Periodic Tasmota discovery: {error}"));
                            true
                        }
                    }
                } else { false };
                let wanted: HashSet<_> = selected_tasmota.iter()
                    .map(|id| crate::device::DeviceId::parse(id)).collect();
                let devices: Vec<_> = crate::tasmota::known_devices().into_iter()
                    .filter(|device| wanted.contains(&crate::device::DeviceId::parse(&device.id)))
                    .collect();
                let (mut readings, errors) = crate::tasmota::fetch_readings(
                    &devices, &settings.tasmota_username, &settings.tasmota_password,
                ).await;
                let mut errors: HashMap<_, _> = errors.into_iter()
                    .map(|(id, name, error)| (crate::device::DeviceId::parse(&id), (name, error)))
                    .collect();
                let mut unresolved = wanted.clone();
                for reading in &readings {
                    unresolved.remove(&crate::device::DeviceId::parse(&reading.id));
                }
                if recover_tasmota && !scanned && !unresolved.is_empty() {
                    match crate::tasmota::refresh_addresses_for_recovery(
                        settings.tasmota_username.clone(),
                        settings.tasmota_password.clone(),
                        settings.url.clone(),
                        settings.tasmota_subnet_scan,
                        manual,
                    ).await {
                        Ok(discovered) => {
                            let retry: Vec<_> = discovered.into_iter().filter(|device| {
                                unresolved.contains(&crate::device::DeviceId::parse(&device.id))
                            }).collect();
                            if !retry.is_empty() {
                                let (recovered, failures) = crate::tasmota::fetch_readings(
                                    &retry, &settings.tasmota_username, &settings.tasmota_password,
                                ).await;
                                for reading in &recovered {
                                    let id = crate::device::DeviceId::parse(&reading.id);
                                    unresolved.remove(&id);
                                    errors.remove(&id);
                                }
                                readings.extend(recovered);
                                errors.extend(failures.into_iter().map(|(id, name, error)| {
                                    (crate::device::DeviceId::parse(&id), (name, error))
                                }));
                            }
                        }
                        Err(error) => {
                            result.tasmota_error = Some(error);
                        }
                    }
                }
                for reading in readings {
                    if let Some(date) = reading.energy_date {
                        let mut daily_wh = Vec::new();
                        if let Some(value) = reading.energy_today_wh {
                            daily_wh.push((date, value));
                        }
                        if let Some(previous) = date.pred_opt()
                            && let Some(value) = reading.energy_yesterday_wh
                        {
                            daily_wh.push((previous, value));
                        }
                        if !daily_wh.is_empty() {
                            result.native_history.push(FritzNativeHistory {
                                ain: normalize_ain_for_selection(&reading.id),
                                daily_wh,
                                power_history: Vec::new(),
                            });
                        }
                    }
                    result.readings.push(FritzReading {
                        ain: reading.id,
                        name: reading.name,
                        power_w: reading.power_w,
                        has_power_meter: true,
                        temperature_c: f64::NAN,
                        humidity_percent: None,
                        co2_ppm: None,
                        pressure_hpa: None,
                        noise_db: None,
                        illuminance_lux: None,
                        power_state: reading.power_state,
                        power_controllable: true,
                        power_toggle_allowed: true,
                    });
                }
                for ain in &selected_tasmota {
                    let id = crate::device::DeviceId::parse(ain);
                    if !unresolved.contains(&id) { continue; }
                    if let Some((name, error)) = errors.remove(&id) {
                        result.device_diagnostics.insert(normalize_ain_for_selection(ain), error);
                        result.missing_devices.push((ain.clone(), name));
                    } else {
                        // A missing address is not proof of an offline device.
                        result.device_diagnostics.insert(normalize_ain_for_selection(ain),
                            "Device absent from Tasmota address cache".into());
                        if result.tasmota_error.is_none() {
                            result.tasmota_error = Some("Could not resolve all selected Tasmota device addresses".into());
                        }
                    }
                }
            }
            progress(&result.readings);
            result
        },
        async {
            let mut result = empty_result();
            if !selected_kasa.is_empty() {
                let kasa_result = if settings.kasa_enabled {
                    crate::kasa::fetch(&settings, &selected_kasa, manual).await
                } else { Err("Kasa is disabled".into()) };
                let errors = match kasa_result {
                    Ok((readings, history, errors)) => {
                        result.readings.extend(readings);
                        result.native_history.extend(history);
                        errors
                    }
                    Err(error) => selected_kasa.iter().map(|id| (id.clone(), error.clone())).collect(),
                };
                for id in &selected_kasa {
                    if result.readings.iter().any(|reading| reading.ain == *id) { continue; }
                    let name = settings.known_devices.iter().find(|device| device.ain == *id)
                        .map(|device| device.name.clone()).unwrap_or_else(|| id.clone());
                    let error = errors.get(id).cloned().unwrap_or_else(|| "Kasa device unavailable".into());
                    result.device_diagnostics.insert(normalize_ain_for_selection(id), error);
                    result.missing_devices.push((id.clone(), name));
                }
            }
            progress(&result.readings);
            result
        },
    );
    for provider in [tasmota, kasa] {
        result.readings.extend(provider.readings);
        result.missing_devices.extend(provider.missing_devices);
        result.device_diagnostics.extend(provider.device_diagnostics);
        result.native_history.extend(provider.native_history);
        if provider.tasmota_error.is_some() {
            result.tasmota_error = provider.tasmota_error;
        }
    }
    if !selected_generic.is_empty() {
        let devices = settings.generic_http_devices.clone();
        for device in devices.into_iter().filter(|device| device.enabled && !device.url.trim().is_empty()) {
            let id = device.device_id();
            if !selected_generic.iter().any(|selected| normalize_ain_for_selection(selected) == normalize_ain_for_selection(&id))
 {
                continue;
            }
            match crate::generic_http::fetch_device(&device).await {
                Ok(reading) => result.readings.push(reading),
                Err(error) => {
                    crate::diagnostics::warn(format!("Generic HTTP device refresh failed: {error}"));
                    let name = if device.name.trim().is_empty() { "Generic HTTP device".to_owned() } else { device.name.trim().to_owned() };
                    result.device_diagnostics.insert(normalize_ain_for_selection(&id), error);
                    result.missing_devices.push((id, name));
                }
            }
        }
    }
    if !selected_home_assistant.is_empty() && crate::home_assistant::configured(&settings) {
        match crate::home_assistant::fetch(&settings).await {
            Ok(reading) => result.readings.push(reading),
            Err(error) => {
                crate::diagnostics::warn(format!("Home Assistant refresh failed: {error}"));
                let id = crate::home_assistant::DEVICE_ID_KEY.to_owned();
                result.device_diagnostics.insert(normalize_ain_for_selection(&id), error);
                result.missing_devices.push((id, "Home Assistant".into()));
            }
        }
    }
    if !selected_mqtt.is_empty() && crate::mqtt::configured(&settings) {
        match crate::mqtt::reading(&settings) {
            Ok(reading) => result.readings.push(reading),
            Err(error) => {
                let id = crate::mqtt::DEVICE_ID_KEY.to_owned();
                result.device_diagnostics.insert(normalize_ain_for_selection(&id), error);
                let name = if settings.mqtt_name.trim().is_empty() { "MQTT sensors" } else { settings.mqtt_name.trim() };
                result.missing_devices.push((id, name.to_owned()));
            }
        }
    }
    let fritz_error = result.fritz_error.clone();
    if let Some(error) = fritz_error.as_ref()
        && !result.readings.is_empty()
        && !selected_fritz.is_empty()
    {
        // A router-level error must not be mistaken for a confirmed device
        // outage. Keep the Tasmota readings, and report the router separately.
        crate::diagnostics::warn(format!("FRITZ!Box readings unavailable: {error}"));
    }

    if result.readings.is_empty()
        && result.tasmota_error.is_none()
        && !result.missing_devices.iter().any(|(ain, _)| {
            selected_positions.contains_key(&normalize_ain_for_selection(ain))
        })
    {
        return Err(
            fritz_error.unwrap_or_else(|| "No selected devices returned usable readings".into())
        );
    }
    result.readings.sort_by_key(|reading| {
        selected_positions
            .get(&normalize_ain_for_selection(&reading.ain))
            .copied()
            .unwrap_or(usize::MAX)
    });
    crate::diagnostics::debug(format!(
        "device refresh completed (readings: {}, missing: {})",
        result.readings.len(),
        result.missing_devices.len()
    ));
    Ok(result)
}

pub async fn set_device_power(ain: String, on: bool) -> Result<(), String> {
    if crate::device::is_kasa(&ain) {
        let settings = FritzSettings::load()?;
        return crate::kasa::set_power(&settings, ain, on).await;
    }
    if crate::device::is_tasmota(&ain) {
        let settings = FritzSettings::load()?;
        return crate::tasmota::set_power(&ain, on, &settings).await;
    }

    let settings = FritzSettings::load()?;
    validate_settings(&settings, false)?;
    let (client, sid) = authenticated_client(&settings).await?;
    let base = settings.url.trim_end_matches('/');
    let command = if on { "setswitchon" } else { "setswitchoff" };
    let response = client
        .get(format!("{base}/webservices/homeautoswitch.lua"))
        .query(&[
            ("sid", sid.as_str()),
            ("switchcmd", command),
            ("ain", ain.as_str()),
        ])
        .send()
        .await
        .map_err(|error| format!("FRITZ!Box power command failed: {error}"))?;
    let body = read_xml_response(response, "FRITZ!Box power command failed").await?;
    if !switch_command_response_matches(&body, on) {
        return Err(format!(
            "FRITZ!Box rejected the power command: {}",
            body.trim()
        ));
    }

    let deadline = Instant::now() + Duration::from_secs(30);
    let mut last_error = None;
    while Instant::now() < deadline {
        match fetch_switch_state(&client, base, &sid, &ain).await {
            Ok(Some(state)) if state == on => return Ok(()),
            Ok(_) => {}
            Err(error) => last_error = Some(error),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(match last_error {
        Some(error) => format!(
            "Timed out waiting for the device to turn {} (last check: {error})",
            if on { "on" } else { "off" }
        ),
        None => format!(
            "Timed out waiting for the device to turn {}",
            if on { "on" } else { "off" }
        ),
    })
}
