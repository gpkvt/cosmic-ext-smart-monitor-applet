//! Compact calendar-day energy accounting and bounded 72-hour sensor history.
use crate::device_graph::Metric;
use crate::device::DeviceId;
use crate::fritz::{FritzNativeHistory, FritzReading, FritzSettings, Watts};
use std::collections::{BTreeMap, HashMap, HashSet};
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};

pub const MIN_RETENTION_MINUTES: u32 = 7 * 1440;
pub const MAX_RETENTION_MINUTES: u32 = 31 * 1440;
pub(crate) const SOLAR_HEATMAP_DAYS: i64 = 365;
pub(crate) const TEMPERATURE_BUCKETS_PER_DAY: usize = 24 * 12;
const TEMPERATURE_RETENTION_BUCKETS: usize = 3 * TEMPERATURE_BUCKETS_PER_DAY;

pub(crate) type DeviceEnergySeries = ([Option<f64>; 7], bool);

pub fn clamp_retention_minutes(minutes: u32) -> u32 {
    minutes.clamp(MIN_RETENTION_MINUTES, MAX_RETENTION_MINUTES)
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct MeterDay {
    absolute_wh: f64,
    export_wh: f64,
    native_wh: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct FlowDay {
    #[serde(default)]
    parents: BTreeMap<String, String>,
    import_wh: f64,
    surplus_wh: f64,
    #[serde(default)]
    flow_valid: bool,
    /// Latest integrated endpoint. Older persisted totals have no known endpoint.
    #[serde(default)]
    covered_until: Option<i64>,
    input_range: Option<(i64, i64)>,
    output_range: Option<(i64, i64)>,
}

#[derive(Clone, Debug)]
struct Observation {
    at: DateTime<Local>,
    watts: HashMap<DeviceId, Watts>,
    inputs: HashSet<DeviceId>,
    parents: BTreeMap<String, String>,
    battery_power_w: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct EnergyLedger {
    // ISO dates are storage keys only; the UI formats dates independently.
    meters: HashMap<String, BTreeMap<String, MeterDay>>,
    signed_meters: HashSet<String>,
    flows: BTreeMap<String, FlowDay>,
    #[serde(default)]
    temperatures: HashMap<String, BTreeMap<i64, f64>>,
    #[serde(default)]
    device_samples: HashMap<String, HashMap<Metric, BTreeMap<i64, f64>>>,
    #[serde(default)]
    battery: crate::battery::BatterySimulation,
    #[serde(skip)]
    previous: Option<Observation>,
}

struct DaySegment {
    key: String,
    left: f64,
    right: f64,
    hours: f64,
    end_unix: i64,
}

impl DaySegment {
    /// Integrate positive and negative portions of a linear power interval.
    fn directional_wh(&self, start: f64, end: f64) -> (f64, f64) {
        let a = start + (end - start) * self.left;
        let b = start + (end - start) * self.right;
        (
            crate::energy::positive_net_wh(a, b, self.hours),
            crate::energy::positive_net_wh(-a, -b, self.hours),
        )
    }
}

fn segments(start: DateTime<Local>, end: DateTime<Local>) -> Vec<DaySegment> {
    let mut segments = Vec::new();
    let seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if seconds <= 0.0 { return segments; }
    let mut cursor = start;
    while cursor < end {
        let Some(next) = cursor.date_naive().succ_opt()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .and_then(|date| date.and_local_timezone(Local).earliest()) else { break; };
        let right = end.min(next);
        if right <= cursor { break; }
        let left_fraction = (cursor - start).num_milliseconds() as f64 / (seconds * 1000.0);
        let right_fraction = (right - start).num_milliseconds() as f64 / (seconds * 1000.0);
        segments.push(DaySegment {
            key: cursor.date_naive().to_string(),
            left: left_fraction,
            right: right_fraction,
            hours: (right - cursor).num_milliseconds() as f64 / 3_600_000.0,
            end_unix: right.timestamp(),
        });
        cursor = right;
    }
    segments
}

fn range_update(range: &mut Option<(i64, i64)>, value: i64) {
    *range = Some(range.map_or((value, value), |(low, high)| (low.min(value), high.max(value))));
}

impl EnergyLedger {
    fn path() -> Result<std::path::PathBuf, String> {
        let root = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".local/share")))
            .ok_or("Neither XDG_DATA_HOME nor HOME is set")?;
        Ok(root.join("cosmic-smartenergy-monitor").join("daily-energy.json"))
    }

    pub(crate) fn load() -> Self {
        Self::path().ok().and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok()).unwrap_or_default()
    }

    fn save(&self) -> Result<(), String> {
        use std::io::Write;
        let path = Self::path()?;
        let parent = path.parent().ok_or("Invalid energy ledger path")?;
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let temporary = parent.join(format!(".daily-energy.{}.tmp", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        // Polling can queue identical snapshots repeatedly. Avoid replacing the
        // ledger file when its persisted contents have not changed.
        if std::fs::read(&path).is_ok_and(|existing| existing == bytes) {
            return Ok(());
        }
        let result = options.open(&temporary).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            std::fs::rename(&temporary, &path)
        });
        if let Err(error) = result {
            let _ = std::fs::remove_file(temporary);
            return Err(error.to_string());
        }
        Ok(())
    }

    /// Clone only persisted data; observations are never written to disk.
    fn persistence_snapshot(&self) -> Self {
        Self {
            meters: self.meters.clone(),
            signed_meters: self.signed_meters.clone(),
            flows: self.flows.clone(),
            temperatures: self.temperatures.clone(),
            device_samples: self.device_samples.clone(),
            battery: self.battery.clone(),
            previous: None,
        }
    }

    /// Keep a single newest snapshot pending; never block the COSMIC event loop on disk I/O.
    pub(crate) fn queue_save(&self) {
        use std::sync::Mutex;

        struct WriterState {
            running: bool,
            latest: Option<EnergyLedger>,
        }

        static PENDING: Mutex<WriterState> = Mutex::new(WriterState {
            running: false,
            latest: None,
        });

        let snapshot = self.persistence_snapshot();
        let mut pending = PENDING.lock().unwrap_or_else(|error| error.into_inner());
        pending.latest = Some(snapshot);
        if pending.running {
            return;
        }
        pending.running = true;
        drop(pending);

        if let Err(error) = std::thread::Builder::new()
            .name("energy-ledger-writer".into())
            .spawn(|| loop {
                let snapshot = {
                    let mut pending = PENDING.lock().unwrap_or_else(|error| error.into_inner());
                    match pending.latest.take() {
                        Some(snapshot) => snapshot,
                        None => {
                            pending.running = false;
                            return;
                        }
                    }
                };
                if let Err(error) = snapshot.save() {
                    crate::diagnostics::warn(format!("Could not save daily energy: {error}"));
                }
            })
        {
            PENDING.lock().unwrap_or_else(|error| error.into_inner()).running = false;
            crate::diagnostics::error(format!("Could not start energy ledger writer: {error}"));
        }
    }

    /// One actual observation per sensor per five-minute UTC bucket.
    /// Keep three rolling days independently of energy retention.
    pub(crate) fn observe_temperature(&mut self, id: &DeviceId, value: f64, now: i64) -> bool {
        if !value.is_finite() { return false; }
        let bucket = now.div_euclid(300);
        let samples = self.temperatures.entry(id.as_str().to_owned()).or_default();
        if samples.contains_key(&bucket) { return false; }
        samples.insert(bucket, value);
        self.prune_temperatures(now);
        true
    }

    /// Reuse temperature history and derive directional power from raw watts.
    pub(crate) fn observe_device_values(&mut self, id: &str, values: crate::device_graph::Values, now: i64) -> bool {
        let bucket = now.div_euclid(300);
        let mut changed = false;
        let key = crate::device_graph::graph_key(id);
        for (metric, value) in values {
            if matches!(metric, Metric::PositivePower | Metric::NegativePower | Metric::Energy) || (metric == Metric::Temperature && !crate::device_graph::measurement_section(id)) { continue; }
            let Some(value) = value.filter(|v| v.is_finite()) else { continue; };
            let samples = self.device_samples.entry(key.clone()).or_default().entry(metric).or_default();
            if let std::collections::btree_map::Entry::Vacant(entry) = samples.entry(bucket) {
                entry.insert(value);
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn prune_device_samples(&mut self, now: i64) {
        let last = now.div_euclid(300);
        self.device_samples.retain(|_, metrics| {
            metrics.retain(|_, samples| {
                samples.retain(|bucket, _| (last - TEMPERATURE_RETENTION_BUCKETS as i64 + 1..=last).contains(bucket));
                !samples.is_empty()
            });
            !metrics.is_empty()
        });
    }

    pub(crate) fn device_series(&self, id: &str, metric: Metric, first: i64, count: usize) -> Vec<Option<f64>> {
        let key = crate::device_graph::graph_key(id);
        let source = match metric { Metric::PositivePower | Metric::NegativePower => Metric::Power, other => other };
        let samples = if source == Metric::Temperature && !crate::device_graph::measurement_section(id) { self.temperatures.get(&key) }
            else { self.device_samples.get(&key).and_then(|metrics| metrics.get(&source)) };
        let mut values = vec![None; count];
        if let Some(samples) = samples {
            for (&bucket, &value) in samples.range(first..first + count as i64) {
                values[(bucket - first) as usize] = value.is_finite().then(|| match metric {
                    Metric::PositivePower => value.max(0.0), Metric::NegativePower => (-value).max(0.0), _ => value,
                });
            }
        }
        values
    }

    pub(crate) fn device_metrics(&self, id: &str) -> Vec<Metric> {
        let key = crate::device_graph::graph_key(id);
        let mut metrics: Vec<_> = self.device_samples.get(&key).into_iter().flat_map(|metrics| metrics.keys().copied()).collect();
        if self.temperatures.contains_key(&key) { metrics.push(Metric::Temperature); }
        if metrics.contains(&Metric::Power) { metrics.extend([Metric::PositivePower, Metric::NegativePower, Metric::Energy]); }
        if self.meters.contains_key(&key) && !metrics.contains(&Metric::Energy) { metrics.push(Metric::Energy); }
        metrics
    }

    /// Use the same attributed daily totals as the household and room views.
    pub(crate) fn daily_devices(&self, ids: &HashSet<String>, inputs: &HashSet<DeviceId>,
        parents: &BTreeMap<String, String>, today: NaiveDate) -> HashMap<String, DeviceEnergySeries> {
        if ids.is_empty() { return HashMap::new(); }
        let mut series: HashMap<String, DeviceEnergySeries> = ids.iter()
            .map(|id| (id.clone(), ([None; 7], false))).collect();
        for (index, (_, attributed)) in self.attributed_days(inputs, parents, today - chrono::Duration::days(6), today).into_iter().enumerate() {
            for (id, (wh, estimated)) in attributed {
                if let Some((samples, series_estimated)) = series.get_mut(id.as_str()) {
                    samples[index] = Some(wh);
                    *series_estimated |= estimated;
                }
            }
        }
        series
    }

    pub(crate) fn prune_temperatures(&mut self, now: i64) {
        let last = now.div_euclid(300);
        self.temperatures.retain(|_, samples| {
            samples.retain(|bucket, _| (last - TEMPERATURE_RETENTION_BUCKETS as i64 + 1..=last).contains(bucket));
            !samples.is_empty()
        });
    }

    /// Equal weight for each sensor that supplied a sample in a bucket.
    /// Current room assignments apply to the retained sensor history.
    pub(crate) fn room_series(&self, name: &str, settings: &FritzSettings, metric: Metric, first: i64, buckets: usize) -> Vec<Option<f64>> {
        let last = first + buckets as i64 - 1;
        let mut totals = vec![(0.0, 0usize); buckets];
        let sources: Box<dyn Iterator<Item = (&String, &BTreeMap<i64, f64>)> + '_> = if metric == Metric::Temperature {
            Box::new(self.temperatures.iter())
        } else {
            Box::new(self.device_samples.iter().filter_map(|(id, metrics)| metrics.get(&metric).map(|samples| (id, samples))))
        };
        for (id, samples) in sources {
            let identity = DeviceId::parse(id);
            if matches!(identity.provider, crate::device::Provider::Fritz | crate::device::Provider::Tasmota | crate::device::Provider::Kasa | crate::device::Provider::GenericHttp | crate::device::Provider::HomeAssistant | crate::device::Provider::Mqtt)
                && !settings.ains.iter().any(|selected| DeviceId::parse(selected) == identity) { continue; }
            let assigned = settings.device_group_assignments.get(id)
                .filter(|group| settings.device_groups.contains(group))
                .map(String::as_str).unwrap_or_default();
            if assigned != name { continue; }
            for (&bucket, &value) in samples.range(first..=last) {
                if !value.is_finite() { continue; }
                let (sum, count) = &mut totals[(bucket - first) as usize];
                *sum += if metric == Metric::Noise { 10_f64.powf(value / 10.0) } else { value };
                *count += 1;
            }
        }
        totals.into_iter().map(|(sum, count)| (count > 0).then(|| {
            let mean = sum / count as f64;
            if metric == Metric::Noise { 10.0 * mean.log10() } else { mean }
        })).collect()
    }

    pub(crate) fn clear_observation(&mut self) {
        self.previous = None;
    }

    /// Recover available simultaneous FRITZ power samples only where live
    /// observations cannot cover a gap. Do not retain time series or add an
    /// interval twice. Tasmota daily counters do not supply this power series.
    pub(crate) fn recover_flow_history(
        &mut self,
        readings: &[FritzReading],
        histories: &[FritzNativeHistory],
        inputs: &HashSet<DeviceId>,
        parents: &BTreeMap<String, String>,
        interval: u32,
        at: DateTime<Local>,
    ) {
        let previous = self.previous.as_ref();
        if previous.is_some_and(|sample| {
            let elapsed = (at - sample.at).num_milliseconds();
            elapsed > 0 && elapsed <= i64::from(interval.max(30)) * 3000
        }) {
            return;
        }
        let meters: HashSet<_> = readings.iter()
            .filter(|reading| reading.measured_power().is_some())
            .map(FritzReading::identity).collect();
        if !inputs.iter().all(|id| meters.contains(id))
            || inputs.is_empty() || !meters.iter().any(|id| !inputs.contains(id)) {
            return;
        }
        let mut by_time: BTreeMap<i64, HashMap<DeviceId, f64>> = BTreeMap::new();
        for meter in &meters {
            let Some(history) = histories.iter().find(|history| DeviceId::parse(&history.ain) == *meter) else { return; };
            if history.power_history.is_empty() { return; }
            for &(timestamp, watts) in &history.power_history {
                by_time.entry(timestamp).or_default().insert(meter.clone(), watts);
            }
            if history.power_history.iter().any(|(_, watts)| *watts < 0.0) {
                self.signed_meters.insert(meter.as_str().to_owned());
            }
        }
        let signed = &self.signed_meters;
        let mut last: Option<(i64, f64)> = None;
        for (timestamp, samples) in by_time {
            if timestamp > at.timestamp() || samples.len() != meters.len() {
                last = None;
                continue;
            }
            let raw = samples.into_iter().map(|(id, watts)| {
                let value = if inputs.contains(&id) && signed.contains(id.as_str()) {
                    (-watts).max(0.0)
                } else {
                    watts.abs()
                };
                (id, value)
            }).collect();
            let net = crate::energy::subtract_child_values(&raw, parents, inputs, |a, b| a - b)
                .iter().map(|(id, watts)| if inputs.contains(id) { -*watts } else { *watts }).sum::<f64>();
            if let Some((start, start_net)) = last.replace((timestamp, net)) {
                if timestamp - start != 10 { continue; }
                if previous.is_some_and(|sample| start < sample.at.timestamp()) { continue; }
                let Some(start_at) = DateTime::from_timestamp(start, 0).map(|time| time.with_timezone(&Local)) else { continue; };
                let Some(end_at) = DateTime::from_timestamp(timestamp, 0).map(|time| time.with_timezone(&Local)) else { continue; };
                for segment in segments(start_at, end_at) {
                    let flow = self.flows.entry(segment.key.clone()).or_default();
                    if flow.parents != *parents { *flow = FlowDay { parents: parents.clone(), ..Default::default() }; }
                    // Old totals have an unknown integration boundary. Never
                    // backfill over them; resume once a new endpoint is known.
                    if flow.flow_valid && flow.covered_until.is_none() { continue; }
                    if flow.covered_until.is_some_and(|end| start < end) { continue; }
                    let (import, surplus) = segment.directional_wh(start_net, net);
                    flow.import_wh += import;
                    flow.surplus_wh += surplus;
                    flow.flow_valid = true;
                    flow.covered_until = Some(segment.end_unix);
                }
            }
        }
    }

    pub(crate) fn observe(&mut self, readings: &[FritzReading], inputs: &HashSet<DeviceId>, parents: &BTreeMap<String, String>, interval: u32, at: DateTime<Local>, battery_capacity_kwh: Option<f64>, battery_max_charge_percent: u8, battery_max_discharge_percent: u8, battery_cycle_life: u32) {
        let watts: HashMap<DeviceId, Watts> = readings.iter().filter_map(|r| r.measured_power().map(|watts| (r.identity(), watts))).collect();
        for (id, value) in &watts {
            if value.0 < 0 { self.signed_meters.insert(id.as_str().to_owned()); }
        }
        let signed_meters = &self.signed_meters;
        let generation = |id: &str, value: i64| {
            if signed_meters.contains(id) { value.saturating_neg().max(0) as f64 }
            else { value.unsigned_abs() as f64 }
        };
        let attributed = |samples: &HashMap<DeviceId, Watts>| {
            let raw = samples.iter().map(|(id, value)| {
                let magnitude = if inputs.contains(id) { generation(id.as_str(), value.0) } else { value.0.unsigned_abs() as f64 };
                (id.clone(), magnitude)
            }).collect();
            crate::energy::subtract_child_values(&raw, parents, inputs, |a, b| a - b)
        };
        let current = attributed(&watts);
        let input_total = current.iter().filter(|(id, _)| inputs.contains(*id)).map(|(_, value)| value).sum::<f64>();
        let output_total = current.iter().filter(|(id, _)| !inputs.contains(*id)).map(|(_, value)| value).sum::<f64>();
        let mut battery_power_w = 0.0;
        let mut battery_sample = None;
        if let Some(capacity) = battery_capacity_kwh {
            // Positive net power is solar surplus; negative is household deficit.
            if inputs.iter().all(|id| watts.contains_key(id)) && watts.keys().any(|id| !inputs.contains(id)) {
            let step = self.battery.observe(input_total - output_total, capacity,
                battery_max_charge_percent, battery_max_discharge_percent,
                battery_cycle_life, at);
            battery_power_w = step.power_w;
            battery_sample = Some(step);
            } else {
                self.battery.pause();
            }
        } else {
            self.battery.pause();
        }
        let flow = self.flows.entry(at.date_naive().to_string()).or_default();
        if flow.parents != *parents { *flow = FlowDay { parents: parents.clone(), ..Default::default() }; }
        if watts.keys().any(|id| inputs.contains(id)) {
            range_update(&mut flow.input_range, input_total as i64);
        }
        if watts.keys().any(|id| !inputs.contains(id)) {
            range_update(&mut flow.output_range, output_total as i64);
        }
        if let Some(previous) = self.previous.take() {
            let elapsed = (at - previous.at).num_milliseconds();
            if elapsed > 0 && elapsed <= i64::from(interval.max(30)) * 3000 {
                let segments = segments(previous.at, at);
                for (id, end) in &watts {
                    let Some(start) = previous.watts.get(id) else { continue; };
                    let start = start.0 as f64;
                    let end = end.0 as f64;
                    let days = self.meters.entry(id.as_str().to_owned()).or_default();
                    for segment in &segments {
                        let (positive_wh, negative_wh) = segment.directional_wh(start, end);
                        let day = days.entry(segment.key.clone()).or_default();
                        day.absolute_wh += positive_wh + negative_wh;
                        day.export_wh += negative_wh;
                    }
                }
                // Do not infer net flow across missing meters or changed roles.
                if previous.inputs == *inputs && previous.parents == *parents && previous.watts.len() == watts.len()
                    && watts.keys().all(|id| previous.watts.contains_key(id))
                    && inputs.iter().all(|id| watts.contains_key(id))
                    && watts.keys().any(|id| !inputs.contains(id)) {
                    let net = |samples: &HashMap<DeviceId, f64>| samples.iter().map(|(id, value)| {
                        if inputs.contains(id) { -*value } else { *value }
                    }).sum::<f64>();
                    let start = net(&attributed(&previous.watts)) - previous.battery_power_w;
                    let end = net(&current) - battery_power_w;
                    for segment in &segments {
                        let (positive_wh, negative_wh) = segment.directional_wh(start, end);
                        let flow = self.flows.entry(segment.key.clone()).or_default();
                        if flow.parents != *parents { *flow = FlowDay { parents: parents.clone(), ..Default::default() }; }
                        flow.flow_valid = true;
                        flow.import_wh += positive_wh;
                        flow.surplus_wh += negative_wh;
                        flow.covered_until = Some(segment.end_unix);
                    }
                }
            }
        }
        self.previous = Some(Observation { at, watts, inputs: inputs.clone(), parents: parents.clone(), battery_power_w });
        // Write history only after the power-attribution closures have released
        // their immutable borrows of the ledger.
        if let Some(step) = battery_sample {
            self.observe_device_values(crate::device_graph::CURRENT_POWER_KEY, vec![
                (Metric::BatteryLevel, Some(step.level_percent)),
                (Metric::BatteryPower, Some(step.power_w)),
                (Metric::BatteryHealth, Some(step.health_percent)),
                (Metric::BatteryCycles, Some(step.equivalent_cycles)),
                (Metric::BatteryStatus, Some(step.status)),
            ], at.timestamp());
        }
        self.prune(at.date_naive(), i64::from(MAX_RETENTION_MINUTES / 1440), inputs);
    }


    pub(crate) fn battery_values(&self) -> crate::device_graph::Values {
        if !self.battery.initialized { return Vec::new(); }
        let step = self.battery.last_step;
        vec![
            (Metric::BatteryLevel, Some(step.level_percent)),
            (Metric::BatteryPower, Some(step.power_w)),
            (Metric::BatteryHealth, Some(step.health_percent)),
            (Metric::BatteryCycles, Some(step.equivalent_cycles)),
            (Metric::BatteryStatus, Some(step.status)),
        ]
    }

    /// Set the simulated charge level once, within the configured limits.
    pub(crate) fn set_battery_level(&mut self, percent: f64, settings: &FritzSettings) -> Result<(), String> {
        let capacity = settings.battery_capacity_kwh.trim().parse::<f64>().ok()
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or("Battery simulation is disabled")?;
        let (low, high) = crate::battery::level_range(settings.battery_max_charge_percent, settings.battery_max_discharge_percent);
        if !(low..=high).contains(&percent) {
            return Err(format!("Charge level must be between {low}% and {high}%"));
        }
        self.battery.set_level(percent, capacity);
        Ok(())
    }

    pub(crate) fn battery_step(&self) -> Option<crate::battery::BatteryStep> {
        self.battery.initialized.then_some(self.battery.last_step)
    }

    pub(crate) fn native_day(&mut self, id: &str, date: NaiveDate, wh: f64) {
        if wh.is_finite() && wh >= 0.0 {
            self.meters.entry(DeviceId::parse(id).into_key()).or_default()
                .entry(date.to_string()).or_default().native_wh = Some(wh);
        }
    }

    pub(crate) fn daily(&self, inputs: &HashSet<DeviceId>, parents: &BTreeMap<String, String>, selected: Option<&HashSet<String>>, today: NaiveDate)
        -> Vec<(NaiveDate, Option<f64>, Option<f64>)> {
        let selected = selected.map(crate::device::selection_ids);
        self.attributed_days(inputs, parents, today - chrono::Duration::days(6), today).into_iter().map(|(date, attributed)| {
            let (mut input, mut output) = (None, None);
            for (id, (wh, _)) in attributed {
                if selected.as_ref().is_some_and(|ids| !ids.contains(&id)) { continue; }
                let total = if inputs.contains(&id) { &mut input } else { &mut output };
                *total = Some(total.unwrap_or(0.0) + wh);
            }
            (date, input, output)
        }).collect()
    }

    fn attributed_days(&self, inputs: &HashSet<DeviceId>, parents: &BTreeMap<String, String>, first: NaiveDate, last: NaiveDate)
        -> Vec<(NaiveDate, HashMap<DeviceId, (f64, bool)>)> {
        let meters: Vec<_> = self.meters.iter().map(|(id, days)| {
            (id, DeviceId::parse(id), days)
        }).collect();
        (0..=last.signed_duration_since(first).num_days()).map(|offset| {
            let date = first + chrono::Duration::days(offset);
            let key = date.to_string();
            let raw = meters.iter().filter_map(|(id, identity, days)| {
                let day = days.get(&key)?;
                let wh = day.native_wh.unwrap_or_else(|| if inputs.contains(identity) && self.signed_meters.contains(*id) { day.export_wh } else { day.absolute_wh });
                Some((identity.clone(), (wh, day.native_wh.is_none())))
            }).collect();
            (date, crate::energy::subtract_child_values(&raw, parents, inputs,
                |(parent, parent_estimated), (child, child_estimated)| (parent - child, parent_estimated || child_estimated)))
        }).collect()
    }

    /// Older days in the rolling solar heatmap, excluding the shared seven-day snapshot.
    pub(crate) fn older_solar(&self, inputs: &HashSet<DeviceId>, parents: &BTreeMap<String, String>, today: NaiveDate)
        -> BTreeMap<NaiveDate, f64> {
        let first = today - chrono::Duration::days(SOLAR_HEATMAP_DAYS - 1);
        let last = today - chrono::Duration::days(7);
        if inputs.is_empty() { return BTreeMap::new(); }
        self.attributed_days(inputs, parents, first, last).into_iter().filter_map(|(date, attributed)| {
            let mut values = attributed.into_iter().filter_map(|(id, (wh, _))| inputs.contains(&id).then_some(wh));
            let total = values.next().map(|first| values.fold(first, |sum, wh| sum + wh))?;
            (total.is_finite() && total >= 0.0).then_some((date, total))
        }).collect()
    }

    /// Attribute parent/child energy before grouping, including across rooms.
    pub(crate) fn daily_groups(&self, inputs: &HashSet<DeviceId>, parents: &BTreeMap<String, String>,
        groups: &[(String, HashSet<DeviceId>)], today: NaiveDate)
        -> Vec<(String, Vec<(NaiveDate, Option<f64>, Option<f64>)>)> {
        if groups.is_empty() { return Vec::new(); }
        let days = self.attributed_days(inputs, parents, today - chrono::Duration::days(6), today);
        groups.iter().map(|(name, members)| {
            let history = days.iter().map(|(date, attributed)| {
                let (mut input, mut output) = (None, None);
                for (id, (wh, _)) in attributed {
                    if !members.contains(id) { continue; }
                    let total = if inputs.contains(id) { &mut input } else { &mut output };
                    *total = Some(total.unwrap_or(0.0) + *wh);
                }
                (*date, input, output)
            }).collect();
            (name.clone(), history)
        }).collect()
    }

    pub(crate) fn flow(&self, today: NaiveDate, surplus: bool, parents: &BTreeMap<String, String>) -> BTreeMap<NaiveDate, f64> {
        (0..SOLAR_HEATMAP_DAYS).filter_map(|offset| {
            let date = today - chrono::Duration::days(offset);
            let flow = self.flows.get(&date.to_string())?;
            if !flow.flow_valid || flow.parents != *parents { return None; }
            Some((date, if surplus { flow.surplus_wh } else { flow.import_wh }))
        }).collect()
    }

    pub(crate) fn ranges(&self, today: NaiveDate, parents: &BTreeMap<String, String>) -> (Option<(i64, i64)>, Option<(i64, i64)>) {
        self.flows.get(&today.to_string()).filter(|day| day.parents == *parents).map(|day| (day.output_range, day.input_range)).unwrap_or_default()
    }

    /// Keep a full solar heatmap independently of the configurable retention period.
    pub(crate) fn prune_to_retention(&mut self, today: NaiveDate, minutes: u32, inputs: &HashSet<DeviceId>) {
        self.prune(today, i64::from(clamp_retention_minutes(minutes).div_ceil(1440)), inputs);
        let now = chrono::Utc::now().timestamp();
        self.prune_temperatures(now);
        self.prune_device_samples(now);
    }

    fn prune(&mut self, today: NaiveDate, days: i64, inputs: &HashSet<DeviceId>) {
        let days = days.clamp(1, i64::from(MAX_RETENTION_MINUTES / 1440));
        let first = (today - chrono::Duration::days(days - 1)).to_string();
        let solar_first = (today - chrono::Duration::days(days.max(SOLAR_HEATMAP_DAYS) - 1)).to_string();
        let last = today.to_string();
        self.meters.retain(|id, records| {
            let cutoff = if inputs.contains(&DeviceId::parse(id)) { &solar_first } else { &first };
            records.retain(|date, _| date >= cutoff && date <= &last);
            !records.is_empty()
        });
        self.flows.retain(|date, _| date >= &solar_first && date <= &last);
    }
}
