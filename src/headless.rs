//! Long-running telemetry mode without a graphical session.
//! Each configured integration refreshes independently and
//! publishes the same cached Prometheus metrics as the panel applet.
use crate::fritz::{FritzBoxSystemInfo, FritzInternetBandwidth, FritzReading, FritzSettings};
use crate::hue::{HueLight, HueSensor};
use crate::monitoring::device_refresh_delay;
use crate::netatmo::NetatmoSensor;
use crate::weather::WeatherData;
use std::sync::{Arc, Mutex};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Applet,
    Client { url: String },
    Headless { listen: Option<String> },
    ConfigureHeadless,
    Help,
    Version,
}

pub const HELP: &str = "\
COSMIC SmartEnergy Monitor

Usage:
  cosmic-smartenergy-monitor                       Run the COSMIC panel applet
  cosmic-smartenergy-monitor --client URL          Use a headless monitor as the data source
  cosmic-smartenergy-monitor --headless            Run without the desktop UI
  cosmic-smartenergy-monitor --headless --listen IP:PORT
                                           Enable the metrics endpoint at IP:PORT
  cosmic-smartenergy-monitor --headless --setup     Configure headless monitoring interactively
  cosmic-smartenergy-monitor --setup-headless      Equivalent standalone setup command
  cosmic-smartenergy-monitor --debug               Enable journal diagnostics (also with --headless)
  cosmic-smartenergy-monitor --help                Show this help
  cosmic-smartenergy-monitor --version             Show version

Headless mode uses the saved FRITZ!Box, Tasmota, Kasa, Home Assistant, MQTT, Hue, Blink, Netatmo and weather
configuration. --headless alone requires the Prometheus exporter to be enabled
in Settings. --listen overrides the saved endpoint and enables it for this run.
The endpoint has no authentication or TLS: use loopback or a trusted LAN only.
Do not start the applet and headless exporter on the same listening port.
Client mode is read-only and polls the headless /snapshot endpoint every 10 seconds.
";

pub fn parse_command_line(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Ok(Command::Applet);
    }
    if args.len() == 2 && args[0] == "--client" {
        let parsed = reqwest::Url::parse(&args[1])
            .map_err(|_| "Invalid client URL; use http://HOST:PORT or https://HOST:PORT")?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || parsed.path() != "/"
        {
            return Err("Invalid client URL; use an HTTP(S) base URL without credentials, query or fragment".into());
        }
        return Ok(Command::Client { url: args[1].trim_end_matches('/').to_owned() });
    }
    if args.len() == 1 {
        match args[0].as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--version" | "-V" => return Ok(Command::Version),
            "--setup-headless" => return Ok(Command::ConfigureHeadless),
            _ => {}
        }
    }
    let mut headless = false;
    let mut setup = false;
    let mut listen = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--headless" {
            if headless {
                return Err("--headless was specified more than once".into());
            }
            headless = true;
        } else if arg == "--setup" || arg == "--configure" {
            if setup {
                return Err("Headless setup was specified more than once".into());
            }
            setup = true;
        } else if arg == "--listen" || arg == "--prometheus-bind" {
            let value = iter.next().ok_or("Missing IP:PORT after --listen")?;
            if listen.replace(value.clone()).is_some() {
                return Err("The listen address was specified more than once".into());
            }
        } else if let Some(value) = arg.strip_prefix("--listen=") {
            if listen.replace(value.to_string()).is_some() {
                return Err("The listen address was specified more than once".into());
            }
        } else {
            return Err(format!("Unknown option: {arg}"));
        }
    }
    if !headless {
        return Err("--setup and --listen require --headless".into());
    }
    if setup {
        if listen.is_some() {
            return Err("--listen cannot be used with --headless --setup".into());
        }
        return Ok(Command::ConfigureHeadless);
    }
    if let Some(address) = &listen
        && crate::prometheus::parse_bind_address(address).is_none()
    {
        return Err(format!("Invalid listen IP:PORT: {address}"));
    }
    Ok(Command::Headless { listen })
}

#[derive(Default)]
struct Measurements {
    devices: Vec<FritzReading>,
    power: crate::energy::LivePower,
    attributed_power: std::collections::HashMap<crate::device::DeviceId, crate::fritz::Watts>,
    bandwidth: Option<FritzInternetBandwidth>,
    router: Option<FritzBoxSystemInfo>,
    hue_lights: Vec<HueLight>,
    hue_sensors: Vec<HueSensor>,
    blink_cameras: Vec<crate::blink::BlinkCamera>,
    blink_up: bool,
    netatmo_sensors: Vec<NetatmoSensor>,
    weather: Option<WeatherData>,
    fritz_error: bool,
    hue_error: bool,
    netatmo_error: bool,
    weather_error: bool,
}

type Shared = Arc<Mutex<Measurements>>;

/// Publishing is synchronous and never performs a network request. The mutex
/// is held only for an in-memory snapshot, not for the external API requests.
fn publish(state: &Shared, settings: &FritzSettings, address: &str) {
    let Ok(state) = state.lock() else {
        crate::diagnostics::error("Headless metrics snapshot lock was poisoned");
        return;
    };
    crate::prometheus::publish(
        true,
        address,
        Some(crate::prometheus::LiveData {
            settings,
            devices: &state.devices,
            attributed_power: &state.attributed_power,
            power: state.power,
            hue_lights: &state.hue_lights,
            hue_sensors: &state.hue_sensors,
            blink_cameras: &state.blink_cameras,
            blink_up: state.blink_up,
            netatmo_sensors: &state.netatmo_sensors,
            weather: state.weather.as_ref(),
            bandwidth: state.bandwidth.as_ref(),
            router: state.router.as_ref(),
            fritz_error: state.fritz_error,
            hue_error: state.hue_error,
            netatmo_error: state.netatmo_error,
            weather_error: state.weather_error,
        }),
    );
    let snapshot = crate::remote::Snapshot {
        timestamp: chrono::Utc::now().timestamp(),
        refresh_interval_seconds: device_refresh_delay(settings.refresh_interval_seconds, false).as_secs(),
        devices: state.devices.clone(),
        known_devices: settings.known_devices.clone(),
        ains: settings.ains.clone(),
        input_ains: settings.input_ains.iter().map(|id| id.as_str().to_owned()).collect(),
        hue_lights: state.hue_lights.clone(),
        hue_sensors: state.hue_sensors.clone(),
        hue_room_scene_revision: Default::default(),
        blink_cameras: state.blink_cameras.clone(),
        blink_up: state.blink_up,
        netatmo_sensors: state.netatmo_sensors.clone(),
        weather: state.weather.clone(),
        weather_enabled: settings.weather_enabled,
        blink_enabled: settings.blink_enabled,
        weather_temperature_ain: settings.weather_temperature_ain.clone(),
        outdoor_temperature_devices: settings.outdoor_temperature_devices.clone(),
        bandwidth: state.bandwidth.clone(),
        router: state.router.clone(),
        fritz_error: state.fritz_error,
        hue_error: state.hue_error,
        netatmo_error: state.netatmo_error,
        weather_error: state.weather_error,
        energy_ledger: None,
        settings: None,
    };
    match serde_json::to_string(&snapshot) {
        Ok(payload) => crate::prometheus::publish_snapshot(true, address, payload),
        Err(error) => crate::diagnostics::warn(format!("Could not encode headless client snapshot: {error}")),
    }
}

fn apply(
    state: &Shared,
    settings: &FritzSettings,
    address: &str,
    update: impl FnOnce(&mut Measurements),
) {
    if let Ok(mut state) = state.lock() {
        update(&mut state);
    }
    publish(state, settings, address);
}

async fn poll_devices(state: Shared, settings: FritzSettings, address: String) {
    loop {
        let missing = match crate::fritz::fetch_fritz_data(false).await {
            Ok(result) => {
                let missing = !result.missing_devices.is_empty();
                let attributed_power = crate::energy::attributed_watts(&result.readings, &settings);
                let power = crate::energy::LivePower::from_watts(&attributed_power, &settings.input_ains);
                apply(&state, &settings, &address, move |state| {
                    state.power = power;
                    state.attributed_power = attributed_power;
                    state.devices = result.readings;
                    state.bandwidth = result.internet_bandwidth;
                    state.router = result.system_info;
                    state.fritz_error = false;
                });
                missing
            }
            Err(error) => {
                crate::diagnostics::warn(format!("Headless FRITZ/Tasmota refresh failed: {error}"));
                apply(&state, &settings, &address, |state| {
                    state.devices.clear();
                    state.attributed_power.clear();
                    state.power = crate::energy::LivePower::default();
                    state.bandwidth = None;
                    state.router = None;
                    state.fritz_error = true;
                });
                true
            }
        };
        // Recheck unreachable devices every minute without changing the
        // interval configured for healthy devices.
        tokio::time::sleep(device_refresh_delay(
            settings.refresh_interval_seconds,
            missing,
        ))
        .await;
    }
}

fn apply_mqtt_reading(state: &Shared, settings: &FritzSettings, address: &str, reading: Option<FritzReading>) {
    apply(state, settings, address, |state| {
        state.devices.retain(|device| !crate::device::is_mqtt(&device.ain));
        if let Some(reading) = reading {
            state.devices.push(reading);
        }
        state.attributed_power = crate::energy::attributed_watts(&state.devices, settings);
        state.power = crate::energy::LivePower::from_watts(&state.attributed_power, &settings.input_ains);
    });
}

async fn poll_mqtt(state: Shared, settings: FritzSettings, address: String) {
    let mut updates = crate::mqtt::subscribe();
    apply_mqtt_reading(&state, &settings, &address, updates.borrow_and_update().clone());
    loop {
        if updates.changed().await.is_err() { return; }
        apply_mqtt_reading(&state, &settings, &address, updates.borrow_and_update().clone());
    }
}

async fn poll_hue(state: Shared, settings: FritzSettings, address: String) {
    loop {
        match crate::hue::fetch_snapshot(
            settings.hue_bridge_ip.clone(),
            settings.hue_application_key.clone(),
            false,
        )
        .await
        {
            Ok(snapshot) => apply(&state, &settings, &address, move |state| {
                state.hue_lights = snapshot.lights;
                state.hue_sensors = snapshot.sensors;
                state.hue_error = false;
            }),
            Err(error) => {
                crate::diagnostics::warn(format!("Headless Hue refresh failed: {error}"));
                apply(&state, &settings, &address, |state| {
                    state.hue_lights.clear();
                    state.hue_sensors.clear();
                    state.hue_error = true;
                });
            }
        }
        tokio::time::sleep(crate::monitoring::hue_refresh_delay(settings.hue_refresh_interval_seconds)).await;
    }
}

fn persist_rotated_netatmo_token(previous: &str, rotated: &str) {
    if previous == rotated {
        return;
    }
    // Reload before saving to avoid overwriting unrelated settings that the
    // desktop applet or another user action may have changed in the meantime.
    match FritzSettings::load() {
        Ok(mut latest) if latest.netatmo_refresh_token == previous => {
            latest.netatmo_refresh_token = rotated.to_string();
            if let Err(error) = latest.save() {
                crate::diagnostics::warn(format!(
                    "Could not persist rotated Netatmo token: {error}"
                ));
            }
        }
        Ok(_) => crate::diagnostics::warn(
            "Netatmo token was modified externally; preserving the newer configuration",
        ),
        Err(error) => crate::diagnostics::warn(format!(
            "Could not reload settings to persist the new Netatmo token: {error}"
        )),
    }
}

async fn poll_blink(state: Shared, settings: FritzSettings, address: String) {
    loop {
        match crate::blink::fetch_cameras(settings.blink_refresh_interval_minutes, false).await {
            Ok(cameras) => apply(&state, &settings, &address, move |state| {
                state.blink_cameras = cameras;
                state.blink_up = true;
            }),
            Err(error) => {
                crate::diagnostics::warn(format!("Headless Blink refresh failed: {error}"));
                apply(&state, &settings, &address, |state| {
                    for camera in &mut state.blink_cameras { camera.clear_readings(); }
                    state.blink_up = false;
                });
            }
        }
        tokio::time::sleep(crate::monitoring::internet_refresh_delay(settings.blink_refresh_interval_minutes)).await;
    }
}

async fn poll_netatmo(state: Shared, settings: FritzSettings, address: String) {
    let mut token = settings.netatmo_refresh_token.clone();
    loop {
        let stations = match crate::netatmo::fetch_stations(
            settings.netatmo_client_id.clone(),
            settings.netatmo_client_secret.clone(),
            token.clone(),
            false,
        )
        .await
        {
            Ok(snapshot) => {
                persist_rotated_netatmo_token(&token, &snapshot.refresh_token);
                token = snapshot.refresh_token;
                snapshot.stations.map_err(|error| error.to_string())
            }
            Err(error) => Err(error.to_string()),
        };
        match stations {
            Ok(sensors) => apply(&state, &settings, &address, move |state| {
                state.netatmo_sensors = sensors;
                state.netatmo_error = false;
            }),
            Err(error) => {
                crate::diagnostics::warn(format!("Headless Netatmo refresh failed: {error}"));
                apply(&state, &settings, &address, |state| {
                    state.netatmo_sensors.clear();
                    state.netatmo_error = true;
                });
            }
        }
        tokio::time::sleep(crate::monitoring::internet_refresh_delay(settings.netatmo_refresh_interval_minutes)).await;
    }
}

async fn poll_weather(state: Shared, settings: FritzSettings, address: String) {
    loop {
        let failed = match crate::weather::fetch_weather(
            settings.openweathermap_api_key.clone(),
            settings.weather_location.clone(),
            false,
        )
        .await
        {
            Ok(weather) => {
                apply(&state, &settings, &address, move |state| {
                    state.weather = Some(weather);
                    state.weather_error = false;
                });
                false
            },
            Err(error) => {
                crate::diagnostics::warn(format!("Headless weather refresh failed: {error}"));
                apply(&state, &settings, &address, |state| {
                    state.weather = None;
                    state.weather_error = true;
                });
                true
            }
        };
        tokio::time::sleep(crate::monitoring::weather_refresh_delay(settings.weather_refresh_interval_minutes, failed))
        .await;
    }
}

pub fn run(listen_override: Option<&str>) -> Result<(), String> {
    let settings = FritzSettings::load()?;
    let address = match listen_override {
        Some(address) => address.to_string(),
        None if settings.prometheus_enabled => settings.prometheus_bind_address.clone(),
        None => {
            return Err(
                "Headless mode requires an enabled Prometheus exporter in saved settings, or --listen IP:PORT".into()
            );
        }
    };
    let listener = crate::prometheus::parse_bind_address(&address)
        .ok_or("Invalid Prometheus listen address; use an IP literal and a nonzero port")?;
    if !listener.ip().is_loopback() {
        crate::diagnostics::warn(
            "Headless Prometheus is exposed on a non-loopback interface; it has no authentication or TLS",
        );
    }
    // Detect conflicts with another applet/service before entering an infinite
    // polling loop with an unreachable exporter. The actual server binds next.
    let probe = std::net::TcpListener::bind(listener)
        .map_err(|error| format!("Cannot bind Prometheus to {listener}: {error}"))?;
    drop(probe);
    let state = Arc::new(Mutex::new(Measurements {
        fritz_error: true,
        hue_error: true,
        netatmo_error: true,
        weather_error: true,
        ..Measurements::default()
    }));
    // Publish a marked-unavailable initial snapshot before any network reply.
    publish(&state, &settings, &address);
    let _exporter_thread = std::thread::Builder::new()
        .name("fritz-headless-prometheus".to_string())
        .spawn(crate::prometheus::serve)
        .map_err(|error| format!("Cannot start Prometheus listener thread: {error}"))?;
    crate::diagnostics::info("headless monitoring started (Prometheus enabled)");
    println!(
        "Headless monitoring running: {}",
        crate::prometheus::endpoint_url(&address).unwrap_or_default()
    );

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Cannot start asynchronous monitor runtime: {error}"))?;
    runtime.block_on(async {
        crate::mqtt::configure(&settings);
        if crate::mqtt::selected(&settings) {
            tokio::spawn(poll_mqtt(state.clone(), settings.clone(), address.clone()));
        }
        if !settings.ains.is_empty() {
            tokio::spawn(poll_devices(
                state.clone(),
                settings.clone(),
                address.clone(),
            ));
        }
        if crate::monitoring::hue_configured(&settings)
        {
            tokio::spawn(poll_hue(state.clone(), settings.clone(), address.clone()));
        }
        if settings.blink_enabled {
            tokio::spawn(poll_blink(state.clone(), settings.clone(), address.clone()));
        }
        if crate::monitoring::netatmo_configured(&settings)
        {
            tokio::spawn(poll_netatmo(
                state.clone(),
                settings.clone(),
                address.clone(),
            ));
        }
        if crate::monitoring::weather_configured(&settings)
        {
            tokio::spawn(poll_weather(
                state.clone(),
                settings.clone(),
                address.clone(),
            ));
        }

        // systemd sends SIGTERM, terminals send SIGINT. Both stop polling and
        // disable the exporter without starting a graphical event loop.
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .map_err(|error| format!("Cannot register SIGTERM handler: {error}"))?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                result.map_err(|error| format!("Cannot register SIGINT handler: {error}"))?;
            }
            _ = terminate.recv() => {}
        }
        Ok::<(), String>(())
    })?;
    crate::prometheus::publish(false, &address, None);
    crate::diagnostics::info("headless monitoring stopped");
    Ok(())
}
