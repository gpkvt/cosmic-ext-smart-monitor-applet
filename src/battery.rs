//! Configurable simulated household battery storage.
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct BatterySimulation {
    #[serde(default)]
    pub(crate) level_kwh: f64,
    #[serde(default)]
    pub(crate) throughput_kwh: f64,
    #[serde(default)]
    pub(crate) last_at: Option<i64>,
    #[serde(default)]
    pub(crate) last_net_w: Option<f64>,
    #[serde(default)]
    pub(crate) initialized: bool,
    #[serde(default)]
    pub(crate) last_step: BatteryStep,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct BatteryStep {
    /// Positive values discharge into the household; negative values charge.
    pub(crate) power_w: f64,
    pub(crate) level_percent: f64,
    pub(crate) health_percent: f64,
    pub(crate) equivalent_cycles: f64,
    pub(crate) status: f64,
}

/// Lowest and highest charge level, in percent, that the limits permit.
pub(crate) fn level_range(max_charge_percent: u8, max_discharge_percent: u8) -> (f64, f64) {
    let limit = f64::from(max_charge_percent.min(100));
    let reserve = 100.0 - f64::from(max_discharge_percent.min(100));
    (reserve.min(limit), limit.max(reserve))
}

impl BatterySimulation {
    /// Correct the level once. Simulation continues from here; throughput and
    /// therefore estimated health are unaffected.
    pub(crate) fn set_level(&mut self, percent: f64, capacity_kwh: f64) {
        self.level_kwh = capacity_kwh.clamp(0.1, 100_000.0) * percent / 100.0;
        // Energy from before the correction must not be added on top of it.
        self.last_at = None;
        self.last_net_w = None;
        if !self.initialized {
            self.initialized = true;
            self.last_step.health_percent = 100.0;
        }
        self.last_step.level_percent = percent;
    }

    pub(crate) fn pause(&mut self) {
        self.last_at = None;
        self.last_net_w = None;
        self.last_step.power_w = 0.0;
        self.last_step.status = 0.0;
    }

    /// net_w is solar generation minus monitored household consumption.
    /// Charging and discharging each use 95% efficiency (90.25% round trip).
    pub(crate) fn observe(
        &mut self,
        net_w: f64,
        capacity_kwh: f64,
        max_charge_percent: u8,
        max_discharge_percent: u8,
        cycle_life: u32,
        at: DateTime<Local>,
    ) -> BatteryStep {
        if !capacity_kwh.is_finite() || capacity_kwh <= 0.0 || !net_w.is_finite() {
            return BatteryStep::default();
        }
        let capacity = capacity_kwh.clamp(0.1, 100_000.0);
        let charge_limit = capacity * f64::from(max_charge_percent.min(100)) / 100.0;
        let reserve = capacity * (1.0 - f64::from(max_discharge_percent.min(100)) / 100.0);
        if !self.initialized {
            self.level_kwh = (capacity * 0.5).min(charge_limit).max(reserve);
            self.initialized = true;
        }
        self.level_kwh = self.level_kwh.clamp(reserve.min(charge_limit), charge_limit.max(reserve));
        let now = at.timestamp();
        let mut battery_power = 0.0;
        if let (Some(previous_at), Some(previous_net)) = (self.last_at, self.last_net_w) {
            let elapsed = now.saturating_sub(previous_at);
            if (1..=1800).contains(&elapsed) && previous_net.is_finite() {
                let average_net = (previous_net + net_w) / 2.0;
                let energy_kwh = average_net * elapsed as f64 / 3_600_000.0;
                if energy_kwh > 0.0 {
                    let stored = (charge_limit - self.level_kwh).max(0.0);
                    let accepted = (energy_kwh * 0.95).min(stored);
                    self.level_kwh += accepted;
                    battery_power = if accepted > 0.0 { -accepted * 3_600_000.0 / elapsed as f64 / 0.95 } else { 0.0 };
                    self.throughput_kwh += accepted;
                } else if energy_kwh < 0.0 {
                    let available = (self.level_kwh - reserve).max(0.0);
                    let delivered = ((-energy_kwh) * 0.95).min(available * 0.95);
                    self.level_kwh -= delivered / 0.95;
                    battery_power = if delivered > 0.0 { delivered * 3_600_000.0 / elapsed as f64 } else { 0.0 };
                    self.throughput_kwh += delivered / 0.95;
                }
            }
        }
        self.last_at = Some(now);
        self.last_net_w = Some(net_w);
        let cycles = self.throughput_kwh / (2.0 * capacity);
        let health = (100.0 - 20.0 * cycles / f64::from(cycle_life.max(1))).clamp(80.0, 100.0);
        let step = BatteryStep {
            power_w: battery_power,
            level_percent: (self.level_kwh / capacity * 100.0).clamp(0.0, 100.0),
            health_percent: health,
            equivalent_cycles: cycles,
            status: if battery_power < -1.0 { 1.0 } else if battery_power > 1.0 { 2.0 } else { 0.0 },
        };
        self.last_step = step;
        step
    }
}
