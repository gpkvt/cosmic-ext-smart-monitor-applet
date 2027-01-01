mod app;
mod blink;
mod battery;
mod diagnostics;
mod device;
mod device_graph;
mod energy;
mod energy_ledger;
mod fritz;
mod generic_http;
mod home_assistant;
mod headless;
mod headless_setup;
mod hue;
mod kasa;
mod i18n;
mod mapped_device;
mod netatmo;
mod monitoring;
mod master;
mod notifications;
mod mqtt;
mod prometheus;
mod remote;
mod refresh_gate;
mod tasmota;
mod updater;
mod weather;

fn main() -> cosmic::iced::Result {
    // Parse the process mode before creating any Wayland/COSMIC UI resources.
    // Headless services must run in an ordinary user session without DISPLAY.
    let arguments: Vec<String> = std::env::args().skip(1).filter(|argument| {
        if argument == "--debug" {
            diagnostics::enable();
            false
        } else {
            true
        }
    }).collect();
    let command = match headless::parse_command_line(&arguments) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{error}\n\n{}", headless::HELP);
            std::process::exit(2);
        }
    };
    match command {
        headless::Command::Help => {
            print!("{}", headless::HELP);
            return Ok(());
        }
        headless::Command::Version => {
            println!("cosmic-smartenergy-monitor v{}", env!("APP_DISPLAY_VERSION"));
            return Ok(());
        }
        headless::Command::ConfigureHeadless => {
            if let Err(error) = headless_setup::run() {
                eprintln!("Headless setup failed: {error}");
                std::process::exit(1);
            }
            return Ok(());
        }
        headless::Command::Headless { listen } => {
            // No window, panel watchdog, event loop or COSMIC initialization.
            if let Err(error) = headless::run(listen.as_deref()) {
                eprintln!("Headless monitor failed: {error}");
                std::process::exit(1);
            }
            return Ok(());
        }
        headless::Command::Client { url } => remote::set_client_url(url),
        headless::Command::Applet => {}
    }
    // Give compositor/panel restarts a durable, privacy-safe journal marker.
    // The default hook still prints the complete backtrace to captured stderr.
    if diagnostics::enabled() {
        let previous_panic_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            if let Some(location) = panic.location() {
                diagnostics::error(format!(
                    "Rust panic at {}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                ));
            } else {
                diagnostics::error("Rust panic at an unknown location");
            }
            previous_panic_hook(panic);
        }));
        diagnostics::info(format!(
            "starting COSMIC applet v{}",
            env!("APP_DISPLAY_VERSION")
        ));
        // A standalone thread remains responsive even if the Wayland/iced event
        // loop stops processing messages or can no longer render the panel.
        // Log frequently during startup, then once per minute. No device IDs,
        // network addresses or credentials are included in these diagnostics.
        let _watchdog = std::thread::Builder::new()
            .name("fritz-monitor-watchdog".to_string())
            .spawn(|| {
                let mut previous = (0_u64, 0_u64);
                let mut iteration = 0_u64;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(if iteration < 12 {
                        5
                    } else {
                        60
                    }));
                    let current = app::diagnostic_event_counts();
                    let ui_progressed = current != previous;
                    diagnostics::debug(format!(
                        "process alive (UI progress: {ui_progressed}, updates: {}, panel views: {})",
                        current.0, current.1
                    ));
                    previous = current;
                    iteration = iteration.saturating_add(1);
                }
            });
    }
    // Explicit remote clients must never compete for the monitoring lock.
    let configured_client_mode = crate::fritz::FritzSettings::load()
        .ok()
        .is_some_and(|settings| settings.client_mode_enabled
            && remote::normalize_client_url(&settings.client_mode_url).is_some());
    // The lock is held until the applet exits. Secondary panel instances
    // remain clients and must not emit monitoring notifications.
    let _master = if remote::client_url().is_none() && !configured_client_mode {
        Some(master::Guard::acquire())
    } else {
        None
    };
    // The listener uses the configured bind address only when explicitly enabled.
    let _exporter = if master::is_master() {
        Some(std::thread::Builder::new()
            .name("fritz-monitor-prometheus".to_string())
            .spawn(prometheus::serve))
    } else {
        None
    };
    let result = cosmic::applet::run::<app::AppModel>(());
    if result.is_err() {
        diagnostics::error("COSMIC applet runtime exited with an error");
    } else {
        // A clean exit means the applet was told to shut down, or its event
        // loop finished. Distinguish it from an absent panic/segfault when
        // diagnosing a panel item disappearing after readings arrive.
        diagnostics::info("COSMIC applet event loop exited normally");
    }
    result
}
