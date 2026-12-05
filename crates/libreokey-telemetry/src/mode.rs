//! Explicit online-only telemetry mode guard enforcing zero offline telemetry.

use libreokey_core::Seat;
use libreokey_protocol::TableId;
use serde::{Deserialize, Serialize};

use crate::error::TelemetryError;
use crate::schema::{ClientInputSummary, OnlineMatchTelemetryBatch};
use crate::stats::validate_non_empty_id;
use crate::timing::MoveTimingSummary;

/// Operating mode determining whether privacy-preserving summary telemetry is permitted.
///
/// LibreOkey guarantees **zero offline telemetry**: local single-player and AI practice matches
/// MUST run under [`TelemetryMode::Offline`], which prevents constructing an
/// [`OnlineTelemetryContext`] or emitting any telemetry batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryMode {
    /// Local / offline play: all telemetry collection and transmission is strictly disabled.
    Offline,
    /// Online multiplayer match: compact statistical summary telemetry is permitted.
    Online,
}

impl TelemetryMode {
    /// Returns `true` if this mode allows online match telemetry summaries.
    pub const fn is_online(self) -> bool {
        matches!(self, Self::Online)
    }

    /// Returns `true` if this mode forbids all telemetry collection.
    pub const fn is_offline(self) -> bool {
        matches!(self, Self::Offline)
    }
}

/// Validated guard proving a match is running online before any telemetry batch can be built.
///
/// Constructing an [`OnlineTelemetryContext`] requires [`TelemetryMode::Online`] and valid
/// match identifiers. Attempting to construct one under [`TelemetryMode::Offline`] always fails
/// with [`TelemetryError::OfflineTelemetryForbidden`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnlineTelemetryContext {
    table_id: TableId,
    match_id: String,
    seat: Seat,
}

impl OnlineTelemetryContext {
    /// Attempts to create an [`OnlineTelemetryContext`] for the given [`TelemetryMode`].
    ///
    /// Fails with [`TelemetryError::OfflineTelemetryForbidden`] when `mode` is
    /// [`TelemetryMode::Offline`], enforcing LibreOkey's zero-offline-telemetry invariant at
    /// runtime boundaries.
    pub fn try_new(
        mode: TelemetryMode,
        table_id: TableId,
        match_id: impl Into<String>,
        seat: Seat,
    ) -> Result<Self, TelemetryError> {
        if mode.is_offline() {
            return Err(TelemetryError::OfflineTelemetryForbidden);
        }
        let match_id = match_id.into();
        validate_non_empty_id("match_id", &match_id)?;
        Ok(Self {
            table_id,
            match_id,
            seat,
        })
    }

    /// Convenience constructor for an explicitly online match context.
    pub fn for_online_match(
        table_id: TableId,
        match_id: impl Into<String>,
        seat: Seat,
    ) -> Result<Self, TelemetryError> {
        Self::try_new(TelemetryMode::Online, table_id, match_id, seat)
    }

    /// Returns [`TelemetryMode::Online`], which is guaranteed for every live context instance.
    pub const fn mode(&self) -> TelemetryMode {
        TelemetryMode::Online
    }

    /// Returns the online [`TableId`] associated with this context.
    pub fn table_id(&self) -> &TableId {
        &self.table_id
    }

    /// Returns the online match identifier associated with this context.
    pub fn match_id(&self) -> &str {
        &self.match_id
    }

    /// Returns the player's [`Seat`] for this context.
    pub const fn seat(&self) -> Seat {
        self.seat
    }

    /// Builds and validates an [`OnlineMatchTelemetryBatch`] bound to this online context.
    pub fn build_batch(
        &self,
        window_start_turn: u64,
        window_end_turn: u64,
        timing: MoveTimingSummary,
        input: ClientInputSummary,
    ) -> Result<OnlineMatchTelemetryBatch, TelemetryError> {
        OnlineMatchTelemetryBatch::from_context(
            self,
            window_start_turn,
            window_end_turn,
            timing,
            input,
        )
    }
}
