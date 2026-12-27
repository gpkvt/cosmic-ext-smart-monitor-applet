//! Optional local TP-Link Kasa/Tapo backend. No cloud requests or Cargo dependencies.
use crate::fritz::{FritzDevice, FritzNativeHistory, FritzReading, FritzSettings};
use serde::Deserialize;
use std::{collections::{BTreeMap, HashMap}, path::PathBuf, process::Stdio, time::Duration};
use tokio::io::AsyncWriteExt;

#[derive(Deserialize)]
struct Reading {
    id: String,
    name: String,
    power_w: Option<f64>,
    power_meter: bool,
    state: Option<bool>,
    daily_wh: BTreeMap<String, f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Response {
    rows: Vec<Reading>,
    errors: HashMap<String, String>,
    failure: Option<String>,
}

async fn request(settings: &FritzSettings, mode: &str, ids: &[String], on: bool, backfill: bool) -> Result<Response, String> {
    let venv = std::env::var_os("HOME").map(PathBuf::from)
        .map(|home| home.join(".local/share/cosmic-smartenergy-monitor/kasa-venv/bin/python"));
    let python = match venv {
        Some(path) if tokio::fs::try_exists(&path).await.unwrap_or(false) => path,
        _ => PathBuf::from("python3"),
    };
    let input = serde_json::to_vec(&serde_json::json!({
        "mode": mode, "ids": ids, "on": on, "backfill": backfill,
        "username": settings.kasa_username, "password": settings.kasa_password,
        "hosts": settings.kasa_device_ips.split(',').map(str::trim).filter(|host| !host.is_empty()).collect::<Vec<_>>(),
    })).map_err(|_| "Cannot prepare Kasa request")?;
    let mut child = tokio::process::Command::new(python)
        .args(["-I", "-c", include_str!("kasa_backend.py")])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .kill_on_drop(true).spawn().map_err(|_| "Cannot start the optional Kasa Python backend")?;
    let mut stdin = child.stdin.take().ok_or("Cannot open Kasa request stream")?;
    stdin.write_all(&input).await.map_err(|_| "Cannot send Kasa request")?;
    drop(stdin);
    let output = tokio::time::timeout(Duration::from_secs(90), child.wait_with_output()).await
        .map_err(|_| "Kasa request timed out")?
        .map_err(|_| "Kasa backend failed")?;
    if !output.status.success() || output.stdout.len() > 2 * 1024 * 1024 {
        return Err("Invalid response from Kasa backend".into());
    }
    let response: Response = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Invalid JSON from Kasa backend")?;
    if let Some(error) = response.failure.as_ref() { return Err(error.clone()); }
    Ok(response)
}

pub async fn check_credentials(settings: &FritzSettings) -> Result<(), String> {
    if settings.kasa_username.trim().is_empty() || settings.kasa_password.is_empty() {
        return Err("Enter the TP-Link account email and password first".into());
    }
    let devices = discover(settings).await?;
    if devices.is_empty() {
        return Err("No reachable Kasa device could verify the credentials".into());
    }
    Ok(())
}

pub async fn discover(settings: &FritzSettings) -> Result<Vec<FritzDevice>, String> {
    let response = request(settings, "discover", &[], false, false).await?;
    for (host, error) in &response.errors {
        crate::diagnostics::warn(format!("Kasa discovery ({host}): {error}"));
    }
    if response.rows.is_empty() {
        let details = response.errors.values().take(3).cloned().collect::<Vec<_>>().join("; ");
        return Err(if details.is_empty() {
            "No compatible Kasa devices discovered; check local network and credentials".into()
        } else {
            format!("Kasa discovery found no usable devices: {details}")
        });
    }
    Ok(response.rows.into_iter().map(|row| FritzDevice {
        ain: row.id, name: row.name, power_meter_capability: Some(row.power_meter),
    }).collect())
}

pub async fn fetch(settings: &FritzSettings, ids: &[String], backfill: bool)
    -> Result<(Vec<FritzReading>, Vec<FritzNativeHistory>, HashMap<String, String>), String>
{
    let response = request(settings, "poll", ids, false, backfill).await?;
    let mut readings = Vec::new();
    let mut history = Vec::new();
    for row in response.rows {
        let power = row.power_w.filter(|w| w.is_finite() && *w >= 0.0);
        let daily_wh: Vec<_> = row.daily_wh.into_iter()
            .filter_map(|(date, wh)| {
                if !wh.is_finite() || wh < 0.0 { return None; }
                chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").ok().map(|date| (date, wh))
            }).collect();
        if !daily_wh.is_empty() {
            history.push(FritzNativeHistory { ain: row.id.clone(), daily_wh, power_history: Vec::new() });
        }
        readings.push(FritzReading {
            ain: row.id, name: row.name, power_w: power.unwrap_or_default().round() as i64,
            has_power_meter: power.is_some(), temperature_c: f64::NAN,
            power_state: row.state, power_controllable: row.state.is_some(), power_toggle_allowed: row.state.is_some(),
        });
    }
    Ok((readings, history, response.errors))
}

pub async fn set_power(settings: &FritzSettings, id: String, on: bool) -> Result<(), String> {
    if !settings.kasa_enabled { return Err("Kasa is disabled".into()); }
    let response = request(settings, "set", &[id.clone()], on, false).await?;
    if let Some(error) = response.errors.get(&id) { return Err(error.clone()); }
    if response.rows.iter().any(|row| row.id == id && row.state == Some(on)) { Ok(()) }
    else { Err("Kasa device did not confirm the requested switch state".into()) }
}
