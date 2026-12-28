//! Opt-in Prometheus text exposition; binds to loopback unless the user
//! explicitly chooses another IP:port in the applet settings.
//! The exporter NEVER makes network requests to external services. It scrapes
//! an in-memory snapshot populated by the normal COSMIC application render.
//! The server only binds while enabled; shutting off removes the listening socket.
use crate::fritz::{FritzBoxSystemInfo, FritzInternetBandwidth, FritzReading, FritzSettings};
use crate::hue::{HueLight, HueSensor};
use crate::netatmo::NetatmoSensor;
use crate::weather::WeatherData;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

pub const DEFAULT_BIND_ADDRESS: &str = "127.0.0.1:9817";

/// Accept IP literals only (including bracketed IPv6), not hostnames. Port 0
/// would create a random listening address that Prometheus could not scrape.
pub fn parse_bind_address(value: &str) -> Option<SocketAddr> {
    value
        .trim()
        .parse::<SocketAddr>()
        .ok()
        .filter(|address| address.port() != 0)
}

pub fn endpoint_url(value: &str) -> Option<String> {
    parse_bind_address(value).map(|address| format!("http://{address}/metrics"))
}

#[derive(Default)]
struct Snapshot {
    enabled: bool,
    bind_address: Option<SocketAddr>,
    text: String,
    json: String,
}
static SNAPSHOT: LazyLock<Mutex<Snapshot>> = LazyLock::new(|| Mutex::new(Snapshot::default()));

pub struct LiveData<'a> {
    pub settings: &'a FritzSettings,
    pub devices: &'a [FritzReading],
    pub(crate) power: crate::energy::LivePower,
    pub(crate) attributed_power: &'a std::collections::HashMap<crate::device::DeviceId, crate::fritz::Watts>,
    pub hue_lights: &'a [HueLight],
    pub hue_sensors: &'a [HueSensor],
    pub blink_cameras: &'a [crate::blink::BlinkCamera],
    pub blink_up: bool,
    pub netatmo_sensors: &'a [NetatmoSensor],
    pub weather: Option<&'a WeatherData>,
    pub bandwidth: Option<&'a FritzInternetBandwidth>,
    pub router: Option<&'a FritzBoxSystemInfo>,
    pub fritz_error: bool,
    pub hue_error: bool,
    pub netatmo_error: bool,
    pub weather_error: bool,
}

fn escape_label(value: &str) -> String {
    // Metric labels are local and may reveal sensor names/IDs, but never
    // credentials, application secrets, raw API payloads or URLs.
    let mut escaped = String::new();
    for c in value.chars().take(256) {
        match c {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' | '\r' => escaped.push_str("\\n"),
            _ if c.is_control() => escaped.push(' '),
            _ => escaped.push(c),
        }
    }
    escaped
}

#[derive(Default)]
struct Encoder {
    buffer: String,
    defined: HashSet<&'static str>,
}

impl Encoder {
    fn gauge(&mut self, name: &'static str, labels: &[(&str, &str)], value: f64) {
        if !value.is_finite() {
            return;
        }
        if self.defined.insert(name) {
            self.buffer.push_str("# HELP ");
            self.buffer.push_str(name);
            self.buffer
                .push_str(" Current measurement from COSMIC SmartEnergy Monitor.\n# TYPE ");
            self.buffer.push_str(name);
            self.buffer.push_str(" gauge\n");
        }
        self.buffer.push_str(name);
        if !labels.is_empty() {
            self.buffer.push('{');
            for (i, (key, value)) in labels.iter().enumerate() {
                if i > 0 {
                    self.buffer.push(',');
                }
                self.buffer.push_str(key);
                self.buffer.push_str("=\"");
                self.buffer.push_str(&escape_label(value));
                self.buffer.push('"');
            }
            self.buffer.push('}');
        }
        self.buffer.push(' ');
        self.buffer.push_str(&value.to_string());
        self.buffer.push('\n');
    }

    fn flag(&mut self, name: &'static str, labels: &[(&str, &str)], state: bool) {
        self.gauge(name, labels, if state { 1.0 } else { 0.0 });
    }

    fn optional(&mut self, name: &'static str, labels: &[(&str, &str)], value: Option<f64>) {
        if let Some(value) = value {
            self.gauge(name, labels, value);
        }
    }
}

pub fn render(data: LiveData<'_>) -> String {
    let mut e = Encoder::default();
    e.gauge(
        "fritz_monitor_info",
        &[("version", env!("CARGO_PKG_VERSION"))],
        1.0,
    );
    e.flag(
        "fritz_monitor_router_up",
        &[],
        !data.fritz_error
            && (data.router.is_some()
                || data.bandwidth.is_some()
                || data
                    .devices
                    .iter()
                    .any(|device| crate::device::is_fritz(&device.ain))),
    );
    e.flag(
        "fritz_monitor_hue_up",
        &[],
        !data.hue_error
            && (data.hue_lights.iter().any(|item| item.reachable)
                || data.hue_sensors.iter().any(|item| item.reachable)),
    );
    e.flag("fritz_monitor_blink_up", &[], data.blink_up);
    e.flag(
        "fritz_monitor_netatmo_up",
        &[],
        !data.netatmo_error && data.netatmo_sensors.iter().any(|sensor| sensor.reachable),
    );
    e.flag(
        "fritz_monitor_weather_up",
        &[],
        !data.weather_error && data.weather.is_some(),
    );

    for device in data.devices {
        let source = match crate::device::DeviceId::parse(&device.ain).provider {
            crate::device::Provider::Kasa => "kasa",
            crate::device::Provider::Tasmota => "tasmota",
            crate::device::Provider::GenericHttp => "http",
            crate::device::Provider::HomeAssistant => "home_assistant",
            crate::device::Provider::Mqtt => "mqtt",
            _ => "fritzbox",
        };
        let id = device.ain.as_str();
        let labels = [
            ("source", source),
            ("id", id),
            ("name", device.name.as_str()),
        ];
        e.flag("fritz_monitor_device_reachable", &labels, true);
        let input = data.settings.input_ains.contains(&crate::device::DeviceId::parse(id));
        e.flag("fritz_monitor_device_is_input", &labels, input);
        e.flag(
            "fritz_monitor_device_has_power_meter",
            &labels,
            device.has_power_meter,
        );
        if device.has_power_meter {
            e.gauge(
                "fritz_monitor_device_power_watts",
                &labels,
                device.power_w as f64,
            );
            e.optional("fritz_monitor_device_attributed_power_watts", &labels,
                crate::energy::displayed_watts(device, data.attributed_power, &data.settings.input_ains).map(|watts| watts as f64));
        }
        e.optional(
            "fritz_monitor_device_temperature_celsius",
            &labels,
            device
                .temperature_c
                .is_finite()
                .then_some(device.temperature_c),
        );
        e.optional("fritz_monitor_device_humidity_percent", &labels, device.humidity_percent);
        e.optional("fritz_monitor_device_co2_ppm", &labels, device.co2_ppm);
        e.optional("fritz_monitor_device_pressure_hpa", &labels, device.pressure_hpa);
        e.optional("fritz_monitor_device_noise_db", &labels, device.noise_db);
        e.optional("fritz_monitor_device_illuminance_lux", &labels, device.illuminance_lux);
        e.optional(
            "fritz_monitor_device_switch_on",
            &labels,
            device
                .power_state
                .map(|value| if value { 1.0 } else { 0.0 }),
        );
        e.flag(
            "fritz_monitor_device_switch_controllable",
            &labels,
            device.power_controllable && device.power_toggle_allowed,
        );
        let alert_key = crate::fritz::normalize_ain_for_selection(id);
        if let Some(thresholds) = data.settings.temperature_alerts.get(&crate::device::DeviceId::parse(&alert_key)) {
            e.gauge(
                "fritz_monitor_temperature_alert_high_celsius",
                &labels,
                thresholds.high_c as f64,
            );
            e.gauge(
                "fritz_monitor_temperature_alert_low_celsius",
                &labels,
                thresholds.low_c as f64,
            );
        }
    }
    // Include selected but unavailable devices with an explicit 0 reachability
    // gauge; their missing power/temperature/switch data is not exported.
    // The 0 denotes reachability, not power consumption.
    for id in &data.settings.ains {
        if data.devices.iter().any(|device| {
            crate::fritz::normalize_ain_for_selection(&device.ain)
                == crate::fritz::normalize_ain_for_selection(id)
        }) {
            continue;
        }
        let source = match crate::device::DeviceId::parse(&id).provider {
            crate::device::Provider::Kasa => "kasa",
            crate::device::Provider::Tasmota => "tasmota",
            crate::device::Provider::GenericHttp => "http",
            crate::device::Provider::HomeAssistant => "home_assistant",
            crate::device::Provider::Mqtt => "mqtt",
            _ => "fritzbox",
        };
        let name = data
            .settings
            .known_devices
            .iter()
            .find(|device| {
                crate::fritz::normalize_ain_for_selection(&device.ain)
                    == crate::fritz::normalize_ain_for_selection(id)
            })
            .map(|device| device.name.as_str())
            .unwrap_or(id.as_str());
        let labels = [("source", source), ("id", id.as_str()), ("name", name)];
        e.flag("fritz_monitor_device_reachable", &labels, false);
    }
    // Missing/offline devices are not reporting 0 W. Publish aggregate
    // wattage only when at least one live power meter produced a sample.
    if !data.fritz_error {
        if data.power.has_output {
            e.gauge("fritz_monitor_output_power_watts", &[], data.power.output_w as f64);
        }
        if data.power.has_input {
            e.gauge("fritz_monitor_input_power_watts", &[], data.power.input_w as f64);
        }
    }
    e.gauge(
        "fritz_monitor_reading_devices",
        &[],
        data.devices.len() as f64,
    );
    e.gauge(
        "fritz_monitor_selected_devices",
        &[],
        data.settings.ains.len() as f64,
    );

    for light in data.hue_lights {
        let labels = [("id", light.id.as_str()), ("name", light.name.as_str())];
        e.flag(
            "fritz_monitor_hue_light_reachable",
            &labels,
            light.reachable,
        );
        if light.reachable {
            e.optional(
                "fritz_monitor_hue_light_on",
                &labels,
                light.on.map(|on| if on { 1.0 } else { 0.0 }),
            );
        }
    }
    for sensor in data.hue_sensors {
        let labels = [("id", sensor.id.as_str()), ("name", sensor.name.as_str())];
        e.flag(
            "fritz_monitor_hue_sensor_reachable",
            &labels,
            sensor.reachable,
        );
        if sensor.reachable {
            e.optional(
                "fritz_monitor_hue_temperature_celsius",
                &labels,
                sensor.temperature_c,
            );
            e.optional(
                "fritz_monitor_hue_illuminance_lux",
                &labels,
                sensor.illuminance_lux,
            );
            e.optional(
                "fritz_monitor_hue_motion",
                &labels,
                sensor.motion.map(|motion| if motion { 1.0 } else { 0.0 }),
            );
        }
    }
    for camera in data.blink_cameras {
        let labels = [("id", camera.id.as_str()), ("name", camera.name.as_str())];
        let flag = |value: Option<bool>| value.map(|v| if v { 1.0 } else { 0.0 });
        e.optional("fritz_monitor_blink_online", &labels, flag(camera.online));
        e.optional("fritz_monitor_blink_temperature_celsius", &labels, camera.temperature_c);
        e.optional("fritz_monitor_blink_battery_low", &labels, flag(camera.battery_low));
        e.optional("fritz_monitor_blink_battery_voltage", &labels, camera.battery_voltage);
        e.optional("fritz_monitor_blink_motion_enabled", &labels, flag(camera.motion_enabled));
    }
    for sensor in data.netatmo_sensors {
        let labels = [("id", sensor.id.as_str()), ("name", sensor.name.as_str())];
        e.flag(
            "fritz_monitor_netatmo_sensor_reachable",
            &labels,
            sensor.reachable,
        );
        e.flag(
            "fritz_monitor_netatmo_sensor_outdoor",
            &labels,
            sensor.is_outdoor,
        );
        if !data.netatmo_error {
            e.optional("fritz_monitor_netatmo_battery_percent", &labels, sensor.battery_percent);
        }
        if sensor.reachable {
            e.optional(
                "fritz_monitor_netatmo_temperature_celsius",
                &labels,
                sensor.temperature_c,
            );
            e.optional(
                "fritz_monitor_netatmo_humidity_percent",
                &labels,
                sensor.humidity_percent,
            );
            e.optional("fritz_monitor_netatmo_co2_ppm", &labels, sensor.co2_ppm);
            e.optional(
                "fritz_monitor_netatmo_pressure_hectopascals",
                &labels,
                sensor.pressure_hpa,
            );
            e.optional(
                "fritz_monitor_netatmo_noise_decibels",
                &labels,
                sensor.noise_db,
            );
            e.optional(
                "fritz_monitor_netatmo_rain_millimeters",
                &labels,
                sensor.rain_mm,
            );
            e.optional(
                "fritz_monitor_netatmo_wind_kilometers_per_hour",
                &labels,
                sensor.wind_kmh,
            );
        }
        if let Some(threshold) = data.settings.netatmo_co2_alerts.get(&sensor.id) {
            e.gauge(
                "fritz_monitor_netatmo_co2_alarm_threshold_ppm",
                &labels,
                *threshold as f64,
            );
        }
    }
    if let Some(weather) = data.weather.filter(|_| !data.weather_error) {
        // Do not label by user-entered location: it is configuration and may
        // contain identifying address details.
        e.gauge(
            "fritz_monitor_weather_temperature_celsius",
            &[],
            weather.temperature_c,
        );
        e.gauge(
            "fritz_monitor_weather_feels_like_celsius",
            &[],
            weather.feels_like_c,
        );
        e.gauge(
            "fritz_monitor_weather_humidity_percent",
            &[],
            f64::from(weather.humidity_percent),
        );
        e.gauge(
            "fritz_monitor_weather_pressure_hectopascals",
            &[],
            f64::from(weather.pressure_hpa),
        );
        e.gauge(
            "fritz_monitor_weather_wind_meters_per_second",
            &[],
            weather.wind_speed_mps,
        );
        e.optional(
            "fritz_monitor_weather_wind_degrees",
            &[],
            weather.wind_direction_degrees.map(f64::from),
        );
        e.gauge(
            "fritz_monitor_weather_cloudiness_percent",
            &[],
            f64::from(weather.cloudiness_percent),
        );
        e.gauge(
            "fritz_monitor_weather_visibility_meters",
            &[],
            f64::from(weather.visibility_m),
        );
        e.gauge(
            "fritz_monitor_weather_sunrise_timestamp_seconds",
            &[],
            weather.sunrise_unix as f64,
        );
        e.gauge(
            "fritz_monitor_weather_sunset_timestamp_seconds",
            &[],
            weather.sunset_unix as f64,
        );
        // OWM ambient pollutants: not Netatmo CO₂ (ppm) and not the
        // 0–500 US AQI scale. Missing/stale measurements are omitted.
        if let Some(pollution) = &weather.air_pollution {
            e.gauge(
                "fritz_monitor_weather_air_pollution_owm_index",
                &[],
                f64::from(pollution.aqi),
            );
            e.optional(
                "fritz_monitor_weather_pm2_5_micrograms_per_cubic_meter",
                &[],
                pollution.pm2_5,
            );
            e.optional(
                "fritz_monitor_weather_pm10_micrograms_per_cubic_meter",
                &[],
                pollution.pm10,
            );
            e.optional(
                "fritz_monitor_weather_no2_micrograms_per_cubic_meter",
                &[],
                pollution.no2,
            );
            e.optional(
                "fritz_monitor_weather_o3_micrograms_per_cubic_meter",
                &[],
                pollution.o3,
            );
        }
    }
    if let Some(bandwidth) = data.bandwidth {
        e.gauge(
            "fritz_monitor_internet_download_bits_per_second",
            &[],
            bandwidth.download_bits_per_second as f64,
        );
        e.gauge(
            "fritz_monitor_internet_upload_bits_per_second",
            &[],
            bandwidth.upload_bits_per_second as f64,
        );
    }
    if let Some(router) = data.router {
        e.optional(
            "fritz_monitor_router_uptime_seconds",
            &[],
            router.uptime_seconds.map(|value| value as f64),
        );
        if let Some(wan) = router.wan.as_ref() {
            e.optional(
                "fritz_monitor_wan_download_capacity_bits_per_second",
                &[],
                wan.download_bits_per_second.map(|value| value as f64),
            );
            e.optional(
                "fritz_monitor_wan_upload_capacity_bits_per_second",
                &[],
                wan.upload_bits_per_second.map(|value| value as f64),
            );
        }
    }
    e.buffer
}

/// Called only from the COSMIC UI render; it never waits on network I/O.
pub fn publish(enabled: bool, bind_address: &str, data: Option<LiveData<'_>>) {
    if let Ok(mut snapshot) = SNAPSHOT.lock() {
        snapshot.enabled = enabled;
        snapshot.bind_address = parse_bind_address(bind_address);
        if enabled {
            if let Some(data) = data {
                snapshot.text = render(data);
            }
        } else {
            snapshot.text.clear();
            snapshot.json.clear();
        }
    }
}

/// Publish the headless-only application snapshot for read-only panel clients.
pub fn publish_snapshot(enabled: bool, bind_address: &str, payload: String) {
    if let Ok(mut snapshot) = SNAPSHOT.lock() {
        snapshot.enabled = enabled;
        snapshot.bind_address = parse_bind_address(bind_address);
        snapshot.json = if enabled { payload } else { String::new() };
    }
}

fn reply(mut stream: TcpStream, enabled: bool, metrics: &str, snapshot: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    let mut request = [0_u8; 2048];
    let count = stream.read(&mut request)?;
    let line = std::str::from_utf8(&request[..count])
        .unwrap_or("")
        .split("\r\n")
        .next()
        .unwrap_or("");
    let (status, body, content_type) = if !enabled {
        (
            "503 Service Unavailable",
            "Exporter disabled\n",
            "text/plain",
        )
    } else if matches!(line, "GET /metrics HTTP/1.1" | "GET /metrics HTTP/1.0") {
        (
            "200 OK",
            metrics,
            "text/plain; version=0.0.4; charset=utf-8",
        )
    } else if matches!(line, "GET /snapshot HTTP/1.1" | "GET /snapshot HTTP/1.0") && !snapshot.is_empty() {
        ("200 OK", snapshot, "application/json; charset=utf-8")
    } else {
        ("404 Not Found", "Not found\n", "text/plain")
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body.as_bytes())
}

/// The listener follows the configured IP:port. Disabling or changing the
/// address drops the old socket before any new bind attempt. Invalid addresses
/// never fall back to a potentially wider interface.
pub fn serve() {
    let mut listener: Option<TcpListener> = None;
    let mut configured_address: Option<SocketAddr> = None;
    let mut bind_failed = false;
    loop {
        let (enabled, bind_address) = SNAPSHOT
            .lock()
            .map(|state| (state.enabled, state.bind_address))
            .unwrap_or((false, None));
        let desired_address = if enabled { bind_address } else { None };
        if desired_address != configured_address {
            listener = None;
            configured_address = desired_address;
            bind_failed = false;
        }
        let Some(address) = desired_address else {
            listener = None;
            std::thread::sleep(Duration::from_millis(250));
            continue;
        };
        if listener.is_none() {
            match TcpListener::bind(address) {
                Ok(socket) => {
                    if let Err(error) = socket.set_nonblocking(true) {
                        eprintln!("Prometheus listener could not become nonblocking: {error}");
                    } else {
                        listener = Some(socket);
                        bind_failed = false;
                    }
                }
                Err(error) if !bind_failed => {
                    eprintln!("Prometheus listener unavailable on {address}: {error}");
                    bind_failed = true;
                }
                Err(_) => {}
            }
        }
        if let Some(socket) = listener.as_ref() {
            match socket.accept() {
                Ok((stream, _)) => {
                    // Read fresh state in case the toggle changed while waiting.
                    let (now_enabled, metrics, snapshot) = SNAPSHOT
                        .lock()
                        .map(|state| (state.enabled, state.text.clone(), state.json.clone()))
                        .unwrap_or((false, String::new(), String::new()));
                    let _ = reply(stream, now_enabled, &metrics, &snapshot);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => eprintln!("Prometheus accept failed: {error}"),
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
