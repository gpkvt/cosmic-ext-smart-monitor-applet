use super::environment::format_temperature;
use crate::fritz::{FritzDevice, FritzReading, TemperatureAlertThresholds};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub(super) fn device_matches_search(device: &FritzDevice, query: &str) -> bool {
    let query = query.trim();
    query.is_empty()
        || device.name.to_lowercase().contains(&query.to_lowercase())
        || device.ain.to_lowercase().contains(&query.to_lowercase())
}

/// Keep a CO₂ alert active until the reading has fallen well below its trigger.
/// This hysteresis prevents repeated ventilation alerts when readings fluctuate
/// around the configured threshold. Missing/offline measurements preserve state.
pub(super) fn netatmo_co2_alert_state(
    previously_above: Option<bool>,
    ppm: Option<f64>,
    threshold: u16,
) -> Option<bool> {
    let ppm = ppm.filter(|value| value.is_finite() && *value >= 0.0)?;
    let threshold = f64::from(threshold);
    let reset_threshold = f64::from(
        (threshold as u16).saturating_sub(((threshold as u16) / 5).max(100)),
    );
    Some(if previously_above == Some(true) {
        ppm > reset_threshold
    } else {
        ppm > threshold
    })
}

pub(super) fn notify_netatmo_co2_alert(name: &str, ppm: f64, threshold: u16) {
    let _ = notify_rust::Notification::new()
        .summary(&format!("High CO₂: {name}"))
        .body(&format!(
            "{ppm:.0} ppm (limit: {threshold} ppm). Ventilate the room."
        ))
        .show();
}

pub(super) fn temperature_outside_limits(temperature: f64, thresholds: TemperatureAlertThresholds) -> bool {
    temperature > f64::from(thresholds.high_c) || temperature < f64::from(thresholds.low_c)
}

const NOTIFICATION_COOLDOWN: Duration = Duration::from_secs(15 * 60);

pub(super) fn allow_notification(muted: bool, times: &mut HashMap<String, Instant>, key: String, now: Instant) -> bool {
    if muted || times.get(&key).is_some_and(|last| now.saturating_duration_since(*last) < NOTIFICATION_COOLDOWN) {
        return false;
    }
    times.insert(key, now);
    true
}

pub(super) fn should_notify_temperature_alert(
    previously_outside: Option<bool>,
    currently_outside: bool,
) -> bool {
    previously_outside == Some(false) && currently_outside
}

pub(super) const OFFLINE_GRACE_PERIOD: Duration = Duration::from_secs(5 * 60);

/// Track missing devices without marking them inactive until the recovery
/// window expires. A live reading cancels a pending warning silently.
pub(super) fn update_missing_device_state(
    pending: &mut HashMap<String, (Instant, String)>,
    inactive: &mut HashSet<String>,
    missing_devices: &[(String, String)],
    readings: &[FritzReading],
    pending_targets: &HashMap<String, bool>,
    now: Instant,
) -> (Vec<String>, Vec<String>) {
    let current: HashMap<String, String> = missing_devices
        .iter()
        .filter_map(|(id, name)| {
            let key = crate::fritz::canonical_device_key(id);
            (!pending_targets.contains_key(&key)).then(|| (key, name.clone()))
        })
        .collect();
    let live: HashMap<String, String> = readings
        .iter()
        .map(|reading| (crate::fritz::canonical_device_key(&reading.ain), reading.name.clone()))
        .collect();

    let recovered: Vec<String> = inactive.iter()
        .filter_map(|id| live.get(id).cloned())
        .collect();
    inactive.retain(|id| current.contains_key(id) && !live.contains_key(id));
    pending.retain(|id, _| current.contains_key(id) && !live.contains_key(id) && !inactive.contains(id));

    for (id, name) in current {
        if !inactive.contains(&id) {
            pending.entry(id).or_insert((now, name));
        }
    }

    let newly_inactive = expire_missing_devices(pending, inactive, now);
    (newly_inactive, recovered)
}

/// Move devices to the inactive list only after the full recovery window.
pub(super) fn expire_missing_devices(
    pending: &mut HashMap<String, (Instant, String)>,
    inactive: &mut HashSet<String>,
    now: Instant,
) -> Vec<String> {
    let expired: Vec<(String, String)> = pending.iter()
        .filter(|(_, (since, _))| now.saturating_duration_since(*since) >= OFFLINE_GRACE_PERIOD)
        .map(|(id, (_, name))| (id.clone(), name.clone()))
        .collect();
    for (id, _) in &expired {
        pending.remove(id);
        inactive.insert(id.clone());
    }
    expired.into_iter().map(|(_, name)| name).collect()
}

/// Return only persisted, selected and confirmed-missing metered devices.
/// A pending/failed refresh is not proof that every saved device is inactive,
/// and a live reading always wins over an obsolete missing-device marker.
pub(super) fn inactive_saved_device_ids(
    devices: &[FritzDevice],
    selected_ains: &[String],
    missing_ains: &HashSet<String>,
    readings: &[FritzReading],
) -> Vec<String> {
    let selected: HashSet<String> = selected_ains
        .iter()
        .map(|id| crate::fritz::canonical_device_key(id))
        .collect();
    let live: HashSet<String> = readings
        .iter()
        .map(|reading| crate::fritz::canonical_device_key(&reading.ain))
        .collect();
    devices
        .iter()
        .filter(|device| {
            let id = crate::fritz::canonical_device_key(&device.ain);
            selected.contains(&id) && missing_ains.contains(&id) && !live.contains(&id)
        })
        .map(|device| device.ain.clone())
        .collect()
}

pub(super) fn clear_confirmed_power_changes(
    pending_targets: &mut HashMap<String, bool>,
    readings: &[FritzReading],
) {
    pending_targets.retain(|ain, requested| {
        !readings.iter().any(|reading| {
            crate::fritz::normalize_ain_for_selection(&reading.ain) == ain.as_str()
                && reading.power_state == Some(*requested)
        })
    });
}

pub(super) fn notify_new_devices(names: &[String]) {
    if names.is_empty() {
        return;
    }
    let body = names.join("\n");
    let _ = notify_rust::Notification::new()
        .summary(if names.len() == 1 {
            "New device discovered"
        } else {
            "New devices discovered"
        })
        .body(&body)
        .show();
}

pub(super) fn notify_missing_devices(names: &[String], language: &str) {
    if names.is_empty() {
        return;
    }
    let body = names.join("\n");
    let _ = notify_rust::Notification::new()
        .summary(if names.len() == 1 {
            crate::i18n::tr(language, "Device moved to inactive list")
        } else {
            crate::i18n::tr(language, "Devices moved to inactive list")
        })
        .body(&body)
        .show();
}

pub(super) fn notify_recovered_devices(names: &[String], language: &str) {
    if names.is_empty() {
        return;
    }
    let body = names.join("\n");
    let _ = notify_rust::Notification::new()
        .summary(if names.len() == 1 {
            crate::i18n::tr(language, "Device restored to active list")
        } else {
            crate::i18n::tr(language, "Devices restored to active list")
        })
        .body(&body)
        .show();
}

/// Recheck inactive devices at least every minute, independent of the normal refresh setting.
pub(super) fn refresh_interval_with_inactive_devices(configured_seconds: u32, has_inactive: bool) -> u64 {
    crate::monitoring::device_refresh_delay(configured_seconds, has_inactive).as_secs()
}

pub(super) fn notify_temperature_alert(
    name: &str,
    temperature: f64,
    thresholds: TemperatureAlertThresholds,
    language: &str,
    unit: &str,
) {
    let (summary, body) = if temperature > f64::from(thresholds.high_c) {
        (
            format!("{}: {name}", crate::i18n::tr(language, "High temperature")),
            format!(
                "{} ({}: {})",
                format_temperature(temperature, unit),
                crate::i18n::tr(language, "maximum"),
                format_temperature(f64::from(thresholds.high_c), unit)
            ),
        )
    } else {
        (
            format!("{}: {name}", crate::i18n::tr(language, "Low temperature")),
            format!(
                "{} ({}: {})",
                format_temperature(temperature, unit),
                crate::i18n::tr(language, "minimum"),
                format_temperature(f64::from(thresholds.low_c), unit)
            ),
        )
    };
    // A missing notification service must never interrupt data refreshes.
    let _ = notify_rust::Notification::new()
        .summary(&summary)
        .body(&body)
        .show();
}
