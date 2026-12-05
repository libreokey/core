//! Server-side anti-cheat signal events, queue pools, and trust state snapshots.
//!
//! Designed directly for `libreokey/server` anti-cheat pipelines (`server#6`, `server#7`,
//! `server#8`): bot/anomaly detection, collusion graph edges, Ranked network/device guards,
//! silent Shadow Queue matchmaking, and clean-play trust score recovery.

use std::collections::BTreeMap;

use libreokey_protocol::{AccountId, TableId};
use serde::{Deserialize, Serialize};

use crate::error::TelemetryError;
use crate::stats::{validate_finite, validate_non_empty_id, validate_range, validate_ratio};

/// Minimum valid trust score on the normalized `[0.0, 100.0]` scale.
pub const MIN_TRUST_SCORE: f64 = 0.0;

/// Maximum valid trust score on the normalized `[0.0, 100.0]` scale.
pub const MAX_TRUST_SCORE: f64 = 100.0;

/// Taxonomy of server-side anti-cheat signals and enforcement observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntiCheatSignalKind {
    /// Suspiciously robotic move timing variance (`stddev_ms` far below human norms).
    LowTimingVariance,
    /// Abnormal continuous play duration (e.g. non-stop 24h automated session).
    ContinuousPlayDuration,
    /// Bot-like desktop mouse trajectory (near-`1.0` straightness, constant speed, zero jitter).
    DesktopLinearityAnomaly,
    /// Autoclicker-like mobile touch digest (zero spatial entropy or repeated exact pixels).
    MobileTouchEntropyAnomaly,
    /// Statistical drift detected during server RNG health checks.
    RngHealthAnomaly,
    /// Statistically impossible or extreme outlier win-rate / round-finish pattern.
    WinRateOrFinishAnomaly,
    /// Collusion graph signal (repeated co-seating, abnormal *işler taş* feeding, one-sided
    /// losses detected by `petgraph` analysis).
    CollusionGraphEdge,
    /// Blocked Ranked matchmaking attempt from a shared `/24` IPv4, `/64` IPv6, or device hash.
    SameNetworkOrDeviceAttempt,
}

impl AntiCheatSignalKind {
    /// All defined anti-cheat signal kinds in canonical order.
    pub const ALL: [Self; 8] = [
        Self::LowTimingVariance,
        Self::ContinuousPlayDuration,
        Self::DesktopLinearityAnomaly,
        Self::MobileTouchEntropyAnomaly,
        Self::RngHealthAnomaly,
        Self::WinRateOrFinishAnomaly,
        Self::CollusionGraphEdge,
        Self::SameNetworkOrDeviceAttempt,
    ];
}

/// Severity classification assigned to an [`AntiCheatEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntiCheatSeverity {
    /// Informational or clean-play recovery audit record.
    Info,
    /// Mild anomaly insufficient on its own to alter matchmaking placement.
    Low,
    /// Moderate anomaly contributing meaningful negative trust weight.
    Medium,
    /// Strong anomaly indicative of automation or collusion.
    High,
    /// Severe violation warranting immediate Shadow Queue placement or enforcement review.
    Critical,
}

impl AntiCheatSeverity {
    /// All severity levels ordered from lowest to highest.
    pub const ALL: [Self; 5] = [
        Self::Info,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Critical,
    ];
}

/// Matchmaking pool governing silent shadow-matchmaking and public leaderboard eligibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueuePool {
    /// Standard matchmaking pool eligible for 7/30/365 public leaderboards.
    Normal,
    /// Silent shadow pool isolating suspected bots/colluders and excluding them from public
    /// 7/30/365 leaderboards until sustained clean play restores trust.
    ShadowQueue,
}

impl QueuePool {
    /// Returns `true` if this pool is [`QueuePool::ShadowQueue`].
    pub const fn is_shadow_queue(self) -> bool {
        matches!(self, Self::ShadowQueue)
    }

    /// Returns `true` if accounts in this pool may appear on public leaderboards.
    pub const fn leaderboard_eligible(self) -> bool {
        matches!(self, Self::Normal)
    }
}

/// Structured server-side anti-cheat event emitted by detection pipelines or trust recovery jobs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntiCheatEvent {
    /// Unique event identifier (non-empty, no whitespace or control characters).
    pub event_id: String,
    /// Account targeted by this signal or recovery adjustment.
    pub account_id: AccountId,
    /// Optional online match identifier associated with the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_id: Option<String>,
    /// Optional online table identifier associated with the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_id: Option<TableId>,
    /// Category of anti-cheat signal observed.
    pub kind: AntiCheatSignalKind,
    /// Severity tier assigned by the detector.
    pub severity: AntiCheatSeverity,
    /// Detector confidence score in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Signed trust-score delta (negative for suspicious anomalies, positive for clean-play
    /// trust recovery).
    pub trust_delta: f64,
    /// Unix epoch timestamp in milliseconds when the event was recorded.
    pub occurred_at_ms: u64,
    /// Finite key-value diagnostic metrics backing the decision (e.g. `stddev_ms`, `z_score`).
    #[serde(default)]
    pub metrics: BTreeMap<String, f64>,
}

impl AntiCheatEvent {
    /// Validates identifiers, confidence range, trust delta finiteness, and all metric values.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        validate_non_empty_id("event_id", &self.event_id)?;
        if let Some(ref match_id) = self.match_id {
            validate_non_empty_id("match_id", match_id)?;
        }
        validate_ratio("anticheat.confidence", self.confidence)?;
        validate_finite("anticheat.trust_delta", self.trust_delta)?;

        for (key, &value) in &self.metrics {
            validate_non_empty_id("metric_key", key)?;
            validate_finite(&format!("anticheat.metrics.{key}"), value)?;
        }
        Ok(())
    }

    /// Validates and serializes this event to compact JSON.
    pub fn to_json(&self) -> Result<String, TelemetryError> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }

    /// Deserializes and validates an [`AntiCheatEvent`] from JSON.
    pub fn from_json(raw: &str) -> Result<Self, TelemetryError> {
        let event: Self = serde_json::from_str(raw)?;
        event.validate()?;
        Ok(event)
    }
}

/// Snapshot of an account's current anti-cheat trust score, matchmaking pool, and recovery state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrustStateSnapshot {
    /// Account whose trust state is represented.
    pub account_id: AccountId,
    /// Current trust score within `[MIN_TRUST_SCORE, MAX_TRUST_SCORE]` (`0.0..=100.0`).
    pub trust_score: f64,
    /// Active matchmaking pool ([`QueuePool::Normal`] or [`QueuePool::ShadowQueue`]).
    pub pool: QueuePool,
    /// Count of consecutive clean online matches contributing to automatic trust recovery.
    pub consecutive_clean_matches: u32,
    /// Whether the account is visible on public 7/30/365 leaderboards (MUST be `false` whenever
    /// `pool == QueuePool::ShadowQueue`).
    pub leaderboard_visible: bool,
    /// Unix epoch timestamp in milliseconds of the last trust state update.
    pub updated_at_ms: u64,
}

impl TrustStateSnapshot {
    /// Validates trust score bounds and enforces Shadow Queue leaderboard exclusion.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        validate_range(
            "trust.trust_score",
            self.trust_score,
            MIN_TRUST_SCORE,
            MAX_TRUST_SCORE,
        )?;
        if self.pool.is_shadow_queue() && self.leaderboard_visible {
            return Err(TelemetryError::ShadowQueueLeaderboardLeak);
        }
        Ok(())
    }

    /// Validates and serializes this trust snapshot to compact JSON.
    pub fn to_json(&self) -> Result<String, TelemetryError> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }

    /// Deserializes and validates a [`TrustStateSnapshot`] from JSON.
    pub fn from_json(raw: &str) -> Result<Self, TelemetryError> {
        let snapshot: Self = serde_json::from_str(raw)?;
        snapshot.validate()?;
        Ok(snapshot)
    }
}
