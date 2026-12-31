//! Device graph configuration and provider measurement extraction.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Metric {
    Download, Upload, Cloudiness, Visibility, FeelsLike,
    Power, PositivePower, NegativePower, Energy, Temperature, Humidity, Co2,
    Pressure, Noise, Rain, Wind, Illuminance, Battery, BatteryVoltage,
    On, Motion, MotionEnabled, Online, BatteryLow,
    SolarEnergy, HomeEnergy, GridEnergy, SolarShare, SelfConsumption, Independence, GridCost, SolarSavings, SurplusValue,
    HomePower, SolarPower, GridImportPower, GridExportPower, SelfConsumedPower,
    BatteryLevel, BatteryPower, BatteryHealth, BatteryCycles, BatteryStatus,
}

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Download => "Download rate",
            Self::Upload => "Upload rate",
            Self::Cloudiness => "Clouds",
            Self::Visibility => "Visibility",
            Self::FeelsLike => "Feels like",
            Self::Power => "Measured power", Self::PositivePower => "Positive power",
            Self::NegativePower => "Negative power magnitude", Self::Energy => "Daily energy",
            Self::Temperature => "Temperature", Self::Humidity => "Humidity", Self::Co2 => "CO₂",
            Self::Pressure => "Pressure", Self::Noise => "Noise", Self::Rain => "Rain",
            Self::Wind => "Wind", Self::Illuminance => "Illuminance", Self::Battery => "Battery",
            Self::BatteryVoltage => "Battery voltage", Self::On => "Power state",
            Self::Motion => "Motion", Self::MotionEnabled => "Motion detection",
            Self::Online => "Connection", Self::BatteryLow => "Low battery",
            Self::SolarEnergy => "SOLAR INPUT", Self::HomeEnergy => "ENERGY USE",
            Self::GridEnergy => "GRID IMPORT", Self::SolarShare => "Solar share (in + out)",
            Self::SelfConsumption => "SELF-CONSUMPTION", Self::Independence => "ENERGY INDEPENDENCE",
            Self::GridCost => "GRID COST",
            Self::SolarSavings => "SOLAR SAVINGS",
            Self::SurplusValue => "SURPLUS VALUE",
            Self::HomePower => "Household consumption", Self::SolarPower => "Solar power",
            Self::GridImportPower => "Grid import", Self::GridExportPower => "Grid export",
            Self::SelfConsumedPower => "Self-consumed",
            Self::BatteryLevel => "Simulated battery level", Self::BatteryPower => "Simulated battery power",
            Self::BatteryHealth => "Estimated battery health", Self::BatteryCycles => "Equivalent full cycles",
            Self::BatteryStatus => "Simulated battery status",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Download => "Mbit/s",
            Self::Upload => "Mbit/s",
            Self::Cloudiness => "%",
            Self::Visibility => "km",
            Self::FeelsLike => "°C",
            Self::Power | Self::PositivePower | Self::NegativePower | Self::HomePower
                | Self::SolarPower | Self::GridImportPower | Self::GridExportPower | Self::SelfConsumedPower | Self::BatteryPower => "W",
            Self::Energy | Self::SolarEnergy | Self::HomeEnergy | Self::GridEnergy => "Wh", Self::Temperature => "°C",
            Self::SolarShare | Self::SelfConsumption | Self::Independence => "%",
            Self::GridCost | Self::SolarSavings | Self::SurplusValue => "€",
            Self::Humidity | Self::Battery | Self::BatteryLevel | Self::BatteryHealth => "%",
            Self::BatteryCycles => "cycles", Self::Co2 => "ppm",
            Self::Pressure => "hPa", Self::Noise => "dB", Self::Rain => "mm",
            Self::Wind => "km/h", Self::Illuminance => "lx", Self::BatteryVoltage => "V",
            _ => "",
        }
    }

    pub fn daily(self) -> bool {
        matches!(self, Self::Energy | Self::SolarEnergy | Self::HomeEnergy | Self::GridEnergy | Self::SolarShare | Self::SelfConsumption | Self::Independence | Self::GridCost | Self::SolarSavings | Self::SurplusValue)
    }

    pub fn compatible(self, other: Self) -> bool {
        self == other || (self.unit() == other.unit() && self.daily() == other.daily())
    }

    pub fn stackable(metrics: &[Self]) -> bool {
        metrics.len() > 1 && metrics.iter().all(|metric| metrics[0].compatible(*metric))
    }

    pub fn shareable(metrics: &[Self]) -> bool {
        metrics.len() == 2 && (
            (metrics.contains(&Self::PositivePower) && metrics.contains(&Self::NegativePower))
            || (metrics.contains(&Self::SelfConsumedPower) && metrics.contains(&Self::GridImportPower))
            || (metrics.contains(&Self::SelfConsumedPower) && metrics.contains(&Self::GridExportPower))
            // Solar generation and grid import are distinct energy sources.
            || (metrics.contains(&Self::SolarEnergy) && metrics.contains(&Self::GridEnergy))
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind { #[default] Line, Bar, Area, Gauge, Number, Ranking, Dot, Step, Pie, Donut, RankingPie, RankingDonut, Histogram }

impl Kind {
    pub fn ranking(self) -> bool { matches!(self, Self::Ranking | Self::RankingPie | Self::RankingDonut) }
    pub fn ranking_share(self) -> bool { matches!(self, Self::RankingPie | Self::RankingDonut) }
    pub const ALL: [Self; 10] = [Self::Line, Self::Bar, Self::Area, Self::Gauge, Self::Number, Self::Dot, Self::Step, Self::Pie, Self::Donut, Self::Histogram];
    pub fn label(self) -> &'static str {
        match self { Self::Line => "Line", Self::Bar => "Bar", Self::Area => "Area", Self::Gauge => "Gauge", Self::Number => "Single number", Self::Ranking => "Device ranking", Self::Dot => "Dot", Self::Step => "Step", Self::Pie => "Pie chart", Self::Donut => "Donut chart", Self::RankingPie => "Pie ranking", Self::RankingDonut => "Donut ranking", Self::Histogram => "Histogram" }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceGraph {
    pub metrics: Vec<Metric>,
    pub kind: Kind,
    #[serde(default)]
    pub stacked: bool,
    #[serde(default)]
    pub long_range: bool,
    #[serde(default)]
    pub full_width: bool,
    #[serde(default)]
    pub ranking_limit: usize,
}

impl DeviceGraph {
    pub fn new(metric: Metric) -> Self {
        Self { metrics: vec![metric], kind: Kind::Line, stacked: false, long_range: false, full_width: false, ranking_limit: 0 }
    }

    pub fn normalize(&mut self) -> bool {
        let Some(first) = self.metrics.first().copied() else { return false; };
        let mut seen = std::collections::HashSet::new();
        self.metrics.retain(|metric| first.compatible(*metric) && seen.insert(*metric));
        if self.kind.ranking_share() { self.metrics = vec![Metric::Power]; }
        if self.kind.ranking() { self.metrics.truncate(1); self.long_range = false; }
        self.stacked &= Metric::stackable(&self.metrics) && matches!(self.kind, Kind::Area | Kind::Bar);
        true
    }
}

pub type Values = Vec<(Metric, Option<f64>)>;

// Section graph keys share the existing graph configuration store, but must
// not be normalized as device IDs (room names are case-sensitive).
pub(crate) const DAILY_KEY: &str = "@graph:daily";
pub(crate) const CURRENT_POWER_KEY: &str = "@graph:current-power";
pub(crate) const POWER_OVERVIEW_KEY: &str = "@graph:power-overview";

pub(crate) fn power_section(key: &str) -> bool {
    matches!(key, CURRENT_POWER_KEY | POWER_OVERVIEW_KEY)
}

pub(crate) fn power_values(power: crate::energy::LivePower) -> Values {
    let flow = power.flow();
    vec![
        (Metric::HomePower, power.has_output.then_some(power.output_w as f64)),
        (Metric::SolarPower, power.has_input.then_some(crate::energy::input_display_power_w(power.input_w) as f64)),
        (Metric::GridImportPower, flow.map(|f| f.grid_import_w as f64)),
        (Metric::GridExportPower, flow.map(|f| f.grid_export_w as f64)),
        (Metric::SelfConsumedPower, flow.map(|f| f.solar_to_home_w as f64)),
    ]
}
pub(crate) const WEATHER_KEY: &str = "@graph:weather";
pub(crate) const BANDWIDTH_KEY: &str = "@graph:bandwidth";
pub(crate) const ROOMS_KEY: &str = "@graph:rooms";
pub(crate) const DEVICES_KEY: &str = "@graph:devices";

pub(crate) fn measurement_section(key: &str) -> bool {
    matches!(key, WEATHER_KEY | BANDWIDTH_KEY | ROOMS_KEY | DEVICES_KEY)
}

const GROUP_PREFIX: &str = "@graph:group:";

pub(crate) fn group_key(name: &str) -> String { format!("{GROUP_PREFIX}{name}") }

pub(crate) fn group_name(key: &str) -> Option<&str> { key.strip_prefix(GROUP_PREFIX) }

pub(crate) fn graph_key(key: &str) -> String {
    if key == DAILY_KEY || measurement_section(key) || power_section(key) || group_name(key).is_some() { key.to_owned() }
    else { crate::fritz::canonical_device_key(key) }
}

fn state(value: Option<bool>) -> Option<f64> { value.map(|on| if on { 1.0 } else { 0.0 }) }

pub fn meter(r: &crate::fritz::FritzReading) -> Values {
    let power = r.has_power_meter.then_some(r.power_w as f64);
    vec![(Metric::Power, power), (Metric::PositivePower, power.map(|v| v.max(0.0))),
        (Metric::NegativePower, power.map(|v| (-v).max(0.0))),
        (Metric::Temperature, r.temperature_c.is_finite().then_some(r.temperature_c)),
        (Metric::On, state(r.power_state))]
}

pub fn hue_light(r: &crate::hue::HueLight) -> Values {
    vec![(Metric::On, state(r.on.filter(|_| r.reachable)))]
}

pub fn hue_sensor(r: &crate::hue::HueSensor) -> Values {
    vec![(Metric::Temperature, r.temperature_c.filter(|_| r.reachable)),
        (Metric::Illuminance, r.illuminance_lux.filter(|_| r.reachable)),
        (Metric::Motion, state(r.motion.filter(|_| r.reachable && r.motion_enabled != Some(false)))),
        (Metric::MotionEnabled, state(r.motion_enabled.filter(|_| r.reachable)))]
}

pub fn netatmo(r: &crate::netatmo::NetatmoSensor) -> Values {
    [(Metric::Temperature, r.temperature_c), (Metric::Humidity, r.humidity_percent),
        (Metric::Co2, r.co2_ppm), (Metric::Pressure, r.pressure_hpa), (Metric::Noise, r.noise_db),
        (Metric::Rain, r.rain_mm), (Metric::Wind, r.wind_kmh)]
        .into_iter().map(|(metric, value)| (metric, value.filter(|_| r.reachable)))
        .chain([(Metric::Battery, r.battery_percent)]).collect()
}

pub fn blink(r: &crate::blink::BlinkCamera) -> Values {
    vec![(Metric::Online, state(r.online)), (Metric::Temperature, r.temperature_c),
        (Metric::BatteryLow, state(r.battery_low)), (Metric::BatteryVoltage, r.battery_voltage),
        (Metric::MotionEnabled, state(r.motion_enabled))]
}
