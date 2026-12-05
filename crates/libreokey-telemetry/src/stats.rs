//! Internal numerical statistics and validation helpers shared across telemetry modules.

use crate::error::TelemetryError;

/// Numerically stable Welford online mean and variance accumulator.
#[derive(Debug, Clone, Default)]
pub(crate) struct WelfordState {
    count: u64,
    mean: f64,
    m2: f64,
}

impl WelfordState {
    /// Creates an empty accumulator.
    pub(crate) const fn new() -> Self {
        Self {
            count: 0,
            mean: 0.0,
            m2: 0.0,
        }
    }

    /// Incorporates a single finite observation.
    pub(crate) fn push(&mut self, value: f64) {
        self.count += 1;
        let delta = value - self.mean;
        self.mean += delta / (self.count as f64);
        let delta2 = value - self.mean;
        self.m2 += delta * delta2;
    }

    /// Returns the number of pushed observations.
    pub(crate) const fn count(&self) -> u64 {
        self.count
    }

    /// Returns the arithmetic mean, or `0.0` when empty.
    pub(crate) const fn mean(&self) -> f64 {
        self.mean
    }

    /// Returns the population standard deviation, or `0.0` when fewer than 2 observations exist.
    pub(crate) fn population_stddev(&self) -> f64 {
        if self.count < 2 {
            return 0.0;
        }
        let variance = (self.m2 / (self.count as f64)).max(0.0);
        variance.sqrt()
    }
}

/// Computes Shannon entropy in bits (`log2`) for a histogram with known `total`.
pub(crate) fn shannon_entropy_bits(counts: impl IntoIterator<Item = u32>, total: u32) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let total_f = f64::from(total);
    let mut entropy = 0.0;
    for count in counts {
        if count > 0 {
            let p = f64::from(count) / total_f;
            entropy -= p * p.log2();
        }
    }
    // Eliminate negative zero from floating-point rounding.
    if entropy <= 0.0 { 0.0 } else { entropy }
}

/// Validates that an identifier is non-empty and free of whitespace or control characters.
pub(crate) fn validate_non_empty_id(kind: &'static str, raw: &str) -> Result<(), TelemetryError> {
    if raw.is_empty() || raw.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err(TelemetryError::InvalidIdentifier {
            kind,
            value: raw.to_owned(),
        });
    }
    Ok(())
}

/// Validates that a float is finite (`!is_nan() && !is_infinite()`).
pub(crate) fn validate_finite(field: &str, value: f64) -> Result<(), TelemetryError> {
    if !value.is_finite() {
        return Err(TelemetryError::NonFiniteFloat {
            field: field.to_owned(),
            value,
        });
    }
    Ok(())
}

/// Validates that a float is finite and `>= 0.0`.
pub(crate) fn validate_non_negative(field: &str, value: f64) -> Result<(), TelemetryError> {
    validate_finite(field, value)?;
    if value < 0.0 {
        return Err(TelemetryError::NegativeFloat {
            field: field.to_owned(),
            value,
        });
    }
    Ok(())
}

/// Validates that a float is finite and within `[min, max]`.
pub(crate) fn validate_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), TelemetryError> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(TelemetryError::FloatOutOfRange {
            field: field.to_owned(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

/// Validates that a float is a finite ratio in `[0.0, 1.0]`.
pub(crate) fn validate_ratio(field: &str, value: f64) -> Result<(), TelemetryError> {
    validate_range(field, value, 0.0, 1.0)
}
