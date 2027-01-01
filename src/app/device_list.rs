use super::lifecycle::device_matches_search;
use crate::fritz::{FritzDevice, FritzReading};
use crate::hue::{HueLight, HueSensor};
use crate::netatmo::NetatmoSensor;
use std::collections::HashSet;

pub(super) fn device_order_position(order: &[String], ain: &str) -> usize {
    let key = crate::fritz::canonical_device_key(ain);
    order
        .iter()
        .position(|id| crate::fritz::canonical_device_key(id) == key)
        .unwrap_or(usize::MAX)
}

impl super::AppModel {
    /// Every orderable device in its saved position, shared by the reorder
    /// action and the arrows that offer it.
    pub(super) fn ordered_device_ids(&self) -> Vec<String> {
        let mut order: Vec<String> = self.settings.known_devices.iter().map(|device| device.ain.clone())
            .chain(self.hue_lights.iter().map(|light| hue_device_id("light", &light.id)))
            .chain(self.hue_sensors.iter().map(|sensor| hue_device_id("sensor", &sensor.id)))
            .chain(self.netatmo_sensors.iter().map(|sensor| format!("NETATMO:{}", sensor.id)))
            .chain(self.blink_cameras.iter().map(|camera| camera.id.clone()))
            .collect();
        order.sort_by_key(|id| device_order_position(&self.settings.device_order, id));
        order
    }
}

pub(super) fn is_device_expanded(expanded: &HashSet<String>, ain: &str) -> bool {
    expanded.contains(&crate::fritz::canonical_device_key(ain))
}

pub(super) fn toggle_collapsible_state(ids: &mut HashSet<String>, id: String) {
    if !ids.remove(&id) {
        ids.insert(id);
    }
}

/// Compare available numeric device readings, keeping unsupported Hue measurements last
/// in both ascending and descending sort order.
pub(super) fn compare_optional_device_values(
    left: Option<f64>,
    right: Option<f64>,
    descending: bool,
) -> std::cmp::Ordering {
    match (left.filter(|v| v.is_finite()), right.filter(|v| v.is_finite())) {
        (Some(left), Some(right)) => {
            if descending {
                right.total_cmp(&left)
            } else {
                left.total_cmp(&right)
            }
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

pub(super) fn hue_device_id(kind: &str, id: &str) -> String {
    format!("hue-{kind}-{id}")
}

pub(super) fn hue_device_list_key(kind: &str, id: &str) -> String {
    format!("2-{}", hue_device_id(kind, id))
}

pub(super) fn hue_device_is_visible(hidden: &[String], id: &str) -> bool {
    let key = crate::fritz::canonical_device_key(id);
    !hidden
        .iter()
        .any(|item| crate::fritz::canonical_device_key(item) == key)
}


pub(super) enum SettingsDeviceEntry<'a> {
    Metered(&'a FritzDevice),
    HueLight(&'a HueLight),
    HueSensor(&'a HueSensor),
    Netatmo(&'a NetatmoSensor),
    Blink(&'a crate::blink::BlinkCamera),
}

impl SettingsDeviceEntry<'_> {
    pub(super) fn device_id(&self) -> String {
        match self {
            Self::Metered(device) => device.ain.clone(),
            Self::HueLight(light) => hue_device_id("light", &light.id),
            Self::HueSensor(sensor) => hue_device_id("sensor", &sensor.id),
            Self::Netatmo(sensor) => format!("NETATMO:{}", sensor.id),
            Self::Blink(camera) => camera.id.clone(),
        }
    }

    pub(super) fn matches_search(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        match self {
            Self::Metered(device) => device_matches_search(device, &query),
            Self::HueLight(light) => {
                light.name.to_lowercase().contains(query.as_str())
                    || light.id.to_lowercase().contains(query.as_str())
                    || "hue light".contains(query.as_str())
            }
            Self::HueSensor(sensor) => {
                sensor.name.to_lowercase().contains(query.as_str())
                    || sensor.id.to_lowercase().contains(query.as_str())
                    || "hue sensor motion temperature lux".contains(query.as_str())
            }
            Self::Blink(camera) => {
                camera.name.to_lowercase().contains(query.as_str()) || camera.id.to_lowercase().contains(query.as_str())
                    || "blink camera doorbell temperature battery".contains(query.as_str())
            }
            Self::Netatmo(sensor) => {
                sensor.name.to_lowercase().contains(query.as_str())
                    || sensor.id.to_lowercase().contains(query.as_str())
                    || "netatmo weather station temperature humidity co2 pressure"
                        .contains(query.as_str())
            }
        }
    }
}

/// Apply live name/power/temperature sorting without overwriting custom device order.
pub(super) fn sorted_device_readings<'a>(
    readings: &'a [FritzReading],
    saved_order: &[String],
    attributed: &std::collections::HashMap<crate::device::DeviceId, crate::fritz::Watts>,
    inputs: &std::collections::HashSet<crate::device::DeviceId>,
    column: &str,
    descending: bool,
) -> Vec<&'a FritzReading> {
    let mut sorted: Vec<_> = readings.iter().collect();
    sorted.sort_by(|left, right| {
        let comparison = match column {
            "name" => {
                let value = left.name.to_lowercase().cmp(&right.name.to_lowercase());
                if descending { value.reverse() } else { value }
            }
            "power" => {
                let a = crate::energy::displayed_watts(left, attributed, inputs).map(|value| value as f64);
                let b = crate::energy::displayed_watts(right, attributed, inputs).map(|value| value as f64);
                compare_optional_device_values(a, b, descending)
            }
            "temperature" => match (
                left.temperature_c.is_finite(),
                right.temperature_c.is_finite(),
            ) {
                (true, true) => {
                    let value = left.temperature_c.total_cmp(&right.temperature_c);
                    if descending { value.reverse() } else { value }
                }
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                (false, false) => std::cmp::Ordering::Equal,
            },
            _ => device_order_position(saved_order, &left.ain)
                .cmp(&device_order_position(saved_order, &right.ain)),
        };
        comparison
            .then_with(|| {
                device_order_position(saved_order, &left.ain)
                    .cmp(&device_order_position(saved_order, &right.ain))
            })
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| {
                crate::fritz::canonical_device_key(&left.ain)
                    .cmp(&crate::fritz::canonical_device_key(&right.ain))
            })
    });
    sorted
}

impl super::AppModel {
    /// Group settings and ordering actions use the same inventory, not just live measurements.
    pub(super) fn ordered_group_devices(&self) -> Vec<(String, String)> {
        let mut devices = std::collections::BTreeMap::new();
        let mut insert = |id: &str, name: &str| {
            devices.insert(crate::fritz::canonical_device_key(id), name.to_owned());
        };
        for device in &self.settings.known_devices { insert(&device.ain, &device.name); }
        for sensor in &self.hue_sensors { insert(&hue_device_id("sensor", &sensor.id), &sensor.name); }
        for light in &self.hue_lights { insert(&hue_device_id("light", &light.id), &light.name); }
        for sensor in &self.netatmo_sensors { insert(&format!("NETATMO:{}", sensor.id), &sensor.name); }
        for camera in &self.blink_cameras { insert(&camera.id, &camera.name); }
        for entry in &self.live.entries { insert(&entry.id, &entry.name); }
        let mut devices: Vec<_> = devices.into_iter().collect();
        devices.sort_by(|(left_id, left_name), (right_id, right_name)| {
            device_order_position(&self.settings.temperature_order, left_id)
                .cmp(&device_order_position(&self.settings.temperature_order, right_id))
                .then_with(|| left_name.cmp(right_name))
                .then_with(|| left_id.cmp(right_id))
        });
        devices
    }
}
