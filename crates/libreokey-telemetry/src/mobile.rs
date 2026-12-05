//! Android / mobile touch coordinate and timing entropy summary.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::TelemetryError;
use crate::stats::{
    WelfordState, shannon_entropy_bits, validate_non_negative, validate_range, validate_ratio,
};

/// Resolution per axis of the 2D normalized grid used for [`MobileTouchSummary::spatial_entropy_bits`].
const SPATIAL_GRID_DIM: u16 = 64;

/// Resolution per axis used for exact-coordinate repeat detection (0.1% viewport granularity).
const EXACT_COORD_GRID_DIM: u16 = 1000;

/// Bucket width in milliseconds used for inter-tap timing Shannon entropy.
const INTER_TAP_BUCKET_MS: u64 = 50;

/// Ephemeral client-local touch observation captured on mobile devices.
///
/// Coordinates are normalized to `[0.0, 1.0]` viewport fractions so raw screen resolutions and
/// display metrics are never exposed or fingerprinted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchEventSample {
    /// Horizontal touch coordinate normalized to `[0.0, 1.0]`.
    pub x_norm: f32,
    /// Vertical touch coordinate normalized to `[0.0, 1.0]`.
    pub y_norm: f32,
    /// Monotonic tap timestamp in milliseconds.
    pub t_ms: u64,
    /// Contact duration between touch-down and touch-up in milliseconds.
    pub contact_duration_ms: u16,
    /// Optional normalized contact pressure when reported by the platform.
    pub pressure: Option<f32>,
}

impl TouchEventSample {
    /// Creates a new [`TouchEventSample`].
    pub const fn new(
        x_norm: f32,
        y_norm: f32,
        t_ms: u64,
        contact_duration_ms: u16,
        pressure: Option<f32>,
    ) -> Self {
        Self {
            x_norm,
            y_norm,
            t_ms,
            contact_duration_ms,
            pressure,
        }
    }
}

/// Compact statistical digest of mobile touch spatial and temporal entropy.
///
/// Autoclickers typically repeat identical quantized coordinates (`spatial_entropy_bits == 0.0`,
/// `exact_repeat_coord_ratio ~ 1.0`) at rigid intervals (`inter_tap_interval_stddev_ms ~ 0.0`),
/// whereas human thumb touches scatter across cells and vary naturally in cadence and duration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MobileTouchSummary {
    /// Number of valid touch taps summarized (must be `>= 1`).
    pub tap_count: u32,
    /// 2D normalized grid Shannon entropy in bits (`>= 0.0`).
    pub spatial_entropy_bits: f64,
    /// Mean interval between consecutive taps in milliseconds (`>= 0.0`).
    pub inter_tap_interval_mean_ms: f64,
    /// Population standard deviation of consecutive inter-tap intervals in milliseconds (`>= 0.0`).
    pub inter_tap_interval_stddev_ms: f64,
    /// Shannon entropy (in bits) of bucketed inter-tap intervals (`>= 0.0`).
    pub inter_tap_entropy_bits: f64,
    /// Mean touch contact duration in milliseconds (`>= 0.0`).
    pub contact_duration_mean_ms: f64,
    /// Population standard deviation of touch contact durations in milliseconds (`>= 0.0`).
    pub contact_duration_stddev_ms: f64,
    /// Fraction of taps landing on a quantized coordinate hit more than once (`0.0..=1.0`).
    pub exact_repeat_coord_ratio: f64,
}

impl MobileTouchSummary {
    /// Validates all floating-point bounds and sample-count invariants.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        if self.tap_count == 0 {
            return Err(TelemetryError::ZeroSamples {
                field: "mobile.tap_count",
            });
        }
        validate_non_negative("mobile.spatial_entropy_bits", self.spatial_entropy_bits)?;
        validate_non_negative(
            "mobile.inter_tap_interval_mean_ms",
            self.inter_tap_interval_mean_ms,
        )?;
        validate_non_negative(
            "mobile.inter_tap_interval_stddev_ms",
            self.inter_tap_interval_stddev_ms,
        )?;
        validate_non_negative("mobile.inter_tap_entropy_bits", self.inter_tap_entropy_bits)?;
        validate_non_negative(
            "mobile.contact_duration_mean_ms",
            self.contact_duration_mean_ms,
        )?;
        validate_non_negative(
            "mobile.contact_duration_stddev_ms",
            self.contact_duration_stddev_ms,
        )?;
        validate_ratio(
            "mobile.exact_repeat_coord_ratio",
            self.exact_repeat_coord_ratio,
        )?;
        Ok(())
    }
}

/// Pure deterministic client-local aggregator for normalized mobile touch samples.
#[derive(Debug, Clone, Default)]
pub struct MobileTouchAccumulator {
    tap_count: u32,
    spatial_cells: BTreeMap<(u16, u16), u32>,
    exact_coords: BTreeMap<(u16, u16), u32>,
    last_tap_t_ms: Option<u64>,
    inter_tap_stats: WelfordState,
    inter_tap_buckets: BTreeMap<u64, u32>,
    inter_tap_count: u32,
    contact_duration_stats: WelfordState,
}

impl MobileTouchAccumulator {
    /// Creates an empty [`MobileTouchAccumulator`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates and records a normalized [`TouchEventSample`].
    ///
    /// Rejects non-finite or out-of-range coordinates (`x_norm`, `y_norm` outside `[0.0, 1.0]`)
    /// and non-finite or negative `pressure` values.
    pub fn try_record_tap(&mut self, sample: TouchEventSample) -> Result<(), TelemetryError> {
        validate_range("touch.x_norm", f64::from(sample.x_norm), 0.0, 1.0)?;
        validate_range("touch.y_norm", f64::from(sample.y_norm), 0.0, 1.0)?;
        if let Some(pressure) = sample.pressure {
            validate_non_negative("touch.pressure", f64::from(pressure))?;
        }

        if self.tap_count == u32::MAX {
            return Ok(());
        }

        self.tap_count += 1;

        let spatial_cell = (
            quantize_norm(sample.x_norm, SPATIAL_GRID_DIM),
            quantize_norm(sample.y_norm, SPATIAL_GRID_DIM),
        );
        *self.spatial_cells.entry(spatial_cell).or_insert(0) += 1;

        let exact_cell = (
            quantize_norm(sample.x_norm, EXACT_COORD_GRID_DIM),
            quantize_norm(sample.y_norm, EXACT_COORD_GRID_DIM),
        );
        *self.exact_coords.entry(exact_cell).or_insert(0) += 1;

        if let Some(prev_t_ms) = self.last_tap_t_ms {
            if sample.t_ms >= prev_t_ms {
                let dt_ms = sample.t_ms - prev_t_ms;
                self.inter_tap_stats.push(dt_ms as f64);
                let bucket = dt_ms / INTER_TAP_BUCKET_MS;
                *self.inter_tap_buckets.entry(bucket).or_insert(0) += 1;
                self.inter_tap_count = self.inter_tap_count.saturating_add(1);
                self.last_tap_t_ms = Some(sample.t_ms);
            }
        } else {
            self.last_tap_t_ms = Some(sample.t_ms);
        }

        self.contact_duration_stats
            .push(f64::from(sample.contact_duration_ms));

        Ok(())
    }

    /// Records a [`TouchEventSample`], silently ignoring samples with non-finite or out-of-range
    /// coordinates.
    pub fn record_tap(&mut self, sample: TouchEventSample) {
        let _ = self.try_record_tap(sample);
    }

    /// Returns the number of accepted taps currently aggregated.
    pub const fn tap_count(&self) -> u32 {
        self.tap_count
    }

    /// Returns `true` when no valid taps have been recorded yet.
    pub const fn is_empty(&self) -> bool {
        self.tap_count == 0
    }

    /// Resets the accumulator for the next telemetry window.
    pub fn clear(&mut self) {
        self.tap_count = 0;
        self.spatial_cells.clear();
        self.exact_coords.clear();
        self.last_tap_t_ms = None;
        self.inter_tap_stats = WelfordState::new();
        self.inter_tap_buckets.clear();
        self.inter_tap_count = 0;
        self.contact_duration_stats = WelfordState::new();
    }

    /// Produces a [`MobileTouchSummary`], or `None` if no valid taps were recorded.
    pub fn summarize(&self) -> Option<MobileTouchSummary> {
        if self.tap_count == 0 {
            return None;
        }

        let spatial_entropy_bits =
            shannon_entropy_bits(self.spatial_cells.values().copied(), self.tap_count);

        let inter_tap_entropy_bits = if self.inter_tap_count > 0 {
            shannon_entropy_bits(
                self.inter_tap_buckets.values().copied(),
                self.inter_tap_count,
            )
        } else {
            0.0
        };

        let repeated_taps: u32 = self
            .exact_coords
            .values()
            .copied()
            .filter(|&count| count > 1)
            .sum();
        let exact_repeat_coord_ratio =
            (f64::from(repeated_taps) / f64::from(self.tap_count)).clamp(0.0, 1.0);

        Some(MobileTouchSummary {
            tap_count: self.tap_count,
            spatial_entropy_bits,
            inter_tap_interval_mean_ms: self.inter_tap_stats.mean().max(0.0),
            inter_tap_interval_stddev_ms: self.inter_tap_stats.population_stddev().max(0.0),
            inter_tap_entropy_bits,
            contact_duration_mean_ms: self.contact_duration_stats.mean().max(0.0),
            contact_duration_stddev_ms: self.contact_duration_stats.population_stddev().max(0.0),
            exact_repeat_coord_ratio,
        })
    }
}

/// Quantizes a normalized coordinate in `[0.0, 1.0]` onto a `0..dim` grid cell.
fn quantize_norm(norm: f32, dim: u16) -> u16 {
    let clamped = f64::from(norm).clamp(0.0, 1.0);
    let cell = (clamped * f64::from(dim)).floor() as u16;
    cell.min(dim - 1)
}
