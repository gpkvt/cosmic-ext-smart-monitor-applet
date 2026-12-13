use crate::device::DeviceId;
use crate::fritz::FritzSettings;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use std::cell::RefCell;
use std::collections::BTreeMap;

pub(super) type DailyEnergy = Vec<(chrono::NaiveDate, Option<f64>, Option<f64>)>;
pub(super) type DayTotals = BTreeMap<chrono::NaiveDate, f64>;
pub(super) type EnergyPair = (Option<f64>, Option<f64>);

#[derive(Debug, Clone)]
pub(super) struct IntervalCache<T> {
    entries: RefCell<HashMap<String, (Instant, chrono::NaiveDate, T)>>,
}

impl<T> Default for IntervalCache<T> {
    fn default() -> Self {
        Self { entries: RefCell::new(HashMap::new()) }
    }
}

impl<T: Clone> IntervalCache<T> {
    pub(super) fn due(&self, key: &str, seconds: u32) -> bool {
        let today = chrono::Local::now().date_naive();
        self.entries.borrow().get(key).is_none_or(|(at, date, _)| {
            *date != today || at.elapsed() >= Duration::from_secs(u64::from(seconds.max(1)))
        })
    }

    // Preserve the last visible snapshot while scheduling recalculation from
    // newly received measurements. The next get() replaces the expired entry.
    pub(super) fn expire(&self, seconds: u32) {
        if let Some(expired_at) = Instant::now().checked_sub(Duration::from_secs(u64::from(seconds.max(1)))) {
            for (at, _, _) in self.entries.borrow_mut().values_mut() {
                *at = expired_at;
            }
        }
    }

    pub(super) fn read(&self, key: &str) -> Option<T> {
        let today = chrono::Local::now().date_naive();
        self.entries.borrow().get(key).filter(|(_, date, _)| *date == today).map(|(_, _, value)| value.clone())
    }

    pub(super) fn get(&self, key: &str, seconds: u32, compute: impl FnOnce() -> T) -> T {
        let now = Instant::now();
        let today = chrono::Local::now().date_naive();
        let mut entries = self.entries.borrow_mut();
        if let Some((at, date, value)) = entries.get(key) {
            if *date == today && now.saturating_duration_since(*at) < Duration::from_secs(u64::from(seconds.max(1))) {
                return value.clone();
            }
        }
        let value = compute();
        entries.insert(key.to_owned(), (now, today, value.clone()));
        value
    }

}

#[derive(Debug, Clone, Default)]
pub struct MenuEnergyCache {
    pub(super) daily: IntervalCache<DailyEnergy>,
    pub(super) older_month_solar: IntervalCache<DayTotals>,
    pub(super) groups: IntervalCache<DailyEnergy>,
    pub(super) flows: IntervalCache<(DayTotals, DayTotals)>,
    pub(super) device: IntervalCache<EnergyPair>,
    pub(super) ranges: IntervalCache<(String, String, String, String)>,
}

impl MenuEnergyCache {
    pub(super) fn expire(&self, seconds: u32) {
        self.daily.expire(seconds);
        self.older_month_solar.expire(seconds);
        self.groups.expire(seconds);
        self.flows.expire(seconds);
        self.device.expire(seconds);
        self.ranges.expire(seconds);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EnergyCacheContext {
    pub(super) input_ains: HashSet<DeviceId>,
    pub(super) selected_ains: Vec<String>,
    pub(super) device_parents: BTreeMap<String, String>,
    pub(super) device_groups: Vec<String>,
    pub(super) group_assignments: BTreeMap<String, String>,
    pub(super) interval_seconds: u32,
    pub(super) retention_minutes: u32,
    pub(super) uncompensated_export: bool,
}

impl From<&FritzSettings> for EnergyCacheContext {
    fn from(settings: &FritzSettings) -> Self {
        Self {
            input_ains: settings.input_ains.clone(),
            selected_ains: settings.ains.clone(),
            device_parents: settings.device_parents.clone(),
            device_groups: settings.device_groups.clone(),
            group_assignments: settings.device_group_assignments.iter().map(|(id, name)| (id.clone(), name.clone())).collect(),
            interval_seconds: settings.refresh_interval_seconds,
            retention_minutes: settings.daily_energy_retention_minutes,
            uncompensated_export: settings.solar_uncompensated_export,
        }
    }
}
