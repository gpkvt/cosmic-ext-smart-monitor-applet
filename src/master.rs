//! Per-user election for the single process allowed to own monitoring side effects.
use std::{
    fs::{File, OpenOptions},
    os::fd::AsRawFd,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

static IS_MASTER: AtomicBool = AtomicBool::new(false);

/// Keeps the advisory lock alive for the lifetime of the applet process.
pub struct Guard {
    _file: Option<File>,
}

impl Guard {
    pub fn acquire() -> Self {
        let path = lock_path();
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path);

        let Ok(file) = file else {
            crate::diagnostics::error("could not open the monitoring master lock; this instance will remain a client");
            return Self { _file: None };
        };

        // LOCK_NB ensures secondary panel instances never block startup.
        // SAFETY: the descriptor is valid and remains owned by Guard.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            crate::diagnostics::info("another applet instance owns monitoring");
            return Self { _file: None };
        }

        IS_MASTER.store(true, Ordering::Release);
        crate::diagnostics::info("this applet instance owns monitoring");
        Self { _file: Some(file) }
    }
}

pub fn is_master() -> bool {
    IS_MASTER.load(Ordering::Acquire)
}

fn lock_path() -> PathBuf {
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        PathBuf::from(runtime_dir).join("cosmic-smartenergy-monitor-master.lock")
    } else {
        PathBuf::from(std::env::temp_dir()).join(format!(
            "cosmic-smartenergy-monitor-master-{}.lock",
            unsafe { libc::geteuid() }
        ))
    }
}
