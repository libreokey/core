//! Error types for online telemetry collection, validation, and wire codec operations.

use thiserror::Error;

/// Errors returned when constructing, validating, or serializing telemetry and anti-cheat schemas.
#[derive(Debug, Error)]
pub enum TelemetryError {
    /// Telemetry collection or batch construction was attempted outside an online match.
    #[error("telemetry is strictly forbidden in offline mode")]
    OfflineTelemetryForbidden,

    /// Incoming telemetry batch declared an unsupported schema version.
    #[error("unsupported telemetry schema version {received} (expected {expected})")]
    UnsupportedSchemaVersion {
        /// Telemetry schema version supported by this build.
        expected: u16,
        /// Schema version found in the payload.
        received: u16,
    },

    /// A required identifier was empty or contained whitespace or control characters.
    #[error(
        "invalid {kind} identifier '{value}': must be non-empty without whitespace or control characters"
    )]
    InvalidIdentifier {
        /// Identifier field name (e.g. `"match_id"`, `"event_id"`, `"metric_key"`).
        kind: &'static str,
        /// Rejected raw identifier value.
        value: String,
    },

    /// Turn window had `window_end_turn < window_start_turn`.
    #[error("inverted turn window: window_end_turn ({end}) < window_start_turn ({start})")]
    InvertedTurnWindow {
        /// First turn sequence included in the window.
        start: u64,
        /// Last turn sequence included in the window.
        end: u64,
    },

    /// A summary declared zero aggregated samples.
    #[error("field '{field}' must contain at least one sample")]
    ZeroSamples {
        /// Field name of the zero-valued sample counter.
        field: &'static str,
    },

    /// A floating-point metric was `NaN`, `+Inf`, or `-Inf`.
    #[error("field '{field}' must be a finite number, got {value}")]
    NonFiniteFloat {
        /// Name of the invalid floating-point field.
        field: String,
        /// Rejected non-finite value.
        value: f64,
    },

    /// A floating-point metric fell outside its permitted closed interval `[min, max]`.
    #[error("field '{field}' value {value} is out of allowed range [{min}, {max}]")]
    FloatOutOfRange {
        /// Name of the out-of-range floating-point field.
        field: String,
        /// Rejected value.
        value: f64,
        /// Inclusive lower bound.
        min: f64,
        /// Inclusive upper bound.
        max: f64,
    },

    /// A floating-point metric that must be non-negative was negative.
    #[error("field '{field}' must be non-negative, got {value}")]
    NegativeFloat {
        /// Name of the negative floating-point field.
        field: String,
        /// Rejected negative value.
        value: f64,
    },

    /// An internal statistical invariant between summary fields was violated.
    #[error("invalid summary invariant for '{field}': {reason}")]
    InvalidSummaryInvariant {
        /// Field whose invariant was violated.
        field: &'static str,
        /// Human-readable explanation of the violated invariant.
        reason: String,
    },

    /// A [`crate::TrustStateSnapshot`] placed an account in `ShadowQueue` while keeping it
    /// visible on public leaderboards.
    #[error("shadow queue accounts must be excluded from public leaderboards")]
    ShadowQueueLeaderboardLeak,

    /// Underlying JSON serialization or deserialization failure.
    #[error("telemetry json error: {0}")]
    Json(#[from] serde_json::Error),
}
