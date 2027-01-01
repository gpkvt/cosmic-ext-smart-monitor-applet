mod panel_layout;
mod graph_scale;
mod widgets;
mod environment;
mod device_list;
mod device_graphs;
mod energy_view;
mod daily_graphs;
mod temperature_graph;
mod weather_forecast_graph;
mod solar_heatmap;
mod message_handler;
mod settings_sync;
mod popup;
mod panel;
mod panel_cache;
mod cache;
mod debug_report;
mod lifecycle;

use cache::{EnergyCacheContext, MenuEnergyCache};
use device_list::is_device_expanded;
use lifecycle::{temperature_outside_limits, allow_notification, should_notify_temperature_alert, notify_temperature_alert};


use crate::device::DeviceId;
use crate::energy::has_input_device;
use crate::fritz::{
    FritzBoxSystemInfo, FritzDevice, FritzFetchResult, FritzInternetBandwidth, FritzReading,
    FritzSettings,
};
use crate::hue::{HueLight, HueSensor, HueSnapshot};
use crate::netatmo::{NetatmoSensor, NetatmoSnapshot};
use crate::weather::{WeatherData, WeatherForecast, fetch_weather_forecast};
use cosmic::iced::{Subscription, futures, window::Id};
use cosmic::prelude::*;
use futures::SinkExt;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

static APPLET_UPDATE_COUNT: AtomicU64 = AtomicU64::new(0);
static PANEL_VIEW_COUNT: AtomicU64 = AtomicU64::new(0);

/// Read by the independent watchdog thread without locking the UI.
pub(crate) fn diagnostic_event_counts() -> (u64, u64) {
    (
        APPLET_UPDATE_COUNT.load(Ordering::Relaxed),
        PANEL_VIEW_COUNT.load(Ordering::Relaxed),
    )
}
#[derive(Default)]
pub struct AppModel {
    live: environment::LiveValues,
    startup_panel_cache: Option<panel_cache::Snapshot>,
    startup_pending: bool,
    startup_started_at: Option<Instant>,
    startup_power_pending: bool,
    panel_cache_last_saved: Option<Instant>,
    panel_cache_saving: bool,
    menu_energy_cache: MenuEnergyCache,
    energy_cache_context: Option<EnergyCacheContext>,
    energy_cache_generation: u64,
    energy_cache_running: bool,
    core: cosmic::Core,
    popup: Option<Id>,
    daily_graph: Option<daily_graphs::DailyGraph>,
    daily_heatmap: bool,
    selected_daily_energy_date: Option<chrono::NaiveDate>,
    graph_position_press: Option<(Option<String>, crate::fritz::GraphItem, bool, Instant)>,
    device_graph_editor: Option<device_graphs::Editor>,
    scroll_to_new_graph: bool,
    device_graph_press: Option<(String, usize, bool, Instant)>,
    temperature_graph_72h: bool,
    daily_summary_copy: Option<(Instant, Option<bool>)>,
    flow_animation_frame: u8,
    popup_max_height: Option<f32>,
    readings: Vec<FritzReading>,
    remote_client_url: Option<String>,
    remote_loading: bool,
    remote_next_refresh_at: Option<Instant>,
    hue_lights: Vec<HueLight>,
    hue_sensors: Vec<HueSensor>,
    hue_sensor_warning: Option<String>,
    hue_error: Option<String>,
    hue_loading: bool,
    hue_pairing: bool,
    hue_discovering: bool,
    hue_pair_after_discovery: bool,
    hue_bridges: Vec<String>,
    hue_discovery_note: Option<String>,
    hue_pending: HashSet<String>,
    hue_room_press: Option<(LightTarget, Instant)>,
    hue_controls: Option<(LightTarget, f32)>,
    hue_color_hue: f32,
    hue_color_saturation: f32,
    hue_last_room_scene: HashMap<String, String>,
    hue_room_scene_revision: HashMap<String, u64>,
    hue_next_refresh_at: Option<Instant>,
    forecast_next_refresh_at: Option<Instant>,
    blink_cameras: Vec<crate::blink::BlinkCamera>,
    blink_error: Option<String>,
    blink_up: bool,
    blink_loading: bool,
    blink_next_refresh_at: Option<Instant>,
    blink_generation: u64,
    netatmo_sensors: Vec<NetatmoSensor>,
    netatmo_error: Option<String>,
    netatmo_loading: bool,
    netatmo_next_refresh_at: Option<Instant>,
    netatmo_generation: u64,
    internet_bandwidth: Option<FritzInternetBandwidth>,
    fritzbox_system_info: Option<FritzBoxSystemInfo>,
    error: Option<String>,
    weather_error: Option<String>,
    settings_open: bool,
    hovered_slider: Option<SliderTarget>,
    retention_keyboard_pending: bool,
    setup_step: u8,
    table_sorts: HashMap<&'static str, (&'static str, bool)>,
    settings: FritzSettings,
    devices_loaded: bool,
    devices_loading: bool,
    device_scan_type: usize,
    device_search: String,
    expanded_device_settings: HashSet<String>,
    new_group_name: String,
    group_rename_drafts: HashMap<String, String>,
    settings_status: Option<String>,
    generic_http_test: Option<Result<FritzReading, String>>,
    home_assistant_test: Option<Result<FritzReading, String>>,
    home_assistant_entities: Vec<crate::home_assistant::Entity>,
    home_assistant_entities_loading: bool,
    home_assistant_entities_error: Option<String>,
    mqtt_test: Option<Result<String, String>>,
    settings_save_at: Option<Instant>,
    /// Saved settings this panel last synchronized with; `None` adopts the next ones unchanged.
    settings_baseline: Option<crate::fritz::SettingsEntries>,
    settings_update_in_flight: bool,
    battery_level_draft: String,
    battery_level_result: Option<Result<(), String>>,
    /// When the published measurements were last updated by a source.
    measured_at: i64,

    energy_ledger: Arc<RwLock<crate::energy_ledger::EnergyLedger>>,
    temperature_history_dirty: bool,
    temperature_alert_state: HashMap<DeviceId, bool>,
    notification_times: HashMap<String, Instant>,
    /// Tracks safe/over-limit CO₂ states independently from temperature alarms.
    netatmo_co2_alert_state: HashMap<String, bool>,
    /// Modules already notified during their current low-battery episode.
    netatmo_battery_alerted: HashSet<String>,
    missing_device_ains: HashSet<String>,
    pending_missing_devices: HashMap<String, (Instant, String)>,
    /// Integration failures awaiting the five-minute recovery window; bool means notified.
    pending_integration_notifications: HashMap<String, (Instant, bool)>,
    next_refresh_at: Option<Instant>,
    refresh_started_at: Option<Instant>,
    last_liveness_logged_at: Option<Instant>,
    weather: Option<WeatherData>,
    weather_forecast: Option<WeatherForecast>,
    weather_forecast_days: Option<u8>,
    weather_forecast_error: Option<String>,
    weather_forecast_loading: bool,


    daily_energy_retention_preview: u32,
    next_weather_refresh_at: Option<Instant>,
    weather_request_in_flight: bool,
    pending_power_targets: HashMap<String, bool>,
    pending_hue_power_targets: HashMap<String, bool>,
    pending_hue_motion_targets: HashMap<String, bool>,
    pending_hue_attribute_targets: HashMap<String, (Option<f64>, Option<(f64, f64)>)>,
    pending_hue_scene_revisions: HashMap<String, u64>,
    latest_version: Option<Result<String, String>>,
    latest_version_loading: bool,
    update_installing: bool,
    update_status: Option<String>,
    diagnostic_events: VecDeque<String>,
    expanded_diagnostic_readings: HashSet<&'static str>,
    device_diagnostics: HashMap<String, String>,
    fritz_diagnostic_error: Option<String>,
    tasmota_diagnostic_error: Option<String>,
    tasmota_discovering: bool,
    tasmota_discovery_status: Option<String>,
}

/// Settings sliders share keyboard adjustment without replacing the native widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliderTarget {
    PanelTextSize,
    PanelItemSpacing,
    DeviceRefresh,
    HueRefresh,
    RouterInfoRefresh,
    ForecastRefresh,
    NetatmoRefresh,
    BlinkRefresh,
    WeatherRefresh,
    DailyEnergyRetention,
    Co2(String),
    TemperatureHigh(String),
    TemperatureLow(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightTarget { Room(String), Light(String) }

#[derive(Debug, Clone)]
pub enum Message {
    OpenPopup,
    SelectDailyEnergyDate(chrono::NaiveDate),
    OpenWeatherImageSource(u8),
    WeatherImageSourceOpened(Result<(), String>),
    SliderHovered(SliderTarget),
    SliderExited(SliderTarget),
    SliderArrow(Id, bool),
    SliderArrowReleased(Id),
    PopupClosed(Id),
    Refresh,
    ClockTick,
    FlowAnimationTick,
    EnergySnapshotReady(u64, Option<Box<MenuEnergyCache>>),
    StartupPanelCacheLoaded(Option<Box<panel_cache::Snapshot>>),
    PanelCacheSaved,

    StartupReadings(Vec<crate::fritz::FritzReading>),
    RemoteSnapshotLoaded(Result<crate::remote::Snapshot, String>),
    LocalSnapshotPublished(Result<(), String>),
    /// Changed settings received by the master from another local panel.
    UpdateSettingsFromPanel(crate::fritz::SettingsEntries, crate::remote::CommandReply),
    SettingsUpdateFinished(Result<(), String>),
    BatteryLevelDraftChanged(String),
    /// Apply the entered charge level once; it is not a stored setting.
    SetBatteryLevel,
    SetBatteryLevelFromPanel(f64, crate::remote::CommandReply),
    BatteryLevelSet(Result<(), String>),
    Updated(Box<Result<FritzFetchResult, String>>),
    SetDevicePower(String, bool),
    PowerCommandFinished(String, bool, Result<(), String>),
    LocalCommandFinished(String, bool, Result<(), String>),
    LocalPowerConfirmationTimedOut(String, bool),
    LocalHueCommandFinished(Vec<String>, bool, Result<(), String>),
    LocalHuePowerConfirmationTimedOut(Vec<String>, bool),
    LocalHueMotionCommandFinished(String, bool, Result<(), String>),
    LocalHueMotionConfirmationTimedOut(String, bool),
    LocalHueAttributesCommandFinished(Vec<String>, Option<f64>, Option<(f64, f64)>, Result<(), String>),
    LocalHueAttributesConfirmationTimedOut(Vec<String>, Option<f64>, Option<(f64, f64)>),
    LocalHueSceneCommandFinished(String, u64, Result<(), String>),
    LocalHueSceneConfirmationTimedOut(String, u64),
    ToggleSettings,
    SetupNext,
    SetupBack,
    SetupFinish,
    ToggleSettingsSection(&'static str),
    ToggleDiagnosticReadings(&'static str),
    LanguageChanged(String),
    EnergyPricePerKwhChanged(String),
    EnergyCurrencyChanged(String),
    BatteryCapacityChanged(String),
    BatteryMaxChargeChanged(String),
    BatteryMaxDischargeChanged(String),
    BatteryCycleLifeChanged(String),
    BackToSettingsCategories,
    UrlChanged(String),
    FritzEnabledChanged(bool),
    TasmotaEnabledChanged(bool),
    HueEnabledChanged(bool),
    NetatmoEnabledChanged(bool),
    GenericHttpSourceEnabledChanged(bool),
    UsernameChanged(String),
    PasswordChanged(String),
    TasmotaUsernameChanged(String),
    TasmotaPasswordChanged(String),
    KasaEnabledChanged(bool),
    GenericHttpDeviceAdded,
    GenericHttpDeviceRemoved(String),
    GenericHttpDeviceEnabledChanged(String, bool),
    GenericHttpDeviceFieldChanged(String, &'static str, String),
    TestGenericHttpDevice(String),
    GenericHttpDeviceTested(String, Result<FritzReading, String>),
    HomeAssistantEnabledChanged(bool),
    HomeAssistantUrlChanged(String),
    HomeAssistantTokenChanged(String),
    HomeAssistantEntityChanged(&'static str, String),
    TestHomeAssistant,
    HomeAssistantTested(Result<FritzReading, String>),
    FetchHomeAssistantEntities,
    HomeAssistantEntitiesFetched(Result<Vec<crate::home_assistant::Entity>, String>),
    MqttEnabledChanged(bool),
    MqttNameChanged(String),
    MqttBrokerUrlChanged(String),
    MqttUsernameChanged(String),
    MqttPasswordChanged(String),
    MqttClientIdChanged(String),
    MqttTopicChanged(&'static str, String),
    TestMqttConnection,
    MqttConnectionTested(Result<String, String>),
    TasmotaSubnetScanChanged(bool),
    HueBridgeIpChanged(String),
    HueApplicationKeyChanged(String),
    DiscoverHueBridges,
    HueBridgesDiscovered(Result<Vec<String>, String>),
    UseHueBridge(String),
    PairHueBridge,
    HueBridgePaired(Result<String, String>),
    RefreshHueLights,
    HueSnapshotLoaded(Result<HueSnapshot, String>),
    SetHueLightPower(String, bool),
    RoomLightPressed(LightTarget),
    RoomLightReleased(LightTarget),
    LightOff(LightTarget),
    CloseLightControls,
    LightBrightness(f32),
    ApplyLightBrightness,
    ApplyLightColor,
    LightControlsBusy,
    LightHue(f32),
    LightSaturation(f32),
    SetGroupLightsPower(String, bool),
    CycleGroupLightScene(String),
    HueSceneCycleFinished(String, Vec<String>, Result<String, String>, Result<HueSnapshot, String>),
    HueGroupSwitchFinished(Vec<String>, Option<String>, Result<HueSnapshot, String>),
    SetHueLightAttributes(Vec<String>, Option<f32>, Option<(f64, f64)>),
    SetHueMotionEnabled(String, bool),
    HueSwitchFinished(String, Result<(), String>),
    BlinkEnabledChanged(bool),
    BlinkRefreshIntervalChanged(u16),
    RefreshBlink,
    BlinkLoaded(u64, Result<Vec<crate::blink::BlinkCamera>, String>),
    ToggleBlinkVisible(String, bool),
    NetatmoClientIdChanged(String),
    NetatmoRefreshIntervalChanged(u16),
    NetatmoClientSecretChanged(String),
    NetatmoRefreshTokenChanged(String),
    RefreshNetatmo,
    NetatmoLoaded(u64, Result<NetatmoSnapshot, String>),
    ToggleNetatmoOutdoorTemperature(String, bool),
    ToggleNetatmoVisible(String, bool),
    ToggleNetatmoCo2Alert(String, bool),
    NetatmoCo2ThresholdChanged(String, u16),
    PrometheusEnabledChanged(bool),
    PrometheusBindChanged(String),
    ClientModeEnabledChanged(bool),
    ClientModeUrlChanged(String),
    AllowInvalidCertsChanged(bool),
    CaCertPathChanged(String),
    PanelTextSizeChanged(u8),
    PanelItemSpacingChanged(u8),
    PopupTransparencyChanged(u8),
    PopupBlurChanged(u8),
    PanelMultilineChanged(bool),
    PanelRefreshButtonChanged(bool),
    PanelAverageSensorReadingsChanged(&'static str, bool),
    PanelExcludeOutdoorSensorsChanged(&'static str, bool),
    PanelSensorDeviceChanged(&'static str, String),
    PanelNetPowerChanged(bool),
    SolarUncompensatedExportChanged(bool),
    DailyEnergyRetentionPreview(u32),
    CommitDailyEnergyRetention,
    TemperatureUnitChanged(String),
    RefreshIntervalChanged(u32),
    HueRefreshIntervalChanged(u32),
    ForecastRefreshIntervalChanged(u16),
    RouterInfoRefreshIntervalChanged(u16),
    DiscoverDevices,
    DeviceScanTypeChanged(usize),
    DiscoverTasmota,
    TasmotaDiscovered(Result<Vec<crate::tasmota::TasmotaDevice>, String>),
    DevicesLoaded(Result<Vec<FritzDevice>, String>),
    RemoveDevice(String),
    RemoveInactiveDevices,
    DeviceSearchChanged(String),
    ToggleDeviceSettings(String),
    ToggleDevice(String, bool),
    ToggleHueDeviceVisible(String, bool),
    MoveDevice(String, bool),
    GroupNameChanged(String),
    AddGroup,
    GroupRenameChanged(String, String),
    RenameGroup(String),
    DeleteGroup(String),
    AssignGroup(String, String),
    AssignDeviceParent(String, String),
    ToggleGroup(String),
    MoveTemperatureDevice(String, bool),
    MoveGroup(String, bool),
    SetTemperatureDeviceOutdoor(String, bool),
    SortDeviceList(&'static str),
    SortTable(&'static str, &'static str),
    ToggleDeviceInput(String, bool),
    ToggleTemperatureAlert(String, bool),
    TemperatureAlertHighChanged(String, i16),
    TemperatureAlertLowChanged(String, i16),
    WeatherNetatmoExtraMetricsChanged(bool),
    WeatherUpdated(Box<Result<WeatherData, String>>),
    ToggleWeatherForecast,
    TestNotification,
    NotificationsMutedChanged(bool),


    WriteDebugFile,
    CopyDiagnostic(String),
    CopyDailySummary,
    DailySummaryCopyChecked(Instant, String, bool, bool),
    DailySummaryCopyFallbackFinished(Instant, bool),
    DailySummaryCopyReset(Instant),
    DebugDumpGenerated(String),
    FetchForecastFromDiagnostics,
    CheckLatestVersion,
    LatestVersionChecked(Result<String, String>),
    InstallLatestUpdate,
    LatestUpdateInstalled(Result<String, String>),
    SelectWeatherForecast(u8),
    WeatherForecastUpdated(u8, Result<WeatherForecast, String>),

    ToggleDeviceDetails(String),
    OpenDeviceGraph(String, Option<usize>),
    EditDeviceGraph(device_graphs::Edit),
    DeleteDeviceGraph,
    CloseDeviceGraph,
    DeviceGraphPressed(String, usize, bool),
    DeviceGraphReleased(String, usize, bool),
    ToggleMenuSection(String),
    ShowDailyGraph(Option<daily_graphs::DailyGraph>),
    ShowDailyHeatmap(bool),
    TemperatureGraphRangeChanged(bool),
    MoveGraph(Option<String>, crate::fritz::GraphItem, bool),
    GraphPositionPressed(Option<String>, crate::fritz::GraphItem, bool),
    GraphPositionReleased(Option<String>, crate::fritz::GraphItem, bool, bool, bool),
    AddDashboardRow,
    RemoveDashboardRow(usize),
    MoveDashboardRow(usize, bool),
    AddDashboardItem(usize, &'static str),
    RemoveDashboardItem(usize, &'static str),
    MoveDashboardItem(usize, &'static str, bool),
    TogglePanelItemVisibility(&'static str, bool),
    MovePanelItem(&'static str, bool),


    WeatherEnabledChanged(bool),
    OpenWeatherMapApiKeyChanged(String),
    WeatherLocationChanged(String),
    ToggleExternalTemperature(String, bool),
    WeatherRefreshIntervalChanged(u16),
}

fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

fn format_link_rate(bits_per_second: u64) -> String {
    let megabits = (bits_per_second as f64 / 1_000_000.0 * 10.0).round() / 10.0;
    if megabits.fract().abs() < f64::EPSILON {
        format!("{megabits:.0} Mb/s")
    } else {
        format!("{megabits:.1} Mb/s")
    }
}

fn cpu_temperature_c() -> Option<f64> {
    let hwmon = std::fs::read_dir("/sys/class/hwmon").ok()?;
    for device in hwmon.flatten() {
        let name = std::fs::read_to_string(device.path().join("name"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !["coretemp", "k10temp", "zenpower", "cpu_thermal"].contains(&name.as_str()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(device.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.starts_with("temp") || !file_name.ends_with("_input") {
                continue;
            }
            let label_path = entry
                .path()
                .with_file_name(format!("{}_label", file_name.trim_end_matches("_input")));
            let label = std::fs::read_to_string(label_path)
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let preferred = ["package", "tctl", "tdie", "cpu"]
                .iter()
                .any(|part| label.contains(part));
            if !preferred && !(label.is_empty() && file_name == "temp1_input") {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(entry.path())
                && let Ok(value) = raw.trim().parse::<f64>()
            {
                let temperature = value / 1000.0;
                if (-20.0..=150.0).contains(&temperature) {
                    return Some(temperature);
                }
            }
        }
    }
    None
}

fn quick_slider_value(position: f32, anchors: &[f32]) -> f32 {
    let last = anchors.len() - 1;
    let position = position.clamp(0.0, last as f32);
    let segment = (position.floor() as usize).min(last - 1);
    let fraction = position - segment as f32;
    anchors[segment] + (anchors[segment + 1] - anchors[segment]) * fraction
}

fn quick_slider_position(value: f32, anchors: &[f32]) -> f32 {
    let last = anchors.len() - 1;
    let value = value.clamp(anchors[0], anchors[last]);
    let segment = (0..last)
        .find(|index| value <= anchors[index + 1])
        .unwrap_or(last - 1);
    let span = anchors[segment + 1] - anchors[segment];
    segment as f32 + (value - anchors[segment]) / span
}

fn format_countdown(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m {seconds:02}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

fn format_duration_minutes(minutes: u32) -> String {
    let days = minutes / 1440;
    if days >= 365 && days.is_multiple_of(365) {
        let years = days / 365;
        format!("{years} {}", if years == 1 { "year" } else { "years" })
    } else if days > 0 && minutes.is_multiple_of(1440) {
        format!("{days} {}", if days == 1 { "day" } else { "days" })
    } else if days > 0 {
        let hours = (minutes % 1440) / 60;
        let remaining_minutes = minutes % 60;
        if remaining_minutes == 0 {
            format!("{days}d {hours}h")
        } else {
            format!("{days}d {hours}h {remaining_minutes}m")
        }
    } else if minutes.is_multiple_of(60) {
        let hours = minutes / 60;
        format!("{hours} {}", if hours == 1 { "hour" } else { "hours" })
    } else if minutes > 60 {
        format!("{}h {}m", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} minutes")
    }
}

fn solar_input_ains(devices: &[FritzDevice]) -> HashSet<DeviceId> {
    devices
        .iter()
        .filter(|device| device.name.to_lowercase().contains("solar"))
        .map(|device| DeviceId::parse(&device.ain))
        .filter(|ain| !ain.as_str().is_empty())
        .collect()
}

/// Tooltip on a panel power value names its contributing devices. An
/// aggregate sum is labelled as a total, never as an average.
fn panel_power_source_label(
    readings: &[FritzReading],
    input_ains: &HashSet<DeviceId>,
    input: bool,
) -> String {
    if !input {
        return "Grid".to_string();
    }
    let names: Vec<&str> = readings
        .iter()
        .filter(|reading| {
            input_ains.contains(&DeviceId::parse(&reading.ain))
        })
        .map(|reading| reading.name.as_str())
        .collect();
    match names.as_slice() {
        [name] => (*name).to_string(),
        [] => "Power input".to_string(),
        _ => format!("Total input: {}", names.join(", ")),
    }
}


fn keep_value_unit_together(value: String) -> String {
    value
        .rsplit_once(' ')
        .map(|(number, unit)| format!("{number}\u{00a0}{unit}"))
        .unwrap_or(value)
}

fn format_compact_decimal(value: f64) -> String {
    let formatted = format!("{value:.1}");
    formatted
        .strip_suffix(".0")
        .unwrap_or(&formatted)
        .to_string()
}

fn format_bandwidth(bits_per_second: u64) -> String {
    let megabits_per_second = bits_per_second as f64 / 1_000_000.0;
    format!("{} Mb/s", format_compact_decimal(megabits_per_second))
}

fn dashboard_item_label(id: &str, has_input: bool) -> &'static str {
    match id {
        "summary" => "Live power summary",
        "weather" => "Weather",
        "internet-bandwidth" => "Internet bandwidth",
        "devices" => "Devices",
        "temperatures" => "Groups / Rooms",
        "history" => "Daily energy",
        "total-power-output" => {
            if has_input {
                "Household consumption & solar"
            } else {
                "Household consumption"
            }
        }
        _ => "Unknown element",
    }
}

fn settings_section_title(section: &str) -> &'static str {
    match section {
        "language" => "Language",
        "panel" => "Panel",
        "refresh" => "Automatic refresh",
        "weather" => "Weather",
        "connection" => "Connection",
        "device" => "Devices",
        "temperatures" => "Groups / Rooms",
        "relationships" => "Device relationships",
        "menu-order" => "Dashboard layout",
        "notifications" => "Notifications",
        "energy-costs" => "Energy costs",
        "diagnostics" => "Diagnostics",
        _ => "Settings",
    }
}

impl AppModel {
    fn remote_snapshot(&self) -> crate::remote::Snapshot {
        crate::remote::Snapshot {
            timestamp: self.measured_at,
            refresh_interval_seconds: crate::monitoring::device_refresh_delay(self.settings.refresh_interval_seconds, false).as_secs(),
            devices: self.readings.clone(),
            known_devices: self.settings.known_devices.clone(),
            ains: self.settings.ains.clone(),
            input_ains: self.settings.input_ains.iter().map(|id| id.as_str().to_owned()).collect(),
            hue_lights: self.hue_lights.clone(),
            hue_sensors: self.hue_sensors.clone(),
            hue_room_scene_revision: self.hue_room_scene_revision.clone(),
            blink_cameras: self.blink_cameras.clone(),
            blink_up: self.blink_up,
            netatmo_sensors: self.netatmo_sensors.clone(),
            weather: self.weather.clone(),
            weather_enabled: self.settings.weather_enabled,
            blink_enabled: self.settings.blink_enabled,
            weather_temperature_ain: self.settings.weather_temperature_ain.clone(),
            outdoor_temperature_devices: self.settings.outdoor_temperature_devices.clone(),
            bandwidth: self.internet_bandwidth.clone(),
            router: self.fritzbox_system_info.clone(),
            fritz_error: self.error.is_some(),
            hue_error: self.hue_error.is_some(),
            netatmo_error: self.netatmo_error.is_some(),
            weather_error: self.weather_error.is_some(),
            energy_ledger: Some(self.energy_ledger.read().unwrap_or_else(|error| error.into_inner()).clone()),
            settings: None,
        }
    }

    /// Match libcosmic's native popup blur policy: it is available only when
    /// the compositor supports blur, the active theme enables frosted applets,
    /// and the popup blur preference is enabled.
    #[cfg(wayland_platform)]
    pub(super) fn popup_blur_enabled(&self) -> bool {
        let theme = cosmic::theme::active();
        self.core.auto_blur().contains(cosmic::core::Auto::Popup)
            && theme.transparent
            && self.core.frosted(theme.cosmic())
    }

    fn room_temperature_history(&self, name: &str) -> temperature_graph::History {
        let now = chrono::Utc::now().timestamp();
        let buckets = crate::energy_ledger::TEMPERATURE_BUCKETS_PER_DAY * if self.temperature_graph_72h { 3 } else { 1 };
        let first = now.div_euclid(300) - buckets as i64 + 1;
        temperature_graph::History {
            first,
            samples: self.energy_ledger.read().unwrap_or_else(|error| error.into_inner())
                .room_series(name, &self.settings, crate::device_graph::Metric::Temperature, first, buckets),
        }
    }

    /// Evaluate one provider-independent temperature observation.
    fn observe_device_graph_values(&mut self, id: &str, values: crate::device_graph::Values) {
        self.temperature_history_dirty |= self.energy_ledger.write().unwrap_or_else(|error| error.into_inner())
            .observe_device_values(id, values, chrono::Utc::now().timestamp());
    }

    fn observe_temperature(&mut self, raw_id: &str, name: &str, temperature: Option<f64>) {
        let id = DeviceId::parse(raw_id);
        if let Some(value) = temperature.filter(|value| value.is_finite()) {
            self.temperature_history_dirty |= self.energy_ledger.write().unwrap_or_else(|error| error.into_inner())
                .observe_temperature(&id, value, chrono::Utc::now().timestamp());
        }
        let Some(thresholds) = self.settings.temperature_alerts.get(&id).copied() else {
            self.temperature_alert_state.remove(&id);
            return;
        };
        let Some(temperature) = temperature.filter(|value| value.is_finite()) else {
            return;
        };
        let outside = temperature_outside_limits(temperature, thresholds);
        if should_notify_temperature_alert(self.temperature_alert_state.get(&id).copied(), outside)
            && allow_notification(self.settings.notifications_muted, &mut self.notification_times,
                format!("temperature:{}", id.as_str()), Instant::now())
        {
            notify_temperature_alert(name, temperature, thresholds, &self.settings.language,
                &self.settings.temperature_unit);
        }
        self.temperature_alert_state.insert(id, outside);
    }

    fn forget_saved_device(&mut self, ain: &str) {
        let canonical = crate::fritz::canonical_device_key(ain);
        let same_device = |id: &str| crate::fritz::canonical_device_key(id) == canonical;
        self.missing_device_ains.remove(&canonical);
        self.settings.known_devices.retain(|device| !same_device(&device.ain));
        self.settings.ains.retain(|selected| !same_device(selected));
        self.settings.device_selection_initialized = true;
        self.settings.device_order.retain(|id| !same_device(id));
        self.settings.device_group_assignments.retain(|id, _| !same_device(id));
        self.settings.device_parents.retain(|child, parent| !same_device(child) && !same_device(parent));
        self.energy_ledger.write().unwrap_or_else(|error| error.into_inner()).clear_observation();
        self.settings.temperature_order.retain(|id| !same_device(id));
        self.settings.outdoor_temperature_devices.retain(|id| !same_device(id));
        self.settings.input_ains.retain(|id| !same_device(id.as_str()));
        self.settings
            .temperature_alerts
            .retain(|id, _| !same_device(id.as_str()));
        self.temperature_alert_state
            .retain(|id, _| !same_device(id.as_str()));
        self.pending_power_targets.retain(|id, _| !same_device(id));
        self.settings.expanded_devices.remove(&canonical);
        self.settings.device_graphs.remove(&canonical);
        if same_device(&self.settings.weather_temperature_ain) {
            self.settings.weather_temperature_ain.clear();
            self.settings.weather_temperature_source_initialized = true;
        }
        self.invalidate_energy_cache_if_needed();
    }

    fn schedule_settings_save(&mut self) {
        // Reordering can emit several updates during a drag. Persist once the
        // user has stopped moving items instead of writing on every step.
        self.settings_save_at = Some(Instant::now() + Duration::from_millis(600));
        self.settings_status = None;
    }

    fn publish_metrics(&self) {
        if self.settings.prometheus_enabled {
            crate::prometheus::publish(
                true,
                &self.settings.prometheus_bind_address,
                Some(crate::prometheus::LiveData {
                    settings: &self.settings,
                    devices: &self.readings,
                    attributed_power: &self.live.attributed_power,
                    power: self.live.power,
                    hue_lights: &self.hue_lights,
                    hue_sensors: &self.hue_sensors,
                    blink_cameras: &self.blink_cameras,
                    blink_up: self.blink_up,
                    netatmo_sensors: &self.netatmo_sensors,
                    weather: self.weather.as_ref(),
                    bandwidth: self.internet_bandwidth.as_ref(),
                    router: self.fritzbox_system_info.as_ref(),
                    fritz_error: self.error.is_some(),
                    hue_error: self.hue_error.is_some(),
                    netatmo_error: self.netatmo_error.is_some(),
                    weather_error: self.weather_error.is_some(),
                }),
            );
        } else {
            crate::prometheus::publish(false, &self.settings.prometheus_bind_address, None);
        }
    }

    fn invalidate_energy_cache_if_needed(&mut self) {
        let context = EnergyCacheContext::from(&self.settings);
        if self.energy_cache_context.as_ref() != Some(&context) {
            self.menu_energy_cache = MenuEnergyCache::default();
            self.energy_cache_generation = self.energy_cache_generation.wrapping_add(1);
            self.energy_cache_context = Some(context);
        }
    }

    /// Schedule only daily energy values needed by the visible UI.
    /// The worker owns a bounded snapshot; rendering never performs integration.
    fn refresh_menu_energy(&mut self) -> Task<cosmic::Action<Message>> {
        self.invalidate_energy_cache_if_needed();
        if self.popup.is_none() || self.settings_open || self.energy_cache_running
            || (self.refresh_started_at.is_some() && !self.startup_pending) {
            return Task::none();
        }
        let visible = |key: &str| self.settings.dashboard_rows.iter().flatten().any(|item| item == key);
        // The toolbar's daily summary is available even when energy sections
        // are hidden. Keep its shared daily values current while the popup is open.
        let summary = !self.settings.ains.is_empty();
        let overview = visible("total-power-output")
            && !self.settings.collapsed_menu_sections.contains("total-power-overview");
        let history_visible = visible("history");
        let interval = self.settings.refresh_interval_seconds;
        let has_input = has_input_device(&self.settings);
        let cache = &self.menu_energy_cache;
        let daily = (summary || overview || history_visible) && cache.daily.due("all", interval);
        let solar_history = has_input && history_visible && self.daily_graph.is_none()
            && !self.settings.collapsed_menu_sections.contains("daily-energy-history")
            && cache.older_solar.due("all", interval);
        let flows = has_input && (summary || overview || history_visible)
            && (daily || cache.flows.due("all", interval));
        let group_due = |name: &str| self.settings.device_groups.iter().any(|group| group == name)
            && cache.groups.due(name, interval);
        let groups: Vec<String> = if let Some(graph) = &self.daily_graph {
            graph.group.iter().filter(|name| group_due(name)).cloned().collect()
        } else if history_visible && self.device_graph_editor.is_none()
            && !self.settings.collapsed_menu_sections.contains("daily-energy-history") {
            self.settings.device_groups.iter().filter(|name| group_due(name)).cloned().collect()
        } else if visible("temperatures") && !self.settings.collapsed_menu_sections.contains("temperatures") {
            self.live.groups.iter()
                .filter(|group| self.settings.expanded_groups.contains(&group.name) && group_due(&group.name))
                .map(|group| group.name.clone()).collect()
        } else { Vec::new() };
        let ranges = overview && cache.ranges.due("overview", interval);
        let mut devices: HashSet<String> = HashSet::new();
        if let Some(editor) = &self.device_graph_editor {
            if editor.uses_device_energy() && cache.device.due(&editor.id, interval) {
                devices.insert(editor.id.clone());
            }
        } else if self.daily_graph.is_none() && visible("devices") && !self.settings.collapsed_menu_sections.contains("devices") {
            devices.extend(self.readings.iter()
                .map(|reading| crate::fritz::canonical_device_key(&reading.ain))
                .filter(|key| is_device_expanded(&self.settings.expanded_devices, key) && cache.device.due(key, interval)));
            // Keep historical graphs available even when a meter is temporarily offline.
            devices.extend(self.settings.device_graphs.iter()
                .filter(|(key, graphs)| is_device_expanded(&self.settings.expanded_devices, key)
                    && cache.device.due(key, interval)
                    && graphs.iter().any(|graph| graph.metrics.contains(&crate::device_graph::Metric::Energy)))
                .map(|(key, _)| key.clone()));
        }
        if !(daily || solar_history || flows || ranges || !groups.is_empty() || !devices.is_empty()) {
            return Task::none();
        }
        let cache = self.menu_energy_cache.clone();
        let inputs = self.settings.input_ains.clone();
        let parents = self.settings.device_parents.clone();
        let group_members: Vec<_> = groups.into_iter().map(|name| {
            let members: HashSet<DeviceId> = self.settings.ains.iter()
                .map(|id| DeviceId::parse(id))
                .filter(|id| self.settings.device_group_assignments.get(id.as_str()) == Some(&name))
                .collect();
            (name, members)
        }).collect();
        // Cloning the ledger copies all retained historical samples. Do that on
        // the blocking worker, not before the popup-creation task is returned.
        let ledger = Arc::clone(&self.energy_ledger);
        let generation = self.energy_cache_generation;
        self.energy_cache_running = true;
        Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                let ledger = ledger.read().unwrap_or_else(|error| error.into_inner()).clone();
                let today = chrono::Local::now().date_naive();
                if daily {
                    cache.daily.get("all", interval, || ledger.daily(&inputs, &parents, None, today));
                }
                if solar_history {
                    cache.older_solar.get("all", interval, || ledger.older_solar(&inputs, &parents, today));
                }
                for (name, history) in ledger.daily_groups(&inputs, &parents, &group_members, today) {
                    cache.groups.get(&name, interval, || history);
                }
                if flows {
                    if daily {
                        cache.flows.expire(interval);
                    }
                    cache.flows.get("all", interval, || {
                        let observed_import = ledger.flow(today, false, &parents);
                        let observed_surplus = ledger.flow(today, true, &parents);
                        let mut imports = cache::DayTotals::new();
                        let mut surplus = cache::DayTotals::new();
                        // Reconcile both directions together against the same
                        // native daily totals. Export cannot exceed generation,
                        // import cannot exceed home use, and both must balance.
                        for (date, solar, home) in cache.daily.get("all", interval, || ledger.daily(&inputs, &parents, None, today)) {
                            let (Some(solar), Some(home)) = (solar, home) else { continue; };
                            if !solar.is_finite() || !home.is_finite() || solar < 0.0 || home < 0.0 {
                                continue;
                            }
                            let imported = observed_import.get(&date).copied().filter(|value| value.is_finite());
                            let exported = observed_surplus.get(&date).copied().filter(|value| value.is_finite());
                            // With no flow samples, only a day with zero
                            // generation or zero consumption has a unique split.
                            if imported.is_none() && exported.is_none() && solar > 0.0 && home > 0.0 {
                                continue;
                            }
                            let export = exported.unwrap_or(0.0)
                                .max(solar - home + imported.unwrap_or(0.0).clamp(0.0, home))
                                .clamp(0.0, solar);
                            let import = (home - (solar - export)).clamp(0.0, home);
                            imports.insert(date, import);
                            surplus.insert(date, export);
                        }
                        (imports, surplus)
                    });
                }
                if ranges {
                    cache.ranges.get("overview", interval, || {
                        let (output, input) = ledger.ranges(today, &parents);
                        let labels = |range: Option<(i64, i64)>| range.map_or(
                            ("— W".to_owned(), "— W".to_owned()),
                            |(low, high)| (format!("{low} W"), format!("{high} W")),
                        );
                        let (output_low, output_high) = labels(output);
                        let (input_low, input_high) = labels(input);
                        (output_low, output_high, input_low, input_high)
                    });
                }
                for (key, history) in ledger.daily_devices(&devices, &inputs, &parents, today) {
                    cache.device.get(&key, interval, || history);
                }
                cache
            }).await.ok().map(Box::new)
        }, move |result| cosmic::Action::App(Message::EnergySnapshotReady(generation, result)))
    }

    fn persist_settings(&mut self) {
        if self.uses_local_master() {
            // Only the master writes shared settings. Send them once the user
            // pauses instead of on every keystroke.
            self.schedule_settings_save();
            return;
        }
        self.settings_save_at = None;
        match self.settings.save() {
            Ok(()) => {
                self.settings_status = None;
            }
            Err(error) => {
                self.settings_status = Some(format!("Could not save settings: {error}"));
            }
        }
    }
}

fn set_popup_auto_blur(core: &mut cosmic::Core, strength: u8) {
    let mut auto_blur = core.auto_blur();
    if strength == 0 {
        auto_blur.remove(cosmic::core::Auto::Popup);
    } else {
        auto_blur.insert(cosmic::core::Auto::Popup);
    }
    core.set_auto_blur(auto_blur);
}

fn refresh_spinner_frame(started_at: Instant) -> String {
    let angle = (started_at.elapsed().as_millis() * 360 / 900) % 360;
    format!("refresh-rotating-{angle}")
}

/// Keep the popup within libcosmic's native 1080 px maximum when monitor
/// geometry is unavailable. A larger guessed surface can be rejected by
/// compositors before their resize constraint is applied.
fn popup_available_height(monitor_height: Option<f32>, source_panel_height: f32) -> f32 {
    let monitor_height = monitor_height
        .filter(|height| height.is_finite() && *height > 0.0)
        .unwrap_or(1080.0);
    (monitor_height.min(1080.0) - source_panel_height.max(0.0)).max(1.0)
}

fn clock_ticks(interval_duration: Duration) -> impl futures::Stream<Item = Message> {
    cosmic::iced::stream::channel(
        4,
        move |mut output: futures::channel::mpsc::Sender<Message>| async move {
            let mut interval = tokio::time::interval(interval_duration);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            interval.tick().await;
            loop {
                interval.tick().await;
                if output.send(Message::ClockTick).await.is_err() {
                    break;
                }
            }
        },
    )
}

fn flow_animation_ticks() -> impl futures::Stream<Item = Message> {
    cosmic::iced::stream::channel(
        1,
        |mut output: futures::channel::mpsc::Sender<Message>| async move {
            let mut interval = tokio::time::interval(Duration::from_millis(250));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            interval.tick().await;
            loop {
                interval.tick().await;
                if output.send(Message::FlowAnimationTick).await.is_err() {
                    break;
                }
            }
        },
    )
}

async fn fetch_latest_release_version() -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!(
            env!("CARGO_PKG_NAME"),
            "/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get("https://api.github.com/repos/gpkvt/cosmic-ext-smart-monitor-applet/releases/latest")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    let release: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
    release
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .filter(|tag| !tag.trim().is_empty())
        .map(str::to_string)
        .ok_or_else(|| "GitHub release response did not contain a tag name".to_string())
}

fn version_components(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| {
            part.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

fn is_newer_version(candidate: &str, current: &str) -> bool {
    let candidate = version_components(candidate);
    let current = version_components(current);
    let length = candidate.len().max(current.len());
    (0..length)
        .map(|index| {
            (
                candidate.get(index).copied().unwrap_or(0),
                current.get(index).copied().unwrap_or(0),
            )
        })
        .find(|(candidate, current)| candidate != current)
        .is_some_and(|(candidate, current)| candidate > current)
}

fn is_current_or_newer_version(current: &str, latest: &str) -> bool {
    !is_newer_version(latest, current)
}

fn idle_clock_ticks() -> impl futures::Stream<Item = Message> {
    // Diagnostic: repaint the panel once per second again. If stray glyphs
    // disappear, reduced repaint frequency exposed a surface invalidation bug.
    // Keep the other lower-frequency popup animations unchanged.
    clock_ticks(Duration::from_secs(1))
}

fn countdown_clock_ticks() -> impl futures::Stream<Item = Message> {
    clock_ticks(Duration::from_secs(1))
}

fn animation_ticks() -> impl futures::Stream<Item = Message> {
    // One update per second keeps the refresh indicator visibly animated
    // without forcing four complete applet redraws per second.
    clock_ticks(Duration::from_secs(1))
}

impl cosmic::Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.gpkvt.CosmicSmartEnergyMonitor";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(
        mut core: cosmic::Core,
        _flags: Self::Flags,
    ) -> (Self, Task<cosmic::Action<Self::Message>>) {
        let mut settings = FritzSettings::load().unwrap_or_default();
        let remote_url = crate::remote::client_url().map(str::to_owned).or_else(|| {
            settings.client_mode_enabled.then(|| crate::remote::normalize_client_url(&settings.client_mode_url)).flatten()
        }).or_else(|| (!crate::master::is_master()).then(|| crate::remote::LOCAL_CLIENT_URL.to_owned()));
        let settings_baseline = settings.entries().ok();
        set_popup_auto_blur(&mut core, settings.popup_blur);
        let setup_assistant = !settings.setup_completed && remote_url.is_none();
        if setup_assistant && settings.url.trim().is_empty() {
            settings.url = "http://fritz.box".into();
        }
        let mut energy_ledger = crate::energy_ledger::EnergyLedger::load();
        energy_ledger.prune_to_retention(chrono::Local::now().date_naive(), settings.daily_energy_retention_minutes, &settings.input_ains);

        if setup_assistant {
            settings.settings_section.clear();
        }

        // The persisted inventory is already a complete, usable device list.
        // Mark it loaded immediately so the UI never waits for network discovery
        // before showing devices restored from the user's settings.
        let saved_devices_loaded = !settings.known_devices.is_empty();
        let daily_energy_retention_preview = settings.daily_energy_retention_minutes;
        let restore_forecast = remote_url.is_none() && settings.weather_forecast_expanded
            && settings.weather_enabled
            && !settings.weather_location.trim().is_empty();
        let forecast_location = settings.weather_location.clone();
        // Device discovery is intentionally user-initiated from Settings → Devices.
        // The saved inventory is restored synchronously above; startup only fetches
        // readings for the already configured selection.
        let mut tasks = if let Some(url) = remote_url.clone() {
            vec![Task::perform(crate::remote::fetch_snapshot(url), |result| {
                cosmic::Action::App(Message::RemoteSnapshotLoaded(result))
            })]
        } else {
            vec![Task::run(cosmic::iced::stream::channel(8, |mut output: futures::channel::mpsc::Sender<Message>| async move {
                let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
                let fetch = crate::fritz::fetch_fritz_progressive(move |readings| {
                    if !readings.is_empty() { let _ = sender.send(readings.to_vec()); }
                });
                tokio::pin!(fetch);
                loop {
                    tokio::select! {
                        biased;
                        Some(readings) = receiver.recv() => {
                            if output.send(Message::StartupReadings(readings)).await.is_err() { return; }
                        }
                        result = &mut fetch => {
                            let _ = output.send(Message::Updated(Box::new(result))).await;
                            break;
                        }
                    }
                }
            }), cosmic::Action::App)]
        };
        if !setup_assistant && remote_url.is_none() {
            tasks.push(Task::perform(async {
                tokio::task::spawn_blocking(panel_cache::Snapshot::load).await.ok().flatten().map(Box::new)
            }, |snapshot| cosmic::Action::App(Message::StartupPanelCacheLoaded(snapshot))));
        }
        if crate::master::is_master() {
            tasks.push(Task::run(
                cosmic::iced::stream::channel(8, |mut output: futures::channel::mpsc::Sender<Message>| async move {
                    crate::remote::serve_local_commands(&mut output).await;
                }),
                cosmic::Action::App,
            ));
        }
        let hue_configured = crate::monitoring::hue_configured(&settings);
        crate::diagnostics::info(format!(
            "startup device loading scheduled (saved devices: {}, Hue paired: {})",
            settings.known_devices.len(),
            hue_configured
        ));
        let hue_auto_discover = settings.hue_bridge_ip.trim().is_empty();
        if remote_url.is_none() && hue_auto_discover {
            tasks.push(Task::perform(crate::hue::discover_bridges(), |result| {
                cosmic::Action::App(Message::HueBridgesDiscovered(result))
            }));
        }
        let blink_needed = settings.blink_enabled && (settings.prometheus_enabled
            || panel_layout::panel_item_is_enabled(&settings, "temperature")
                && (settings.panel_average_temperature || settings.panel_temperature_device.is_empty() || settings.panel_temperature_device.starts_with("BLINK"))
            || !settings.notifications_muted && settings.temperature_alerts.keys().any(|id| id.provider == crate::device::Provider::Blink));
        if remote_url.is_none() && blink_needed {
            tasks.push(Task::perform(crate::blink::fetch_cameras(settings.blink_refresh_interval_minutes, false),
                |result| cosmic::Action::App(Message::BlinkLoaded(0, result))));
        }
        let netatmo_configured = crate::monitoring::netatmo_configured(&settings);
        if remote_url.is_none() && netatmo_configured {
            tasks.push(Task::perform(
                crate::netatmo::fetch_stations(
                    settings.netatmo_client_id.clone(),
                    settings.netatmo_client_secret.clone(),
                    settings.netatmo_refresh_token.clone(),
                    false,
                ),
                |result| cosmic::Action::App(Message::NetatmoLoaded(0, result)),
            ));
        }
        if remote_url.is_none() && hue_configured {
            tasks.push(Task::perform(
                crate::hue::fetch_snapshot(
                    settings.hue_bridge_ip.clone(),
                    settings.hue_application_key.clone(),
                    false,
                ),
                |result| cosmic::Action::App(Message::HueSnapshotLoaded(result)),
            ));
        }
        if remote_url.is_none() && restore_forecast {
            tasks.push(Task::perform(
                fetch_weather_forecast(forecast_location, 7),
                |result| cosmic::Action::App(Message::WeatherForecastUpdated(7, result)),
            ));
        }
        (
            Self {
                core,
                startup_pending: !setup_assistant && remote_url.is_none(),
                startup_started_at: (!setup_assistant && remote_url.is_none()).then(Instant::now),
                startup_power_pending: !setup_assistant && remote_url.is_none(),
                hue_loading: remote_url.is_none() && hue_configured,
                blink_loading: remote_url.is_none() && blink_needed,
                blink_next_refresh_at: (remote_url.is_none() && settings.blink_enabled && !blink_needed).then(Instant::now),
                netatmo_loading: remote_url.is_none() && netatmo_configured,
                hue_discovering: remote_url.is_none() && hue_auto_discover,
                devices_loaded: saved_devices_loaded,
                devices_loading: false,
                energy_cache_context: Some(EnergyCacheContext::from(&settings)),
                table_sorts: HashMap::new(),
                settings,
                settings_open: setup_assistant,
                setup_step: 0,
                energy_ledger: Arc::new(RwLock::new(energy_ledger)),


                daily_energy_retention_preview,
                weather_forecast_days: restore_forecast.then_some(7),
                weather_forecast_loading: restore_forecast,
                refresh_started_at: remote_url.is_none().then(Instant::now),
                remote_client_url: remote_url.clone(),
                settings_baseline,
                remote_loading: remote_url.is_some(),
                remote_next_refresh_at: remote_url.as_ref().map(|_| Instant::now() + Duration::from_secs(10)),
                ..Default::default()
            },
            Task::batch(tasks),
        )
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        // Use non-capturing function pointers: this libcosmic iced version's
        // Subscription::run accepts a fn pointer rather than a closure.
        // Keep fast ticks only for visible animation and imminent deadlines.
        let now = Instant::now();
        let needs_second_precision = self.settings_save_at.is_some()
            || self.next_refresh_at.is_some_and(|deadline| {
                deadline.saturating_duration_since(now) <= Duration::from_secs(15)
            })
            || self.next_weather_refresh_at.is_some_and(|deadline| {
                deadline.saturating_duration_since(now) <= Duration::from_secs(15)
            })
            || self.devices_loading
            || self.hue_loading
            || self.netatmo_loading
            || self.netatmo_next_refresh_at.is_some_and(|deadline| {
                deadline.saturating_duration_since(now) <= Duration::from_secs(15)
            })
            || self.hue_pairing
            || self.hue_discovering
            || self.hue_next_refresh_at.is_some_and(|deadline| {
                deadline.saturating_duration_since(now) <= Duration::from_secs(15)
            });
        let clock = if self.startup_pending || self.refresh_started_at.is_some() {
            Subscription::run(animation_ticks)
        } else if needs_second_precision {
            // Preserve the final-second refresh countdown and short save status.
            Subscription::run(countdown_clock_ticks)
        } else {
            Subscription::run(idle_clock_ticks)
        };

        // Animate only while the live summary is actually visible and power
        // is flowing. Closed popups and settings never receive animation ticks.
        let battery_flow_active = self.settings.battery_capacity_kwh.trim()
            .parse::<f64>()
            .is_ok_and(|capacity| capacity.is_finite() && capacity > 0.0)
            && self.energy_ledger.read().unwrap_or_else(|error| error.into_inner())
                .battery_step().is_some_and(|step| step.power_w.is_finite() && step.power_w.abs() > 1.0);
        let animate_flow = self.popup.is_some()
            && !self.settings_open
            && self.daily_graph.is_none()
            && self.error.is_none()
            && !self.settings.collapsed_menu_sections.contains("summary")
            && self.settings.dashboard_rows.iter().flatten().any(|item| item == "summary")
            && (battery_flow_active || self.live.flow.is_some_and(|flow| {
                flow.solar_to_home_w > 0 || flow.grid_import_w > 0 || flow.grid_export_w > 0
            }));
        let mut subscriptions = vec![clock];
        if animate_flow {
            subscriptions.push(Subscription::run(flow_animation_ticks));
        }
        if self.popup.is_some() && self.settings_open
            && (self.hovered_slider.is_some() || self.retention_keyboard_pending)
        {
            subscriptions.push(cosmic::iced::event::listen_with(|event, status, id| {
                use cosmic::iced::keyboard::{Event as KeyEvent, Key, key::Named};
                match event {
                    cosmic::iced::Event::Keyboard(KeyEvent::KeyPressed { key: Key::Named(key), modifiers, .. })
                        if status == cosmic::iced::event::Status::Ignored && modifiers.is_empty() =>
                    {
                        match key {
                            Named::ArrowLeft | Named::ArrowDown => Some(Message::SliderArrow(id, false)),
                            Named::ArrowRight | Named::ArrowUp => Some(Message::SliderArrow(id, true)),
                            _ => None,
                        }
                    }
                    cosmic::iced::Event::Keyboard(KeyEvent::KeyReleased { key: Key::Named(Named::ArrowLeft | Named::ArrowRight | Named::ArrowUp | Named::ArrowDown), .. }) => {
                        Some(Message::SliderArrowReleased(id))
                    }
                    _ => None,
                }
            }));
        }
        Subscription::batch(subscriptions)
    }

    fn view(&self) -> Element<'_, Self::Message> {
        self.panel_view()
    }

    fn view_window(&self, id: Id) -> Element<'_, Self::Message> {
        self.popup_view(id)
    }

    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        let _timing = crate::diagnostics::Timing::new("applet update");
        let refresh_live = matches!(&message,
            Message::StartupReadings(_) | Message::RemoteSnapshotLoaded(_) | Message::Updated(_) | Message::PowerCommandFinished(..) | Message::WeatherUpdated(_)
            | Message::HueSnapshotLoaded(_) | Message::HueGroupSwitchFinished(..) | Message::HueSceneCycleFinished(..) | Message::NetatmoLoaded(..)
            | Message::BlinkLoaded(..) | Message::BlinkEnabledChanged(_) | Message::ToggleBlinkVisible(..)
            | Message::WeatherEnabledChanged(_) | Message::OpenWeatherMapApiKeyChanged(_)
            | Message::WeatherLocationChanged(_) | Message::NetatmoClientIdChanged(_)
            | Message::NetatmoClientSecretChanged(_) | Message::NetatmoRefreshTokenChanged(_)
            | Message::HueBridgeIpChanged(_) | Message::HueApplicationKeyChanged(_) | Message::UseHueBridge(_)
            | Message::PanelAverageSensorReadingsChanged(..) | Message::PanelExcludeOutdoorSensorsChanged(..)
            | Message::PanelSensorDeviceChanged(..)
            | Message::ToggleDevice(..) | Message::ToggleDeviceInput(..)
            | Message::ToggleHueDeviceVisible(..) | Message::ToggleNetatmoVisible(..)
            | Message::ToggleExternalTemperature(..) | Message::ToggleNetatmoOutdoorTemperature(..)
            | Message::SetTemperatureDeviceOutdoor(..)
            | Message::MoveGroup(..) | Message::MoveTemperatureDevice(..) | Message::DevicesLoaded(_)
            | Message::AddGroup | Message::RenameGroup(..) | Message::DeleteGroup(..) | Message::AssignGroup(..)
            | Message::AssignDeviceParent(..) | Message::RemoveDevice(_) | Message::RemoveInactiveDevices
            | Message::UpdateSettingsFromPanel(..));
        let publish_metrics = refresh_live || matches!(&message,
            Message::PrometheusEnabledChanged(_) | Message::PrometheusBindChanged(_));
        let weather_only = matches!(&message, Message::WeatherUpdated(_) | Message::WeatherEnabledChanged(_) | Message::OpenWeatherMapApiKeyChanged(_) | Message::WeatherLocationChanged(_));
        let mut retention_task = None;
        // Do not retain a hovered control after its settings page is replaced.
        if matches!(&message, Message::OpenPopup | Message::PopupClosed(_) | Message::ToggleSettings
            | Message::ToggleSettingsSection(_) | Message::BackToSettingsCategories
            | Message::DeviceSearchChanged(_) | Message::ToggleDeviceSettings(_) | Message::ToggleTemperatureAlert(..) | Message::ToggleNetatmoCo2Alert(..))
        {
            self.hovered_slider = None;
            if self.retention_keyboard_pending {
                self.retention_keyboard_pending = false;
                retention_task = Some(self.handle_message(Message::CommitDailyEnergyRetention));
            }
        }
        let fresh_power = matches!(&message, Message::Updated(result) if result.is_ok())
            || matches!(&message, Message::RemoteSnapshotLoaded(Ok(_)));
        let source_update = matches!(&message, Message::StartupReadings(_) | Message::RemoteSnapshotLoaded(_) | Message::Updated(_) | Message::HueSnapshotLoaded(_)
            | Message::HueGroupSwitchFinished(..) | Message::HueSceneCycleFinished(..)
            | Message::NetatmoLoaded(..) | Message::BlinkLoaded(..));
        let fresh_source = fresh_power
            || matches!(&message, Message::HueSnapshotLoaded(Ok(_)))
            || matches!(&message, Message::NetatmoLoaded(generation, Ok(snapshot))
                if *generation == self.netatmo_generation && snapshot.stations.is_ok())
            || matches!(&message, Message::BlinkLoaded(generation, Ok(_)) if *generation == self.blink_generation);
        if matches!(&message, Message::Updated(_)) {
            self.startup_power_pending = false;
        }
        // Never restore a panel snapshot after changing its data sources.
        if self.startup_pending && ((refresh_live && !source_update && !weather_only)
            || matches!(&message, Message::UrlChanged(_) | Message::UsernameChanged(_) | Message::PasswordChanged(_)
                | Message::TasmotaUsernameChanged(_) | Message::TasmotaPasswordChanged(_)
                | Message::KasaEnabledChanged(_))) {
            self.startup_pending = false;
            self.startup_power_pending = false;
            self.startup_panel_cache = None;
        }
        let battery_level_set = matches!(&message, Message::SetBatteryLevel | Message::SetBatteryLevelFromPanel(..));
        let fresh_weather = matches!(&message, Message::WeatherUpdated(result) if result.is_ok());
        let task = self.handle_message(message);
        if weather_only { self.refresh_weather_live_value(); } else if refresh_live { self.refresh_live_values(); }
        if source_update { self.measured_at = chrono::Utc::now().timestamp(); }
        // Publishing a corrected battery level must not make older readings look new.
        let snapshot_task = if crate::master::is_master() && (source_update || battery_level_set && self.measured_at > 0) {
            let snapshot = self.remote_snapshot();
            Some(Task::perform(async move {
                tokio::task::spawn_blocking(move || crate::remote::publish_local_snapshot(&snapshot))
                    .await.unwrap_or_else(|error| Err(error.to_string()))
            }, |result| cosmic::Action::App(Message::LocalSnapshotPublished(result))))
        } else {
            None
        };
        if fresh_power && !self.readings.is_empty() && self.error.is_none() {
            self.observe_device_graph_values(crate::device_graph::CURRENT_POWER_KEY,
                crate::device_graph::power_values(self.live.power));
        }
        for (fresh, key) in [
            (fresh_weather, crate::device_graph::WEATHER_KEY),
            (fresh_power, crate::device_graph::BANDWIDTH_KEY),
            (fresh_source, crate::device_graph::ROOMS_KEY),
            (fresh_source, crate::device_graph::DEVICES_KEY),
        ] {
            if fresh {
                let (_, values) = self.graph_device(key);
                self.observe_device_graph_values(key, values);
            }
        }
        let local_client = self.uses_local_master();
        if std::mem::take(&mut self.temperature_history_dirty) {
            let mut ledger = self.energy_ledger.write().unwrap_or_else(|error| error.into_inner());
            ledger.prune_device_samples(chrono::Utc::now().timestamp());
            if !local_client { ledger.queue_save(); }
        }
        if publish_metrics && !self.startup_power_pending { self.publish_metrics(); }
        let sources_pending = self.refresh_started_at.is_some() || self.hue_loading
            || self.netatmo_loading || self.blink_loading;
        if self.startup_pending && !sources_pending {
            self.startup_pending = false;
            self.startup_panel_cache = None;
        }
        let cache_task = if fresh_source && !local_client && !self.startup_pending && !sources_pending && self.settings.setup_completed
            && !self.panel_cache_saving
            && self.panel_cache_last_saved.is_none_or(|at| at.elapsed() >= Duration::from_secs(120))
            && let Some(snapshot) = panel_cache::Snapshot::capture(self)
        {
            self.panel_cache_saving = true;
            self.panel_cache_last_saved = Some(Instant::now());
            Some(Task::perform(async move {
                let _ = tokio::task::spawn_blocking(move || snapshot.save()).await;
            }, |_| cosmic::Action::App(Message::PanelCacheSaved)))
        } else { None };
        let mut tasks = vec![task];
        if let Some(retention) = retention_task { tasks.push(retention); }
        if let Some(cache) = cache_task { tasks.push(cache); }
        if let Some(snapshot) = snapshot_task { tasks.push(snapshot); }
        Task::batch(tasks)
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

impl AppModel {
    fn target_lights(&self, target: &LightTarget) -> Vec<&HueLight> {
        match target {
            LightTarget::Light(id) => self.hue_lights.iter().filter(|light| &light.id == id && light.reachable).collect(),
            LightTarget::Room(name) => self.live.groups.iter().find(|group| &group.name == name)
                .into_iter().flat_map(|group| group.hue_lights.iter())
                .filter_map(|&index| self.hue_lights.get(index)).filter(|light| light.reachable).collect(),
        }
    }
}
