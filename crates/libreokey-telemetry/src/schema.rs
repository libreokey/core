//! Online match telemetry batch contract and validated JSON wire helpers.

use libreokey_core::Seat;
use libreokey_protocol::TableId;
use serde::{Deserialize, Serialize};

use crate::anticheat::{AntiCheatEvent, TrustStateSnapshot};
use crate::desktop::DesktopPointerSummary;
use crate::error::TelemetryError;
use crate::mobile::MobileTouchSummary;
use crate::mode::OnlineTelemetryContext;
use crate::stats::validate_non_empty_id;
use crate::timing::MoveTimingSummary;

/// Current version of the online telemetry batch wire schema.
pub const TELEMETRY_SCHEMA_VERSION: u16 = 1;

/// Platform-specific statistical input digest included in an [`OnlineMatchTelemetryBatch`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "platform", content = "summary", rename_all = "snake_case")]
pub enum ClientInputSummary {
    /// Desktop pointer linearity, curvature entropy, and velocity variation digest.
    Desktop(DesktopPointerSummary),
    /// Mobile normalized touch spatial entropy, inter-tap timing, and contact duration digest.
    Mobile(MobileTouchSummary),
}

impl ClientInputSummary {
    /// Validates the inner platform-specific summary invariants.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        match self {
            Self::Desktop(summary) => summary.validate(),
            Self::Mobile(summary) => summary.validate(),
        }
    }
}

impl From<DesktopPointerSummary> for ClientInputSummary {
    fn from(value: DesktopPointerSummary) -> Self {
        Self::Desktop(value)
    }
}

impl From<MobileTouchSummary> for ClientInputSummary {
    fn from(value: MobileTouchSummary) -> Self {
        Self::Mobile(value)
    }
}

/// Compact statistical telemetry digest emitted periodically during an **online** match.
///
/// Contains zero raw PII, zero screen captures, and zero raw pointer/touch event streams—only
/// bounded summary statistics scoped to a turn window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnlineMatchTelemetryBatch {
    /// Wire schema version (must equal [`TELEMETRY_SCHEMA_VERSION`]).
    pub schema_version: u16,
    /// Online table identifier assigned by the server.
    pub table_id: TableId,
    /// Online match identifier assigned by the server.
    pub match_id: String,
    /// Seat occupied by the reporting player.
    pub seat: Seat,
    /// Inclusive first turn sequence covered by this summary window.
    pub window_start_turn: u64,
    /// Inclusive last turn sequence covered by this summary window.
    pub window_end_turn: u64,
    /// Move think-time distribution summary for the window.
    pub timing: MoveTimingSummary,
    /// Platform-specific pointer or touch kinematic summary for the window.
    pub input: ClientInputSummary,
}

#[derive(Deserialize)]
struct SchemaVersionHeader {
    schema_version: u16,
}

impl OnlineMatchTelemetryBatch {
    /// Constructs and validates an [`OnlineMatchTelemetryBatch`] from an [`OnlineTelemetryContext`].
    ///
    /// Requiring [`OnlineTelemetryContext`] ensures callers cannot accidentally construct a batch
    /// during offline single-player matches.
    pub fn from_context(
        ctx: &OnlineTelemetryContext,
        window_start_turn: u64,
        window_end_turn: u64,
        timing: MoveTimingSummary,
        input: ClientInputSummary,
    ) -> Result<Self, TelemetryError> {
        let batch = Self {
            schema_version: TELEMETRY_SCHEMA_VERSION,
            table_id: ctx.table_id().clone(),
            match_id: ctx.match_id().to_owned(),
            seat: ctx.seat(),
            window_start_turn,
            window_end_turn,
            timing,
            input,
        };
        batch.validate()?;
        Ok(batch)
    }

    /// Validates schema version, identifiers, turn window monotonicity, and all nested summaries.
    ///
    /// Rejects `NaN`/`Inf` floats, out-of-range ratios, inverted turn windows, zero sample counts,
    /// invalid identifiers, and unsupported schema versions.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        if self.schema_version != TELEMETRY_SCHEMA_VERSION {
            return Err(TelemetryError::UnsupportedSchemaVersion {
                expected: TELEMETRY_SCHEMA_VERSION,
                received: self.schema_version,
            });
        }
        validate_non_empty_id("match_id", &self.match_id)?;
        if self.window_end_turn < self.window_start_turn {
            return Err(TelemetryError::InvertedTurnWindow {
                start: self.window_start_turn,
                end: self.window_end_turn,
            });
        }
        self.timing.validate()?;
        self.input.validate()?;
        Ok(())
    }

    /// Validates and serializes this batch to compact JSON.
    pub fn to_json(&self) -> Result<String, TelemetryError> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }

    /// Deserializes an [`OnlineMatchTelemetryBatch`] from JSON after verifying
    /// [`TELEMETRY_SCHEMA_VERSION`] and all payload invariants.
    pub fn from_json(raw: &str) -> Result<Self, TelemetryError> {
        let header: SchemaVersionHeader = serde_json::from_str(raw)?;
        if header.schema_version != TELEMETRY_SCHEMA_VERSION {
            return Err(TelemetryError::UnsupportedSchemaVersion {
                expected: TELEMETRY_SCHEMA_VERSION,
                received: header.schema_version,
            });
        }
        let batch: Self = serde_json::from_str(raw)?;
        batch.validate()?;
        Ok(batch)
    }
}

/// Tagged JSON envelope for exchanging validated telemetry and anti-cheat payloads.
///
/// Keeps `libreokey-protocol` independent while providing a single validated JSON codec for
/// client-to-server telemetry uploads and server-side anti-cheat event streams.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum TelemetryProtocolMessage {
    /// Client-to-server online match statistical telemetry summary batch.
    OnlineMatchTelemetryBatch(OnlineMatchTelemetryBatch),
    /// Server-side anti-cheat signal or clean-play recovery event.
    AntiCheatEvent(AntiCheatEvent),
    /// Server-side account trust score and Shadow Queue pool snapshot.
    TrustStateSnapshot(TrustStateSnapshot),
}

impl TelemetryProtocolMessage {
    /// Validates the contained telemetry or anti-cheat payload.
    pub fn validate(&self) -> Result<(), TelemetryError> {
        match self {
            Self::OnlineMatchTelemetryBatch(batch) => batch.validate(),
            Self::AntiCheatEvent(event) => event.validate(),
            Self::TrustStateSnapshot(snapshot) => snapshot.validate(),
        }
    }

    /// Validates and encodes this message into a compact JSON string.
    pub fn to_json(&self) -> Result<String, TelemetryError> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }

    /// Decodes a [`TelemetryProtocolMessage`] from JSON and validates its payload.
    pub fn from_json(raw: &str) -> Result<Self, TelemetryError> {
        let message: Self = serde_json::from_str(raw)?;
        message.validate()?;
        Ok(message)
    }
}

impl From<OnlineMatchTelemetryBatch> for TelemetryProtocolMessage {
    fn from(value: OnlineMatchTelemetryBatch) -> Self {
        Self::OnlineMatchTelemetryBatch(value)
    }
}

impl From<AntiCheatEvent> for TelemetryProtocolMessage {
    fn from(value: AntiCheatEvent) -> Self {
        Self::AntiCheatEvent(value)
    }
}

impl From<TrustStateSnapshot> for TelemetryProtocolMessage {
    fn from(value: TrustStateSnapshot) -> Self {
        Self::TrustStateSnapshot(value)
    }
}
