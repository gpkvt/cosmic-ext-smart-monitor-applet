//! Serialize measurement requests per provider and enforce minimum spacing
//! for scheduled refreshes; explicit manual requests bypass the spacing.
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::Instant;

// NetworkManager exposes the aggregate metered status of the primary connection.
// Cache the inexpensive system-bus lookup so simultaneous cloud providers share it.
static METERED_STATUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn is_metered() -> bool {
    METERED_STATUS.load(std::sync::atomic::Ordering::Relaxed)
}

static METERED: Mutex<Option<(Instant, bool)>> = Mutex::const_new(None);

async fn metered_connection() -> bool {
    let mut cached = METERED.lock().await;
    if let Some((at, metered)) = *cached {
        if at.elapsed() < Duration::from_secs(30) { return metered; }
    }
    let mut command = tokio::process::Command::new("busctl");
    command.args(["--system", "get-property", "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", "Metered"]).kill_on_drop(true);
    let metered = match tokio::time::timeout(Duration::from_secs(2), command.output()).await {
        Ok(Ok(output)) if output.status.success() => {
            matches!(String::from_utf8_lossy(&output.stdout).split_whitespace().last(), Some("1" | "3"))
        }
        _ => false,
    };
    METERED_STATUS.store(metered, std::sync::atomic::Ordering::Relaxed);
    *cached = Some((Instant::now(), metered));
    metered
}


pub struct RefreshGate(Mutex<Option<Instant>>);

impl RefreshGate {
    pub const fn new() -> Self {
        Self(Mutex::const_new(None))
    }

    pub async fn enter_device(&self, interval: Duration, manual: bool) -> MutexGuard<'_, Option<Instant>> {
        let metered = metered_connection().await;
        self.enter(if metered { interval.max(Duration::from_secs(300)) } else { interval }, manual).await
    }

    pub async fn enter_cloud(&self, interval: Duration, manual: bool) -> MutexGuard<'_, Option<Instant>> {
        let metered = metered_connection().await;
        self.enter(if metered { interval.max(Duration::from_secs(3600)) } else { interval }, manual).await
    }

    pub async fn enter(&self, interval: Duration, manual: bool) -> MutexGuard<'_, Option<Instant>> {
        let mut last = self.0.lock().await;
        let interval = interval.max(Duration::from_secs(10));
        if !manual && let Some(previous) = *last {
            tokio::time::sleep_until(previous + interval).await;
        }
        *last = Some(Instant::now());
        last
    }
}

pub static FRITZ: RefreshGate = RefreshGate::new();
pub static HUE: RefreshGate = RefreshGate::new();
pub static BLINK: RefreshGate = RefreshGate::new();
pub static NETATMO: RefreshGate = RefreshGate::new();
pub static WEATHER: RefreshGate = RefreshGate::new();
pub static FORECAST: RefreshGate = RefreshGate::new();
