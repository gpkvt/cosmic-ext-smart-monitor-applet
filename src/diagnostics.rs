//! Lightweight syslog diagnostics without a background logger or dependencies.
//!
//! All device-loading messages are explicitly authored from known-safe fields:
//! stage names, counts and outcomes. Never log URLs, session IDs, credentials,
//! raw device responses or Hue application keys here.
use std::os::unix::net::UnixDatagram;
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// RFC 3164 user facility (8) combined with syslog severity.
const USER_FACILITY: u8 = 8;
const DEBUG: u8 = 7;
const INFO: u8 = 6;
const WARNING: u8 = 4;
const ERROR: u8 = 3;
const MAX_LOG_CHARACTERS: usize = 1024;
const IDENTIFIER: &str = "cosmic-smartenergy-monitor";

fn clean_message(message: &str) -> String {
    // Apply the same single-line limit to syslog and stderr.
    message
        .chars()
        .take(MAX_LOG_CHARACTERS)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn format_record(severity: u8, cleaned: &str, pid: u32) -> String {
    format!(
        "<{}>{IDENTIFIER}[{pid}]: {cleaned}",
        USER_FACILITY + severity
    )
}

fn log(severity: u8, message: &str) {
    if enabled() {
        write_log(severity, message);
    }
}

// Popup lifecycle events are needed to diagnose failures in ordinary panel
// launches, where the optional --debug flag is not passed by COSMIC.
pub fn popup(message: impl AsRef<str>) {
    write_log(INFO, message.as_ref());
}

fn write_log(severity: u8, message: &str) {
    let cleaned = clean_message(message);
    let record = format_record(severity, &cleaned, std::process::id());
    // On Pop!_OS / COSMIC, /dev/log forwards to the systemd journal and often
    // also to traditional syslog collectors. The alternative is used by some
    // containerized environments. No secrets or raw network responses are sent.
    let sent = UnixDatagram::unbound().and_then(|socket| {
        socket
            .send_to(record.as_bytes(), "/dev/log")
            .or_else(|_| socket.send_to(record.as_bytes(), "/run/systemd/journal/dev-log"))
    });
    if sent.is_err() {
        // Restricted environments may not expose a syslog socket.
        // Preserve visibility in cosmic-panel's captured stderr journal.
        eprintln!("{IDENTIFIER}: {cleaned}");
    }
}

pub fn debug(message: impl AsRef<str>) {
    log(DEBUG, message.as_ref());
}

pub fn info(message: impl AsRef<str>) {
    log(INFO, message.as_ref());
}

pub fn warn(message: impl AsRef<str>) {
    log(WARNING, message.as_ref());
}

pub fn error(message: impl AsRef<str>) {
    log(ERROR, message.as_ref());
}


/// Logs unusually slow synchronous work while detailed diagnostics are enabled.
pub struct Timing {
    label: &'static str,
    started: std::time::Instant,
}

impl Timing {
    pub fn new(label: &'static str) -> Self {
        Self { label, started: std::time::Instant::now() }
    }
}

impl Drop for Timing {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed();
        if elapsed >= std::time::Duration::from_millis(16) {
            debug(format!("slow {}: {:.1} ms", self.label, elapsed.as_secs_f64() * 1000.0));
        }
    }
}
