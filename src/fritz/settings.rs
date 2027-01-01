//! Persisted monitor settings and configuration parsing.
use super::{FritzDevice, canonical_device_key, normalize_ain_for_selection};
use crate::device::DeviceId;
use std::{collections::{HashMap, HashSet}, env, fs, io::Write};

/// One independently configured read-only HTTP(S) JSON sensor.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GenericHttpDevice {
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub power_path: String,
    #[serde(default)]
    pub temperature_path: String,
    #[serde(default)]
    pub humidity_path: String,
    #[serde(default)]
    pub co2_path: String,
    #[serde(default)]
    pub pressure_path: String,
    #[serde(default)]
    pub noise_path: String,
    #[serde(default)]
    pub illuminance_path: String,
}

fn default_true() -> bool { true }

impl GenericHttpDevice {
    pub(crate) fn device_id(&self) -> String {
        format!("GENERIC:HTTP:{}", self.id.chars().filter(char::is_ascii_alphanumeric).collect::<String>())
    }

}

/// Stable persisted identifiers for the energy displays within a popup section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GraphItem {
    Table,
    Solar,
    Home,
    Grid,
    Ratio,
    SelfConsumption,
    Independence,
    Flow,
    Heatmap,
    GroupUse,
    GroupSolar,
    GroupTemperature,
}

impl GraphItem {
    const DAILY: [Self; 9] = [Self::Table, Self::Solar, Self::Home, Self::Grid, Self::Ratio, Self::Flow, Self::SelfConsumption, Self::Independence, Self::Heatmap];
    const GROUP: [Self; 3] = [Self::GroupUse, Self::GroupSolar, Self::GroupTemperature];

    pub(crate) fn visible_in_daily(self, has_solar: bool) -> bool {
        has_solar || matches!(self, Self::Table | Self::Home)
    }

    fn normalize_order(mut saved: Vec<Self>, defaults: &[Self]) -> Vec<Self> {
        let mut order = Vec::with_capacity(defaults.len());
        saved.retain(|item| defaults.contains(item));
        // A newly orderable table starts in its original position, without
        // disturbing any previously saved chart order.
        if defaults.contains(&Self::Table) && !saved.contains(&Self::Table) {
            saved.insert(0, Self::Table);
        }
        for item in saved.into_iter().chain(defaults.iter().copied()) {
            if !order.contains(&item) { order.push(item); }
        }
        order
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemperatureAlertThresholds {
    pub high_c: i16,
    pub low_c: i16,
}

impl Default for TemperatureAlertThresholds {
    fn default() -> Self {
        Self {
            high_c: 40,
            low_c: -10,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FritzSettings {
    pub language: String,
    pub url: String,
    pub username: String,
    pub password: String,
    pub fritz_enabled: bool,
    pub tasmota_enabled: bool,
    pub hue_enabled: bool,
    pub netatmo_enabled: bool,
    pub generic_http_enabled: bool,
    pub tasmota_username: String,
    pub tasmota_password: String,
    pub kasa_enabled: bool,
    pub generic_http_devices: Vec<GenericHttpDevice>,
    pub home_assistant_enabled: bool,
    pub home_assistant_url: String,
    pub home_assistant_token: String,
    pub home_assistant_power_entity: String,
    pub home_assistant_temperature_entity: String,
    pub home_assistant_humidity_entity: String,
    pub home_assistant_co2_entity: String,
    pub home_assistant_pressure_entity: String,
    pub home_assistant_noise_entity: String,
    pub home_assistant_illuminance_entity: String,
    pub mqtt_enabled: bool,
    pub mqtt_name: String,
    pub mqtt_broker_url: String,
    pub mqtt_username: String,
    pub mqtt_password: String,
    pub mqtt_client_id: String,
    pub mqtt_power_topic: String,
    pub mqtt_temperature_topic: String,
    pub mqtt_humidity_topic: String,
    pub mqtt_co2_topic: String,
    pub mqtt_pressure_topic: String,
    pub mqtt_noise_topic: String,
    pub mqtt_illuminance_topic: String,
    pub hue_bridge_ip: String,
    pub hue_application_key: String,
    pub blink_enabled: bool,
    pub blink_refresh_interval_minutes: u16,
    pub hidden_blink_devices: Vec<String>,
    pub netatmo_client_id: String,
    pub netatmo_client_secret: String,
    pub netatmo_refresh_token: String,
    pub netatmo_refresh_interval_minutes: u16,
    pub hidden_netatmo_devices: Vec<String>,
    /// Enabled CO₂ thresholds (ppm), keyed by Netatmo station/module ID.
    pub netatmo_co2_alerts: HashMap<String, u16>,
    /// Hue devices hidden from the unified Devices list; other services are unaffected.
    pub hidden_hue_devices: Vec<String>,
    pub tasmota_subnet_scan: bool,
    pub ains: Vec<String>,
    /// Persisted inventory; discovery only adds/updates entries and never prunes them.
    pub known_devices: Vec<FritzDevice>,
    pub allow_invalid_certs: bool,
    pub ca_cert_path: String,
    pub panel_text_size: u8,
    pub panel_item_spacing: u8,
    pub popup_transparency: u8,
    pub popup_blur: u8,
    pub panel_multiline: bool,
    pub panel_refresh_button: bool,
    pub panel_average_temperature: bool,
    pub panel_exclude_outdoor_temperature: bool,
    pub panel_average_humidity: bool,
    pub panel_exclude_outdoor_humidity: bool,
    pub panel_temperature_device: String,
    pub panel_humidity_device: String,
    pub panel_internet_bandwidth: bool,
    pub panel_net_power: bool,
    pub solar_uncompensated_export: bool,
    /// User-entered flat electricity price; empty disables cost calculations.
    pub energy_price_per_kwh: String,
    /// Currency symbol used for estimated energy costs.
    pub energy_currency: String,
    /// Empty capacity disables the simulated battery.
    pub battery_capacity_kwh: String,
    pub battery_max_charge_percent: u8,
    pub battery_max_discharge_percent: u8,
    pub battery_cycle_life: u32,
    /// Retention period for locally stored daily energy totals.
    pub daily_energy_retention_minutes: u32,
    pub temperature_unit: String,
    pub refresh_interval_seconds: u32,
    pub hue_refresh_interval_seconds: u32,
    pub forecast_refresh_interval_minutes: u16,
    pub router_info_refresh_interval_minutes: u16,
    pub temperature_alerts: HashMap<DeviceId, TemperatureAlertThresholds>,
    pub notifications_muted: bool,
    pub input_ains: HashSet<DeviceId>,
    pub input_defaults_initialized: bool,
    pub prometheus_enabled: bool,
    pub prometheus_bind_address: String,
    pub client_mode_enabled: bool,
    pub client_mode_url: String,
    pub weather_enabled: bool,
    /// Show unique Netatmo measurements below the OpenWeatherMap weather card.
    pub weather_netatmo_extra_metrics: bool,
    pub openweathermap_api_key: String,
    pub weather_location: String,
    pub weather_temperature_ain: String,
    pub weather_temperature_source_initialized: bool,
    pub weather_refresh_interval_minutes: u16,
    pub dashboard_rows: Vec<Vec<String>>,
    pub hidden_panel_items: Vec<String>,
    pub panel_order: Vec<String>,
    pub device_order: Vec<String>,
    pub device_groups: Vec<String>,
    pub daily_graph_order: Vec<GraphItem>,
    pub group_graph_orders: std::collections::BTreeMap<String, Vec<GraphItem>>,
    pub daily_graph_widths: HashMap<GraphItem, bool>,
    pub group_graph_widths: std::collections::BTreeMap<String, HashMap<GraphItem, bool>>,
    pub device_graphs: HashMap<String, Vec<crate::device_graph::DeviceGraph>>,
    pub expanded_groups: std::collections::BTreeSet<String>,
    pub device_group_assignments: std::collections::BTreeMap<String, String>,
    /// Child meter identity → parent meter identity.
    pub device_parents: std::collections::BTreeMap<String, String>,
    pub temperature_order: Vec<String>,
    pub outdoor_temperature_devices: Vec<String>,
    /// Popup device list sorting (saved, name, power, temperature).
    pub device_sort: String,
    pub device_sort_descending: bool,
    pub collapsed_menu_sections: HashSet<String>,
    pub expanded_devices: HashSet<String>,

    pub weather_forecast_expanded: bool,
    pub settings_section: String,
    pub setup_completed: bool,
    pub device_selection_initialized: bool,
}

impl Default for FritzSettings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            url: String::new(),
            username: String::new(),
            password: String::new(),
            fritz_enabled: true,
            tasmota_enabled: true,
            hue_enabled: true,
            netatmo_enabled: true,
            generic_http_enabled: true,
            tasmota_username: String::new(),
            tasmota_password: String::new(),
            kasa_enabled: false,
            generic_http_devices: Vec::new(),
            home_assistant_enabled: false,
            home_assistant_url: String::new(),
            home_assistant_token: String::new(),
            home_assistant_power_entity: String::new(),
            home_assistant_temperature_entity: String::new(),
            home_assistant_humidity_entity: String::new(),
            home_assistant_co2_entity: String::new(),
            home_assistant_pressure_entity: String::new(),
            home_assistant_noise_entity: String::new(),
            home_assistant_illuminance_entity: String::new(),
            mqtt_enabled: false,
            mqtt_name: "MQTT sensors".into(),
            mqtt_broker_url: "mqtt://localhost:1883".into(),
            mqtt_username: String::new(),
            mqtt_password: String::new(),
            mqtt_client_id: String::new(),
            mqtt_power_topic: String::new(),
            mqtt_temperature_topic: String::new(),
            mqtt_humidity_topic: String::new(),
            mqtt_co2_topic: String::new(),
            mqtt_pressure_topic: String::new(),
            mqtt_noise_topic: String::new(),
            mqtt_illuminance_topic: String::new(),
            hue_bridge_ip: String::new(),
            hue_application_key: String::new(),
            blink_enabled: false,
            blink_refresh_interval_minutes: 15,
            hidden_blink_devices: Vec::new(),
            netatmo_client_id: String::new(),
            netatmo_client_secret: String::new(),
            netatmo_refresh_token: String::new(),
            netatmo_refresh_interval_minutes: 5,
            hidden_netatmo_devices: Vec::new(),
            netatmo_co2_alerts: HashMap::new(),
            hidden_hue_devices: Vec::new(),
            tasmota_subnet_scan: true,
            ains: Vec::new(),
            known_devices: Vec::new(),
            allow_invalid_certs: false,
            ca_cert_path: String::new(),
            panel_text_size: 14,
            panel_item_spacing: 3,
            popup_transparency: 78,
            popup_blur: 5,
            panel_multiline: true,
            panel_refresh_button: true,
            panel_average_temperature: false,
            panel_exclude_outdoor_temperature: false,
            panel_average_humidity: false,
            panel_exclude_outdoor_humidity: false,
            panel_temperature_device: String::new(),
            panel_humidity_device: String::new(),
            panel_internet_bandwidth: false,
            panel_net_power: false,
            solar_uncompensated_export: false,
            energy_price_per_kwh: String::new(),
            energy_currency: "€".into(),
            battery_capacity_kwh: String::new(),
            battery_max_charge_percent: 100,
            battery_max_discharge_percent: 70,
            battery_cycle_life: 6000,
            daily_energy_retention_minutes: crate::energy_ledger::MAX_RETENTION_MINUTES,
            temperature_unit: "C".into(),
            refresh_interval_seconds: 60,
            hue_refresh_interval_seconds: 60,
            forecast_refresh_interval_minutes: 60,
            router_info_refresh_interval_minutes: 60,
            temperature_alerts: HashMap::new(),
            notifications_muted: false,
            input_ains: HashSet::new(),
            input_defaults_initialized: false,
            prometheus_enabled: false,
            prometheus_bind_address: crate::prometheus::DEFAULT_BIND_ADDRESS.into(),
            client_mode_enabled: false,
            client_mode_url: String::new(),
            weather_enabled: false,
            weather_netatmo_extra_metrics: false,
            openweathermap_api_key: String::new(),
            weather_location: String::new(),
            weather_temperature_ain: String::new(),
            weather_temperature_source_initialized: false,
            weather_refresh_interval_minutes: 10,
            dashboard_rows: default_dashboard_rows(),
            hidden_panel_items: vec!["humidity".into()],
            panel_order: default_panel_order(),
            device_order: Vec::new(),
            device_groups: Vec::new(),
            daily_graph_order: GraphItem::DAILY.to_vec(),
            group_graph_orders: Default::default(),
            daily_graph_widths: Default::default(),
            group_graph_widths: Default::default(),
            device_graphs: Default::default(),
            expanded_groups: Default::default(),
            device_group_assignments: Default::default(),
            device_parents: Default::default(),
            temperature_order: Vec::new(),
            outdoor_temperature_devices: Vec::new(),
            device_sort: "saved".into(),
            device_sort_descending: false,
            collapsed_menu_sections: HashSet::from([
                "internet-bandwidth".into(),
                "daily-energy-history".into(),
                "connection-fritz".into(),
                "connection-tasmota".into(),
                "connection-kasa".into(),
                "connection-hue".into(),
                "connection-netatmo".into(),
                "connection-blink".into(),
                "connection-generic-http".into(),
                "connection-home-assistant".into(),
                "connection-mqtt".into(),
                "connection-prometheus".into(),
                "connection-client".into(),
            ]),
            expanded_devices: HashSet::new(),

            weather_forecast_expanded: false,
            settings_section: String::new(),
            setup_completed: false,
            device_selection_initialized: false,
        }
    }
}

fn parse_clamped<T>(value: &str, default: T, min: T, max: T) -> T
where
    T: std::str::FromStr + Ord + Copy,
{
    value.parse::<T>().unwrap_or(default).clamp(min, max)
}

fn parse_panel_text_size(value: &str) -> u8 {
    parse_clamped(value, 14, 10, 24)
}

fn parse_panel_item_spacing(value: &str) -> u8 {
    parse_clamped(value, 3, 0, 16)
}

fn parse_daily_energy_retention_minutes(value: &str) -> u32 {
    parse_clamped(value, crate::energy_ledger::MAX_RETENTION_MINUTES, crate::energy_ledger::MIN_RETENTION_MINUTES, crate::energy_ledger::MAX_RETENTION_MINUTES)
}

fn parse_temperature_unit(value: &str) -> String {
    if value.eq_ignore_ascii_case("F") {
        "F".into()
    } else {
        "C".into()
    }
}

fn parse_refresh_interval_seconds(value: &str) -> u32 {
    parse_clamped(value, 60, 10, 1800)
}

fn parse_u16_setting(value: &str, default: u16, min: u16, max: u16) -> u16 {
    parse_clamped(value, default, min, max)
}

pub const DASHBOARD_ITEM_IDS: [&str; 7] = [
    "summary",
    "weather",
    "internet-bandwidth",
    "devices",
    "temperatures",
    "total-power-output",
    "history",
];

fn default_legacy_menu_order() -> Vec<String> {
    DASHBOARD_ITEM_IDS
        .iter()
        .map(|id| (*id).to_string())
        .collect()
}

fn default_dashboard_rows() -> Vec<Vec<String>> {
    DASHBOARD_ITEM_IDS.iter().map(|id| vec![(*id).to_string()]).collect()
}

fn parse_dashboard_rows(value: &str, legacy_order: &[String], hidden: &[String]) -> Vec<Vec<String>> {
    let rows = if value.trim().is_empty() {
        legacy_order.iter()
            .filter(|id| !hidden.contains(*id))
            .map(|id| vec![id.clone()])
            .collect()
    } else {
        serde_json::from_str::<Vec<Vec<String>>>(value).unwrap_or_else(|_| default_dashboard_rows())
    };
    let mut assigned = HashSet::new();
    rows.into_iter().map(|row| row.into_iter()
        .filter(|id| DASHBOARD_ITEM_IDS.contains(&id.as_str()) && assigned.insert(id.clone()))
        .collect::<Vec<_>>())
        .collect()
}

fn unique_strings(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut unique = Vec::new();
    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

fn parse_legacy_menu_order(value: &str) -> Vec<String> {
    if value.trim().is_empty() {
        return default_legacy_menu_order();
    }

    let order: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter(|id| DASHBOARD_ITEM_IDS.contains(id))
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut order = unique_strings(order);
    if !order.iter().any(|id| id == "internet-bandwidth") {
        let insert_at = order
            .iter()
            .position(|id| id == "devices")
            .unwrap_or(order.len());
        order.insert(insert_at, "internet-bandwidth".to_string());
    }
    for id in DASHBOARD_ITEM_IDS {
        if !order.iter().any(|existing| existing == id) {
            order.push(id.to_string());
        }
    }
    order
}

const PANEL_ITEM_IDS: [&str; 5] = [
    "power-consumption",
    "solar-power",
    "internet-bandwidth",
    "temperature",
    "humidity",
];

fn default_panel_order() -> Vec<String> {
    PANEL_ITEM_IDS.iter().map(|id| (*id).to_string()).collect()
}

fn parse_unique_known_ids(value: &str, allowed: &[&str]) -> Vec<String> {
    let ids = value
        .split(',')
        .map(str::trim)
        .filter(|id| allowed.contains(id))
        .map(str::to_string)
        .collect::<Vec<_>>();
    unique_strings(ids)
}

fn parse_legacy_hidden_menu_elements(value: &str) -> Vec<String> {
    parse_unique_known_ids(value, &DASHBOARD_ITEM_IDS)
}

fn parse_hidden_panel_items(value: &str) -> Vec<String> {
    parse_unique_known_ids(value, &PANEL_ITEM_IDS)
}

fn parse_panel_order(value: &str) -> Vec<String> {
    let order: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|id| PANEL_ITEM_IDS.contains(id) && !id.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut order = unique_strings(order);
    for id in PANEL_ITEM_IDS {
        if !order.iter().any(|existing| existing == id) {
            order.push(id.to_string());
        }
    }
    order
}

fn parse_hidden_hue_devices(value: &str) -> Vec<String> {
    unique_strings(
        value
            .split(',')
            .map(str::trim)
            .filter(|value| {
                // Only accept namespaced Hue resource identifiers, never
                // arbitrary power-meter AINs or configuration delimiters.
                let resource = value
                    .strip_prefix("hue-light-")
                    .or_else(|| value.strip_prefix("hue-sensor-"));
                resource.is_some_and(|id| {
                    id.len() == 36
                        && id.bytes().enumerate().all(|(index, byte)| {
                            if matches!(index, 8 | 13 | 18 | 23) {
                                byte == b'-'
                            } else {
                                byte.is_ascii_hexdigit()
                            }
                        })
                })
            })
            .map(str::to_string)
            .collect::<Vec<_>>(),
    )
}

fn parse_device_order(value: &str) -> Vec<String> {
    unique_strings(
        value
            .split(',')
            .map(normalize_ain_for_selection)
            .filter(|ain| !ain.is_empty())
            .collect::<Vec<_>>(),
    )
}
fn parse_settings_section(value: &str) -> String {
    match value.trim() {
        "language" | "panel" | "refresh" | "weather" | "connection" | "device"
        | "menu-order" | "temperatures" | "relationships" | "notifications" | "diagnostics" => value.trim().into(),
        _ => String::new(),
    }
}

fn parse_collapsed_menu_sections(value: &str) -> Vec<String> {
    const SECTION_IDS: &[&str] = &["summary", "weather", "weather-details", "devices", "temperatures", "internet-bandwidth", "total-power-overview", "daily-energy-history", "connection-fritz", "connection-tasmota", "connection-kasa", "connection-hue", "connection-netatmo", "connection-blink", "connection-generic-http", "connection-home-assistant", "connection-mqtt", "connection-prometheus", "connection-client"];
    unique_strings(value.split(',').map(str::trim).filter(|id| {
        SECTION_IDS.contains(id)
            || id.strip_prefix("graphs:").is_some_and(|key| {
                !key.is_empty()
                    && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '@' | '-' | '_' | '.'))
            })
    }).map(str::to_string))
}

fn parse_expanded_devices(value: &str) -> Vec<String> {
    unique_strings(
        value
            .split(',')
            .map(canonical_device_key)
            .filter(|ain| !ain.is_empty())
            .collect::<Vec<_>>(),
    )
}
fn parse_input_ains(value: &str) -> HashSet<DeviceId> {
    value
        .split(',')
        .map(DeviceId::parse)
        .filter(|ain| !ain.as_str().is_empty())
        .collect()
}

fn parse_temperature_alerts(value: &str) -> HashMap<DeviceId, TemperatureAlertThresholds> {
    value
        .split(';')
        .filter_map(|entry| {
            // Split from the right so AINs containing colons remain supported.
            let mut parts = entry.rsplitn(3, ':');
            let last = parts.next()?;
            let middle = parts.next()?;
            let (ain, high, low) = (parts.next()?, middle, last);
            let ain = DeviceId::parse(ain);
            let high_c = high.parse::<i16>().ok()?.clamp(0, 40);
            let low_c = low.parse::<i16>().ok()?.clamp(-10, 30).min(high_c - 1);
            (!ain.as_str().is_empty()).then_some((ain, TemperatureAlertThresholds { high_c, low_c }))
        })
        .collect()
}

/// Treat each Netatmo module as an opaque ID: colons are valid within IDs,
/// so split each entry at its final separator. Malformed values are ignored.
fn parse_netatmo_co2_alerts(value: &str) -> HashMap<String, u16> {
    value
        .split(';')
        .filter_map(|entry| {
            let (id, threshold) = entry.rsplit_once(':')?;
            let ppm = threshold.parse::<u16>().ok()?;
            (crate::netatmo::valid_id(id) && (600..=5000).contains(&ppm))
                .then_some((id.to_owned(), ppm))
        })
        .collect()
}

fn serialize_netatmo_co2_alerts(alerts: &HashMap<String, u16>) -> String {
    let mut entries: Vec<_> = alerts
        .iter()
        .filter(|(id, threshold)| crate::netatmo::valid_id(id) && (600..=5000).contains(*threshold))
        .map(|(id, threshold)| format!("{id}:{threshold}"))
        .collect();
    entries.sort_unstable();
    entries.join(";")
}

/// Reject self-links and cycles, including those in manually edited settings.
fn can_link(parents: &std::collections::BTreeMap<String, String>, child: &str, parent: &str) -> bool {
    if child.is_empty() || parent.is_empty() { return false; }
    let mut current = parent;
    for _ in 0..=parents.len() {
        if current == child { return false; }
        match parents.get(current) {
            Some(next) => current = next,
            None => return true,
        }
    }
    false
}

fn parse_device_parents(value: &str) -> std::collections::BTreeMap<String, String> {
    let saved: std::collections::BTreeMap<String, String> = serde_json::from_str(value).unwrap_or_default();
    let mut parents = std::collections::BTreeMap::new();
    for (child, parent) in saved {
        let child = canonical_device_key(&child);
        let parent = canonical_device_key(&parent);
        if can_link(&parents, &child, &parent) { parents.insert(child, parent); }
    }
    parents
}

/// Settings in their canonical textual form, keyed by configuration key.
pub(crate) type SettingsEntries = std::collections::BTreeMap<String, String>;

/// The settings page being viewed belongs to one panel, not to all of them.
pub(crate) const PANEL_LOCAL_KEY: &str = "SETTINGS_SECTION";

/// Shared settings in `current` that differ from `previous`.
pub(crate) fn changed_entries(previous: &SettingsEntries, current: &SettingsEntries) -> SettingsEntries {
    current.iter()
        .filter(|(key, value)| key.as_str() != PANEL_LOCAL_KEY && previous.get(*key) != Some(*value))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn parse_entries(contents: &str) -> SettingsEntries {
    contents.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (
            key.trim().to_owned(),
            value.trim().trim_matches('"').trim_matches('\'').to_owned(),
        ))
        .collect()
}

impl FritzSettings {
    pub(crate) fn graph_order(&self, group: Option<&str>) -> &[GraphItem] {
        match group {
            Some(name) => self.group_graph_orders.get(name).map(Vec::as_slice).unwrap_or(&GraphItem::GROUP),
            None => &self.daily_graph_order,
        }
    }

    /// An absent override retains the original automatic preview layout.
    pub(crate) fn graph_width(&self, group: Option<&str>, item: GraphItem) -> Option<bool> {
        match group {
            Some(name) => self.group_graph_widths.get(name).and_then(|widths| widths.get(&item)).copied(),
            None => self.daily_graph_widths.get(&item).copied(),
        }
    }

    pub(crate) fn set_graph_width(&mut self, group: Option<&str>, item: GraphItem, full: bool) {
        if matches!(item, GraphItem::Table | GraphItem::Heatmap) { return; }
        match group {
            Some(name) => { self.group_graph_widths.entry(name.to_owned()).or_default().insert(item, full); }
            None => { self.daily_graph_widths.insert(item, full); }
        }
    }

    pub(crate) fn move_graph_item(&mut self, group: Option<&str>, item: GraphItem, up: bool) -> bool {
        let has_solar = crate::energy::has_input_device(self);
        let visible = |item: GraphItem| group.is_some() || item.visible_in_daily(has_solar);
        let order = match group {
            Some(name) => self.group_graph_orders.entry(name.to_owned()).or_insert_with(|| GraphItem::GROUP.to_vec()),
            None => &mut self.daily_graph_order,
        };
        let Some(index) = order.iter().position(|saved| *saved == item && visible(*saved)) else { return false; };
        let target = if up {
            (0..index).rev().find(|&i| visible(order[i]))
        } else {
            (index + 1..order.len()).find(|&i| visible(order[i]))
        };
        let Some(target) = target else { return false; };
        order.swap(index, target);
        true
    }

    pub(crate) fn can_assign_parent(&self, child: &str, parent: &str) -> bool {
        can_link(&self.device_parents, child, parent)
            && self.input_ains.contains(&DeviceId::parse(child)) == self.input_ains.contains(&DeviceId::parse(parent))
    }

    /// A selected weather temperature source is necessarily outdoors.
    pub(crate) fn temperature_device_is_outdoor(&self, id: &str) -> bool {
        let key = canonical_device_key(id);
        self.outdoor_temperature_devices.contains(&key)
            || (!self.weather_temperature_ain.is_empty()
                && canonical_device_key(&self.weather_temperature_ain) == key)
    }

    pub(crate) fn set_temperature_device_outdoor(&mut self, id: &str, outdoor: bool) {
        let key = canonical_device_key(id);
        self.outdoor_temperature_devices.retain(|saved| saved != &key);
        if outdoor {
            self.outdoor_temperature_devices.push(key);
        } else if canonical_device_key(&self.weather_temperature_ain) == key {
            self.weather_temperature_ain.clear();
            self.weather_temperature_source_initialized = true;
        }
    }

    pub(crate) fn set_weather_temperature_source(&mut self, id: String) {
        // Changing the weather source does not change the physical location
        // of the previous device.
        if !self.weather_temperature_ain.is_empty() {
            let previous = self.weather_temperature_ain.clone();
            self.set_temperature_device_outdoor(&previous, true);
        }
        if !id.is_empty() {
            self.set_temperature_device_outdoor(&id, true);
        }
        self.weather_temperature_ain = id;
        self.weather_temperature_source_initialized = true;
    }

    pub fn load() -> Result<Self, String> {
        // Preferences and the device inventory are loaded independently. If the
        // preferences file is missing or damaged, saved devices must still load.
        let contents = fs::read_to_string(config_path()?).unwrap_or_default();
        Ok(Self::from_entries(&parse_entries(&contents)))
    }

    /// Settings as last saved by the monitoring master. Unlike `load`, an
    /// unreadable file is an error instead of silently becoming the defaults.
    pub(crate) fn load_saved() -> Result<Self, String> {
        let contents = fs::read_to_string(config_path()?).map_err(|error| error.to_string())?;
        Ok(Self::from_entries(&parse_entries(&contents)))
    }

    /// Canonical key/value form, identical to what a saved file reads back as.
    pub(crate) fn entries(&self) -> Result<SettingsEntries, String> {
        self.serialize().map(|contents| parse_entries(&contents))
    }

    /// Apply individual changed settings. Values pass through the same parser
    /// and limits as the settings file; unknown keys are rejected.
    pub(crate) fn with_changes(&self, changes: &SettingsEntries) -> Result<Self, String> {
        let mut entries = self.entries()?;
        for (key, value) in changes {
            if value.contains(['\n', '\r']) {
                return Err("Configuration values must not contain newlines".into());
            }
            *entries.get_mut(key).ok_or("Unknown setting")? = value.clone();
        }
        Ok(Self::from_entries(&entries))
    }

    fn from_entries(values: &SettingsEntries) -> Self {
        let get = |key: &str| values.get(key).cloned().unwrap_or_default();
        let mut settings = Self {
            language: crate::i18n::language_setting(&get("LANGUAGE")).to_owned(),
            url: get("FRITZ_URL"),
            username: get("USERNAME"),
            password: get("PASSWORD"),
            fritz_enabled: !values.contains_key("FRITZ_ENABLED") || get("FRITZ_ENABLED").eq_ignore_ascii_case("true"),
            tasmota_enabled: !values.contains_key("TASMOTA_ENABLED") || get("TASMOTA_ENABLED").eq_ignore_ascii_case("true"),
            hue_enabled: !values.contains_key("HUE_ENABLED") || get("HUE_ENABLED").eq_ignore_ascii_case("true"),
            netatmo_enabled: !values.contains_key("NETATMO_ENABLED") || get("NETATMO_ENABLED").eq_ignore_ascii_case("true"),
            generic_http_enabled: !values.contains_key("GENERIC_HTTP_SOURCE_ENABLED") || get("GENERIC_HTTP_SOURCE_ENABLED").eq_ignore_ascii_case("true"),
            tasmota_username: get("TASMOTA_USERNAME"),
            tasmota_password: get("TASMOTA_PASSWORD"),
            kasa_enabled: get("KASA_ENABLED").eq_ignore_ascii_case("true"),
            generic_http_devices: {
                let saved: Vec<GenericHttpDevice> = serde_json::from_str(&get("GENERIC_HTTP_DEVICES")).unwrap_or_default();
                if values.contains_key("GENERIC_HTTP_DEVICES") { saved } else if get("GENERIC_HTTP_ENABLED").eq_ignore_ascii_case("true") && !get("GENERIC_HTTP_URL").trim().is_empty() {
                    vec![GenericHttpDevice {
                        id: "1".into(), enabled: true,
                        name: { let value = get("GENERIC_HTTP_NAME"); if value.trim().is_empty() { "ESP32 sensor".into() } else { value } },
                        url: get("GENERIC_HTTP_URL"), power_path: get("GENERIC_HTTP_POWER_PATH"),
                        temperature_path: get("GENERIC_HTTP_TEMPERATURE_PATH"), humidity_path: get("GENERIC_HTTP_HUMIDITY_PATH"),
                        co2_path: get("GENERIC_HTTP_CO2_PATH"), pressure_path: get("GENERIC_HTTP_PRESSURE_PATH"),
                        noise_path: get("GENERIC_HTTP_NOISE_PATH"), illuminance_path: get("GENERIC_HTTP_ILLUMINANCE_PATH"),
                    }]
                } else { Vec::new() }
            },
            home_assistant_enabled: get("HOME_ASSISTANT_ENABLED").eq_ignore_ascii_case("true"),
            home_assistant_url: get("HOME_ASSISTANT_URL"),
            home_assistant_token: get("HOME_ASSISTANT_TOKEN"),
            home_assistant_power_entity: get("HOME_ASSISTANT_POWER_ENTITY"),
            home_assistant_temperature_entity: get("HOME_ASSISTANT_TEMPERATURE_ENTITY"),
            home_assistant_humidity_entity: get("HOME_ASSISTANT_HUMIDITY_ENTITY"),
            home_assistant_co2_entity: get("HOME_ASSISTANT_CO2_ENTITY"),
            home_assistant_pressure_entity: get("HOME_ASSISTANT_PRESSURE_ENTITY"),
            home_assistant_noise_entity: get("HOME_ASSISTANT_NOISE_ENTITY"),
            home_assistant_illuminance_entity: get("HOME_ASSISTANT_ILLUMINANCE_ENTITY"),
            mqtt_enabled: get("MQTT_ENABLED").eq_ignore_ascii_case("true"),
            mqtt_name: { let value = get("MQTT_NAME"); if value.trim().is_empty() { "MQTT sensors".into() } else { value } },
            mqtt_broker_url: { let value = get("MQTT_BROKER_URL"); if value.trim().is_empty() { "mqtt://localhost:1883".into() } else { value } },
            mqtt_username: get("MQTT_USERNAME"),
            mqtt_password: get("MQTT_PASSWORD"),
            mqtt_client_id: get("MQTT_CLIENT_ID"),
            mqtt_power_topic: get("MQTT_POWER_TOPIC"),
            mqtt_temperature_topic: get("MQTT_TEMPERATURE_TOPIC"),
            mqtt_humidity_topic: get("MQTT_HUMIDITY_TOPIC"),
            mqtt_co2_topic: get("MQTT_CO2_TOPIC"),
            mqtt_pressure_topic: get("MQTT_PRESSURE_TOPIC"),
            mqtt_noise_topic: get("MQTT_NOISE_TOPIC"),
            mqtt_illuminance_topic: get("MQTT_ILLUMINANCE_TOPIC"),
            hue_bridge_ip: get("HUE_BRIDGE_IP"),
            hue_application_key: get("HUE_APPLICATION_KEY"),
            blink_enabled: get("BLINK_ENABLED").eq_ignore_ascii_case("true"),
            blink_refresh_interval_minutes: parse_u16_setting(&get("BLINK_REFRESH_INTERVAL_MINUTES"), 15, 5, 1440),
            hidden_blink_devices: get("BLINK_HIDDEN_DEVICES").split(',').map(canonical_device_key).filter(|id| id.starts_with("BLINK")).collect(),
            netatmo_client_id: get("NETATMO_CLIENT_ID"),
            netatmo_client_secret: get("NETATMO_CLIENT_SECRET"),
            netatmo_refresh_token: get("NETATMO_REFRESH_TOKEN"),
            hue_refresh_interval_seconds: parse_clamped(&get("HUE_REFRESH_INTERVAL_SECONDS"), parse_refresh_interval_seconds(&get("REFRESH_INTERVAL_SECONDS")), 10, 1800),
            forecast_refresh_interval_minutes: parse_u16_setting(&get("FORECAST_REFRESH_INTERVAL_MINUTES"), 60, 5, 1440),
            router_info_refresh_interval_minutes: parse_u16_setting(&get("ROUTER_INFO_REFRESH_INTERVAL_MINUTES"), 60, 5, 1440),
            netatmo_refresh_interval_minutes: parse_u16_setting(&get("NETATMO_REFRESH_INTERVAL_MINUTES"), 5, 5, 1440),
            netatmo_co2_alerts: parse_netatmo_co2_alerts(&get("NETATMO_CO2_ALERTS")),
            hidden_netatmo_devices: get("NETATMO_HIDDEN_DEVICES")
                .split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect(),
            hidden_hue_devices: parse_hidden_hue_devices(&get("HUE_HIDDEN_DEVICES")),
            tasmota_subnet_scan: !values.contains_key("TASMOTA_SUBNET_SCAN")
                || get("TASMOTA_SUBNET_SCAN").eq_ignore_ascii_case("true"),
            ains: get("AINS")
                .split(',')
                .map(str::trim)
                .filter(|ain| !ain.is_empty())
                .map(str::to_string)
                .collect(),
            known_devices: serde_json::from_str(&get("KNOWN_DEVICES")).unwrap_or_default(),
            device_selection_initialized: get("DEVICE_SELECTION_INITIALIZED").eq_ignore_ascii_case("true"),
            allow_invalid_certs: get("ALLOW_INVALID_CERTS").eq_ignore_ascii_case("true"),
            ca_cert_path: get("CA_CERT_PATH"),
            panel_text_size: parse_panel_text_size(&get("PANEL_TEXT_SIZE")),
            panel_item_spacing: parse_panel_item_spacing(&get("PANEL_ITEM_SPACING")),
            popup_transparency: parse_clamped(&get("POPUP_TRANSPARENCY"), 78, 0, 100),
            popup_blur: parse_clamped(&get("POPUP_BLUR"), 5, 0, 10),
            panel_multiline: !values.contains_key("PANEL_MULTILINE")
                || get("PANEL_MULTILINE").eq_ignore_ascii_case("true"),
            panel_refresh_button: !values.contains_key("PANEL_REFRESH_BUTTON")
                || get("PANEL_REFRESH_BUTTON").eq_ignore_ascii_case("true"),
            panel_average_temperature: get("PANEL_AVERAGE_TEMPERATURE").eq_ignore_ascii_case("true"),
            panel_exclude_outdoor_temperature: get("PANEL_EXCLUDE_SOLAR_TEMPERATURE").eq_ignore_ascii_case("true"),
            panel_average_humidity: if values.contains_key("PANEL_AVERAGE_HUMIDITY") {
                get("PANEL_AVERAGE_HUMIDITY").eq_ignore_ascii_case("true")
            } else {
                get("PANEL_AVERAGE_TEMPERATURE").eq_ignore_ascii_case("true")
                    || get("PANEL_EXCLUDE_OUTDOOR_HUMIDITY").eq_ignore_ascii_case("true")
            },
            panel_exclude_outdoor_humidity: if values.contains_key("PANEL_EXCLUDE_OUTDOOR_HUMIDITY") {
                get("PANEL_EXCLUDE_OUTDOOR_HUMIDITY").eq_ignore_ascii_case("true")
            } else {
                get("PANEL_EXCLUDE_SOLAR_TEMPERATURE").eq_ignore_ascii_case("true")
            },
            panel_temperature_device: canonical_device_key(&get("PANEL_TEMPERATURE_DEVICE")),
            panel_humidity_device: canonical_device_key(&get("PANEL_HUMIDITY_DEVICE")),
            panel_internet_bandwidth: get("PANEL_INTERNET_BANDWIDTH").eq_ignore_ascii_case("true"),
            panel_net_power: get("PANEL_NET_POWER").eq_ignore_ascii_case("true"),
            solar_uncompensated_export: get("SOLAR_UNCOMPENSATED_EXPORT").eq_ignore_ascii_case("true"),
            daily_energy_retention_minutes: parse_daily_energy_retention_minutes(&get("DAILY_ENERGY_RETENTION_MINUTES")),
            energy_price_per_kwh: get("ENERGY_PRICE_PER_KWH"),
            energy_currency: { let value = get("ENERGY_CURRENCY"); if value.trim().is_empty() { "€".into() } else { value } },
            battery_capacity_kwh: get("BATTERY_CAPACITY_KWH"),
            battery_max_charge_percent: parse_clamped(&get("BATTERY_MAX_CHARGE_PERCENT"), 100, 0, 100) as u8,
            battery_max_discharge_percent: parse_clamped(&get("BATTERY_MAX_DISCHARGE_PERCENT"), 70, 0, 100) as u8,
            battery_cycle_life: parse_clamped(&get("BATTERY_CYCLE_LIFE"), 6000, 100, 100000),
            notifications_muted: get("NOTIFICATIONS_MUTED").eq_ignore_ascii_case("true"),
            temperature_unit: parse_temperature_unit(&get("TEMPERATURE_UNIT")),
            refresh_interval_seconds: parse_refresh_interval_seconds(&get(
                "REFRESH_INTERVAL_SECONDS",
            )),
            temperature_alerts: parse_temperature_alerts(&get("TEMPERATURE_ALERTS")),
            input_ains: parse_input_ains(&get("INPUT_AINS")),
            input_defaults_initialized: get("INPUT_DEFAULTS_INITIALIZED")
                .eq_ignore_ascii_case("true"),
            prometheus_enabled: get("PROMETHEUS_ENABLED").eq_ignore_ascii_case("true"),
            prometheus_bind_address: crate::prometheus::parse_bind_address(&get(
                "PROMETHEUS_BIND_ADDRESS",
            ))
            .map(|address| address.to_string())
            .unwrap_or_else(|| crate::prometheus::DEFAULT_BIND_ADDRESS.into()),
            client_mode_enabled: get("CLIENT_MODE_ENABLED").eq_ignore_ascii_case("true")
                && crate::remote::normalize_client_url(&get("CLIENT_MODE_URL")).is_some(),
            client_mode_url: crate::remote::normalize_client_url(&get("CLIENT_MODE_URL")).unwrap_or_default(),
            weather_enabled: get("WEATHER_ENABLED").eq_ignore_ascii_case("true"),
            weather_netatmo_extra_metrics: get("WEATHER_NETATMO_EXTRA_METRICS")
                .eq_ignore_ascii_case("true"),
            openweathermap_api_key: get("OPENWEATHERMAP_API_KEY"),
            weather_location: get("WEATHER_LOCATION"),
            weather_temperature_ain: get("WEATHER_TEMPERATURE_AIN"),
            weather_temperature_source_initialized: get("WEATHER_TEMPERATURE_SOURCE_INITIALIZED")
                .eq_ignore_ascii_case("true"),
            weather_refresh_interval_minutes: parse_u16_setting(
                &get("WEATHER_REFRESH_INTERVAL_MINUTES"),
                10,
                5,
                1440,
            ),
            dashboard_rows: parse_dashboard_rows(
                &get("DASHBOARD_ROWS"),
                &parse_legacy_menu_order(&get("MENU_ORDER")),
                &parse_legacy_hidden_menu_elements(&get("HIDDEN_MENU_ELEMENTS")),
            ),
            hidden_panel_items: {
                let saved_hidden = get("HIDDEN_PANEL_ITEMS");
                let mut hidden = parse_hidden_panel_items(&saved_hidden);
                let saved_order = get("PANEL_ORDER");
                let contains = |items: &str, id: &str| items.split(',').any(|item| item.trim() == id);
                // Preserve an enabled humidity reading when combining the previous two items.
                if !contains(&saved_order, "humidity")
                    && !["indoor-humidity", "outdoor-humidity"].iter().any(|id| {
                        contains(&saved_order, id) && !contains(&saved_hidden, id)
                    })
                {
                    hidden.push("humidity".to_owned());
                }
                unique_strings(hidden)
            },
            panel_order: parse_panel_order(&get("PANEL_ORDER").replace("indoor-humidity", "humidity").replace("outdoor-humidity", "humidity")),
            device_order: parse_device_order(&get("DEVICE_ORDER")),
            device_groups: serde_json::from_str(&get("DEVICE_GROUPS")).unwrap_or_default(),
            daily_graph_order: GraphItem::normalize_order(
                serde_json::from_str(&get("DAILY_GRAPH_ORDER")).unwrap_or_default(), &GraphItem::DAILY),
            group_graph_orders: serde_json::from_str::<std::collections::BTreeMap<String, Vec<GraphItem>>>(&get("GROUP_GRAPH_ORDERS"))
                .unwrap_or_default().into_iter()
                .map(|(name, order)| (name, GraphItem::normalize_order(order, &GraphItem::GROUP))).collect(),
            daily_graph_widths: serde_json::from_str(&get("DAILY_GRAPH_WIDTHS")).unwrap_or_default(),
            group_graph_widths: serde_json::from_str(&get("GROUP_GRAPH_WIDTHS")).unwrap_or_default(),
            device_graphs: serde_json::from_str::<HashMap<String, Vec<crate::device_graph::DeviceGraph>>>(&get("DEVICE_GRAPHS"))
                .unwrap_or_default().into_iter().filter_map(|(id, mut graphs)| {
                    graphs.retain_mut(|graph| graph.normalize());
                    (!graphs.is_empty()).then(|| (crate::device_graph::graph_key(&id), graphs))
                }).collect(),
            expanded_groups: serde_json::from_str(&get("EXPANDED_GROUPS")).unwrap_or_default(),
            device_group_assignments: serde_json::from_str(&get("DEVICE_GROUP_ASSIGNMENTS")).unwrap_or_default(),
            device_parents: parse_device_parents(&get("DEVICE_PARENTS")),
            temperature_order: parse_expanded_devices(&get("TEMPERATURE_ORDER")),
            outdoor_temperature_devices: parse_expanded_devices(&get("OUTDOOR_TEMPERATURE_DEVICES")),
            device_sort: match get("DEVICE_SORT").as_str() {
                "name" => "name".into(),
                "power" => "power".into(),
                "temperature" => "temperature".into(),
                _ => "saved".into(),
            },
            device_sort_descending: get("DEVICE_SORT_DESCENDING").eq_ignore_ascii_case("true"),
            collapsed_menu_sections: if values.contains_key("COLLAPSED_MENU_SECTIONS") {
                parse_collapsed_menu_sections(&get("COLLAPSED_MENU_SECTIONS")).into_iter().collect()
            } else {
                Self::default().collapsed_menu_sections
            },
            expanded_devices: parse_expanded_devices(&get("EXPANDED_DEVICES")).into_iter().collect(),

            weather_forecast_expanded: get("WEATHER_FORECAST_EXPANDED")
                .eq_ignore_ascii_case("true"),
            settings_section: parse_settings_section(&get("SETTINGS_SECTION")),
            setup_completed: get("SETUP_COMPLETED").eq_ignore_ascii_case("true"),
        };
        // The main configuration file is the source of truth for the device
        // inventory. Do not resurrect stale entries from the auxiliary JSON
        // cache when KNOWN_DEVICES is empty: an empty config means discovery is
        // required and the UI should offer it immediately.
        let generic_devices = settings.generic_http_devices.clone();
        for device in generic_devices.iter().filter(|device| device.enabled && !device.url.trim().is_empty()) {
            let id = device.device_id();
            let name = if device.name.trim().is_empty() { "Generic HTTP device" } else { device.name.trim() };
            let already_known = settings.known_devices.iter().any(|known| canonical_device_key(&known.ain) == canonical_device_key(&id));
            if let Some(known) = settings.known_devices.iter_mut().find(|known| canonical_device_key(&known.ain) == canonical_device_key(&id)) {
                known.name = name.to_owned();
                known.power_meter_capability = Some(!device.power_path.trim().is_empty());
            } else {
                settings.known_devices.push(FritzDevice {
                    name: name.to_owned(),
                    ain: id.clone(),
                    power_meter_capability: Some(!device.power_path.trim().is_empty()),
                });
            }
            if !already_known && !settings.ains.iter().any(|ain| canonical_device_key(ain) == canonical_device_key(&id)) {
                settings.ains.push(id);
            }
        }
        let active_generic_ids: HashSet<_> = generic_devices.iter()
            .filter(|device| device.enabled && !device.url.trim().is_empty())
            .map(GenericHttpDevice::device_id)
            .map(|id| canonical_device_key(&id))
            .collect();
        settings.ains.retain(|ain| {
            !crate::device::is_generic_http(ain)
                || active_generic_ids.contains(&canonical_device_key(ain))
        });
        if crate::home_assistant::configured(&settings) {
            let id = crate::home_assistant::DEVICE_ID_KEY;
            let already_known = settings.known_devices.iter().any(|device| canonical_device_key(&device.ain) == canonical_device_key(id));
            if let Some(device) = settings.known_devices.iter_mut().find(|device| canonical_device_key(&device.ain) == canonical_device_key(id)) {
                device.name = "Home Assistant".into();
                device.power_meter_capability = Some(!settings.home_assistant_power_entity.trim().is_empty());
            } else {
                settings.known_devices.push(FritzDevice {
                    name: "Home Assistant".into(),
                    ain: id.into(),
                    power_meter_capability: Some(!settings.home_assistant_power_entity.trim().is_empty()),
                });
            }
            if !already_known && !settings.ains.iter().any(|ain| canonical_device_key(ain) == canonical_device_key(id)) {
                settings.ains.push(id.into());
            }
        } else {
            settings.ains.retain(|ain| !crate::device::is_home_assistant(ain));
        }
        if crate::mqtt::configured(&settings) {
            let id = crate::mqtt::DEVICE_ID_KEY;
            let name = if settings.mqtt_name.trim().is_empty() { "MQTT sensors" } else { settings.mqtt_name.trim() };
            let already_known = settings.known_devices.iter().any(|device| canonical_device_key(&device.ain) == canonical_device_key(id));
            if let Some(device) = settings.known_devices.iter_mut().find(|device| canonical_device_key(&device.ain) == canonical_device_key(id)) {
                device.name = name.to_owned();
                device.power_meter_capability = Some(!settings.mqtt_power_topic.trim().is_empty());
            } else {
                settings.known_devices.push(FritzDevice {
                    name: name.to_owned(),
                    ain: id.into(),
                    power_meter_capability: Some(!settings.mqtt_power_topic.trim().is_empty()),
                });
            }
            if !already_known && !settings.ains.iter().any(|ain| canonical_device_key(ain) == canonical_device_key(id)) {
                settings.ains.push(id.into());
            }
        } else {
            settings.ains.retain(|ain| !crate::device::is_mqtt(ain));
        }
        settings
    }

    fn serialize(&self) -> Result<String, String> {
        for value in [
            &self.url,
            &self.username,
            &self.password,
            &self.tasmota_username,
            &self.tasmota_password,
            &self.hue_bridge_ip,
            &self.hue_application_key,
            &self.netatmo_client_id,
            &self.netatmo_client_secret,
            &self.netatmo_refresh_token,
            &self.ca_cert_path,
            &self.home_assistant_url,
            &self.home_assistant_token,
            &self.home_assistant_power_entity,
            &self.home_assistant_temperature_entity,
            &self.home_assistant_humidity_entity,
            &self.home_assistant_co2_entity,
            &self.home_assistant_pressure_entity,
            &self.home_assistant_noise_entity,
            &self.home_assistant_illuminance_entity,
            &self.mqtt_name,
            &self.mqtt_broker_url,
            &self.mqtt_username,
            &self.mqtt_password,
            &self.mqtt_client_id,
            &self.mqtt_power_topic,
            &self.mqtt_temperature_topic,
            &self.mqtt_humidity_topic,
            &self.mqtt_co2_topic,
            &self.mqtt_pressure_topic,
            &self.mqtt_noise_topic,
            &self.mqtt_illuminance_topic,
            &self.openweathermap_api_key,
            &self.weather_location,
            &self.weather_temperature_ain,
            &self.client_mode_url,
            &self.energy_price_per_kwh,
            &self.energy_currency,
            &self.battery_capacity_kwh,
        ] {
            if value.contains('\n') || value.contains('\r') {
                return Err("Configuration values must not contain newlines".into());
            }
        }
        let known_devices = serde_json::to_string(&self.known_devices)
            .map_err(|error| format!("Cannot serialize saved device inventory: {error}"))?;
        let selected_ains = self.ains.join(",");
        let mut temperature_alerts: Vec<String> = self
            .temperature_alerts
            .iter()
            .map(|(ain, thresholds)| {
                let high = thresholds.high_c.clamp(0, 40);
                let low = thresholds.low_c.clamp(-10, 30).min(high - 1);
                format!("{}:{}:{}", ain.as_str(), high, low)
            })
            .collect();
        temperature_alerts.sort_unstable();
        let temperature_alerts = temperature_alerts.join(";");
        let mut input_ains: Vec<String> = self
            .input_ains
            .iter()
            .map(|ain| ain.as_str().to_owned())
            .filter(|ain| !ain.is_empty())
            .collect();
        input_ains.sort_unstable();
        let input_ains = input_ains.join(",");
        let dashboard_rows = serde_json::to_string(&self.dashboard_rows)
            .map_err(|error| error.to_string())?;
        let hidden_panel_items =
            parse_hidden_panel_items(&self.hidden_panel_items.join(",")).join(",");
        let panel_order = parse_panel_order(&self.panel_order.join(",")).join(",");
        let device_order = parse_device_order(&self.device_order.join(",")).join(",");
        let hidden_hue_devices =
            parse_hidden_hue_devices(&self.hidden_hue_devices.join(",")).join(",");
        let mut collapsed: Vec<_> = self.collapsed_menu_sections.iter().cloned().collect();
        collapsed.sort();
        let collapsed_menu_sections = parse_collapsed_menu_sections(&collapsed.join(",")).join(",");
        let mut expanded: Vec<_> = self.expanded_devices.iter().cloned().collect();
        expanded.sort();
        let expanded_devices = parse_expanded_devices(&expanded.join(",")).join(",");
        let mut contents = format!(
            "LANGUAGE={}\nFRITZ_URL={}\nUSERNAME={}\nPASSWORD={}\nTASMOTA_USERNAME={}\nTASMOTA_PASSWORD={}\nHUE_BRIDGE_IP={}\nHUE_APPLICATION_KEY={}\nHUE_HIDDEN_DEVICES={}\nTASMOTA_SUBNET_SCAN={}\nAINS={}\nKNOWN_DEVICES={}\nALLOW_INVALID_CERTS={}\nCA_CERT_PATH={}\nPANEL_TEXT_SIZE={}\nPANEL_ITEM_SPACING={}\nPOPUP_TRANSPARENCY={}\nPOPUP_BLUR={}\nPANEL_MULTILINE={}\nPANEL_REFRESH_BUTTON={}\nPANEL_AVERAGE_TEMPERATURE={}\nPANEL_EXCLUDE_SOLAR_TEMPERATURE={}\nPANEL_AVERAGE_HUMIDITY={}\nPANEL_EXCLUDE_OUTDOOR_HUMIDITY={}\nPANEL_TEMPERATURE_DEVICE={}\nPANEL_HUMIDITY_DEVICE={}\nPANEL_INTERNET_BANDWIDTH={}\nPANEL_NET_POWER={}\nSOLAR_UNCOMPENSATED_EXPORT={}\nTEMPERATURE_UNIT={}\nREFRESH_INTERVAL_SECONDS={}\nTEMPERATURE_ALERTS={}\nWEATHER_ENABLED={}\nOPENWEATHERMAP_API_KEY={}\nWEATHER_LOCATION={}\nWEATHER_TEMPERATURE_AIN={}\nWEATHER_TEMPERATURE_SOURCE_INITIALIZED={}\nWEATHER_REFRESH_INTERVAL_MINUTES={}\nINPUT_AINS={}\nINPUT_DEFAULTS_INITIALIZED={}\nDASHBOARD_ROWS={}\nHIDDEN_PANEL_ITEMS={}\nPANEL_ORDER={}\nDEVICE_ORDER={}\nTEMPERATURE_ORDER={}\nOUTDOOR_TEMPERATURE_DEVICES={}\nDEVICE_SORT={}\nDEVICE_SORT_DESCENDING={}\nCOLLAPSED_MENU_SECTIONS={}\nEXPANDED_DEVICES={}\nWEATHER_FORECAST_EXPANDED={}\nSETTINGS_SECTION={}\nSETUP_COMPLETED={}\nDEVICE_SELECTION_INITIALIZED={}\n",
            match self.language.as_str() {
                "de" => "de",
                "en" => "en",
                _ => "system",
            },
            self.url,
            self.username,
            self.password,
            self.tasmota_username,
            self.tasmota_password,
            self.hue_bridge_ip,
            self.hue_application_key,
            hidden_hue_devices,
            if self.tasmota_subnet_scan {
                "true"
            } else {
                "false"
            },
            selected_ains,
            known_devices,
            if self.allow_invalid_certs {
                "true"
            } else {
                "false"
            },
            self.ca_cert_path,
            self.panel_text_size.clamp(10, 24),
            self.panel_item_spacing.clamp(0, 16),
            self.popup_transparency.clamp(0, 100),
            self.popup_blur.clamp(0, 10),
            if self.panel_multiline {
                "true"
            } else {
                "false"
            },
            if self.panel_refresh_button {
                "true"
            } else {
                "false"
            },
            if self.panel_average_temperature {
                "true"
            } else {
                "false"
            },
            if self.panel_exclude_outdoor_temperature {
                "true"
            } else {
                "false"
            },
            self.panel_average_humidity,
            self.panel_exclude_outdoor_humidity,
            self.panel_temperature_device,
            self.panel_humidity_device,
            if self.panel_internet_bandwidth {
                "true"
            } else {
                "false"
            },
            if self.panel_net_power {
                "true"
            } else {
                "false"
            },
            self.solar_uncompensated_export,
            if self.temperature_unit.eq_ignore_ascii_case("F") {
                "F"
            } else {
                "C"
            },
            self.refresh_interval_seconds.clamp(10, 1800),
            temperature_alerts,
            if self.weather_enabled {
                "true"
            } else {
                "false"
            },
            self.openweathermap_api_key,
            self.weather_location,
            self.weather_temperature_ain,
            if self.weather_temperature_source_initialized {
                "true"
            } else {
                "false"
            },
            self.weather_refresh_interval_minutes.clamp(5, 1440),
            input_ains,
            if self.input_defaults_initialized {
                "true"
            } else {
                "false"
            },
            dashboard_rows,
            hidden_panel_items,
            panel_order,
            device_order,
            parse_expanded_devices(&self.temperature_order.join(",")).join(","),
            parse_expanded_devices(&self.outdoor_temperature_devices.join(",")).join(","),
            match self.device_sort.as_str() {
                "name" => "name",
                "power" => "power",
                "temperature" => "temperature",
                _ => "saved",
            },
            if self.device_sort_descending {
                "true"
            } else {
                "false"
            },
            collapsed_menu_sections,
            expanded_devices,
            if self.weather_forecast_expanded {
                "true"
            } else {
                "false"
            },
            parse_settings_section(&self.settings_section),
            if self.setup_completed {
                "true"
            } else {
                "false"
            },
            if self.device_selection_initialized {
                "true"
            } else {
                "false"
            },
        );
        contents.push_str(&format!("HUE_REFRESH_INTERVAL_SECONDS={}\nFORECAST_REFRESH_INTERVAL_MINUTES={}\nROUTER_INFO_REFRESH_INTERVAL_MINUTES={}\n", self.hue_refresh_interval_seconds.clamp(10, 1800), self.forecast_refresh_interval_minutes.clamp(5, 1440), self.router_info_refresh_interval_minutes.clamp(5, 1440)));
        contents.push_str(&format!("EXPANDED_GROUPS={}\n",
            serde_json::to_string(&self.expanded_groups).map_err(|error| error.to_string())?));
        contents.push_str(&format!("DEVICE_GROUPS={}\nDEVICE_GROUP_ASSIGNMENTS={}\n",
            serde_json::to_string(&self.device_groups).map_err(|error| error.to_string())?,
            serde_json::to_string(&self.device_group_assignments).map_err(|error| error.to_string())?));
        contents.push_str(&format!("DAILY_GRAPH_ORDER={}\nGROUP_GRAPH_ORDERS={}\n",
            serde_json::to_string(&self.daily_graph_order).map_err(|error| error.to_string())?,
            serde_json::to_string(&self.group_graph_orders).map_err(|error| error.to_string())?));
        contents.push_str(&format!("DAILY_GRAPH_WIDTHS={}\nGROUP_GRAPH_WIDTHS={}\n",
            serde_json::to_string(&self.daily_graph_widths).map_err(|error| error.to_string())?,
            serde_json::to_string(&self.group_graph_widths).map_err(|error| error.to_string())?));
        contents.push_str(&format!("DEVICE_GRAPHS={}\n", serde_json::to_string(&self.device_graphs).map_err(|error| error.to_string())?));
        contents.push_str(&format!("DEVICE_PARENTS={}\n", serde_json::to_string(&self.device_parents).map_err(|error| error.to_string())?));
        contents.push_str(&format!("NOTIFICATIONS_MUTED={}\n", self.notifications_muted));
        contents.push_str(&format!(
            "DAILY_ENERGY_RETENTION_MINUTES={}\n",
            crate::energy_ledger::clamp_retention_minutes(self.daily_energy_retention_minutes)
        ));
        contents.push_str(&format!("ENERGY_PRICE_PER_KWH={}\nENERGY_CURRENCY={}\n", self.energy_price_per_kwh, self.energy_currency.trim()));
        contents.push_str(&format!("BATTERY_CAPACITY_KWH={}\nBATTERY_MAX_CHARGE_PERCENT={}\nBATTERY_MAX_DISCHARGE_PERCENT={}\nBATTERY_CYCLE_LIFE={}\n", self.battery_capacity_kwh.trim(), self.battery_max_charge_percent.min(100), self.battery_max_discharge_percent.min(100), self.battery_cycle_life.clamp(100, 100000)));
        contents.push_str(&format!(
            "PROMETHEUS_ENABLED={}\n",
            if self.prometheus_enabled {
                "true"
            } else {
                "false"
            }
        ));
        // Persist only parsed socket addresses to prevent newline/config injection.
        let bind_address = crate::prometheus::parse_bind_address(&self.prometheus_bind_address)
            .map(|address| address.to_string())
            .unwrap_or_else(|| crate::prometheus::DEFAULT_BIND_ADDRESS.into());
        contents.push_str(&format!("PROMETHEUS_BIND_ADDRESS={bind_address}\n"));
        let client_mode_url = crate::remote::normalize_client_url(&self.client_mode_url).unwrap_or_default();
        contents.push_str(&format!("CLIENT_MODE_ENABLED={}\nCLIENT_MODE_URL={}\n", self.client_mode_enabled && !client_mode_url.is_empty(), client_mode_url));
        contents.push_str(&format!("FRITZ_ENABLED={}\nTASMOTA_ENABLED={}\nHUE_ENABLED={}\nNETATMO_ENABLED={}\nGENERIC_HTTP_SOURCE_ENABLED={}\n", self.fritz_enabled, self.tasmota_enabled, self.hue_enabled, self.netatmo_enabled, self.generic_http_enabled));
        contents.push_str(&format!("KASA_ENABLED={}\n", self.kasa_enabled));
        contents.push_str(&format!("GENERIC_HTTP_DEVICES={}\n", serde_json::to_string(&self.generic_http_devices).unwrap_or_default()));
        contents.push_str(&format!("HOME_ASSISTANT_ENABLED={}\nHOME_ASSISTANT_URL={}\nHOME_ASSISTANT_TOKEN={}\nHOME_ASSISTANT_POWER_ENTITY={}\nHOME_ASSISTANT_TEMPERATURE_ENTITY={}\nHOME_ASSISTANT_HUMIDITY_ENTITY={}\nHOME_ASSISTANT_CO2_ENTITY={}\nHOME_ASSISTANT_PRESSURE_ENTITY={}\nHOME_ASSISTANT_NOISE_ENTITY={}\nHOME_ASSISTANT_ILLUMINANCE_ENTITY={}\n", self.home_assistant_enabled, self.home_assistant_url, self.home_assistant_token, self.home_assistant_power_entity, self.home_assistant_temperature_entity, self.home_assistant_humidity_entity, self.home_assistant_co2_entity, self.home_assistant_pressure_entity, self.home_assistant_noise_entity, self.home_assistant_illuminance_entity));
        contents.push_str(&format!("MQTT_ENABLED={}\nMQTT_NAME={}\nMQTT_BROKER_URL={}\nMQTT_USERNAME={}\nMQTT_PASSWORD={}\nMQTT_CLIENT_ID={}\nMQTT_POWER_TOPIC={}\nMQTT_TEMPERATURE_TOPIC={}\nMQTT_HUMIDITY_TOPIC={}\nMQTT_CO2_TOPIC={}\nMQTT_PRESSURE_TOPIC={}\nMQTT_NOISE_TOPIC={}\nMQTT_ILLUMINANCE_TOPIC={}\n", self.mqtt_enabled, self.mqtt_name, self.mqtt_broker_url, self.mqtt_username, self.mqtt_password, self.mqtt_client_id, self.mqtt_power_topic, self.mqtt_temperature_topic, self.mqtt_humidity_topic, self.mqtt_co2_topic, self.mqtt_pressure_topic, self.mqtt_noise_topic, self.mqtt_illuminance_topic));
        contents.push_str(&format!("BLINK_ENABLED={}\nBLINK_REFRESH_INTERVAL_MINUTES={}\nBLINK_HIDDEN_DEVICES={}\n", self.blink_enabled, self.blink_refresh_interval_minutes.clamp(5, 1440), self.hidden_blink_devices.join(",")));
        // Keep rotating Netatmo OAuth refresh tokens in the same owner-only
        // atomic settings file as the existing Hue and router credentials.
        contents.push_str(&format!(
            "WEATHER_NETATMO_EXTRA_METRICS={}\n",
            if self.weather_netatmo_extra_metrics {
                "true"
            } else {
                "false"
            },
        ));
        contents.push_str(&format!(
            "NETATMO_CLIENT_ID={}\nNETATMO_CLIENT_SECRET={}\nNETATMO_REFRESH_TOKEN={}\nNETATMO_REFRESH_INTERVAL_MINUTES={}\nNETATMO_HIDDEN_DEVICES={}\nNETATMO_CO2_ALERTS={}\n",
            self.netatmo_client_id,
            self.netatmo_client_secret,
            self.netatmo_refresh_token,
            self.netatmo_refresh_interval_minutes.clamp(5, 1440),
            self.hidden_netatmo_devices.join(","),
            serialize_netatmo_co2_alerts(&self.netatmo_co2_alerts),
        ));
        Ok(contents)
    }

    pub fn save(&self) -> Result<(), String> {
        let contents = self.serialize()?;
        let path = config_path()?;
        let parent = path.parent().ok_or("Invalid configuration path")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let temporary = parent.join(format!(".cosmic_smartenergy_monitor.cfg.{}.tmp", std::process::id()));
        // Settings handlers may persist immediately and again after a debounce.
        // Compare the complete canonical representation before doing any writes.
        if fs::read(&path).is_ok_and(|existing| existing == contents.as_bytes()) {
            return Ok(());
        }
        #[cfg(unix)]
        let mut file = {
            use std::os::unix::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temporary)
                .map_err(|error| error.to_string())?
        };
        #[cfg(not(unix))]
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        let result = file
            .write_all(contents.as_bytes())
            .and_then(|_| file.sync_all())
            .and_then(|_| fs::rename(&temporary, &path));
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(error.to_string());
        }
        Ok(())
    }
}

fn config_path() -> Result<std::path::PathBuf, String> {
    let home = env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    Ok(std::path::PathBuf::from(home).join(".config/cosmic_smartenergy_monitor.cfg"))
}
