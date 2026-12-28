//! Read-only Blink cloud inventory. Authentication is established separately
//! with packaging/blink-login.py; never store the account password.
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::{fs::{MetadataExt, OpenOptionsExt}, io::AsRawFd},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_JSON: usize = 2 * 1024 * 1024;
const TOKEN_URL: &str = "https://api.oauth.blink.com/oauth/token";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BlinkCamera {
    pub id: String,
    pub name: String,
    pub doorbell: bool,
    pub online: Option<bool>,
    pub temperature_c: Option<f64>,
    pub battery_low: Option<bool>,
    pub battery_voltage: Option<f64>,
    /// Configuration, not a live motion event.
    pub motion_enabled: Option<bool>,
}

impl BlinkCamera {
    pub fn clear_readings(&mut self) {
        self.online = None;
        self.temperature_c = None;
        self.battery_low = None;
        self.battery_voltage = None;
        self.motion_enabled = None;
    }
}

#[derive(Deserialize, Serialize)]
struct Session {
    token: String,
    refresh_token: String,
    hardware_id: String,
    expiration_date: f64,
    region_id: String,
    account_id: String,
}

fn session_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home).join(".config/cosmic_smartenergy_monitor.blink.json"))
}

fn private_file(file: &File) -> Result<(), String> {
    let meta = file.metadata().map_err(|_| "Cannot inspect Blink session file")?;
    if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return Err("Blink session files must be owned by the current user with mode 0600".into());
    }
    Ok(())
}

fn read_session(path: &Path) -> Result<Session, String> {
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(path)
        .map_err(|_| "Run the Blink login helper before connecting")?;
    private_file(&file)?;
    let mut bytes = Vec::new();
    file.take((MAX_JSON + 1) as u64).read_to_end(&mut bytes)
        .map_err(|_| "Cannot read Blink session")?;
    if bytes.len() > MAX_JSON { return Err("Invalid Blink session".into()); }
    let session: Session = serde_json::from_slice(&bytes).map_err(|_| "Invalid Blink session")?;
    // Only send credentials to a validated Blink host, not an arbitrary URL.
    if session.region_id.is_empty() || session.region_id.len() > 32
        || !session.region_id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        || session.account_id.is_empty() || !session.account_id.bytes().all(|b| b.is_ascii_digit())
        || session.hardware_id.is_empty() || session.refresh_token.is_empty()
    {
        return Err("Invalid Blink session".into());
    }
    Ok(session)
}

fn save_session(path: &Path, session: &Session) -> Result<(), String> {
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600)
        .open(&tmp).map_err(|_| "Cannot save renewed Blink session")?;
    let result = (|| {
        serde_json::to_writer(&mut file, session).map_err(|_| "Cannot save renewed Blink session")?;
        file.flush().map_err(|_| "Cannot save renewed Blink session")?;
        file.sync_all().map_err(|_| "Cannot save renewed Blink session")?;
        fs::rename(&tmp, path).map_err(|_| "Cannot save renewed Blink session")?;
        Ok(())
    })();
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}

fn lock_session(path: &Path) -> Result<File, String> {
    let lock = OpenOptions::new().read(true).write(true).create(true).mode(0o600)
        .custom_flags(libc::O_NOFOLLOW).open(path.with_extension("lock"))
        .map_err(|_| "Cannot lock Blink session")?;
    private_file(&lock)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("Blink session is in use; retry later".into());
    }
    Ok(lock)
}

async fn json(mut response: Response) -> Result<Value, String> {
    if !response.status().is_success() {
        return Err(format!("Blink API returned HTTP {}", response.status().as_u16()));
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Blink response interrupted")? {
        if data.len().saturating_add(chunk.len()) > MAX_JSON {
            return Err("Blink response exceeds the size limit".into());
        }
        data.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&data).map_err(|_| "Blink returned malformed JSON".into())
}

fn now_epoch() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

async fn renew(client: &Client, path: &Path, session: &mut Session) -> Result<(), String> {
    let response = client.post(TOKEN_URL)
        .header("User-Agent", "Blink/2511191620 CFNetwork/3860.200.71 Darwin/25.1.0")
        .form(&[
            ("grant_type", "refresh_token"), ("client_id", "ios"), ("scope", "client"),
            ("refresh_token", session.refresh_token.as_str()), ("hardware_id", session.hardware_id.as_str()),
        ])
        .send().await.map_err(|_| "Blink OAuth service is unavailable")?;
    let value = json(response).await?;
    session.token = value["access_token"].as_str().filter(|s| !s.is_empty())
        .ok_or("Blink OAuth response contains no access token")?.to_owned();
    if let Some(token) = value["refresh_token"].as_str().filter(|s| !s.is_empty()) {
        session.refresh_token = token.to_owned();
    }
    session.expiration_date = now_epoch() + value["expires_in"].as_f64()
        .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(3600.0);
    // Persist rotation before any further request can fail.
    save_session(path, session)
}

fn numeric_id(value: &Value) -> Option<String> {
    if let Some(number) = value.as_u64() { return Some(number.to_string()); }
    value.as_str().filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).map(str::to_owned)
}

fn parse_cameras(value: &Value) -> Result<Vec<BlinkCamera>, String> {
    let mut cameras = Vec::new();
    let mut recognized = false;
    for (key, kind) in [("cameras", "CAMERA"), ("owls", "MINI"), ("doorbells", "DOORBELL")] {
        let Some(items) = value.get(key).and_then(Value::as_array) else { continue; };
        recognized = true;
        for item in items {
            let (Some(id), Some(network)) = (numeric_id(&item["id"]), numeric_id(&item["network_id"])) else { continue; };
            let Some(name) = item["name"].as_str().filter(|name| !name.trim().is_empty()) else { continue; };
            let online = match item["status"].as_str() {
                Some("online" | "done") => Some(true),
                Some("offline") => Some(false),
                _ => None,
            };
            let available = online != Some(false);
            // Blink reports Fahrenheit. The homescreen contains last-reported
            // values, not an on-demand temperature measurement.
            let temp = item["signals"]["temp"].as_f64().or_else(|| item["temperature"].as_f64())
                .map(|f| (f - 32.0) * 5.0 / 9.0)
                .filter(|c| available && c.is_finite() && (-60.0..=100.0).contains(c));
            let battery_low = match item["battery_state"].as_str().or_else(|| item["battery"].as_str()) {
                Some("low" | "replace") if available => Some(true),
                Some("ok" | "normal") if available => Some(false),
                _ => None,
            };
            cameras.push(BlinkCamera {
                id: format!("BLINK{kind}N{network}D{id}"),
                name: name.to_owned(),
                doorbell: kind == "DOORBELL",
                online,
                temperature_c: temp,
                battery_low,
                battery_voltage: item["battery_voltage"].as_f64().map(|v| v / 100.0)
                    .filter(|v| available && v.is_finite() && *v > 0.0),
                motion_enabled: item["enabled"].as_bool().filter(|_| available),
            });
        }
    }
    if !recognized { return Err("Blink response contains no camera inventory".into()); }
    cameras.sort_by(|a, b| a.id.cmp(&b.id));
    cameras.dedup_by(|a, b| a.id == b.id);
    Ok(cameras)
}

pub async fn fetch_cameras(minutes: u16, manual: bool) -> Result<Vec<BlinkCamera>, String> {
    let _gate = crate::refresh_gate::BLINK.enter_cloud(crate::monitoring::cloud_refresh_delay(minutes), manual).await;
    let path = session_path()?;
    // The same advisory lock is used by the setup helper and headless mode.
    // It prevents two processes from rotating the same refresh token.
    let _lock = lock_session(&path)?;
    let mut session = read_session(&path)?;
    let client = Client::builder().timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none()).build()
        .map_err(|_| "Could not create Blink HTTPS client")?;
    if session.token.is_empty() || session.expiration_date <= now_epoch() + 60.0 {
        renew(&client, &path, &mut session).await?;
    }
    let url = format!("https://rest-{}.immedia-semi.com/api/v3/accounts/{}/homescreen",
        session.region_id, session.account_id);
    let response = client.get(&url).bearer_auth(&session.token).send().await
        .map_err(|_| "Blink cloud API is unavailable")?;
    // If the server invalidated an otherwise unexpired access token, renew once.
    let response = if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        renew(&client, &path, &mut session).await?;
        client.get(&url).bearer_auth(&session.token).send().await
            .map_err(|_| "Blink cloud API is unavailable")?
    } else { response };
    parse_cameras(&json(response).await?)
}
