//! Shared monitoring policy for desktop and headless operation.
use std::time::Duration;

/// Detect battery operation through Linux power-supply sysfs without adding a
/// dependency or running a background monitor. Called only when scheduling a
/// refresh, so this does not add periodic polling of the power subsystem.
fn on_battery_power() -> bool {
    let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    supplies.flatten().any(|supply| {
        std::fs::read_to_string(supply.path().join("type"))
            .is_ok_and(|kind| kind.trim() == "Battery")
            && std::fs::read_to_string(supply.path().join("status"))
                .is_ok_and(|status| status.trim() == "Discharging")
    })
}

/// Keep measurements useful on battery while reducing network wakeups.
/// Fast local/device refreshes are doubled, capped at 15 minutes; cloud
/// refreshes are doubled, capped at one day. Unknown power state uses AC policy.
fn battery_adjusted(delay: Duration, maximum: Duration) -> Duration {
    if on_battery_power() {
        delay.saturating_mul(2).min(maximum)
    } else {
        delay
    }
}

pub(crate) fn device_refresh_delay(seconds: u32, missing: bool) -> Duration {
    let delay = fast_refresh_delay(seconds);
    let delay = if crate::refresh_gate::is_metered() {
        delay.max(Duration::from_secs(300))
    } else if missing {
        delay.min(Duration::from_secs(60))
    } else {
        delay
    };
    battery_adjusted(delay, Duration::from_secs(900))
}

/// Normal polling interval for Hue and other fast providers.
pub(crate) fn fast_refresh_delay(seconds: u32) -> Duration {
    Duration::from_secs(u64::from(seconds.clamp(10, 1800)))
}

/// Device requests are limited on metered networks, regardless of VPN use.
pub(crate) fn hue_refresh_delay(seconds: u32) -> Duration {
    let delay = fast_refresh_delay(seconds);
    let delay = if crate::refresh_gate::is_metered() {
        delay.max(Duration::from_secs(300))
    } else {
        delay
    };
    battery_adjusted(delay, Duration::from_secs(600))
}

/// Normal polling interval for cloud providers.
pub(crate) fn cloud_refresh_delay(minutes: u16) -> Duration {
    Duration::from_secs(u64::from(minutes.clamp(5, 1440)) * 60)
}

/// Preserve the user's longer intervals while limiting automatic cloud traffic.
pub(crate) fn internet_refresh_delay(minutes: u16) -> Duration {
    let delay = cloud_refresh_delay(minutes);
    let delay = if crate::refresh_gate::is_metered() {
        delay.max(Duration::from_secs(3600))
    } else {
        delay
    };
    battery_adjusted(delay, Duration::from_secs(86400))
}

/// Weather failures are retried after one minute unless the connection is metered.
pub(crate) fn weather_refresh_delay(minutes: u16, failed: bool) -> Duration {
    let delay = if crate::refresh_gate::is_metered() {
        cloud_refresh_delay(minutes).max(Duration::from_secs(3600))
    } else if failed {
        Duration::from_secs(60)
    } else {
        cloud_refresh_delay(minutes)
    };
    battery_adjusted(delay, Duration::from_secs(86400))
}

use crate::fritz::FritzSettings;

pub(crate) fn hue_configured(settings: &FritzSettings) -> bool {
    !settings.hue_bridge_ip.trim().is_empty()
        && !settings.hue_application_key.trim().is_empty()
}

pub(crate) fn netatmo_configured(settings: &FritzSettings) -> bool {
    !settings.netatmo_client_id.trim().is_empty()
        && !settings.netatmo_client_secret.trim().is_empty()
        && !settings.netatmo_refresh_token.trim().is_empty()
}

pub(crate) fn weather_configured(settings: &FritzSettings) -> bool {
    settings.weather_enabled
        && !settings.openweathermap_api_key.trim().is_empty()
        && !settings.weather_location.trim().is_empty()
}
