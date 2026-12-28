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
        let padding = minimum_step.max(max.abs() * 0.01) * 2.0;
        min -= padding;
        max += padding;
    } else {
        let padding = span * 0.015;
        if min < 0.0 || !include_zero { min -= padding; }
        if max > 0.0 { max += padding; }
    }

    (min, max)
}
