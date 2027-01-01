//! Cross-process notification deduplication for multiple panel instances.
use std::{
    collections::hash_map::DefaultHasher,
    fs::{File, OpenOptions},
    hash::{Hash, Hasher},
    io::{Read, Seek, SeekFrom, Write},
    os::fd::AsRawFd,
    os::unix::fs::OpenOptionsExt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const DEDUPLICATION_WINDOW: Duration = Duration::from_secs(10);

/// Deliver each identical notification only once across all applet instances.
pub(crate) fn show(summary: &str, body: &str) {
    // Only the elected process owns user-facing monitoring notifications.
    if !crate::master::is_master() {
        return;
    }
    let Some(mut lock) = open_lock_file() else {
        show_uncoordinated(summary, body);
        return;
    };

    // SAFETY: the descriptor belongs to the open lock file; closing it releases the lock.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        show_uncoordinated(summary, body);
        return;
    }

    let mut hasher = DefaultHasher::new();
    summary.hash(&mut hasher);
    body.hash(&mut hasher);
    let event = hasher.finish();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let cutoff = now.saturating_sub(DEDUPLICATION_WINDOW.as_secs());

    let mut contents = String::new();
    let _ = lock.read_to_string(&mut contents);
    let mut recent = Vec::new();
    let mut duplicate = false;
    for line in contents.lines() {
        let mut fields = line.split_whitespace();
        let Some(timestamp) = fields.next().and_then(|value| value.parse::<u64>().ok()) else { continue };
        let Some(previous_event) = fields.next().and_then(|value| value.parse::<u64>().ok()) else { continue };
        if timestamp >= cutoff {
            duplicate |= previous_event == event;
            recent.push((timestamp, previous_event));
        }
    }

    if duplicate {
        return;
    }

    recent.push((now, event));
    if lock.set_len(0).is_ok() && lock.seek(SeekFrom::Start(0)).is_ok() {
        for (timestamp, previous_event) in recent {
            let _ = writeln!(lock, "{timestamp} {previous_event}");
        }
        let _ = lock.flush();
    }
    let _ = notify_rust::Notification::new().summary(summary).body(body).show();
}

fn show_uncoordinated(summary: &str, body: &str) {
    let _ = notify_rust::Notification::new().summary(summary).body(body).show();
}

fn open_lock_file() -> Option<File> {
    let path = if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        std::path::PathBuf::from(runtime_dir).join("cosmic-smartenergy-monitor-notifications.lock")
    } else {
        std::env::temp_dir().join(format!(
            "cosmic-smartenergy-monitor-notifications-{}.lock",
            unsafe { libc::geteuid() }
        ))
    };
    OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .ok()
}
