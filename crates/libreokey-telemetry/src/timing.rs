//! Move timing distribution summary and numerically stable client-local accumulator.

use serde::{Deserialize, Serialize};

use crate::error::TelemetryError;
use crate::stats::{WelfordState, validate_non_negative, validate_range};

/// Default threshold (in milliseconds) below which a move is counted as suspiciously fast.
pub const DEFAULT_FAST_MOVE_THRESHOLD_MS: u32 = 250;

/// Ephemeral client-local timing observation for a single player move.
///
/// Raw samples are aggregated locally by [`MoveTimingAccumulator`] into a compact
/// [`MoveTimingSummary`] and are never transmitted over the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTimingSample {
    /// Monotonic turn sequence number within the online match.
    pub turn_seq: u64,
    /// Elapsed think time in milliseconds between turn start and action submission.
    pub think_time_ms: u32,
    /// High-level action category (e.g. `"draw_stock"`, `"discard"`, `"open_meld"`).
    pub action_kind: String,
}

impl MoveTimingSample {
    /// Creates a new client-local [`MoveTimingSample`].
    pub fn new(turn_seq: u64, think_time_ms: u32, action_kind: impl Into<String>) -> Self {
        Self {
            turn_seq,
            think_time_ms,
            action_kind: action_kind.into(),
        }
    }
}

/// Compact statistical digest of move think times over an online match turn window.
///
/// Consumed by server-side bot detection (`server#8`) to identify inhumanly constant timing
/// (`stddev_ms` approaching `0.0`) or bursts of sub-human reaction speeds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoveTimingSummary {
    /// Number of moves aggregated into this summary (must be `>= 1`).
    pub sample_count: u32,
    /// Shortest observed think time in milliseconds.
    pub min_ms: u32,
    /// Longest observed think time in milliseconds.
    pub max_ms: u32,
    /// Arithmetic mean think time in milliseconds.
    pub mean_ms: f64,
    /// Population standard deviation of think times in milliseconds (via Welford's algorithm).
    pub stddev_ms: f64,
    /// Exact 50th percentile (median) think time in milliseconds (nearest-rank).
    pub p50_ms: u32,
    /// Exact 95th percentile think time in milliseconds (nearest-rank).
    pub p95_ms: u32,
    /// Count of moves with think time strictly below the fast-move threshold (default `< 250ms`).
    pub sub_threshold_fast_moves: u32,
}

impl MoveTimingSummary {
    /// Validates all statistical invariants and floating-point bounds of this summary.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        if self.sample_count == 0 {
            return Err(TelemetryError::ZeroSamples {
                field: "timing.sample_count",
            });
        }
        if self.min_ms > self.max_ms {
            return Err(TelemetryError::InvalidSummaryInvariant {
                field: "timing.min_ms",
                reason: format!("min_ms ({}) > max_ms ({})", self.min_ms, self.max_ms),
            });
        }
        if self.p50_ms < self.min_ms || self.p50_ms > self.max_ms {
            return Err(TelemetryError::InvalidSummaryInvariant {
                field: "timing.p50_ms",
                reason: format!(
                    "p50_ms ({}) outside [min_ms ({}), max_ms ({})]",
                    self.p50_ms, self.min_ms, self.max_ms
                ),
            });
        }
        if self.p95_ms < self.p50_ms || self.p95_ms > self.max_ms {
            return Err(TelemetryError::InvalidSummaryInvariant {
                field: "timing.p95_ms",
                reason: format!(
                    "p95_ms ({}) outside [p50_ms ({}), max_ms ({})]",
                    self.p95_ms, self.p50_ms, self.max_ms
                ),
            });
        }
        if self.sub_threshold_fast_moves > self.sample_count {
            return Err(TelemetryError::InvalidSummaryInvariant {
                field: "timing.sub_threshold_fast_moves",
                reason: format!(
                    "sub_threshold_fast_moves ({}) > sample_count ({})",
                    self.sub_threshold_fast_moves, self.sample_count
                ),
            });
        }

        // Allow small floating-point tolerance around exact integer extrema.
        let min_bound = f64::from(self.min_ms) - 1e-6;
        let max_bound = f64::from(self.max_ms) + 1e-6;
        validate_range("timing.mean_ms", self.mean_ms, min_bound, max_bound)?;
        validate_non_negative("timing.stddev_ms", self.stddev_ms)?;

        Ok(())
    }
}

/// Pure deterministic client-local accumulator for move think times.
///
/// Uses Welford's online algorithm for numerically stable mean/variance calculation while
/// retaining only the integer think times in memory until [`Self::summarize`] produces a
/// compact [`MoveTimingSummary`].
#[derive(Debug, Clone)]
pub struct MoveTimingAccumulator {
    fast_move_threshold_ms: u32,
    welford: WelfordState,
    min_ms: u32,
    max_ms: u32,
    sub_threshold_fast_moves: u32,
    samples_ms: Vec<u32>,
}

impl Default for MoveTimingAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

impl MoveTimingAccumulator {
    /// Creates an empty accumulator using [`DEFAULT_FAST_MOVE_THRESHOLD_MS`] (`250ms`).
    pub fn new() -> Self {
        Self::with_fast_move_threshold_ms(DEFAULT_FAST_MOVE_THRESHOLD_MS)
    }

    /// Creates an empty accumulator with a custom fast-move threshold in milliseconds.
    pub fn with_fast_move_threshold_ms(threshold_ms: u32) -> Self {
        Self {
            fast_move_threshold_ms: threshold_ms,
            welford: WelfordState::new(),
            min_ms: u32::MAX,
            max_ms: 0,
            sub_threshold_fast_moves: 0,
            samples_ms: Vec::new(),
        }
    }

    /// Returns the configured fast-move threshold in milliseconds.
    pub const fn fast_move_threshold_ms(&self) -> u32 {
        self.fast_move_threshold_ms
    }

    /// Records a single move think time in milliseconds.
    pub fn record(&mut self, think_time_ms: u32) {
        if self.samples_ms.len() >= u32::MAX as usize {
            return;
        }
        self.welford.push(f64::from(think_time_ms));
        self.min_ms = self.min_ms.min(think_time_ms);
        self.max_ms = self.max_ms.max(think_time_ms);
        if think_time_ms < self.fast_move_threshold_ms {
            self.sub_threshold_fast_moves = self.sub_threshold_fast_moves.saturating_add(1);
        }
        self.samples_ms.push(think_time_ms);
    }

    /// Records a [`MoveTimingSample`] by extracting only its `think_time_ms`.
    pub fn record_sample(&mut self, sample: &MoveTimingSample) {
        self.record(sample.think_time_ms);
    }

    /// Returns the number of recorded timing samples.
    pub fn len(&self) -> usize {
        self.samples_ms.len()
    }

    /// Returns `true` when no samples have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.samples_ms.is_empty()
    }

    /// Clears all recorded samples so the accumulator can be reused for the next turn window.
    pub fn clear(&mut self) {
        self.welford = WelfordState::new();
        self.min_ms = u32::MAX;
        self.max_ms = 0;
        self.sub_threshold_fast_moves = 0;
        self.samples_ms.clear();
    }

    /// Computes a deterministic [`MoveTimingSummary`], or `None` if no moves were recorded.
    pub fn summarize(&self) -> Option<MoveTimingSummary> {
        let count = self.samples_ms.len();
        if count == 0 {
            return None;
        }

        let mut sorted = self.samples_ms.clone();
        sorted.sort_unstable();

        let p50_ms = nearest_rank_percentile(&sorted, 50);
        let p95_ms = nearest_rank_percentile(&sorted, 95);

        Some(MoveTimingSummary {
            sample_count: u32::try_from(count).unwrap_or(u32::MAX),
            min_ms: self.min_ms,
            max_ms: self.max_ms,
            mean_ms: self.welford.mean(),
            stddev_ms: self.welford.population_stddev(),
            p50_ms,
            p95_ms,
            sub_threshold_fast_moves: self.sub_threshold_fast_moves,
        })
    }
}

/// Computes the exact nearest-rank percentile (`1..=100`) on a non-empty sorted slice.
fn nearest_rank_percentile(sorted: &[u32], percentile: u64) -> u32 {
    debug_assert!(!sorted.is_empty());
    let n = sorted.len() as u64;
    let rank = (percentile * n).div_ceil(100);
    let idx = rank.saturating_sub(1).min(n - 1) as usize;
    sorted[idx]
}
