//! Read-only client connection to a headless monitor instance.
use crate::fritz::{FritzBoxSystemInfo, FritzDevice, FritzInternetBandwidth, FritzReading};
use crate::hue::{HueLight, HueSensor};
use crate::netatmo::NetatmoSensor;
use crate::weather::WeatherData;
use std::sync::{OnceLock, atomic::{AtomicU64, Ordering}};
use std::{fs, io::Write, os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt}, path::PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use futures::SinkExt;

static CLIENT_URL: OnceLock<String> = OnceLock::new();
static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static SNAPSHOT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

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
    /// Seconds until the publisher's next scheduled device refresh.
    /// Zero for publishers predating this field.
    #[serde(default)]
    pub refresh_interval_seconds: u64,
    pub devices: Vec<FritzReading>,
    pub known_devices: Vec<FritzDevice>,
    pub ains: Vec<String>,
    pub input_ains: Vec<String>,
    pub hue_lights: Vec<HueLight>,
    pub hue_sensors: Vec<HueSensor>,
    #[serde(default)]
    pub hue_room_scene_revision: std::collections::HashMap<String, u64>,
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
    /// Authoritative energy, battery and graph history from the monitoring master.
    #[serde(default)]
    pub(crate) energy_ledger: Option<crate::energy_ledger::EnergyLedger>,
    /// Read by local clients from the owner-only settings file, so credentials
    /// are never copied into a published snapshot.
    #[serde(skip)]
    pub(crate) settings: Option<Box<crate::fritz::FritzSettings>>,
}

impl Snapshot {
    /// Time allowed for a scheduled refresh to finish and be published.
    const REFRESH_GRACE_SECONDS: i64 = 60;

    /// A snapshot stays current until the publisher has missed its own next
    /// scheduled refresh; timestamps too far in the future are never trusted.
    pub fn is_stale(&self, now: i64) -> bool {
        let interval = i64::try_from(self.refresh_interval_seconds).unwrap_or(i64::MAX);
        let maximum_age = interval.saturating_add(Self::REFRESH_GRACE_SECONDS);
        now.saturating_sub(self.timestamp) > maximum_age
            || self.timestamp.saturating_sub(now) > Self::REFRESH_GRACE_SECONDS
    }
}

pub const LOCAL_CLIENT_URL: &str = "local://master";
const LOCAL_PROTOCOL_VERSION: u16 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalCommandEnvelope {
    version: u16,
    command: LocalCommand,
}

/// Answers a local command once the master has actually processed it.
#[derive(Debug, Clone)]
pub struct CommandReply(std::sync::Arc<std::sync::Mutex<Option<tokio::sync::oneshot::Sender<Result<(), String>>>>>);

impl CommandReply {
    fn new() -> (Self, tokio::sync::oneshot::Receiver<Result<(), String>>) {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        (Self(std::sync::Arc::new(std::sync::Mutex::new(Some(sender)))), receiver)
    }

    pub fn send(&self, result: Result<(), String>) {
        if let Some(sender) = self.0.lock().unwrap_or_else(|error| error.into_inner()).take() {
            let _ = sender.send(result);
        }
    }
}

/// Large enough for every saved graph and the complete device inventory.
const MAX_COMMAND_BYTES: usize = 256 * 1024;
const MAX_RESPONSE_BYTES: usize = 512;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum LocalCommand {
    SetDevicePower { ain: String, on: bool },
    SetHueLightPower { id: String, on: bool },
    SetHueMotionEnabled { id: String, enabled: bool },
    SetGroupLightsPower { name: String, on: bool },
    CycleGroupLightScene { name: String },
    SetHueLightAttributes { ids: Vec<String>, brightness: Option<f32>, color: Option<(f64, f64)> },
    /// Changed settings only; may contain credentials, so commands are never logged.
    UpdateSettings { changes: crate::fritz::SettingsEntries },
    SetBatteryLevel { percent: f64 },
}

fn local_command_path() -> PathBuf {
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        PathBuf::from(runtime_dir).join("cosmic-smartenergy-monitor.sock")
    } else {
        std::env::temp_dir().join(format!(
            "cosmic-smartenergy-monitor-{}.sock",
            unsafe { libc::geteuid() }
        ))
    }
}

pub async fn send_local_command(command: LocalCommand) -> Result<(), String> {
    tokio::time::timeout(Duration::from_secs(3), async {
        let mut stream = tokio::net::UnixStream::connect(local_command_path())
            .await.map_err(|error| format!("Cannot reach local monitoring master: {error}"))?;
        let envelope = LocalCommandEnvelope { version: LOCAL_PROTOCOL_VERSION, command };
        let mut payload = serde_json::to_vec(&envelope).map_err(|error| error.to_string())?;
        if payload.len() >= MAX_COMMAND_BYTES {
            return Err("Command is too large for the local monitoring master".to_owned());
        }
        payload.push(10);
        stream.write_all(&payload).await.map_err(|error| error.to_string())?;
        let mut response = Vec::new();
        let mut byte = [0_u8; 1];
        while response.len() < MAX_RESPONSE_BYTES {
            let count = stream.read(&mut byte).await.map_err(|error| error.to_string())?;
            if count == 0 || byte[0] == 10 { break; }
            response.push(byte[0]);
        }
        if response == b"ok" { Ok(()) }
        else { Err(String::from_utf8_lossy(&response).into_owned()) }
    }).await.map_err(|_| "Local monitoring master command timed out".to_owned())?
}

/// Removes the socket on shutdown only if the path still identifies the
/// exact socket inode created by this master.
struct LocalSocketPathGuard {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl Drop for LocalSocketPathGuard {
    fn drop(&mut self) {
        let Ok(metadata) = fs::symlink_metadata(&self.path) else {
            return;
        };
        if metadata.file_type().is_socket()
            && metadata.uid() == unsafe { libc::geteuid() }
            && metadata.dev() == self.device
            && metadata.ino() == self.inode
        {
            if let Err(error) = fs::remove_file(&self.path) {
                crate::diagnostics::warn(format!("Could not remove owned local command socket: {error}"));
            }
        }
    }
}

fn bind_local_command_socket() -> Result<(tokio::net::UnixListener, LocalSocketPathGuard), String> {
    let path = local_command_path();
    match fs::symlink_metadata(&path) {
        Ok(metadata) => {
            // Never unlink regular files, symlinks, sockets owned by another
            // UID, or a socket which still accepts connections.
            if !metadata.file_type().is_socket()
                || metadata.uid() != unsafe { libc::geteuid() }
            {
                return Err("Refusing to replace an unexpected local command socket path".into());
            }
            match std::os::unix::net::UnixStream::connect(&path) {
                Ok(_) => return Err("Another process is already listening on the local command socket".into()),
                Err(error) if matches!(
                    error.kind(),
                    std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
                ) => {
                    fs::remove_file(&path)
                        .map_err(|error| format!("Could not remove stale local command socket: {error}"))?;
                }
                Err(error) => return Err(format!("Could not verify existing local command socket: {error}")),
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect local command socket path: {error}")),
    }

    let listener = tokio::net::UnixListener::bind(&path)
        .map_err(|error| format!("Could not bind local command socket: {error}"))?;
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| format!("Could not inspect newly created local command socket: {error}"))?;
    let guard = LocalSocketPathGuard {
        path: path.clone(),
        device: metadata.dev(),
        inode: metadata.ino(),
    };
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure local command socket: {error}"))?;
    Ok((listener, guard))
}

pub async fn serve_local_commands(
    output: &mut futures::channel::mpsc::Sender<crate::app::Message>,
) {
    let (listener, _socket_path_guard) = match bind_local_command_socket() {
        Ok(socket) => socket,
        Err(error) => {
            crate::diagnostics::error(error);
            return;
        }
    };
    loop {
        let (mut stream, _) = match listener.accept().await {
            Ok(connection) => connection,
            Err(error) => {
                crate::diagnostics::warn(format!("Local command socket accept failed: {error}"));
                continue;
            }
        };
        let mut payload = Vec::with_capacity(128);
        let mut chunk = [0_u8; 4096];
        let mut complete = false;
        // Apply one deadline to the entire frame, not a fresh timeout for
        // every read; a peer must not keep the master occupied by drip-feeding.
        let frame_deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while payload.len() < MAX_COMMAND_BYTES {
            let count = match tokio::time::timeout_at(frame_deadline, stream.read(&mut chunk)).await {
                Ok(Ok(0)) => break,
                Ok(Ok(count)) => count,
                _ => break,
            };
            if let Some(end) = chunk[..count].iter().position(|byte| *byte == 10) {
                payload.extend_from_slice(&chunk[..end]);
                complete = true;
                break;
            }
            payload.extend_from_slice(&chunk[..count]);
        }
        let response = if complete {
            match serde_json::from_slice::<LocalCommandEnvelope>(&payload) {
                Ok(envelope) if envelope.version == LOCAL_PROTOCOL_VERSION => {
                    let mut processed = None;
                    let message = match envelope.command {
                        LocalCommand::SetDevicePower { ain, on } => crate::app::Message::SetDevicePower(ain, on),
                        LocalCommand::SetHueLightPower { id, on } => crate::app::Message::SetHueLightPower(id, on),
                        LocalCommand::SetHueMotionEnabled { id, enabled } => crate::app::Message::SetHueMotionEnabled(id, enabled),
                        LocalCommand::SetGroupLightsPower { name, on } => crate::app::Message::SetGroupLightsPower(name, on),
                        LocalCommand::CycleGroupLightScene { name } => crate::app::Message::CycleGroupLightScene(name),
                        LocalCommand::SetHueLightAttributes { ids, brightness, color } =>
                            crate::app::Message::SetHueLightAttributes(ids, brightness, color),
                        LocalCommand::UpdateSettings { changes } => {
                            let (reply, receiver) = CommandReply::new();
                            processed = Some(receiver);
                            crate::app::Message::UpdateSettingsFromPanel(changes, reply)
                        }
                        LocalCommand::SetBatteryLevel { percent } => {
                            let (reply, receiver) = CommandReply::new();
                            processed = Some(receiver);
                            crate::app::Message::SetBatteryLevelFromPanel(percent, reply)
                        }
                    };
                    if output.send(message).await.is_err() {
                        "master unavailable".to_owned()
                    } else if let Some(receiver) = processed {
                        // Answer before the client's own three-second deadline.
                        match tokio::time::timeout(Duration::from_secs(2), receiver).await {
                            Ok(Ok(Ok(()))) => "ok".to_owned(),
                            Ok(Ok(Err(error))) => error.replace(['\n', '\r'], " ")
                                .chars().take(MAX_RESPONSE_BYTES / 4).collect(),
                            _ => "master did not respond".to_owned(),
                        }
                    } else {
                        "ok".to_owned()
                    }
                }
                Ok(_) => "unsupported protocol version".to_owned(),
                Err(_) => "invalid command".to_owned(),
            }
        } else { "invalid command".to_owned() };
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.write_all(&[10]).await;
    }
}

fn local_snapshot_path() -> PathBuf {
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        PathBuf::from(runtime_dir).join("cosmic-smartenergy-monitor-snapshot.json")
    } else {
        std::env::temp_dir().join(format!(
            "cosmic-smartenergy-monitor-snapshot-{}.json",
            unsafe { libc::geteuid() }
        ))
    }
}

/// Atomically publish the latest in-memory monitoring state for local applet clients.
pub fn publish_local_snapshot(snapshot: &Snapshot) -> Result<(), String> {
    let path = local_snapshot_path();
    let sequence = SNAPSHOT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("{}.{}.tmp", std::process::id(), sequence));
    let payload = serde_json::to_vec(snapshot).map_err(|error| error.to_string())?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temporary)
        .map_err(|error| error.to_string())?;
    let result = (|| {
        file.write_all(&payload)?;
        file.sync_all()?;
        fs::rename(&temporary, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|error| error.to_string())
}

pub async fn fetch_snapshot(base_url: String) -> Result<Snapshot, String> {
    if base_url == LOCAL_CLIENT_URL {
        return tokio::task::spawn_blocking(|| {
            use std::io::Read;
            let file = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(local_snapshot_path())
                .map_err(|error| format!("Cannot read local monitoring master snapshot: {error}"))?;
            let metadata = file.metadata().map_err(|error| error.to_string())?;
            if !metadata.file_type().is_file()
                || metadata.uid() != unsafe { libc::geteuid() }
                || metadata.mode() & 0o077 != 0
            {
                return Err("Local monitoring master snapshot has unexpected ownership or permissions".to_owned());
            }
            if metadata.len() > 4 * 1024 * 1024 {
                return Err("Local monitoring master snapshot exceeds the 4 MiB limit".to_owned());
            }
            let mut bytes = Vec::new();
            file.take(4 * 1024 * 1024 + 1).read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            let mut snapshot: Snapshot = serde_json::from_slice(&bytes)
                .map_err(|_| "Local monitoring master returned an invalid snapshot".to_owned())?;
            snapshot.settings = match crate::fritz::FritzSettings::load_saved() {
                Ok(settings) => Some(Box::new(settings)),
                Err(error) => {
                    crate::diagnostics::warn(format!("Could not read shared settings: {error}"));
                    None
                }
            };
            Ok(snapshot)
        }).await.map_err(|error| error.to_string())?;
    }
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
