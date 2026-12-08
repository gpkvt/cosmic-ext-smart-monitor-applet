//! Energy accounting shared independently of COSMIC widgets.
use crate::device::DeviceId;
use crate::fritz::{FritzReading, FritzSettings};
use std::collections::HashSet;

pub(crate) fn input_display_power_w(power_w: i64) -> i64 {
    power_w.saturating_abs()
}

pub(crate) fn signed_device_power(power_w: i64, is_input: bool) -> i64 {
    if is_input { -power_w.saturating_abs() } else { power_w }
}

/// Integrate the positive portion of a linear power interval in watt-hours.
pub(crate) fn positive_net_wh(start: f64, end: f64, hours: f64) -> f64 {
    if start >= 0.0 && end >= 0.0 {
        (start + end) * 0.5 * hours
    } else if start <= 0.0 && end <= 0.0 {
        0.0
    } else {
        let positive = start.max(end);
        positive * 0.5 * hours * positive / (start - end).abs()
    }
}

/// Return yesterday's and today's available daily input or output totals.
pub(crate) fn energy_for_calendar_days(
    history: &[(chrono::NaiveDate, Option<f64>, Option<f64>)],
    today: chrono::NaiveDate,
    input_energy: bool,
) -> (Option<f64>, Option<f64>) {
    let yesterday = today.pred_opt();
    let energy_for_date = |date| {
        history
            .iter()
            .find(|(day, _, _)| Some(*day) == date)
            .and_then(|(_, input, output)| if input_energy { *input } else { *output })
    };
    (energy_for_date(yesterday), energy_for_date(Some(today)))
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EnergyFlow {
    pub(crate) consumption_w: i64,
    pub(crate) solar_generation_w: i64,
    pub(crate) solar_to_home_w: i64,
    pub(crate) grid_import_w: i64,
    pub(crate) grid_export_w: i64,
}

/// Aggregate live measured power once, retaining availability independently of zero.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct LivePower {
    pub(crate) output_w: i64,
    pub(crate) input_w: i64,
    pub(crate) has_output: bool,
    pub(crate) has_input: bool,
}

impl LivePower {
    pub(crate) fn from_readings(readings: &[FritzReading], inputs: &HashSet<DeviceId>) -> Self {
        let mut totals = Self::default();
        for reading in readings {
            let Some(watts) = reading.measured_power() else { continue };
            if inputs.contains(&reading.identity()) {
                totals.has_input = true;
                totals.input_w = totals.input_w.saturating_add(signed_device_power(watts.0, true));
            } else {
                totals.has_output = true;
                totals.output_w = totals.output_w.saturating_add(watts.0);
            }
        }
        totals
    }

    pub(crate) fn flow(self) -> Option<EnergyFlow> {
        if !self.has_input || !self.has_output { return None; }
        let consumption_w = self.output_w.max(0);
        let solar_generation_w = self.input_w.saturating_neg().max(0);
        let grid_balance_w = consumption_w.saturating_sub(solar_generation_w);
        Some(EnergyFlow {
            consumption_w,
            solar_generation_w,
            solar_to_home_w: consumption_w.min(solar_generation_w),
            grid_import_w: grid_balance_w.max(0),
            grid_export_w: grid_balance_w.saturating_neg().max(0),
        })
    }
}

pub(crate) fn energy_input_output_ratio_percent(input_wh: Option<f64>, output_wh: Option<f64>) -> Option<f64> {
    let input = input_wh.filter(|value| value.is_finite())?;
    let output = output_wh.filter(|value| value.is_finite() && *value > 0.0)?;
    Some(input / output * 100.0)
}

/// Device roles are saved independently of reachability. A configured input
/// keeps the solar UI visible when its readings are temporarily unavailable.
pub(crate) fn has_input_device(settings: &FritzSettings) -> bool {
    !settings.input_ains.is_empty()
}

