//! Persistent MQTT sensor subscription shared by desktop and headless monitoring.
use crate::device::Provider;
use crate::fritz::{FritzReading, FritzSettings};
use crate::mapped_device::{MappedDevice, Measurement};
use reqwest::Url;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    sync::{mpsc, watch},
    task::JoinHandle,
};
use tokio_rustls::{TlsConnector, rustls::{ClientConfig, RootCertStore, pki_types::ServerName}};

const KEEP_ALIVE: Duration = Duration::from_secs(30);
const STALE_AFTER: Duration = Duration::from_secs(5 * 60);
const MAX_PACKET_SIZE: usize = 1024 * 1024;

/// Split `topic` or `topic#/json/pointer`. `#` cannot occur in an exact topic,
/// so it separates the optional JSON Pointer without ambiguity.
pub(crate) fn parse_mapping(mapping: &str) -> Option<(&str, Option<&str>)> {
    let (topic, pointer) = match mapping.trim().split_once('#') {
        Some((topic, pointer)) => (topic.trim_end(), Some(pointer)),
        None => (mapping.trim(), None),
    };
    let valid = !topic.is_empty() && topic.len() <= u16::MAX as usize
        && !topic.contains(['+', '\0'])
        && pointer.is_none_or(|pointer| pointer.len() > 1 && pointer.starts_with('/'));
    valid.then_some((topic, pointer))
}

#[derive(Clone, Debug, PartialEq)]
struct Config {
    enabled: bool,
    broker_url: String,
    username: String,
    password: String,
    client_id: String,
    devices: Vec<MappedDevice>,
}

impl Config {
    fn new<'a>(settings: &FritzSettings, devices: impl Iterator<Item = &'a MappedDevice>) -> Self {
        Self {
            enabled: settings.mqtt_enabled,
            broker_url: settings.mqtt_broker_url.trim().to_owned(),
            username: settings.mqtt_username.trim().to_owned(),
            password: settings.mqtt_password.clone(),
            client_id: settings.mqtt_client_id.trim().to_owned(),
            devices: devices.cloned().collect(),
        }
    }

    /// Only devices selected for monitoring are subscribed.
    fn selected(settings: &FritzSettings) -> Self {
        Self::new(settings, settings.selected_mapped_devices(Provider::Mqtt))
    }

    fn same_broker(&self, other: &Self) -> bool {
        self.enabled == other.enabled
            && self.broker_url == other.broker_url
            && self.username == other.username
            && self.password == other.password
            && self.client_id == other.client_id
    }

    /// Names may change without a new subscription; mappings may not.
    fn same_connection(&self, other: &Self) -> bool {
        self.same_broker(other)
            && self.devices.len() == other.devices.len()
            && self.devices.iter().zip(&other.devices)
                .all(|(left, right)| left.id == right.id && left.mappings == right.mappings)
    }

    fn topics(&self) -> Vec<String> {
        let mut topics = Vec::new();
        for mapping in self.devices.iter().flat_map(|device| device.mappings.values()) {
            if let Some((topic, _)) = parse_mapping(mapping)
                && !topics.iter().any(|existing| existing == topic)
            {
                topics.push(topic.to_owned());
            }
        }
        topics
    }

    fn validate(&self) -> Result<(String, u16, bool), String> {
        if !self.enabled {
            return Err("MQTT integration is disabled".into());
        }
        if self.username.is_empty() && !self.password.is_empty() {
            return Err("An MQTT username is required when a password is set".into());
        }
        let url = Url::parse(&self.broker_url)
            .map_err(|_| "Enter a valid mqtt:// or mqtts:// broker URL")?;
        if !matches!(url.scheme(), "mqtt" | "mqtts")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || (url.path() != "" && url.path() != "/")
        {
            return Err("MQTT broker URL must use mqtt:// or mqtts:// without embedded credentials or paths".into());
        }
        let secure = url.scheme() == "mqtts";
        let port = url.port().unwrap_or(if secure { 8883 } else { 1883 });
        let host = url.host_str().unwrap_or_default().to_owned();
        if self.client_id.len() > 128 || self.client_id.contains('\0') {
            return Err("MQTT client ID must be at most 128 bytes".into());
        }
        Ok((host, port, secure))
    }
}

#[derive(Clone, Copy)]
struct Sample {
    value: f64,
    at: Instant,
}

impl Sample {
    fn fresh(&self) -> bool { self.at.elapsed() <= STALE_AFTER }
}

#[derive(Default)]
struct Cache {
    samples: HashMap<(String, Measurement), Sample>,
    /// Fresh samples in the last published readings; a lower count means values expired.
    published: usize,
    connected: bool,
    status: String,
}

impl Cache {
    fn update(&mut self, config: &Config, topic: &str, payload: &[u8]) {
        let text = std::str::from_utf8(payload).unwrap_or_default().trim();
        // Parse each JSON message once, however many measurements it carries.
        let json = std::cell::LazyCell::new(|| serde_json::from_str::<serde_json::Value>(text).ok());
        for device in &config.devices {
            for (&measurement, mapping) in &device.mappings {
                let Some((mapped_topic, pointer)) = parse_mapping(mapping) else { continue };
                if mapped_topic != topic { continue; }
                let value = match pointer {
                    Some(pointer) => match json.as_ref() {
                        // Partial updates are common: a missing field keeps its last value until stale.
                        Some(json) if json.pointer(pointer).is_none() => continue,
                        Some(json) => crate::generic_http::number(json, pointer),
                        None => None,
                    },
                    None => text.parse::<f64>().ok(),
                }.filter(|value| value.is_finite() && measurement.plausible(*value));
                let key = (device.id.clone(), measurement);
                match value {
                    Some(value) => { self.samples.insert(key, Sample { value, at: Instant::now() }); }
                    None => { self.samples.remove(&key); }
                }
            }
        }
    }

    fn fresh_count(&self) -> usize {
        self.samples.values().filter(|sample| sample.fresh()).count()
    }

    fn reading(&self, device: &MappedDevice) -> Option<FritzReading> {
        device.reading(|measurement| self.samples.get(&(device.id.clone(), measurement))
            .filter(|sample| sample.fresh()).map(|sample| sample.value))
    }

    fn readings(&mut self, config: &Config) -> Vec<FritzReading> {
        self.published = self.fresh_count();
        config.devices.iter().filter_map(|device| self.reading(device)).collect()
    }

    fn unavailable_reason(&self, device: &MappedDevice) -> String {
        if !self.connected && !self.status.is_empty() {
            self.status.clone()
        } else if self.samples.keys().any(|(id, _)| *id == device.id) {
            "MQTT sensor messages are stale".into()
        } else {
            "Waiting for MQTT sensor messages (retained messages are recommended)".into()
        }
    }
}

static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
static READINGS: OnceLock<watch::Sender<Vec<FritzReading>>> = OnceLock::new();
static CONFIG: OnceLock<watch::Sender<Option<Config>>> = OnceLock::new();
static CONFIG_STATE: OnceLock<Mutex<Option<Config>>> = OnceLock::new();

fn cache() -> &'static Mutex<Cache> {
    CACHE.get_or_init(|| Mutex::new(Cache::default()))
}

fn reading_sender() -> &'static watch::Sender<Vec<FritzReading>> {
    READINGS.get_or_init(|| watch::channel(Vec::new()).0)
}

pub(crate) fn subscribe() -> watch::Receiver<Vec<FritzReading>> {
    reading_sender().subscribe()
}

fn publish_readings(config: &Config) {
    let readings = cache().lock().map(|mut cache| cache.readings(config)).unwrap_or_default();
    reading_sender().send_replace(readings);
}

fn publish_expired(config: &Config) {
    if cache().lock().is_ok_and(|cache| cache.fresh_count() != cache.published) {
        publish_readings(config);
    }
}

/// Whether the broker settings are complete, independently of any device.
pub(crate) fn connection_configured(settings: &FritzSettings) -> bool {
    Config::new(settings, std::iter::empty()).validate().is_ok()
}

/// Update the persistent worker's configuration. The same worker is used in
/// both the applet runtime and the headless Tokio runtime.
pub(crate) fn configure(settings: &FritzSettings) {
    let config = Config::selected(settings);
    let _ = reading_sender();
    let state = CONFIG_STATE.get_or_init(|| Mutex::new(None));
    let Ok(mut previous) = state.lock() else { return };
    if let Some(sender) = CONFIG.get() {
        if previous.as_ref() != Some(&config) {
            if previous.as_ref().is_none_or(|previous| !previous.same_connection(&config)) {
                if let Ok(mut cache) = cache().lock() {
                    // Editing one device must not discard the readings of the others.
                    cache.samples.retain(|(id, measurement), _| previous.as_ref().is_some_and(|previous| {
                        let mapping = |config: &Config| config.devices.iter().find(|device| device.id == *id)
                            .map(|device| device.mapping(*measurement).to_owned());
                        previous.same_broker(&config) && mapping(previous) == mapping(&config)
                    }));
                }
                publish_readings(&config);
            }
            *previous = Some(config.clone());
            sender.send_replace(Some(config));
        }
        return;
    }
    let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
    let (sender, receiver) = watch::channel(Some(config.clone()));
    *previous = Some(config);
    if CONFIG.set(sender).is_ok() {
        handle.spawn(run(receiver));
    }
}

/// The cached reading of one device, or why it is unavailable.
pub(crate) fn reading(device: &MappedDevice) -> Result<FritzReading, String> {
    let cache = cache().lock().map_err(|_| "MQTT sensor cache is unavailable")?;
    cache.reading(device).ok_or_else(|| cache.unavailable_reason(device))
}

pub(crate) async fn test_connection(settings: &FritzSettings) -> Result<String, String> {
    let config = Config::new(settings, settings.mqtt_devices.iter().filter(|device| device.enabled));
    for device in &config.devices {
        if device.mappings.values().any(|mapping| !mapping.trim().is_empty() && parse_mapping(mapping).is_none()) {
            return Err(format!("{}: use exact topics without wildcards, optionally followed by # and a JSON Pointer such as #/power", device.display_name()));
        }
    }
    if config.topics().is_empty() {
        return Err("Configure at least one MQTT measurement topic".into());
    }
    let (mut stream, host) = connect(&config, true).await?;
    let _ = stream.write_all(&[0xE0, 0x00]).await;
    Ok(host)
}

trait MqttStream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> MqttStream for T {}
type Stream = Box<dyn MqttStream>;

async fn connect(config: &Config, test: bool) -> Result<(Stream, String), String> {
    let (host, port, secure) = config.validate()?;
    let tcp = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect((host.as_str(), port)))
        .await.map_err(|_| "MQTT broker connection timed out")?
        .map_err(|_| "MQTT broker is unavailable")?;
    let mut stream: Stream = if secure {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls = ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(tls));
        let server_name = ServerName::try_from(host.clone())
            .map_err(|_| "Invalid MQTT TLS server name")?;
        let stream = tokio::time::timeout(Duration::from_secs(5), connector.connect(server_name, tcp))
            .await.map_err(|_| "MQTT TLS handshake timed out")?
            .map_err(|_| "MQTT TLS certificate validation failed")?;
        Box::new(stream)
    } else {
        Box::new(tcp)
    };

    let client_id = if config.client_id.is_empty() {
        format!("cosmic-smartenergy-monitor-{}{}", std::process::id(), if test { "-test" } else { "" })
    } else if test {
        format!("{}-test", config.client_id)
    } else {
        config.client_id.clone()
    };
    let packet = connect_packet(&client_id, &config.username, &config.password)?;
    stream.write_all(&packet).await.map_err(|_| "Could not send MQTT CONNECT")?;
    let (header, body) = tokio::time::timeout(Duration::from_secs(5), read_packet(stream.as_mut()))
        .await.map_err(|_| "MQTT broker did not respond to CONNECT")?
        .map_err(|_| "MQTT broker closed the connection during CONNECT")?;
    if header >> 4 != 2 || body.len() != 2 || body[1] != 0 {
        return Err(match body.get(1).copied() {
            Some(4) | Some(5) => "MQTT broker rejected the username or password".into(),
            Some(1) => "MQTT broker rejected the protocol version".into(),
            Some(2) => "MQTT broker rejected the client ID".into(),
            Some(3) => "MQTT broker is unavailable".into(),
            _ => "MQTT broker returned an invalid CONNACK".into(),
        });
    }
    let topics = config.topics();
    let subscribe = subscribe_packet(&topics)?;
    stream.write_all(&subscribe).await.map_err(|_| "Could not subscribe to MQTT topics")?;
    let (header, body) = tokio::time::timeout(Duration::from_secs(5), read_packet(stream.as_mut()))
        .await.map_err(|_| "MQTT broker did not acknowledge topic subscriptions")?
        .map_err(|_| "MQTT connection closed before topic subscriptions were acknowledged")?;
    if header >> 4 != 9 || body.len() != topics.len() + 2 || body.get(..2) != Some(&[0_u8, 1_u8][..]) {
        return Err("MQTT broker returned an invalid SUBACK".into());
    }
    // A broker may refuse the topics of one device; keep monitoring the others.
    let refused = body[2..].iter().filter(|code| **code == 0x80).count();
    if refused > 0 && !test && refused < topics.len() {
        crate::diagnostics::warn(format!("MQTT broker refused {refused} of {} sensor topic subscriptions", topics.len()));
    } else if refused > 0 {
        return Err("MQTT broker refused one or more sensor topic subscriptions".into());
    }
    Ok((stream, host))
}

fn push_utf8(output: &mut Vec<u8>, value: &str) -> Result<(), String> {
    let bytes = value.as_bytes();
    let length = u16::try_from(bytes.len()).map_err(|_| "MQTT string exceeds the protocol limit")?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(bytes);
    Ok(())
}

fn push_remaining_length(mut length: usize, output: &mut Vec<u8>) -> Result<(), String> {
    if length > 268_435_455 { return Err("MQTT packet exceeds the protocol limit".into()); }
    loop {
        let mut byte = (length % 128) as u8;
        length /= 128;
        if length > 0 { byte |= 0x80; }
        output.push(byte);
        if length == 0 { break; }
    }
    Ok(())
}

fn connect_packet(client_id: &str, username: &str, password: &str) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    push_utf8(&mut body, "MQTT")?;
    let mut flags = 0x02;
    if !username.is_empty() { flags |= 0x80; }
    if !password.is_empty() { flags |= 0x40; }
    body.extend_from_slice(&[4, flags]);
    body.extend_from_slice(&(KEEP_ALIVE.as_secs() as u16).to_be_bytes());
    push_utf8(&mut body, client_id)?;
    if !username.is_empty() { push_utf8(&mut body, username)?; }
    if !password.is_empty() { push_utf8(&mut body, password)?; }
    let mut packet = vec![0x10];
    push_remaining_length(body.len(), &mut packet)?;
    packet.extend(body);
    Ok(packet)
}

fn subscribe_packet(topics: &[String]) -> Result<Vec<u8>, String> {
    let mut body = vec![0x00, 0x01];
    for topic in topics {
        push_utf8(&mut body, topic)?;
        body.push(1);
    }
    let mut packet = vec![0x82];
    push_remaining_length(body.len(), &mut packet)?;
    packet.extend(body);
    Ok(packet)
}

async fn read_packet<R: AsyncRead + Unpin + ?Sized>(stream: &mut R) -> Result<(u8, Vec<u8>), String> {
    let mut header = [0_u8; 1];
    stream.read_exact(&mut header).await.map_err(|_| "MQTT connection closed")?;
    let mut remaining = 0_usize;
    let mut multiplier = 1_usize;
    let mut complete = false;
    for _ in 0..4 {
        let mut byte = [0_u8; 1];
        stream.read_exact(&mut byte).await.map_err(|_| "Incomplete MQTT packet")?;
        remaining = remaining.saturating_add(((byte[0] & 0x7f) as usize).saturating_mul(multiplier));
        if byte[0] & 0x80 == 0 { complete = true; break; }
        multiplier = multiplier.saturating_mul(128);
    }
    if !complete { return Err("Invalid MQTT packet length".into()); }
    if remaining > MAX_PACKET_SIZE { return Err("MQTT packet exceeds the 1 MiB limit".into()); }
    let mut body = vec![0_u8; remaining];
    stream.read_exact(&mut body).await.map_err(|_| "Incomplete MQTT packet")?;
    Ok((header[0], body))
}

fn publish_message(header: u8, body: &[u8]) -> Option<(String, &[u8], Option<u16>)> {
    if body.len() < 2 { return None; }
    let topic_len = u16::from_be_bytes([body[0], body[1]]) as usize;
    let topic_end = 2_usize.checked_add(topic_len)?;
    let topic = std::str::from_utf8(body.get(2..topic_end)?).ok()?.to_owned();
    let qos = (header >> 1) & 0x03;
    if qos == 3 { return None; }
    let packet_id = if qos > 0 {
        let bytes = body.get(topic_end..topic_end.checked_add(2)?)?;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    } else {
        None
    };
    let payload_start = topic_end.checked_add(if qos > 0 { 2 } else { 0 })?;
    Some((topic, body.get(payload_start..)?, packet_id))
}

async fn run(mut receiver: watch::Receiver<Option<Config>>) {
    let mut failure_logged = false;
    let mut connected_once = false;
    loop {
        let Some(mut config) = receiver.borrow().clone() else {
            if receiver.changed().await.is_err() { return; }
            continue;
        };
        if config.topics().is_empty() || config.validate().is_err() {
            set_status("MQTT configuration is incomplete");
            if receiver.changed().await.is_err() { return; }
            continue;
        }
        set_status("Connecting to MQTT broker");
        let (stream, host) = match connect(&config, false).await {
            Ok(connection) => connection,
            Err(error) => {
                set_status(&error);
                publish_expired(&config);
                if !failure_logged {
                    crate::diagnostics::warn(format!("MQTT connection failed: {error}"));
                    failure_logged = true;
                }
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(5)) => {},
                    changed = receiver.changed() => if changed.is_err() { return; },
                }
                continue;
            }
        };
        if let Ok(mut cache) = cache().lock() { cache.connected = true; }
        if !connected_once || failure_logged {
            crate::diagnostics::info(format!("MQTT sensor subscription connected to {host}"));
        }
        connected_once = true;
        failure_logged = false;
        let (reader, mut writer) = tokio::io::split(stream);
        let (tx, mut rx) = mpsc::channel::<Result<(u8, Vec<u8>), String>>(16);
        let reader_task: JoinHandle<()> = tokio::spawn(async move {
            let mut reader = reader;
            loop {
                let packet = read_packet(&mut reader).await;
                let failed = packet.is_err();
                if tx.send(packet).await.is_err() || failed { break; }
            }
        });
        let mut keep_alive = tokio::time::interval(KEEP_ALIVE / 2);
        keep_alive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        keep_alive.tick().await;
        let mut reconfigure = false;
        loop {
            tokio::select! {
                changed = receiver.changed() => {
                    if changed.is_err() { reader_task.abort(); return; }
                    if let Some(updated) = receiver.borrow().clone()
                        && config.same_connection(&updated)
                    {
                        config = updated;
                        publish_readings(&config);
                        continue;
                    }
                    reconfigure = true;
                    break;
                }
                _ = keep_alive.tick() => {
                    publish_expired(&config);
                    if writer.write_all(&[0xC0, 0x00]).await.is_err() {
                        set_status("MQTT keep-alive failed");
                        break;
                    }
                }
                packet = rx.recv() => {
                    let Some(packet) = packet else { break };
                    match packet {
                        Ok((header, body)) if header >> 4 == 3 => {
                            if let Some((topic, payload, packet_id)) = publish_message(header, &body) {
                                if let Ok(mut cache) = cache().lock() {
                                    cache.update(&config, &topic, payload);
                                }
                                publish_readings(&config);
                                if let Some(packet_id) = packet_id {
                                    let acknowledgement = [0x40, 0x02, (packet_id >> 8) as u8, packet_id as u8];
                                    if writer.write_all(&acknowledgement).await.is_err() {
                                        set_status("MQTT message acknowledgement failed");
                                        break;
                                    }
                                }
                            }
                        }
                        Ok((header, _)) if header >> 4 == 14 => {}
                        Ok(_) => {}
                        Err(error) => {
                            set_status(&error);
                            break;
                        }
                    }
                }
            }
        }
        reader_task.abort();
        if reconfigure {
            set_status("Reconfiguring MQTT subscription");
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(350)) => break,
                    changed = receiver.changed() => if changed.is_err() { return; },
                }
            }
            continue;
        }
        set_status("MQTT connection lost; reconnecting");
        if !failure_logged {
            crate::diagnostics::warn("MQTT connection lost");
            failure_logged = true;
        }
        publish_expired(&config);
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(5)) => {},
            changed = receiver.changed() => if changed.is_err() { return; },
        }
    }
}

fn set_status(status: &str) {
    if let Ok(mut cache) = cache().lock() {
        cache.connected = false;
        cache.status = status.to_owned();
    }
}
