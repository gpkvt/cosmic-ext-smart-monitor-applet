use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::{IpAddr, Ipv4Addr},
    sync::{
        Arc, LazyLock, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use futures::StreamExt;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use reqwest::Client;
use serde_json::Value;

static DISCOVERY_DIAGNOSTICS: LazyLock<Mutex<VecDeque<String>>> =
    LazyLock::new(|| Mutex::new(VecDeque::new()));

fn record_discovery_diagnostic(message: impl Into<String>) {
    if let Ok(mut events) = DISCOVERY_DIAGNOSTICS.lock() {
        events.push_back(message.into());
        while events.len() > 40 {
            events.pop_front();
        }
    }
}

pub fn take_discovery_diagnostics() -> Vec<String> {
    DISCOVERY_DIAGNOSTICS
        .lock()
        .map(|mut events| events.drain(..).collect())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TasmotaDevice {
    pub id: String,
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TasmotaReading {
    pub id: String,
    pub name: String,
    pub power_w: i64,
    pub power_state: Option<bool>,
    pub energy_today_wh: Option<f64>,
    pub energy_yesterday_wh: Option<f64>,
    pub energy_date: Option<chrono::NaiveDate>,
}

fn is_tasmota_service(info: &mdns_sd::ResolvedService) -> bool {
    let identity_matches = [info.get_fullname(), info.get_hostname()]
        .iter()
        .any(|value| value.to_ascii_lowercase().contains("tasmota"));
    let txt_matches = [
        "devicetype",
        "app",
        "type",
        "device",
        "vendor",
        "manufacturer",
    ]
    .iter()
    .filter_map(|key| info.get_property_val_str(key))
    .any(|value| value.to_ascii_lowercase().contains("tasmota"));
    identity_matches || txt_matches
}

fn json_string<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter()
        .try_fold(value, |node, key| node.get(*key))?
        .as_str()
}

fn json_number(value: &Value, path: &[&str]) -> Option<f64> {
    path.iter()
        .try_fold(value, |node, key| node.get(*key))?
        .as_f64()
}

fn parse_power_state(value: &Value) -> Option<bool> {
    let status = value.get("StatusSTS")?;
    let power = status.get("POWER").or_else(|| status.get("POWER1"))?;
    match power.as_str()?.to_ascii_uppercase().as_str() {
        "ON" => Some(true),
        "OFF" => Some(false),
        _ => None,
    }
}

/// Use the hardware identity, never an IP address or a mutable device name.
fn status_device_id(value: &Value) -> Option<String> {
    let mac: String = json_string(value, &["StatusNET", "Mac"])?
        .chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (mac.len() == 12 && mac != "000000000000").then(|| format!("TASMOTA:{}", mac.to_ascii_uppercase()))
}

fn validate_device_identity(device: &TasmotaDevice, status: &Value) -> Result<(), String> {
    let actual = status_device_id(status).ok_or_else(|| format!("Tasmota at {} did not report a valid MAC address", device.address))?;
    if crate::device::DeviceId::parse(&actual) != crate::device::DeviceId::parse(&device.id) {
        return Err(format!("Tasmota address {} now belongs to {actual}, not {}", device.address, device.id));
    }
    Ok(())
}

fn parse_reading(device: &TasmotaDevice, value: &Value) -> Result<TasmotaReading, String> {
    let power = json_number(value, &["StatusSNS", "ENERGY", "Power"])
        .or_else(|| json_number(value, &["StatusSNS", "ENERGY", "ApparentPower"]))
        .ok_or_else(|| format!("{} does not report power measurements", device.name))?;
    let name = json_string(value, &["Status", "DeviceName"])
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&device.name)
        .to_string();
    Ok(TasmotaReading {
        id: device.id.clone(),
        name,
        power_w: power.round() as i64,
        power_state: parse_power_state(value),
        energy_today_wh: json_number(value, &["StatusSNS", "ENERGY", "Today"])
            .filter(|wh| wh.is_finite() && *wh >= 0.0)
            .map(|kwh| kwh * 1000.0),
        energy_yesterday_wh: json_number(value, &["StatusSNS", "ENERGY", "Yesterday"])
            .filter(|wh| wh.is_finite() && *wh >= 0.0)
            .map(|kwh| kwh * 1000.0),
        energy_date: json_string(value, &["StatusSNS", "Time"])
            .or_else(|| json_string(value, &["Time"]))
            .and_then(|time| time.split('T').next())
            .and_then(|day| chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()),
    })
}

fn discover_services(scan_duration: Duration) -> Result<Vec<(String, u16, IpAddr)>, String> {
    let daemon = ServiceDaemon::new().map_err(|error| {
        let message = format!("mDNS discovery unavailable: {error}");
        record_discovery_diagnostic(message.clone());
        message
    })?;
    let service_type = "_http._tcp.local.";
    let receiver = daemon.browse(service_type).map_err(|error| {
        let message = format!("Cannot browse local HTTP services: {error}");
        record_discovery_diagnostic(message.clone());
        message
    })?;
    let deadline = Instant::now() + scan_duration;
    let mut found = HashSet::new();
    let mut resolved_services = 0usize;
    let mut matching_services = 0usize;

    while Instant::now() < deadline {
        let wait = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(250));
        let Ok(event) = receiver.recv_timeout(wait) else {
            continue;
        };
        if let ServiceEvent::ServiceResolved(info) = event {
            resolved_services += 1;
            if resolved_services <= 20 {
                let txt: Vec<String> = [
                    "devicetype",
                    "app",
                    "type",
                    "device",
                    "vendor",
                    "manufacturer",
                    "fn",
                    "md",
                    "id",
                ]
                .iter()
                .filter_map(|key| {
                    info.get_property_val_str(key)
                        .map(|value| format!("{key}={value}"))
                })
                .collect();
                record_discovery_diagnostic(format!(
                    "mDNS HTTP service observed: service={}, host={}, port={}, TXT=[{}].",
                    info.get_fullname(),
                    info.get_hostname(),
                    info.get_port(),
                    if txt.is_empty() {
                        "no recognized TXT fields".into()
                    } else {
                        txt.join("; ")
                    }
                ));
            }
            if !is_tasmota_service(&info) {
                continue;
            }
            matching_services += 1;
            let addresses: Vec<_> = info
                .get_addresses()
                .iter()
                .map(ToString::to_string)
                .collect();
            record_discovery_diagnostic(format!(
                "mDNS Tasmota candidate: service={}, host={}, port={}, addresses={}",
                info.get_fullname(),
                info.get_hostname(),
                info.get_port(),
                if addresses.is_empty() {
                    "none".into()
                } else {
                    addresses.join(", ")
                }
            ));
            for address in info.get_addresses() {
                if matches!(address.to_ip_addr(), IpAddr::V4(_)) {
                    found.insert((
                        info.get_hostname().trim_end_matches('.').to_string(),
                        info.get_port(),
                        address.to_ip_addr(),
                    ));
                }
            }
        }
    }

    let _ = daemon.stop_browse(service_type);
    let _ = daemon.shutdown();
    record_discovery_diagnostic(format!(
        "mDNS scan finished: {resolved_services} HTTP service(s) resolved, {matching_services} Tasmota candidate(s), {} IPv4 endpoint(s).",
        found.len()
    ));
    if matching_services == 0 {
        record_discovery_diagnostic(
            "No Tasmota mDNS identity matched. Checked service/host names and TXT fields devicetype, app, type, device, vendor and manufacturer.",
        );
    }
    Ok(found.into_iter().collect())
}

/// Enumerate usable hosts in the /24 containing the configured FRITZ!Box IPv4 address.
/// This deliberately avoids scanning Docker, VPN and other unrelated local networks.
async fn scan_fritzbox_ipv4_addresses(fritzbox_url: &str) -> Vec<Ipv4Addr> {
    let host = reqwest::Url::parse(fritzbox_url).ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    let ip = if let Some(host) = host {
        tokio::task::spawn_blocking(move || {
            use std::net::ToSocketAddrs;
            (host.as_str(), 80).to_socket_addrs().ok()?
                .find_map(|address| match address.ip() {
                    IpAddr::V4(ip) if ip.is_private() && !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
                    _ => None,
                })
        }).await.ok().flatten()
    } else { None };
    let Some(fritzbox_ip) = ip else {
        record_discovery_diagnostic("Tasmota IP range scan skipped: FRITZ!Box hostname did not resolve to a private IPv4 address.");
        return Vec::new();
    };

    let ip_number = u32::from(fritzbox_ip);
    let mask = u32::from(Ipv4Addr::new(255, 255, 255, 0));
    let network = ip_number & mask;
    let broadcast = network | !mask;
    let range = format!("{}/24", Ipv4Addr::from(network));
    record_discovery_diagnostic(format!(
        "Tasmota IP scan: scanning {range} (253 target addresses; excluding FRITZ!Box {fritzbox_ip})."
    ));

    let mut addresses: Vec<_> = ((network + 1)..broadcast)
        .map(Ipv4Addr::from)
        .filter(|address| *address != fritzbox_ip)
        .collect();
    addresses.sort_unstable();
    record_discovery_diagnostic(format!(
        "Tasmota IP scan prepared {} address(es) in {range}.",
        addresses.len()
    ));
    addresses
}
async fn query_status(
    client: &Client,
    address: &str,
    username: &str,
    password: &str,
) -> Result<Value, String> {
    // Tasmota's default web username is "admin". Sending an empty
    // username when a password is configured makes every protected device
    // reject the request, even though the password itself is correct.
    let username = if username.trim().is_empty() {
        "admin"
    } else {
        username
    };
    let mut response = client
        .get(format!("http://{address}/cm"))
        .query(&[
            ("user", username),
            ("password", password),
            ("cmnd", "Status 0"),
        ])
        .send()
        .await
        .map_err(|error| {
            format!(
                "Tasmota at {address} is unreachable: {}",
                error.without_url()
            )
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "Tasmota at {address} rejected the status request (HTTP {status}); check the Tasmota web username/password and web server settings"
        ));
    }
    // Local status payloads should be small. A broken HTTP server must not
    // accumulate an unbounded response while scanning many device addresses.
    const MAX_TASMOTA_STATUS_BYTES: usize = 256 * 1024;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_TASMOTA_STATUS_BYTES as u64)
    {
        return Err(format!(
            "Tasmota at {address} returned an oversized status response"
        ));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        format!(
            "Tasmota at {address} status response could not be read (HTTP {status}): {}",
            error.without_url()
        )
    })? {
        if chunk.len() > MAX_TASMOTA_STATUS_BYTES.saturating_sub(bytes.len()) {
            return Err(format!(
                "Tasmota at {address} returned an oversized status response"
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    let body = std::str::from_utf8(&bytes)
        .map_err(|error| format!("Tasmota at {address} returned invalid UTF-8: {error}"))?;
    serde_json::from_str::<Value>(body).map_err(|error| {
        format!(
            "Tasmota at {address} returned invalid status JSON: {error}; response starts with {:?}",
            body.chars().take(160).collect::<String>()
        )
    })
}

type DeviceCache = Mutex<Option<Vec<TasmotaDevice>>>;

fn device_cache() -> &'static DeviceCache {
    static CACHE: OnceLock<DeviceCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn persisted_devices_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .map(|home| home.join(".config").join("cosmic_smartenergy_monitor_tasmota.json"))
}

fn load_persisted_devices() -> Vec<TasmotaDevice> {
    let Some(path) = persisted_devices_path() else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str::<Vec<TasmotaDevice>>(&contents).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|device| !device.id.trim().is_empty() && !device.address.trim().is_empty())
        .collect()
}

fn persist_devices(devices: &[TasmotaDevice]) {
    let Some(path) = persisted_devices_path() else {
        return;
    };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let Ok(contents) = serde_json::to_vec_pretty(devices) else {
        return;
    };
    let temporary = parent.join(format!(".cosmic_smartenergy_monitor_tasmota.{}.tmp", std::process::id()));
    if std::fs::write(&temporary, contents).is_ok() && std::fs::rename(&temporary, &path).is_err() {
        let _ = std::fs::remove_file(temporary);
    }
}

/// Read previously confirmed addresses. Discovery is only needed when a
/// selected address is absent or fails, not when a healthy cache ages.
pub fn known_devices() -> Vec<TasmotaDevice> {
    if let Some(devices) = device_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        return devices.clone();
    }
    // Reuse confirmed IP addresses immediately after process restart. The
    // reading request validates reachability; manual discovery refreshes DHCP changes.
    let persisted = load_persisted_devices();
    let mut cache = device_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // A concurrent discovery may have completed while the file was read.
    if let Some(devices) = cache.as_ref() {
        return devices.clone();
    }
    record_discovery_diagnostic(format!(
        "Restored {} Tasmota device address(es) from the local discovery cache.",
        persisted.len()
    ));
    *cache = Some(persisted.clone());
    persisted
}

/// Merge validated discoveries without dropping devices absent from this scan.
fn merge_discovered_devices(devices: &[TasmotaDevice]) {
    let _ = known_devices();
    let mut cache = device_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(saved) = cache.as_mut() else { return; };
    let mut changed = false;
    for device in devices {
        // A confirmed new occupant invalidates another device's old endpoint.
        // Only address mappings are removed; the user's inventory is untouched.
        let previous_len = saved.len();
        saved.retain(|known| known.address != device.address
            || crate::device::DeviceId::parse(&known.id) == crate::device::DeviceId::parse(&device.id));
        changed |= saved.len() != previous_len;
        if let Some(known) = saved.iter_mut().find(|known| crate::device::DeviceId::parse(&known.id) == crate::device::DeviceId::parse(&device.id)) {
            if *known != *device {
                if known.address != device.address {
                    record_discovery_diagnostic(format!("Tasmota {} moved from {} to {}.", device.id, known.address, device.address));
                }
                *known = device.clone();
                changed = true;
            }
        } else {
            saved.push(device.clone());
            changed = true;
        }
    }
    if changed {
        persist_devices(saved);
    }
}

pub async fn discover_devices(
    username: String,
    password: String,
    fritzbox_url: String,
    scan_subnet: bool,
) -> Result<Vec<TasmotaDevice>, String> {
    discover_devices_with_options(
        username,
        password,
        fritzbox_url,
        scan_subnet,
        Duration::from_secs(6),
    )
    .await
}

const PERIODIC_SUBNET_SCAN_INTERVAL: Duration = Duration::from_secs(15 * 60);
static LAST_DISCOVERY: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_SUBNET_SCAN: Mutex<Option<Instant>> = Mutex::new(None);
static DISCOVERY_GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn discover_devices_with_options(
    username: String,
    password: String,
    fritzbox_url: String,
    scan_subnet: bool,
    mdns_duration: Duration,
) -> Result<Vec<TasmotaDevice>, String> {
    let _guard = DISCOVERY_GATE.lock().await;
    *LAST_DISCOVERY.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
    if scan_subnet {
        *LAST_SUBNET_SCAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
    }
    crate::diagnostics::info(format!(
        "Tasmota discovery started (mDNS seconds: {}, subnet scan: {})",
        mdns_duration.as_secs(),
        scan_subnet
    ));
    record_discovery_diagnostic(format!(
        "Starting Tasmota discovery: browsing _http._tcp.local. for {} seconds.",
        mdns_duration.as_secs()
    ));
    record_discovery_diagnostic(format!(
        "Tasmota authentication: username configured={}, password configured={}.",
        !username.trim().is_empty(),
        !password.is_empty()
    ));
    let services = match tokio::task::spawn_blocking(move || discover_services(mdns_duration)).await
    {
        Ok(Ok(services)) => services,
        Ok(Err(error)) => {
            record_discovery_diagnostic(format!("Tasmota mDNS scan failed: {error}"));
            if !scan_subnet { return Err(error); }
            Vec::new()
        }
        Err(error) => {
            let message = format!("Tasmota discovery task failed: {error}");
            record_discovery_diagnostic(message.clone());
            if !scan_subnet { return Err(message); }
            Vec::new()
        }
    };
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|error| {
            let message = format!("Could not create Tasmota HTTP client: {error}");
            record_discovery_diagnostic(message.clone());
            message
        })?;
    // Keep mDNS as the fast path, then supplement it with a bounded scan of
    // the FRITZ!Box /24. The HTTP status response is the final identity check.
    let mut endpoints: HashMap<(String, u16, IpAddr), bool> = HashMap::new();
    for (hostname, port, ip) in services {
        endpoints.insert((hostname, port, ip), true);
    }
    if scan_subnet {
        for ip in scan_fritzbox_ipv4_addresses(&fritzbox_url).await {
            endpoints
                .entry((ip.to_string(), 80, IpAddr::V4(ip)))
                .or_insert(false);
        }
    }
    record_discovery_diagnostic(format!(
        "Tasmota discovery probing {} unique endpoint(s) ({}), with up to 32 requests in parallel.",
        endpoints.len(),
        if scan_subnet {
            "mDNS plus FRITZ!Box /24 scan"
        } else {
            "mDNS only"
        }
    ));

    let total_probes = endpoints.len();
    let completed_probes = Arc::new(AtomicUsize::new(0));
    let probes = futures::stream::iter(endpoints.into_iter().map(
        |((hostname, port, ip), is_mdns)| {
            let client = client.clone();
            let username = username.clone();
            let password = password.clone();
            let completed_probes = Arc::clone(&completed_probes);
            async move {
                let address = format!("{ip}:{port}");
                let result = query_status(&client, &address, &username, &password).await;
                let completed = completed_probes.fetch_add(1, Ordering::Relaxed) + 1;
                if completed.is_multiple_of(16) || completed == total_probes {
                    record_discovery_diagnostic(format!(
                        "Tasmota scan progress: completed {completed}/{total_probes} endpoint probes."
                    ));
                }
                (hostname, address, is_mdns, result)
            }
        },
    ))
    .buffer_unordered(32)
    .collect::<Vec<_>>()
    .await;

    let mut devices = Vec::new();
    let mut rejected = 0usize;
    let mut ip_scan_responses = 0usize;

    for (hostname, address, is_mdns, result) in probes {
        match result {
            Ok(status) => {
                // A successful HTTP/JSON response is not enough to establish a
                // device identity. Require Tasmota's Status 0 response structure.
                if !status.get("Status").is_some_and(Value::is_object)
                    || !status.get("StatusNET").is_some_and(Value::is_object)
                    || !status.get("StatusFWR").is_some_and(Value::is_object)
                {
                    rejected += 1;
                    if is_mdns {
                        record_discovery_diagnostic(format!("Tasmota mDNS candidate at {address} returned no Tasmota status."));
                    }
                    continue;
                }
                ip_scan_responses += usize::from(!is_mdns);
                record_discovery_diagnostic(format!(
                    "Tasmota status probe succeeded: {hostname} at {address} ({}).",
                    if is_mdns { "mDNS" } else { "IP range scan" }
                ));
                let Some(id) = status_device_id(&status) else {
                    rejected += 1;
                    record_discovery_diagnostic(format!("Tasmota candidate at {address} returned no valid MAC address."));
                    continue;
                };
                let name = json_string(&status, &["Status", "DeviceName"])
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or(&hostname)
                    .to_string();
                devices.push(TasmotaDevice {
                    id: id.clone(),
                    name: name.clone(),
                    address: address.clone(),
                });
                record_discovery_diagnostic(format!(
                    "Tasmota device accepted: name={name}, id={id}, endpoint={address}."
                ));
            }
            Err(error) => {
                rejected += 1;
                if is_mdns {
                    record_discovery_diagnostic(format!(
                        "Tasmota mDNS candidate rejected at {address}: {error}"
                    ));
                }
            }
        }
    }
    devices.sort_by_key(|device| device.name.to_lowercase());
    let mut identities = HashSet::new();
    devices.retain(|device| identities.insert(crate::device::DeviceId::parse(&device.id)));
    record_discovery_diagnostic(format!(
        "Tasmota discovery complete: {} device(s) accepted, {rejected} endpoint(s) rejected, {ip_scan_responses} device response(s) found by IP scan.",
        devices.len()
    ));
    merge_discovered_devices(&devices);
    crate::diagnostics::info(format!(
        "Tasmota discovery finished (accepted: {}, rejected: {}, IP responses: {})",
        devices.len(),
        rejected,
        ip_scan_responses
    ));
    Ok(devices)
}

pub async fn fetch_readings(
    devices: &[TasmotaDevice],
    username: &str,
    password: &str,
) -> (Vec<TasmotaReading>, Vec<(String, String, String)>) {
    crate::diagnostics::debug(format!(
        "Tasmota reading requests started (devices: {})",
        devices.len()
    ));
    let client = match Client::builder().timeout(Duration::from_secs(5)).build() {
        Ok(client) => client,
        Err(error) => {
            record_discovery_diagnostic(format!("Could not create Tasmota client: {error}"));
            return (
                Vec::new(),
                devices
                    .iter()
                    .map(|device| (device.id.clone(), device.name.clone(), format!("Could not create Tasmota client: {error}")))
                    .collect(),
            );
        }
    };
    // Each device gets three attempts, in parallel with the other devices.
    // Never make a slow or disconnected plug block healthy plugs.
    let results = futures::future::join_all(devices.iter().map(|device| async {
        for attempt in 0..3 {
            let result = match query_status(&client, &device.address, username, password).await {
                Ok(status) => {
                    // A wrong identity is not a transient reading failure.
                    // Trigger address recovery instead of polling the wrong plug again.
                    if let Err(error) = validate_device_identity(device, &status) {
                        record_discovery_diagnostic(error.clone());
                        return Err((device.id.clone(), device.name.clone(), error));
                    }
                    parse_reading(device, &status)
                }
                Err(error) => Err(error),
            };
            match result {
                Ok(reading) => return Ok(reading),
                Err(error) => {
                    if attempt == 2 {
                        record_discovery_diagnostic(format!(
                            "Tasmota {} unavailable after 3 attempts: {error}",
                            device.name
                        ));
                        return Err((device.id.clone(), device.name.clone(), error));
                    }
                    tokio::time::sleep(Duration::from_millis(350)).await;
                }
            }
        }
        unreachable!("the third attempt always returns");
    }))
    .await;
    let mut readings = Vec::new();
    let mut errors = Vec::new();
    for result in results {
        match result {
            Ok(reading) => readings.push(reading),
            Err(device) => errors.push(device),
        }
    }
    crate::diagnostics::debug(format!(
        "Tasmota reading requests finished (readings: {}, unreachable: {})",
        readings.len(),
        errors.len()
    ));
    (readings, errors)
}

/// Rediscover missing or changed addresses, respecting the configured scan mode.
/// Return only addresses confirmed by this pass for an immediate reading retry.
pub async fn refresh_addresses_for_recovery(
    username: String,
    password: String,
    fritzbox_url: String,
    scan_subnet: bool,
    manual: bool,
) -> Result<Vec<TasmotaDevice>, String> {
    if !manual && LAST_DISCOVERY.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some_and(|time| time.elapsed() < Duration::from_secs(60))
    {
        return Ok(Vec::new());
    }
    discover_devices_with_options(
        username, password, fritzbox_url, scan_subnet, Duration::from_secs(2),
    ).await
}

/// Run a periodic scan even when every selected device is reachable.
pub async fn refresh_subnet_if_due(username: String, password: String, fritzbox_url: String) -> Result<bool, String> {
    if LAST_SUBNET_SCAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some_and(|time| time.elapsed() < PERIODIC_SUBNET_SCAN_INTERVAL)
    {
        return Ok(false);
    }
    discover_devices_with_options(username, password, fritzbox_url, true, Duration::from_secs(2)).await?;
    Ok(true)
}

pub async fn set_power(
    id: &str,
    on: bool,
    settings: &crate::fritz::FritzSettings,
) -> Result<(), String> {
    let username = &settings.tasmota_username;
    let password = &settings.tasmota_password;
    let wanted = crate::device::DeviceId::parse(id);
    let lookup = || known_devices().into_iter()
        .find(|device| crate::device::DeviceId::parse(&device.id) == wanted);
    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|error| error.to_string())?;
    let mut device = lookup();
    let mut verified = false;
    if let Some(candidate) = &device {
        if let Ok(status) = query_status(&client, &candidate.address, username, password).await {
            verified = validate_device_identity(candidate, &status).is_ok();
        }
    }
    if !verified {
        // Only retry discovery before sending a command, never replay a
        // command whose outcome may already have changed the relay.
        refresh_addresses_for_recovery(username.clone(), password.clone(),
            settings.url.clone(), settings.tasmota_subnet_scan, true).await?;
        device = lookup();
        let candidate = device.as_ref().ok_or("Tasmota device address could not be resolved")?;
        let status = query_status(&client, &candidate.address, username, password).await?;
        validate_device_identity(candidate, &status)?;
    }
    let device = device.ok_or("Tasmota device address could not be resolved")?;
    let command = if on { "Power On" } else { "Power Off" };
    let username = if username.trim().is_empty() {
        "admin"
    } else {
        username
    };
    let response = client
        .get(format!("http://{}/cm", device.address))
        .query(&[
            ("user", username),
            ("password", password.as_str()),
            ("cmnd", command),
        ])
        .send()
        .await
        .map_err(|error| format!("Tasmota power command failed: {}", error.without_url()))?
        .error_for_status()
        .map_err(|error| {
            format!(
                "Tasmota rejected the power command: {}",
                error.without_url()
            )
        })?;
    let result: Value = response.json().await.map_err(|error| {
        format!(
            "Tasmota returned invalid power-command JSON: {}",
            error.without_url()
        )
    })?;
    let actual = result
        .get("POWER")
        .or_else(|| result.get("POWER1"))
        .and_then(Value::as_str)
        .is_some_and(|value| value.eq_ignore_ascii_case(if on { "ON" } else { "OFF" }));
    if actual {
        Ok(())
    } else {
        Err("Tasmota did not confirm the requested relay state".into())
    }
}
