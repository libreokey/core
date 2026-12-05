//! Desktop mouse linearity, curvature entropy, and velocity variation summary.

use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::error::TelemetryError;
use crate::stats::{WelfordState, shannon_entropy_bits, validate_non_negative, validate_ratio};

/// Number of uniform angular bins across `(-PI, PI]` for curvature entropy (5-degree bins).
const CURVATURE_BIN_COUNT: usize = 72;

/// Minimum Euclidean segment/path length treated as actual pointer motion.
const MIN_MOTION_EPSILON: f64 = 1e-6;

/// Minimum straightness ratio required for a stroke to qualify as zero-jitter.
const ZERO_JITTER_STRAIGHTNESS_MIN: f64 = 0.999;

/// Maximum absolute heading change (radians) allowed for a stroke to qualify as zero-jitter.
const ZERO_JITTER_MAX_HEADING_DELTA_RAD: f64 = 1e-3;

/// Ephemeral client-local pointer coordinate sample captured during a desktop stroke.
///
/// Raw pointer coordinates are never persisted or sent over the network; they are immediately
/// folded into a compact [`DesktopPointerSummary`] by [`DesktopPointerAccumulator`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerPoint {
    /// Horizontal pointer position in local window or normalized coordinates.
    pub x: f32,
    /// Vertical pointer position in local window or normalized coordinates.
    pub y: f32,
    /// Monotonic sample timestamp in milliseconds.
    pub t_ms: u64,
}

impl PointerPoint {
    /// Creates a new [`PointerPoint`].
    pub const fn new(x: f32, y: f32, t_ms: u64) -> Self {
        Self { x, y, t_ms }
    }
}

/// Compact statistical digest of desktop pointer trajectories over an online match window.
///
/// Captures kinematic properties that separate human hand movement (curved trajectories,
/// micro-jitter, bell-shaped acceleration/deceleration profiles) from naive macros or bots
/// (near-`1.0` straightness, near-`0.0` curvature entropy, constant velocity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesktopPointerSummary {
    /// Number of valid non-degenerate pointer strokes summarized (must be `>= 1`).
    pub stroke_count: u32,
    /// Mean ratio of straight-line chord length to total path length (`0.0..=1.0`).
    pub mean_straightness_ratio: f64,
    /// Mean Shannon entropy (in bits) of consecutive heading-angle deltas per stroke (`>= 0.0`).
    pub mean_curvature_entropy: f64,
    /// Mean coefficient of variation (`stddev / mean`) of pointer speed per stroke (`>= 0.0`).
    pub mean_velocity_cv: f64,
    /// Fraction of strokes exhibiting virtually zero angular jitter (`0.0..=1.0`).
    pub zero_jitter_stroke_ratio: f64,
}

impl DesktopPointerSummary {
    /// Validates all floating-point bounds and sample-count invariants.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        if self.stroke_count == 0 {
            return Err(TelemetryError::ZeroSamples {
                field: "desktop.stroke_count",
            });
        }
        validate_ratio(
            "desktop.mean_straightness_ratio",
            self.mean_straightness_ratio,
        )?;
        validate_non_negative(
            "desktop.mean_curvature_entropy",
            self.mean_curvature_entropy,
        )?;
        validate_non_negative("desktop.mean_velocity_cv", self.mean_velocity_cv)?;
        validate_ratio(
            "desktop.zero_jitter_stroke_ratio",
            self.zero_jitter_stroke_ratio,
        )?;
        Ok(())
    }
}

/// Pure deterministic client-local aggregator for desktop pointer strokes.
#[derive(Debug, Clone, Default)]
pub struct DesktopPointerAccumulator {
    straightness: WelfordState,
    curvature_entropy: WelfordState,
    velocity_cv: WelfordState,
    zero_jitter_strokes: u32,
}

impl DesktopPointerAccumulator {
    /// Creates an empty [`DesktopPointerAccumulator`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Processes a single pointer stroke and folds its kinematic summary into the accumulator.
    ///
    /// Degenerate strokes (fewer than 2 points, any non-finite coordinate, or total path length
    /// `<= 1e-6`) are safely ignored without mutating accumulator state.
    pub fn record_stroke(&mut self, points: &[PointerPoint]) {
        if points.len() < 2 || self.straightness.count() >= u64::from(u32::MAX) {
            return;
        }
        if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return;
        }

        let mut path_len = 0.0_f64;
        let mut prev_heading: Option<f64> = None;
        let mut heading_bins = [0_u32; CURVATURE_BIN_COUNT];
        let mut heading_delta_count = 0_u32;
        let mut max_abs_dtheta = 0.0_f64;
        let mut speed_stats = WelfordState::new();

        for window in points.windows(2) {
            let p0 = window[0];
            let p1 = window[1];
            let dx = f64::from(p1.x) - f64::from(p0.x);
            let dy = f64::from(p1.y) - f64::from(p0.y);
            let seg_len = dx.hypot(dy);

            if p1.t_ms > p0.t_ms {
                let dt_ms = (p1.t_ms - p0.t_ms) as f64;
                speed_stats.push(seg_len / dt_ms);
            }

            if seg_len <= MIN_MOTION_EPSILON {
                continue;
            }

            path_len += seg_len;
            let heading = dy.atan2(dx);

            if let Some(prev) = prev_heading {
                let dtheta = wrap_angle_rad(heading - prev);
                max_abs_dtheta = max_abs_dtheta.max(dtheta.abs());
                let bin = quantize_angle_delta(dtheta);
                heading_bins[bin] = heading_bins[bin].saturating_add(1);
                heading_delta_count = heading_delta_count.saturating_add(1);
            }
            prev_heading = Some(heading);
        }

        if path_len <= MIN_MOTION_EPSILON {
            return;
        }

        let first = points[0];
        let last = points[points.len() - 1];
        let chord_len =
            (f64::from(last.x) - f64::from(first.x)).hypot(f64::from(last.y) - f64::from(first.y));
        let straightness_ratio = (chord_len / path_len).clamp(0.0, 1.0);

        let curvature_entropy = if heading_delta_count > 0 {
            shannon_entropy_bits(heading_bins, heading_delta_count)
        } else {
            0.0
        };

        let velocity_cv = if speed_stats.count() >= 2 && speed_stats.mean() > 1e-12 {
            (speed_stats.population_stddev() / speed_stats.mean()).max(0.0)
        } else {
            0.0
        };

        let is_zero_jitter = straightness_ratio >= ZERO_JITTER_STRAIGHTNESS_MIN
            && max_abs_dtheta < ZERO_JITTER_MAX_HEADING_DELTA_RAD;

        self.straightness.push(straightness_ratio);
        self.curvature_entropy.push(curvature_entropy);
        self.velocity_cv.push(velocity_cv);
        if is_zero_jitter {
            self.zero_jitter_strokes = self.zero_jitter_strokes.saturating_add(1);
        }
    }

    /// Returns the number of accepted strokes currently aggregated.
    pub fn stroke_count(&self) -> u32 {
        u32::try_from(self.straightness.count()).unwrap_or(u32::MAX)
    }

    /// Returns `true` when no valid strokes have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.straightness.count() == 0
    }

    /// Resets the accumulator for the next telemetry window.
    pub fn clear(&mut self) {
        self.straightness = WelfordState::new();
        self.curvature_entropy = WelfordState::new();
        self.velocity_cv = WelfordState::new();
        self.zero_jitter_strokes = 0;
    }

    /// Produces a [`DesktopPointerSummary`], or `None` if no valid strokes were recorded.
    pub fn summarize(&self) -> Option<DesktopPointerSummary> {
        let count = self.stroke_count();
        if count == 0 {
            return None;
        }

        Some(DesktopPointerSummary {
            stroke_count: count,
            mean_straightness_ratio: self.straightness.mean().clamp(0.0, 1.0),
            mean_curvature_entropy: self.curvature_entropy.mean().max(0.0),
            mean_velocity_cv: self.velocity_cv.mean().max(0.0),
            zero_jitter_stroke_ratio: (f64::from(self.zero_jitter_strokes) / f64::from(count))
                .clamp(0.0, 1.0),
        })
    }
}

/// Wraps an angle difference in radians into `(-PI, PI]`.
fn wrap_angle_rad(mut delta: f64) -> f64 {
    while delta > PI {
        delta -= TAU;
    }
    while delta <= -PI {
        delta += TAU;
    }
    delta
}

/// Maps an angle delta in `(-PI, PI]` into a deterministic bin index in `0..CURVATURE_BIN_COUNT`.
fn quantize_angle_delta(dtheta: f64) -> usize {
    let normalized = ((dtheta + PI) / TAU).clamp(0.0, 1.0);
    let idx = (normalized * (CURVATURE_BIN_COUNT as f64)).floor() as usize;
    idx.min(CURVATURE_BIN_COUNT - 1)
}
