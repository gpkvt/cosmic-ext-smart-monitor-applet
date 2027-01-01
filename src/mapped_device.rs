//! Devices assembled from individually mapped measurements (Home Assistant and MQTT).
use crate::device::{DeviceId, Provider, selection_key};
use crate::fritz::{FritzDevice, FritzReading, FritzSettings};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Measurement { Power, Temperature, Humidity, Co2, Pressure, Noise, Illuminance }

impl Measurement {
    pub(crate) const ALL: [Self; 7] = [
        Self::Power, Self::Temperature, Self::Humidity, Self::Co2, Self::Pressure, Self::Noise, Self::Illuminance,
    ];

    /// Discard implausible values instead of showing or accounting for them.
    pub(crate) fn plausible(self, value: f64) -> bool {
        match self {
            Self::Power => -1_000_000.0..=1_000_000.0,
            Self::Temperature => -100.0..=150.0,
            Self::Humidity => 0.0..=100.0,
            Self::Co2 => 0.0..=100_000.0,
            Self::Pressure => 100.0..=2_000.0,
            Self::Noise => 0.0..=200.0,
            Self::Illuminance => 0.0..=200_000.0,
        }.contains(&value)
    }
}

/// One user-defined device whose measurements come from entity IDs or topics.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MappedDevice {
    /// Complete device identity, such as `MQTT:2`; history and groups refer to it.
    pub(crate) id: String,
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) mappings: BTreeMap<Measurement, String>,
}

impl MappedDevice {
    /// The trimmed entity ID or topic, or an empty string when not mapped.
    pub(crate) fn mapping(&self, measurement: Measurement) -> &str {
        self.mappings.get(&measurement).map(|value| value.trim()).unwrap_or_default()
    }

    pub(crate) fn set_mapping(&mut self, measurement: Measurement, value: String) {
        if value.trim().is_empty() {
            self.mappings.remove(&measurement);
        } else {
            self.mappings.insert(measurement, value);
        }
    }

    pub(crate) fn display_name(&self) -> &str {
        match self.name.trim() {
            "" if crate::device::is_mqtt(&self.id) => "MQTT device",
            "" => "Home Assistant device",
            name => name,
        }
    }

    /// Build a reading, or `None` when no measurement is available.
    pub(crate) fn reading(&self, value: impl Fn(Measurement) -> Option<f64>) -> Option<FritzReading> {
        let value = |measurement: Measurement| {
            value(measurement).filter(|value| value.is_finite() && measurement.plausible(*value))
        };
        if Measurement::ALL.into_iter().all(|measurement| value(measurement).is_none()) { return None; }
        let power = value(Measurement::Power);
        Some(FritzReading {
            ain: self.id.clone(),
            name: self.display_name().to_owned(),
            power_w: power.unwrap_or_default().round() as i64,
            has_power_meter: power.is_some(),
            temperature_c: value(Measurement::Temperature).unwrap_or(f64::NAN),
            humidity_percent: value(Measurement::Humidity),
            co2_ppm: value(Measurement::Co2),
            pressure_hpa: value(Measurement::Pressure),
            noise_db: value(Measurement::Noise),
            illuminance_lux: value(Measurement::Illuminance),
            power_state: None,
            power_controllable: false,
            power_toggle_allowed: false,
        })
    }

    /// Convert the former single-device settings, keeping the identity its history uses.
    pub(super) fn from_legacy(id: &str, name: String, value: impl Fn(Measurement) -> String) -> Vec<Self> {
        let mappings: BTreeMap<_, _> = Measurement::ALL.into_iter()
            .map(|measurement| (measurement, value(measurement)))
            .filter(|(_, value)| !value.trim().is_empty())
            .collect();
        if mappings.is_empty() { return Vec::new(); }
        vec![Self { id: id.into(), enabled: true, name, mappings }]
    }
}

fn same_id(left: &str, right: &str) -> bool { selection_key(left) == selection_key(right) }

impl FritzSettings {
    /// Configured devices of a mapped provider; other providers have none.
    pub(crate) fn mapped_devices(&self, provider: Provider) -> &[MappedDevice] {
        match provider {
            Provider::HomeAssistant => &self.home_assistant_devices,
            Provider::Mqtt => &self.mqtt_devices,
            _ => &[],
        }
    }

    fn mapped_devices_mut(&mut self, provider: Provider) -> Option<&mut Vec<MappedDevice>> {
        match provider {
            Provider::HomeAssistant => Some(&mut self.home_assistant_devices),
            Provider::Mqtt => Some(&mut self.mqtt_devices),
            _ => None,
        }
    }

    pub(crate) fn mapped_device_mut(&mut self, id: &str) -> Option<&mut MappedDevice> {
        self.mapped_devices_mut(DeviceId::parse(id).provider)?.iter_mut().find(|device| device.id == id)
    }

    /// Devices that can currently deliver readings.
    pub(crate) fn active_mapped_devices(&self, provider: Provider) -> impl Iterator<Item = &MappedDevice> {
        let connected = match provider {
            Provider::HomeAssistant => crate::home_assistant::connection_configured(self),
            Provider::Mqtt => crate::mqtt::connection_configured(self),
            _ => false,
        };
        self.mapped_devices(provider).iter().filter(move |device| {
            connected && device.enabled && Measurement::ALL.into_iter().any(|measurement| {
                let mapping = device.mapping(measurement);
                if provider == Provider::Mqtt { crate::mqtt::parse_mapping(mapping).is_some() } else { !mapping.is_empty() }
            })
        })
    }

    pub(crate) fn has_active_mapped_devices(&self, provider: Provider) -> bool {
        self.active_mapped_devices(provider).next().is_some()
    }

    /// Whether a known or returned device still belongs to the configuration.
    /// Devices of providers without mappings are always accepted.
    pub(crate) fn mapped_device_is_active(&self, id: &str) -> bool {
        let provider = DeviceId::parse(id).provider;
        !matches!(provider, Provider::HomeAssistant | Provider::Mqtt)
            || self.active_mapped_devices(provider).any(|device| same_id(&device.id, id))
    }

    /// Active devices that the user also selected for monitoring.
    pub(crate) fn selected_mapped_devices(&self, provider: Provider) -> impl Iterator<Item = &MappedDevice> {
        self.active_mapped_devices(provider)
            .filter(|device| self.ains.iter().any(|ain| same_id(ain, &device.id)))
    }

    pub(crate) fn active_mapped_ids(&self, provider: Provider) -> HashSet<String> {
        self.active_mapped_devices(provider).map(|device| device.id.clone()).collect()
    }

    /// Add an empty device and return its ID.
    pub(crate) fn add_mapped_device(&mut self, provider: Provider, name: &str) -> Option<String> {
        let prefix = if provider == Provider::Mqtt { "MQTT" } else { "HOMEASSISTANT" };
        // Known devices outlive removed ones: never hand an old history to a new device.
        let next = self.mapped_devices(provider).iter().map(|device| &device.id)
            .chain(self.known_devices.iter().map(|device| &device.ain))
            .filter_map(|id| selection_key(id).strip_prefix(prefix)?.parse::<u64>().ok())
            .max().unwrap_or(0) + 1;
        let id = format!("{prefix}:{next}");
        self.mapped_devices_mut(provider)?.push(MappedDevice {
            id: id.clone(), enabled: true, name: format!("{name} {next}"), mappings: BTreeMap::new(),
        });
        Some(id)
    }

    pub(crate) fn remove_mapped_device(&mut self, id: &str) {
        if let Some(devices) = self.mapped_devices_mut(DeviceId::parse(id).provider) {
            devices.retain(|device| device.id != id);
        }
    }

    /// Update the device inventory and selection after a configuration change.
    /// Newly active devices are selected; a device the user deselected stays so.
    pub(crate) fn sync_mapped_devices(&mut self, provider: Provider, previously_active: &HashSet<String>) {
        let active: Vec<_> = self.active_mapped_devices(provider).cloned().collect();
        self.ains.retain(|ain| DeviceId::parse(ain).provider != provider
            || active.iter().any(|device| same_id(&device.id, ain)));
        for device in active {
            let capability = Some(!device.mapping(Measurement::Power).is_empty());
            let name = device.display_name().to_owned();
            if let Some(known) = self.known_devices.iter_mut().find(|known| same_id(&known.ain, &device.id)) {
                known.name = name;
                known.power_meter_capability = capability;
            } else {
                self.known_devices.push(FritzDevice { name, ain: device.id.clone(), power_meter_capability: capability });
            }
            if !previously_active.iter().any(|id| same_id(id, &device.id)) && !self.ains.iter().any(|ain| same_id(ain, &device.id)) {
                self.ains.push(device.id);
            }
        }
    }
}
