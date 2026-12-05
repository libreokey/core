//! Privacy-preserving online match summary telemetry and anti-cheat event schemas for LibreOkey.
//!
//! This crate enforces **privacy-by-design** and **zero offline telemetry**:
//! - **Online-only mode guard ([`mode`])**: [`TelemetryMode::Offline`] strictly forbids
//!   constructing an [`OnlineTelemetryContext`] or emitting telemetry batches.
//! - **Move timing digest ([`timing`])**: Welford online mean/stddev + exact nearest-rank
//!   `p50`/`p95` quantiles aggregated locally from ephemeral [`MoveTimingSample`] values.
//! - **Desktop pointer digest ([`desktop`])**: straightness ratio, heading-curvature Shannon
//!   entropy, velocity coefficient of variation, and zero-jitter ratio aggregated locally from
//!   ephemeral [`PointerPoint`] strokes.
//! - **Mobile touch digest ([`mobile`])**: normalized `[0.0, 1.0]` viewport spatial entropy,
//!   inter-tap interval statistics, contact duration statistics, and exact-coordinate repeat ratio
//!   aggregated locally from ephemeral [`TouchEventSample`] taps (zero screen-size fingerprinting).
//! - **Validated wire & anti-cheat contracts ([`schema`], [`anticheat`])**: versioned
//!   [`OnlineMatchTelemetryBatch`], server-side [`AntiCheatEvent`] / [`AntiCheatSignalKind`],
//!   [`QueuePool`] / [`TrustStateSnapshot`], and validated [`TelemetryProtocolMessage`] JSON helpers.

pub mod anticheat;
pub mod desktop;
pub mod error;
pub mod mobile;
pub mod mode;
pub mod schema;
mod stats;
pub mod timing;

pub use anticheat::{
    AntiCheatEvent, AntiCheatSeverity, AntiCheatSignalKind, MAX_TRUST_SCORE, MIN_TRUST_SCORE,
    QueuePool, TrustStateSnapshot,
};
pub use desktop::{DesktopPointerAccumulator, DesktopPointerSummary, PointerPoint};
pub use error::TelemetryError;
pub use mobile::{MobileTouchAccumulator, MobileTouchSummary, TouchEventSample};
pub use mode::{OnlineTelemetryContext, TelemetryMode};
pub use schema::{
    ClientInputSummary, OnlineMatchTelemetryBatch, TELEMETRY_SCHEMA_VERSION,
    TelemetryProtocolMessage,
};
pub use timing::{
    DEFAULT_FAST_MOVE_THRESHOLD_MS, MoveTimingAccumulator, MoveTimingSample, MoveTimingSummary,
};
