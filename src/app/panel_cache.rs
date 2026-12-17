//! Disposable display-only snapshot; never feed cached values to monitoring.
use super::AppModel;
use crate::fritz::FritzSettings;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    signature: u64,
    saved_at: i64,
    pub(super) output_w: Option<i64>,
    pub(super) input_w: Option<i64>,
    pub(super) temperature: Option<f64>,
    pub(super) outdoor_temperature: Option<f64>,
    pub(super) humidity: Option<f64>,
    pub(super) outdoor_humidity: Option<f64>,
    pub(super) bandwidth: Option<(u64, u64)>,
}

fn signature(settings: &FritzSettings) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut inputs: Vec<_> = settings.input_ains.iter().map(|id| id.as_str()).collect();
    inputs.sort_unstable();
    // Only non-secret source and selection settings; no credentials on disk.
    (&settings.url, &settings.username, &settings.ains, inputs,
        &settings.device_parents, settings.kasa_enabled, &settings.hue_bridge_ip,
        settings.blink_enabled, &settings.netatmo_client_id).hash(&mut hasher);
    (&settings.hidden_hue_devices, &settings.hidden_blink_devices,
        &settings.hidden_netatmo_devices, &settings.outdoor_temperature_devices,
        &settings.temperature_order, settings.panel_average_temperature,
        settings.panel_exclude_outdoor_temperature, &settings.panel_temperature_device,
        settings.panel_average_humidity, settings.panel_exclude_outdoor_humidity,
        &settings.panel_humidity_device).hash(&mut hasher);
    hasher.finish()
}

fn path() -> Option<PathBuf> {
    let root = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(root.join("cosmic-smartenergy-monitor").join("panel-readings.json"))
}

impl Snapshot {
    pub(super) fn matches(&self, settings: &FritzSettings) -> bool {
        self.signature == signature(settings) && self.recent()
    }

    pub(super) fn recent(&self) -> bool {
        let age = chrono::Utc::now().timestamp().saturating_sub(self.saved_at);
        (0..=3600).contains(&age)
    }

    pub(super) fn capture(app: &AppModel) -> Option<Self> {
        let power = app.live.power;
        let snapshot = Self {
            signature: signature(&app.settings),
            saved_at: chrono::Utc::now().timestamp(),
            output_w: power.has_output.then_some(power.output_w),
            input_w: power.has_input.then_some(power.input_w),
            temperature: app.live.temperature.filter(|v| v.is_finite()),
            outdoor_temperature: app.live.outdoor_temperature.filter(|v| v.is_finite()),
            humidity: app.live.humidity.filter(|v| v.is_finite()),
            outdoor_humidity: app.live.outdoor_humidity.filter(|v| v.is_finite()),
            bandwidth: app.internet_bandwidth.as_ref().map(|v| (v.download_bits_per_second, v.upload_bits_per_second)),
        };
        (snapshot.output_w.is_some() || snapshot.input_w.is_some()
            || snapshot.temperature.is_some() || snapshot.outdoor_temperature.is_some()
            || snapshot.humidity.is_some() || snapshot.outdoor_humidity.is_some()
            || snapshot.bandwidth.is_some()).then_some(snapshot)
    }

    pub(super) fn save(self) {
        use std::io::Write;
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let path = path().ok_or("no cache directory")?;
            let parent = path.parent().ok_or("no cache parent")?;
            std::fs::create_dir_all(parent)?;
            let temp = parent.join(format!(".panel-readings.{}.tmp", std::process::id()));
            let bytes = serde_json::to_vec(&self)?;
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            if let Err(error) = options.open(&temp).and_then(|mut file| {
                file.write_all(&bytes)?;
                std::fs::rename(&temp, &path)
            }) {
                let _ = std::fs::remove_file(temp);
                return Err(error.into());
            }
            Ok(())
        })();
        if let Err(error) = result {
            crate::diagnostics::debug(format!("Panel cache write failed: {error}"));
        }
    }

    pub(super) fn load() -> Option<Self> {
        serde_json::from_slice(&std::fs::read(path()?).ok()?).ok()
    }
}
