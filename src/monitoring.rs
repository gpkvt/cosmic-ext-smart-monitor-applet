//! Shared monitoring policy for desktop and headless operation.
use std::time::Duration;

pub(crate) fn device_refresh_delay(seconds: u32, missing: bool) -> Duration {
    let delay = fast_refresh_delay(seconds);
    if crate::refresh_gate::is_metered() { delay.max(Duration::from_secs(300)) }
    else if missing { delay.min(Duration::from_secs(60)) } else { delay }
}

/// Normal polling interval for Hue and other fast providers.
pub(crate) fn fast_refresh_delay(seconds: u32) -> Duration {
    Duration::from_secs(u64::from(seconds.clamp(10, 1800)))
}

/// Device requests are limited on metered networks, regardless of VPN use.
pub(crate) fn hue_refresh_delay(seconds: u32) -> Duration {
    let delay = fast_refresh_delay(seconds);
    if crate::refresh_gate::is_metered() { delay.max(Duration::from_secs(300)) } else { delay }
}

/// Normal polling interval for cloud providers.
pub(crate) fn cloud_refresh_delay(minutes: u16) -> Duration {
    Duration::from_secs(u64::from(minutes.clamp(5, 1440)) * 60)
}

/// Preserve the user's longer intervals while limiting automatic cloud traffic.
pub(crate) fn internet_refresh_delay(minutes: u16) -> Duration {
    let delay = cloud_refresh_delay(minutes);
    if crate::refresh_gate::is_metered() { delay.max(Duration::from_secs(3600)) } else { delay }
}

/// Weather failures are retried after one minute unless the connection is metered.
pub(crate) fn weather_refresh_delay(minutes: u16, failed: bool) -> Duration {
    if crate::refresh_gate::is_metered() { internet_refresh_delay(minutes) } else if failed { Duration::from_secs(60) } else { cloud_refresh_delay(minutes) }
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
