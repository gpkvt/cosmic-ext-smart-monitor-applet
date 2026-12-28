//! Shared numeric scaling for graph axes.

/// Returns readable axis bounds with four evenly spaced grid intervals.
pub(super) fn bounds(min: f64, max: f64, include_zero: bool, minimum_step: f64) -> (f64, f64) {
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0);
    }

    let (mut min, mut max) = if min <= max { (min, max) } else { (max, min) };
    if include_zero {
        min = min.min(0.0);
        max = max.max(0.0);
    }

    let span = max - min;
    if span <= f64::EPSILON {
        let padding = minimum_step.max(max.abs() * 0.05);
        min -= padding;
        max += padding;
    } else if !include_zero {
        let padding = span * 0.04;
        min -= padding;
        max += padding;
    }

    let raw_step = ((max - min) / 4.0).max(minimum_step);
    let magnitude = 10.0_f64.powf(raw_step.log10().floor());
    let normalized = raw_step / magnitude;
    let nice = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .find(|step| normalized <= *step)
        .unwrap_or(10.0);
    let step = (nice * magnitude).max(minimum_step);
    let low = (min / step).floor() * step;
    let high = (max / step).ceil() * step;

    if high > low { (low, high) } else { (low, low + 4.0 * step) }
}
