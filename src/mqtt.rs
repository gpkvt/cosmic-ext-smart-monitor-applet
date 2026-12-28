//! Persistent MQTT sensor subscription shared by desktop and headless monitoring.
use crate::fritz::{FritzReading, FritzSettings};
use reqwest::Url;
use std::{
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

const DEVICE_ID: &str = "MQTT:SENSORS";
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const STALE_AFTER: Duration = Duration::from_secs(5 * 60);
const MAX_PACKET_SIZE: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
struct Config {
    enabled: bool,
    name: String,
    broker_url: String,
    username: String,
    password: String,
    client_id: String,
    power_topic: String,
    temperature_topic: String,
    humidity_topic: String,
    co2_topic: String,
    pressure_topic: String,
    noise_topic: String,
    illuminance_topic: String,
}

impl From<&FritzSettings> for Config {
    fn from(settings: &FritzSettings) -> Self {
        Self {
            enabled: settings.mqtt_enabled,
            name: settings.mqtt_name.trim().to_owned(),
            broker_url: settings.mqtt_broker_url.trim().to_owned(),
            username: settings.mqtt_username.trim().to_owned(),
            password: settings.mqtt_password.clone(),
            client_id: settings.mqtt_client_id.trim().to_owned(),
            power_topic: settings.mqtt_power_topic.trim().to_owned(),
            temperature_topic: settings.mqtt_temperature_topic.trim().to_owned(),
            humidity_topic: settings.mqtt_humidity_topic.trim().to_owned(),
            co2_topic: settings.mqtt_co2_topic.trim().to_owned(),
            pressure_topic: settings.mqtt_pressure_topic.trim().to_owned(),
            noise_topic: settings.mqtt_noise_topic.trim().to_owned(),
            illuminance_topic: settings.mqtt_illuminance_topic.trim().to_owned(),
        }
    }
}

impl Config {
    fn same_connection(&self, other: &Self) -> bool {
        self.enabled == other.enabled
            && self.broker_url == other.broker_url
            && self.username == other.username
            && self.password == other.password
            && self.client_id == other.client_id
            && self.power_topic == other.power_topic
            && self.temperature_topic == other.temperature_topic
            && self.humidity_topic == other.humidity_topic
            && self.co2_topic == other.co2_topic
            && self.pressure_topic == other.pressure_topic
            && self.noise_topic == other.noise_topic
            && self.illuminance_topic == other.illuminance_topic
    }

    fn topics(&self) -> Vec<String> {
        let mut topics = Vec::new();
        for topic in [
            &self.power_topic, &self.temperature_topic, &self.humidity_topic,
            &self.co2_topic, &self.pressure_topic, &self.noise_topic, &self.illuminance_topic,
        ] {
            if !topic.is_empty() && !topics.contains(topic) {
                topics.push(topic.clone());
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
        if self.topics().is_empty() {
            return Err("Configure at least one MQTT measurement topic".into());
        }
        for topic in self.topics() {
            if topic.is_empty() || topic.len() > u16::MAX as usize
                || topic.chars().any(|character| matches!(character, '+' | '#' | '\0'))
            {
                return Err("MQTT measurement topics must be exact topics without wildcards".into());
            }
        }
        if self.client_id.len() > 128 || self.client_id.contains('\0') {
            return Err("MQTT client ID must be at most 128 bytes".into());
        }
        Ok((host, port, secure))
    }

    fn configured(&self) -> bool {
        self.validate().is_ok()
    }
}

#[derive(Clone, Copy)]
struct Sample {
    value: f64,
    at: Instant,
}

#[derive(Default)]
struct Cache {
    power: Option<Sample>,
    temperature: Option<Sample>,
    humidity: Option<Sample>,
    co2: Option<Sample>,
    pressure: Option<Sample>,
    noise: Option<Sample>,
    illuminance: Option<Sample>,
    status: String,
}

impl Cache {
    fn update(&mut self, config: &Config, topic: &str, payload: &[u8]) {
        let value = std::str::from_utf8(payload).ok()
            .and_then(|payload| payload.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite());
        let sample = value.map(|value| Sample { value, at: Instant::now() });
        let topic_matches = |configured: &str| !configured.is_empty() && configured == topic;
        if topic_matches(&config.power_topic) {
            self.power = sample.filter(|sample| (-1_000_000.0..=1_000_000.0).contains(&sample.value));
        }
        if topic_matches(&config.temperature_topic) {
            self.temperature = sample.filter(|sample| (-100.0..=150.0).contains(&sample.value));
        }
        if topic_matches(&config.humidity_topic) {
            self.humidity = sample.filter(|sample| (0.0..=100.0).contains(&sample.value));
        }
        if topic_matches(&config.co2_topic) {
            self.co2 = sample.filter(|sample| (0.0..=100_000.0).contains(&sample.value));
        }
        if topic_matches(&config.pressure_topic) {
            self.pressure = sample.filter(|sample| (100.0..=2_000.0).contains(&sample.value));
        }
        if topic_matches(&config.noise_topic) {
            self.noise = sample.filter(|sample| (0.0..=200.0).contains(&sample.value));
        }
        if topic_matches(&config.illuminance_topic) {
            self.illuminance = sample.filter(|sample| (0.0..=200_000.0).contains(&sample.value));
        }
    }

    fn fresh(sample: Option<Sample>) -> Option<f64> {
        sample.filter(|sample| sample.at.elapsed() <= STALE_AFTER).map(|sample| sample.value)
    }

    fn expire(sample: &mut Option<Sample>) -> bool {
        if sample.as_ref().is_some_and(|sample| sample.at.elapsed() > STALE_AFTER) {
            *sample = None;
            true
        } else {
            false
        }
    }

    fn expire_stale(&mut self) -> bool {
        let mut changed = false;
        changed |= Self::expire(&mut self.power);
        changed |= Self::expire(&mut self.temperature);
        changed |= Self::expire(&mut self.humidity);
        changed |= Self::expire(&mut self.co2);
        changed |= Self::expire(&mut self.pressure);
        changed |= Self::expire(&mut self.noise);
        changed |= Self::expire(&mut self.illuminance);
        changed
    }

    fn reading(&self, config: &Config) -> Option<FritzReading> {
        let power = Self::fresh(self.power);
        let temperature = Self::fresh(self.temperature);
        let humidity = Self::fresh(self.humidity);
        let co2 = Self::fresh(self.co2);
        let pressure = Self::fresh(self.pressure);
        let noise = Self::fresh(self.noise);
        let illuminance = Self::fresh(self.illuminance);
        if [power, temperature, humidity, co2, pressure, noise, illuminance].iter().all(Option::is_none) {
            return None;
        }
        Some(FritzReading {
            ain: DEVICE_ID.into(),
            name: if config.name.is_empty() { "MQTT sensors".into() } else { config.name.clone() },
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
}

static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
static READINGS: OnceLock<watch::Sender<Option<FritzReading>>> = OnceLock::new();
static CONFIG: OnceLock<watch::Sender<Option<Config>>> = OnceLock::new();
static CONFIG_STATE: OnceLock<Mutex<Option<Config>>> = OnceLock::new();

fn cache() -> &'static Mutex<Cache> {
    CACHE.get_or_init(|| Mutex::new(Cache::default()))
}

fn reading_sender() -> &'static watch::Sender<Option<FritzReading>> {
    READINGS.get_or_init(|| watch::channel(None).0)
}

fn publish_reading(reading: Option<FritzReading>) {
    reading_sender().send_replace(reading);
}

pub(crate) fn subscribe() -> watch::Receiver<Option<FritzReading>> {
    reading_sender().subscribe()
}

fn publish_stale_state(config: &Config) {
    let update = cache().lock().ok().and_then(|mut cache| {
        if !cache.expire_stale() {
            return None;
        }
        let reading = cache.reading(config);
        cache.status = if reading.is_some() {
            "Connected".into()
        } else {
            "MQTT sensor messages are stale".into()
        };
        Some(reading)
    });
    if let Some(reading) = update {
        publish_reading(reading);
    }
}

pub(crate) fn configured(settings: &FritzSettings) -> bool {
    Config::from(settings).configured()
}

pub(crate) fn selected(settings: &FritzSettings) -> bool {
    configured(settings) && settings.ains.iter().any(|id| crate::device::is_mqtt(id))
}

/// Update the persistent worker's configuration. The same worker is used in
/// both the applet runtime and the headless Tokio runtime.
pub(crate) fn configure(settings: &FritzSettings) {
    let mut config = Config::from(settings);
    config.enabled &= settings.ains.iter().any(|id| crate::device::is_mqtt(id));
    let _ = reading_sender();
    let state = CONFIG_STATE.get_or_init(|| Mutex::new(None));
    let Ok(mut previous) = state.lock() else { return };
    if let Some(sender) = CONFIG.get() {
        if previous.as_ref() != Some(&config) {
            if previous.as_ref().is_none_or(|previous| !previous.same_connection(&config)) {
                if let Ok(mut cache) = cache().lock() {
                    cache.power = None;
                    cache.temperature = None;
                    cache.humidity = None;
                    cache.co2 = None;
                    cache.pressure = None;
                    cache.noise = None;
                    cache.illuminance = None;
                    cache.status = "MQTT configuration changed".into();
                }
                publish_reading(None);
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

pub(crate) fn reading(settings: &FritzSettings) -> Result<FritzReading, String> {
    let config = Config::from(settings);
    let cache = cache().lock().map_err(|_| "MQTT sensor cache is unavailable")?;
    cache.reading(&config).ok_or_else(|| {
        if cache.status.is_empty() {
            "Waiting for MQTT sensor messages (retained messages are recommended)".into()
        } else {
            cache.status.clone()
        }
    })
}

pub(crate) async fn test_connection(settings: &FritzSettings) -> Result<String, String> {
    let config = Config::from(settings);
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
    if body[2..].contains(&0x80) {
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
        if !config.configured() {
            set_status("MQTT configuration is incomplete");
            if receiver.changed().await.is_err() { return; }
            continue;
        }
        set_status("Connecting to MQTT broker");
        let (stream, host) = match connect(&config, false).await {
            Ok(connection) => connection,
            Err(error) => {
                set_status(&error);
                publish_stale_state(&config);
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
        set_status("Connected; waiting for MQTT sensor messages");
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
                        let reading = cache().lock().ok().and_then(|cache| cache.reading(&config));
                        publish_reading(reading);
                        continue;
                    }
                    reconfigure = true;
                    break;
                }
                _ = keep_alive.tick() => {
                    publish_stale_state(&config);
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
                                let reading = if let Ok(mut cache) = cache().lock() {
                                    cache.update(&config, &topic, payload);
                                    let reading = cache.reading(&config);
                                    cache.status = if reading.is_some() {
                                        "Connected".into()
                                    } else {
                                        "Waiting for MQTT sensor messages".into()
                                    };
                                    reading
                                } else { None };
                                publish_reading(reading);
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
        publish_stale_state(&config);
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(5)) => {},
            changed = receiver.changed() => if changed.is_err() { return; },
        }
    }
}

fn set_status(status: &str) {
    if let Ok(mut cache) = cache().lock() {
        cache.status = status.to_owned();
    }
}

pub(crate) const DEVICE_ID_KEY: &str = DEVICE_ID;
