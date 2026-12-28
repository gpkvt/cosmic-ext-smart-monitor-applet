//! Local Philips Hue Bridge (CLIP v2) integration.
//!
//! Hue light resources expose on/off state, not measured watts. Keep them
//! separate from FRITZ!/Tasmota metering and never manufacture power samples.
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    net::IpAddr,
    time::{Duration, Instant},
};

use mdns_sd::{ServiceDaemon, ServiceEvent};

use reqwest::Client;
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HueLight {
    pub id: String,
    pub name: String,
    /// None means the bridge did not return a usable live state.
    pub on: Option<bool>,
    pub brightness: Option<f64>,
    pub color_supported: bool,
    pub color_xy: Option<(f64, f64)>,
    pub reachable: bool,
}

/// Measurements and motion-service state published by Hue sensors.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HueSensor {
    /// Stable physical Hue device resource ID (not a power meter AIN).
    pub id: String,
    pub name: String,
    pub temperature_c: Option<f64>,
    pub illuminance_lux: Option<f64>,
    pub motion: Option<bool>,
    /// CLIP motion service ID, distinct from the physical device ID.
    pub motion_id: Option<String>,
    pub motion_enabled: Option<bool>,
    pub reachable: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct HueSnapshot {
    pub lights: Vec<HueLight>,
    pub sensors: Vec<HueSensor>,
    /// Partial failures must not hide working light switches.
    pub sensor_warning: Option<String>,
}

fn is_local_bridge_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_loopback(),
    }
}

fn bridge_origin(address: &str) -> Result<String, String> {
    let ip: IpAddr = address
        .trim()
        .parse()
        .map_err(|_| "Enter the Hue Bridge's local IP address (without http:// or a port)")?;
    if !is_local_bridge_ip(ip) {
        return Err("Only a private or link-local Hue Bridge IP address is supported".into());
    }
    Ok(match ip {
        IpAddr::V4(ip) => format!("https://{ip}"),
        IpAddr::V6(ip) => format!("https://[{ip}]"),
    })
}

/// Prefer an IPv4 address per discovered bridge; avoid listing every interface
/// or accidentally returning an Internet-facing address from untrusted mDNS.
fn local_service_address(addresses: impl IntoIterator<Item = IpAddr>) -> Option<String> {
    let mut addresses: Vec<_> = addresses
        .into_iter()
        .filter(|ip| is_local_bridge_ip(*ip))
        .collect();
    addresses.sort_by_key(|ip| (matches!(ip, IpAddr::V6(_)), ip.to_string()));
    addresses.first().map(ToString::to_string)
}

fn discover_bridges_mdns(duration: Duration) -> Result<Vec<String>, String> {
    let daemon = ServiceDaemon::new()
        .map_err(|error| format!("Cannot start Hue mDNS discovery: {error}"))?;
    let service_type = "_hue._tcp.local.";
    let receiver = daemon
        .browse(service_type)
        .map_err(|error| format!("Cannot browse for Hue Bridges: {error}"))?;
    let deadline = Instant::now() + duration;
    let mut addresses = BTreeSet::new();
    while Instant::now() < deadline {
        let timeout = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(250));
        if let Ok(ServiceEvent::ServiceResolved(service)) = receiver.recv_timeout(timeout)
            && let Some(ip) = local_service_address(
                service
                    .get_addresses()
                    .iter()
                    .map(|address| address.to_ip_addr()),
            )
        {
            addresses.insert(ip);
        }
    }
    let _ = daemon.stop_browse(service_type);
    let _ = daemon.shutdown();
    Ok(addresses.into_iter().collect())
}

/// Local-only discovery: no Hue cloud request, FRITZ!Box subnet sweep or
/// UI-thread blocking.
pub async fn discover_bridges() -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(|| discover_bridges_mdns(Duration::from_secs(5)))
        .await
        .map_err(|error| format!("Hue Bridge discovery task failed: {error}"))?
}

fn resource_id_valid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn client() -> Result<Client, String> {
    // Bridge certificates are signed by the Hue-specific CA and use the
    // bridge ID, not its IP, as their hostname. A narrowly scoped local
    // client is used for pairing and CLIP v2 traffic only; the standard
    // FRITZ!Box and weather clients keep normal TLS validation.
    Client::builder()
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(4))
        // Do not let environment proxies or redirects forward the API key
        // outside the explicitly configured local bridge.
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|error| format!("Cannot configure the Hue Bridge connection: {error}"))
}

fn api_errors(value: &Value) -> Result<(), String> {
    if let Some(errors) = value.get("errors").and_then(Value::as_array)
        && let Some(error) = errors.first()
    {
        let description = error
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("the Hue Bridge rejected the request");
        return Err(format!("Hue Bridge: {description}"));
    }
    Ok(())
}

fn parse_pairing(value: &Value) -> Result<String, String> {
    let entry = value
        .as_array()
        .and_then(|entries| entries.first())
        .ok_or("Unexpected Hue Bridge pairing response")?;
    if let Some(username) = entry
        .get("success")
        .and_then(|success| success.get("username"))
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty())
    {
        return Ok(username.to_string());
    }
    let error = entry
        .get("error")
        .and_then(|error| error.get("description"))
        .and_then(Value::as_str)
        .unwrap_or("Pairing failed; press the link button on the bridge and retry");
    Err(format!("Hue Bridge: {error}"))
}

fn parse_lights(
    light_response: &Value,
    device_response: &Value,
    connectivity_response: Option<&Value>,
) -> Result<Vec<HueLight>, String> {
    api_errors(light_response)?;
    api_errors(device_response)?;
    let data = light_response
        .get("data")
        .and_then(Value::as_array)
        .ok_or("Hue Bridge returned an invalid light inventory")?;
    let device_names: HashMap<&str, &str> = device_response
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|device| {
            Some((
                device.get("id")?.as_str()?,
                device.get("metadata")?.get("name")?.as_str()?,
            ))
        })
        .collect();
    let connectivity: HashMap<&str, bool> = connectivity_response
        .and_then(|value| value.get("data"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|resource| {
            Some((
                resource.get("owner")?.get("rid")?.as_str()?,
                resource.get("status")?.as_str()? == "connected",
            ))
        })
        .collect();

    let mut lights = Vec::new();
    for resource in data {
        let Some(id) = resource.get("id").and_then(Value::as_str) else {
            continue;
        };
        if !resource_id_valid(id) {
            continue;
        }
        let owner = resource
            .get("owner")
            .and_then(|owner| owner.get("rid"))
            .and_then(Value::as_str);
        let name = owner
            .and_then(|owner| device_names.get(owner).copied())
            .or_else(|| {
                resource
                    .get("metadata")
                    .and_then(|metadata| metadata.get("name"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("Hue light");
        let reachable = owner
            .and_then(|owner| connectivity.get(owner).copied())
            .unwrap_or(true);
        let on = resource
            .get("on")
            .and_then(|on| on.get("on"))
            .and_then(Value::as_bool)
            .filter(|_| reachable);
        lights.push(HueLight {
            id: id.to_string(),
            name: name.to_string(),
            on,
            brightness: resource.pointer("/dimming/brightness").and_then(Value::as_f64).filter(|v| v.is_finite()),
            color_supported: resource.pointer("/color/xy").is_some(),
            color_xy: resource.pointer("/color/xy").and_then(|xy| Some((xy.get("x")?.as_f64()?, xy.get("y")?.as_f64()?))),
            reachable,
        });
    }
    lights.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(lights)
}

/// Hue CLIP v2 encodes illuminance logarithmically:
/// level = 10000 * log10(lux) + 1, not a raw lux value.
fn light_level_to_lux(raw: f64) -> Option<f64> {
    if !raw.is_finite() || raw < 0.0 {
        return None;
    }
    let lux = 10.0_f64.powf((raw - 1.0) / 10_000.0);
    lux.is_finite().then_some(lux)
}

fn valid_sensor_feature(resource: &Value, feature: &str, valid: &str, report_path: &str) -> bool {
    resource.get("enabled").and_then(Value::as_bool) != Some(false)
        // New CLIP v2 report data supersedes the deprecated validity flag.
        && (resource.pointer(report_path).is_some()
            || resource
                .get(feature)
                .and_then(|feature| feature.get(valid))
                .and_then(Value::as_bool)
                != Some(false))
}

/// Join separate temperature, light-level, and motion service resources by
/// their owner device ID. Do not report disabled, invalid, or offline values.
fn parse_sensors(
    temperature_response: Option<&Value>,
    light_response: Option<&Value>,
    motion_response: Option<&Value>,
    device_response: &Value,
    connectivity_response: Option<&Value>,
) -> Vec<HueSensor> {
    let names: HashMap<&str, &str> = device_response
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|device| {
            Some((
                device.get("id")?.as_str()?,
                device.get("metadata")?.get("name")?.as_str()?,
            ))
        })
        .collect();
    let connectivity: HashMap<&str, bool> = connectivity_response
        .and_then(|value| value.get("data"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|resource| {
            Some((
                resource.get("owner")?.get("rid")?.as_str()?,
                resource.get("status")?.as_str()? == "connected",
            ))
        })
        .collect();
    let mut sensors: BTreeMap<String, HueSensor> = BTreeMap::new();
    for (kind, response) in [
        ("temperature", temperature_response),
        ("light_level", light_response),
        ("motion", motion_response),
    ] {
        for resource in response
            .and_then(|value| value.get("data"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(owner) = resource
                .get("owner")
                .and_then(|owner| owner.get("rid"))
                .and_then(Value::as_str)
                .filter(|id| resource_id_valid(id))
            else {
                continue;
            };
            let reachable = connectivity.get(owner).copied().unwrap_or(true);
            let item = sensors
                .entry(owner.to_string())
                .or_insert_with(|| HueSensor {
                    id: owner.to_string(),
                    name: names
                        .get(owner)
                        .copied()
                        .unwrap_or("Hue sensor")
                        .to_string(),
                    temperature_c: None,
                    illuminance_lux: None,
                    motion: None,
                    motion_id: None,
                    motion_enabled: None,
                    reachable,
                    diagnostics: Vec::new(),
                });
            item.reachable &= reachable;
            if kind == "motion" {
                item.motion_id = resource.get("id").and_then(Value::as_str)
                    .filter(|id| resource_id_valid(id)).map(str::to_owned);
                item.motion_enabled = resource.get("enabled").and_then(Value::as_bool)
                    .filter(|_| item.reachable);
            }
            if !item.reachable {
                // If Zigbee connectivity is down, any previously parsed feature
                // becomes unavailable, irrespective of resource enumeration order.
                item.temperature_c = None;
                item.illuminance_lux = None;
                item.motion = None;
                item.motion_enabled = None;
                continue;
            }
            match kind {
                "temperature"
                    if valid_sensor_feature(
                        resource,
                        "temperature",
                        "temperature_valid",
                        "/temperature/temperature_report/temperature",
                    ) =>
                {
                    item.temperature_c = resource
                        .pointer("/temperature/temperature_report/temperature")
                        .or_else(|| resource.pointer("/temperature/temperature"))
                        .and_then(Value::as_f64)
                        .filter(|value| value.is_finite());
                }
                "light_level"
                    if valid_sensor_feature(
                        resource,
                        "light",
                        "light_level_valid",
                        "/light/light_level_report/light_level",
                    ) =>
                {
                    item.illuminance_lux = resource
                        .pointer("/light/light_level_report/light_level")
                        .or_else(|| resource.pointer("/light/light_level"))
                        .and_then(Value::as_f64)
                        .and_then(light_level_to_lux);
                }
                "motion"
                    if valid_sensor_feature(
                        resource,
                        "motion",
                        "motion_valid",
                        "/motion/motion_report/motion",
                    ) =>
                {
                    item.motion = resource
                        .pointer("/motion/motion_report/motion")
                        .or_else(|| resource.pointer("/motion/motion"))
                        .and_then(Value::as_bool);
                }
                _ => {}
            }
            let missing = match kind {
                "temperature" => item.temperature_c.is_none(),
                "light_level" => item.illuminance_lux.is_none(),
                "motion" => item.motion.is_none(),
                _ => false,
            };
            if missing && !(kind == "motion" && item.motion_enabled == Some(false)) {
                let (feature, valid, report, legacy) = match kind {
                    "temperature" => ("temperature", "temperature_valid", "/temperature/temperature_report/temperature", "/temperature/temperature"),
                    "light_level" => ("light", "light_level_valid", "/light/light_level_report/light_level", "/light/light_level"),
                    _ => ("motion", "motion_valid", "/motion/motion_report/motion", "/motion/motion"),
                };
                let evidence = serde_json::json!({
                    "enabled": resource.get("enabled").and_then(Value::as_bool),
                    "valid": resource.get(feature).and_then(|v| v.get(valid)).and_then(Value::as_bool),
                    "report": resource.pointer(report).filter(|v| v.is_number() || v.is_boolean()),
                    "legacy": resource.pointer(legacy).filter(|v| v.is_number() || v.is_boolean()),
                });
                item.diagnostics.push(format!("Hue {kind}: no usable measurement; API fields:\n{evidence:#}"));
            }
        }
    }
    let mut sensors: Vec<_> = sensors.into_values().collect();
    sensors.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
    sensors
}

async fn fetch_resource(
    client: &Client,
    origin: &str,
    key: &str,
    resource: &str,
) -> Result<Value, String> {
    let mut response = client
        .get(format!("{origin}/clip/v2/resource/{resource}"))
        .header("hue-application-key", key)
        .send()
        .await
        .map_err(|error| format!("Hue Bridge request failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Hue Bridge returned an HTTP error: {error}"))?;
    // Six Hue resources can refresh concurrently; reject unbounded responses
    // from a misbehaving bridge instead of exhausting the panel's memory.
    const MAX_HUE_RESOURCE_BYTES: usize = 4 * 1024 * 1024;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_HUE_RESOURCE_BYTES as u64)
    {
        return Err(format!("Hue Bridge {resource} response exceeds 4 MiB"));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Hue Bridge {resource} response could not be read: {error}"))?
    {
        if chunk.len() > MAX_HUE_RESOURCE_BYTES.saturating_sub(bytes.len()) {
            return Err(format!("Hue Bridge {resource} response exceeds 4 MiB"));
        }
        bytes.extend_from_slice(&chunk);
    }
    let value = serde_json::from_slice::<Value>(&bytes)
        .map_err(|error| format!("Hue Bridge sent an invalid response: {error}"))?;
    api_errors(&value)?;
    Ok(value)
}

fn pairing_waits_for_link_button(value: &Value) -> bool {
    let Some(error) = value
        .as_array()
        .and_then(|entries| entries.first())
        .and_then(|entry| entry.get("error"))
    else {
        return false;
    };
    error.get("type").and_then(Value::as_i64) == Some(101)
        || error
            .get("description")
            .and_then(Value::as_str)
            .is_some_and(|description| {
                description
                    .to_ascii_lowercase()
                    .contains("link button not pressed")
            })
}

async fn send_pair_request(client: &Client, origin: &str) -> Result<Value, reqwest::Error> {
    client
        .post(format!("{origin}/api"))
        .json(&json!({"devicetype": "cosmic_smartenergy_monitor#cosmic"}))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await
}

/// Keep attempting authorization while the user presses the physical link
/// button. Older bridges may support pairing over HTTP only, while Hue Bridge
/// Pro requires HTTPS; the HTTP fallback transmits no existing secrets.
pub async fn pair(address: String) -> Result<String, String> {
    let mut origin = bridge_origin(&address)?;
    let client = client()?;
    for attempt in 0..15 {
        let value = match send_pair_request(&client, &origin).await {
            Ok(value) => value,
            Err(error)
                if attempt == 0
                    && (error.is_connect()
                        || matches!(
                            error.status(),
                            Some(reqwest::StatusCode::NOT_FOUND)
                                | Some(reqwest::StatusCode::METHOD_NOT_ALLOWED)
                        )) =>
            {
                origin = origin.replacen("https://", "http://", 1);
                send_pair_request(&client, &origin).await.map_err(|error| {
                    format!("Hue Bridge pairing failed (HTTPS and HTTP): {error}")
                })?
            }
            Err(error) => return Err(format!("Hue Bridge pairing request failed: {error}")),
        };
        if pairing_waits_for_link_button(&value) {
            if attempt == 14 {
                return Err(
                    "Hue Bridge link button was not detected within 30 seconds. Press the physical button and try pairing again.".into()
                );
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        return parse_pairing(&value);
    }
    Err("Hue Bridge pairing timed out; press the link button and try again".into())
}

pub async fn fetch_snapshot(address: String, key: String, manual: bool) -> Result<HueSnapshot, String> {
    let _refresh_guard = crate::refresh_gate::HUE.enter_device(Duration::from_secs(10), manual).await;
    if key.trim().is_empty() {
        return Err("Pair the Hue Bridge or enter its application key first".into());
    }
    let origin = bridge_origin(&address)?;
    let client = client()?;
    crate::diagnostics::debug("Hue Bridge resource requests started");
    let (lights, devices, connectivity, temperature, level, motion) = tokio::join!(
        fetch_resource(&client, &origin, &key, "light"),
        fetch_resource(&client, &origin, &key, "device"),
        fetch_resource(&client, &origin, &key, "zigbee_connectivity"),
        fetch_resource(&client, &origin, &key, "temperature"),
        fetch_resource(&client, &origin, &key, "light_level"),
        fetch_resource(&client, &origin, &key, "motion"),
    );
    crate::diagnostics::debug(format!(
        "Hue Bridge resource requests finished (light: {}, device: {}, connectivity: {}, temperature: {}, light level: {}, motion: {})",
        lights.is_ok(),
        devices.is_ok(),
        connectivity.is_ok(),
        temperature.is_ok(),
        level.is_ok(),
        motion.is_ok()
    ));
    let devices = devices?;
    let mut warnings = Vec::new();
    let connectivity = match connectivity {
        Ok(value) => Some(value),
        Err(error) => { warnings.push(format!("connectivity: {error}")); None }
    };
    let lights = parse_lights(&lights?, &devices, connectivity.as_ref())?;
    // A bridge/firmware may lack a sensor endpoint; keep usable lights and
    // other sensor services visible rather than failing the whole snapshot.
    let temperature = match temperature {
        Ok(value) => Some(value),
        Err(error) => {
            warnings.push(format!("temperature: {error}"));
            None
        }
    };
    let level = match level {
        Ok(value) => Some(value),
        Err(error) => {
            warnings.push(format!("light level: {error}"));
            None
        }
    };
    let motion = match motion {
        Ok(value) => Some(value),
        Err(error) => {
            warnings.push(format!("motion: {error}"));
            None
        }
    };
    let sensors = parse_sensors(
        temperature.as_ref(),
        level.as_ref(),
        motion.as_ref(),
        &devices,
        connectivity.as_ref(),
    );
    crate::diagnostics::debug(format!(
        "Hue Bridge resources parsed (lights: {}, sensors: {}, unsupported sensor services: {})",
        lights.len(),
        sensors.len(),
        warnings.len()
    ));
    Ok(HueSnapshot {
        lights,
        sensors,
        sensor_warning: (!warnings.is_empty())
            .then(|| format!("Hue sensor readings unavailable: {}", warnings.join(", "))),
    })
}

/// Cycle saved scenes for exactly this set of lights. Do not recall a scene
/// whose actions would also affect lights belonging to another applet room.
pub async fn cycle_room_scene(address: String, key: String, ids: Vec<String>, last_scene: Option<String>) -> Result<String, String> {
    if key.trim().is_empty() { return Err("Pair the Hue Bridge first".into()); }
    let origin = bridge_origin(&address)?;
    let client = client()?;
    let value = fetch_resource(&client, &origin, &key, "scene").await?;
    let scenes = value.get("data").and_then(Value::as_array).ok_or("Hue Bridge returned no scene inventory")?;
    let wanted: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    let mut matching: Vec<_> = scenes.iter().filter_map(|scene| {
        let id = scene.get("id")?.as_str().filter(|id| resource_id_valid(id))?;
        let targets = scene.get("actions")?.as_array()?.iter().map(|action| {
            let target = action.get("target")?;
            if target.get("rtype")?.as_str()? != "light" { return None; }
            target.get("rid")?.as_str()
        }).collect::<Option<BTreeSet<_>>>()?;
        if targets != wanted || targets.is_empty() { return None; }
        let name = scene.pointer("/metadata/name").and_then(Value::as_str).unwrap_or_default();
        let active = matches!(scene.pointer("/status/active").and_then(Value::as_str), Some("static" | "dynamic_palette" | "active"));
        let last_recall = scene.pointer("/status/last_recall").and_then(Value::as_str).unwrap_or_default();
        Some((id, name.to_lowercase(), active, last_recall))
    }).collect();
    if matching.is_empty() { return Err("No Hue scene matches this room's assigned lights".into()); }
    matching.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));
    // Prefer the active scene; otherwise continue from the most recent recall.
    let current = matching.iter().enumerate().filter(|(_, scene)| scene.2 || !scene.3.is_empty())
        .max_by_key(|(_, scene)| (scene.2, scene.3)).map(|(index, _)| index)
        .or_else(|| last_scene.as_deref().and_then(|id| matching.iter().position(|scene| scene.0 == id)));
    let next = current.map_or(0, |index| (index + 1) % matching.len());
    let id = matching[next].0.to_owned();
    set_resource(address, key, "scene", id.clone(), json!({"recall": {"action": "active"}})).await?;
    Ok(id)
}

pub async fn set_light_attributes(address: String, key: String, id: String, brightness: Option<f32>, color: Option<(f64, f64)>) -> Result<(), String> {
    let mut payload = json!({});
    if let Some(value) = brightness { payload["dimming"] = json!({"brightness": value.clamp(1.0, 100.0)}); }
    if let Some((x, y)) = color { payload["color"] = json!({"xy": {"x": x, "y": y}}); }
    set_resource(address, key, "light", id, payload).await
}

pub async fn set_light_power(
    address: String,
    key: String,
    id: String,
    on: bool,
) -> Result<(), String> {
    set_resource(address, key, "light", id, json!({"on": {"on": on}})).await
}

pub async fn set_motion_enabled(
    address: String,
    key: String,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    set_resource(address, key, "motion", id, json!({"enabled": enabled})).await
}

async fn set_resource(
    address: String,
    key: String,
    resource: &str,
    id: String,
    payload: Value,
) -> Result<(), String> {
    if key.trim().is_empty() {
        return Err("Pair the Hue Bridge first".into());
    }
    if !resource_id_valid(&id) {
        return Err(format!("Invalid Hue {resource} identifier"));
    }
    let origin = bridge_origin(&address)?;
    let response = client()?
        .put(format!("{origin}/clip/v2/resource/{resource}/{id}"))
        .header("hue-application-key", key)
        .json(&payload)
        .send()
        .await
        .map_err(|error| format!("Hue Bridge switch request failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Hue Bridge switch HTTP error: {error}"))?;
    let value: Value = response
        .json()
        .await
        .map_err(|error| format!("Invalid Hue Bridge switch response: {error}"))?;
    api_errors(&value)?;
    Ok(())
}

// Convert HSV (value = 1) to CIE xy using linear sRGB and D65.
pub fn hs_to_rgb(hue: f32, saturation: f32) -> (f64, f64, f64) {
    let h = f64::from(hue).rem_euclid(360.0) / 60.0;
    let s = f64::from(saturation).clamp(0.0, 100.0) / 100.0;
    let x = s * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u8 {
        0 => (s, x, 0.0), 1 => (x, s, 0.0), 2 => (0.0, s, x),
        3 => (0.0, x, s), 4 => (x, 0.0, s), _ => (s, 0.0, x),
    };
    (r + 1.0 - s, g + 1.0 - s, b + 1.0 - s)
}
pub fn hs_to_xy(hue: f32, saturation: f32) -> (f64, f64) {
    let (r, g, b) = hs_to_rgb(hue, saturation);
    let linear = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let x = 0.4124564*r + 0.3575761*g + 0.1804375*b;
    let y = 0.2126729*r + 0.7151522*g + 0.0721750*b;
    let z = 0.0193339*r + 0.1191920*g + 0.9503041*b;
    (x/(x+y+z), y/(x+y+z))
}
pub fn xy_to_hs(x: f64, y: f64) -> (f32, f32) {
    if !x.is_finite() || !y.is_finite() || y <= 0.0 { return (0.0, 0.0); }
    let z = (1.0-x-y)/y;
    let x = x/y;
    let (r,g,b) = (3.2404542*x-1.5371385-0.4985314*z, -0.9692660*x+1.8760108+0.0415560*z, 0.0556434*x-0.2040259+1.0572252*z);
    let max = r.max(g).max(b);
    if max <= 0.0 { return (0.0, 0.0); }
    let gamma = |v: f64| { let v = (v/max).clamp(0.0,1.0); if v <= 0.0031308 { 12.92*v } else { 1.055*v.powf(1.0/2.4)-0.055 } };
    let (r,g,b) = (gamma(r),gamma(g),gamma(b));
    let max = r.max(g).max(b);
    let d = max-r.min(g).min(b);
    let hue = if d <= f64::EPSILON { 0.0 } else if max == r { ((g-b)/d).rem_euclid(6.0) } else if max == g { (b-r)/d+2.0 } else { (r-g)/d+4.0 };
    ((hue*60.0) as f32, (100.0*d/max) as f32)
}
