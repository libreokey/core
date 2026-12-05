//! Gameplay actions, zero-leakage state/event sync, disconnect/AI takeover, reconnect, and
//! achievement notifications.

use libreokey_101::{LayOffPlacement, MeldId, Okey101Action};
use libreokey_achievements::{AchievementUnlock, RarestBadgeSelection};
use libreokey_classic::ClassicAction;
use libreokey_core::{Seat, TileId, VariantId};
use libreokey_view::{PlayerEvent, PlayerView};
use serde::{Deserialize, Serialize};

use crate::envelope::{ProtocolError, ReconnectToken, TableId};
use crate::lobby::TableSnapshot;

/// JSON-safe wire representation of a [`ClassicAction`].
///
/// Uses explicit struct fields on every parameterized variant so `serde_json` roundtrips cleanly
/// under internal tagging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClassicActionPayload {
    /// Declares gösterge before the active seat's first discard.
    DeclareIndicator,
    /// Draws the top tile from the center stock.
    DrawFromStock,
    /// Draws the top tile from the previous seat's discard pile.
    DrawFromDiscard,
    /// Discards the specified tile from the active seat's rack.
    Discard {
        /// Identifier of the tile to discard.
        tile_id: TileId,
    },
    /// Finishes the round by discarding `discard_tile` and revealing a valid 14-tile winning hand.
    FinishRound {
        /// Identifier of the 15th tile discarded to close the round.
        discard_tile: TileId,
    },
}

impl From<ClassicAction> for ClassicActionPayload {
    fn from(action: ClassicAction) -> Self {
        match action {
            ClassicAction::DeclareIndicator => Self::DeclareIndicator,
            ClassicAction::DrawFromStock => Self::DrawFromStock,
            ClassicAction::DrawFromDiscard => Self::DrawFromDiscard,
            ClassicAction::Discard(tile_id) => Self::Discard { tile_id },
            ClassicAction::FinishRound { discard_tile } => Self::FinishRound { discard_tile },
        }
    }
}

impl From<ClassicActionPayload> for ClassicAction {
    fn from(payload: ClassicActionPayload) -> Self {
        match payload {
            ClassicActionPayload::DeclareIndicator => Self::DeclareIndicator,
            ClassicActionPayload::DrawFromStock => Self::DrawFromStock,
            ClassicActionPayload::DrawFromDiscard => Self::DrawFromDiscard,
            ClassicActionPayload::Discard { tile_id } => Self::Discard(tile_id),
            ClassicActionPayload::FinishRound { discard_tile } => {
                Self::FinishRound { discard_tile }
            }
        }
    }
}

/// JSON-safe wire representation of an [`Okey101Action`].
///
/// Uses explicit struct fields on every parameterized variant so `serde_json` roundtrips cleanly
/// under internal tagging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Okey101ActionPayload {
    /// Draws the top tile from the center stock.
    DrawFromStock,
    /// Takes the top discard tile from the previous seat (`seat.prev()`).
    DrawFromDiscard,
    /// Opens one or more validated runs/sets onto the table.
    OpenSeries {
        /// Groups of tile IDs, each forming a valid 101 run or set.
        melds: Vec<Vec<TileId>>,
    },
    /// Opens one or more validated pairs (`çift`) onto the table.
    OpenPairs {
        /// Pairs of tile IDs, each forming a valid 101 pair.
        pairs: Vec<[TileId; 2]>,
    },
    /// Lays off (`işleme`) a tile from the rack onto an opened table meld.
    LayOff {
        /// Physical tile on the player's rack to lay off.
        tile_id: TileId,
        /// Target table meld identifier.
        target_meld_id: MeldId,
        /// Placement mode on the target meld.
        placement: LayOffPlacement,
    },
    /// Discards a tile from the rack to end the turn (or win if the rack becomes empty).
    Discard {
        /// Identifier of the tile to discard.
        tile_id: TileId,
    },
}

impl From<Okey101Action> for Okey101ActionPayload {
    fn from(action: Okey101Action) -> Self {
        match action {
            Okey101Action::DrawFromStock => Self::DrawFromStock,
            Okey101Action::DrawFromDiscard => Self::DrawFromDiscard,
            Okey101Action::OpenSeries { melds } => Self::OpenSeries { melds },
            Okey101Action::OpenPairs { pairs } => Self::OpenPairs { pairs },
            Okey101Action::LayOff {
                tile_id,
                target_meld_id,
                placement,
            } => Self::LayOff {
                tile_id,
                target_meld_id,
                placement,
            },
            Okey101Action::Discard(tile_id) => Self::Discard { tile_id },
        }
    }
}

impl From<Okey101ActionPayload> for Okey101Action {
    fn from(payload: Okey101ActionPayload) -> Self {
        match payload {
            Okey101ActionPayload::DrawFromStock => Self::DrawFromStock,
            Okey101ActionPayload::DrawFromDiscard => Self::DrawFromDiscard,
            Okey101ActionPayload::OpenSeries { melds } => Self::OpenSeries { melds },
            Okey101ActionPayload::OpenPairs { pairs } => Self::OpenPairs { pairs },
            Okey101ActionPayload::LayOff {
                tile_id,
                target_meld_id,
                placement,
            } => Self::LayOff {
                tile_id,
                target_meld_id,
                placement,
            },
            Okey101ActionPayload::Discard { tile_id } => Self::Discard(tile_id),
        }
    }
}

/// Variant-tagged, JSON-safe gameplay action submitted in [`SubmitAction`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "variant", content = "action", rename_all = "snake_case")]
pub enum GameActionPayload {
    /// Action for a Klasik (Düz) Okey table.
    Classic(ClassicActionPayload),
    /// Action for a 101 Okey table.
    Okey101(Okey101ActionPayload),
}

impl GameActionPayload {
    /// Returns the canonical variant slug ([`VariantId::CLASSIC`] or [`VariantId::OKEY_101`]).
    pub const fn variant_id(&self) -> &'static str {
        match self {
            Self::Classic(_) => VariantId::CLASSIC,
            Self::Okey101(_) => VariantId::OKEY_101,
        }
    }
}

impl From<ClassicActionPayload> for GameActionPayload {
    fn from(action: ClassicActionPayload) -> Self {
        Self::Classic(action)
    }
}

impl From<Okey101ActionPayload> for GameActionPayload {
    fn from(action: Okey101ActionPayload) -> Self {
        Self::Okey101(action)
    }
}

impl From<ClassicAction> for GameActionPayload {
    fn from(action: ClassicAction) -> Self {
        Self::Classic(action.into())
    }
}

impl From<Okey101Action> for GameActionPayload {
    fn from(action: Okey101Action) -> Self {
        Self::Okey101(action.into())
    }
}

impl TryFrom<GameActionPayload> for ClassicAction {
    type Error = ProtocolError;

    fn try_from(payload: GameActionPayload) -> Result<Self, Self::Error> {
        match payload {
            GameActionPayload::Classic(action) => Ok(action.into()),
            GameActionPayload::Okey101(_) => Err(ProtocolError::ActionVariantMismatch {
                expected_variant: VariantId::CLASSIC,
                actual_variant: VariantId::OKEY_101,
            }),
        }
    }
}

impl TryFrom<GameActionPayload> for Okey101Action {
    type Error = ProtocolError;

    fn try_from(payload: GameActionPayload) -> Result<Self, Self::Error> {
        match payload {
            GameActionPayload::Okey101(action) => Ok(action.into()),
            GameActionPayload::Classic(_) => Err(ProtocolError::ActionVariantMismatch {
                expected_variant: VariantId::OKEY_101,
                actual_variant: VariantId::CLASSIC,
            }),
        }
    }
}

/// Client request submitting a gameplay move for the active turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmitAction {
    /// Identifier of the table where the action is submitted.
    pub table_id: TableId,
    /// Last authoritative turn sequence number observed by the client (for idempotency / staleness).
    pub turn_seq: u64,
    /// Variant-tagged gameplay action payload.
    pub action: GameActionPayload,
}

/// Authoritative zero-information-leakage state snapshot synchronized to a single seated player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchStateSync {
    /// Identifier of the active table.
    pub table_id: TableId,
    /// Monotonically increasing authoritative turn/event sequence number.
    pub turn_seq: u64,
    /// Viewer-scoped, zero-leakage [`PlayerView`] (never exposes opponent racks or closed stock).
    pub view: PlayerView,
    /// Optional Unix timestamp in milliseconds when the active turn timer expires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_turn_deadline_ms: Option<u64>,
}

/// Authoritative batch of viewer-redacted domain events pushed to a seated player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchEventsBroadcast {
    /// Identifier of the active table.
    pub table_id: TableId,
    /// Authoritative sequence number reached after applying [`Self::events`].
    pub turn_seq: u64,
    /// Redacted [`PlayerEvent`] list scoped strictly to the receiving seat.
    pub events: Vec<PlayerEvent>,
}

/// Client request to reclaim a seat at an active table after a network disconnect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconnectTable {
    /// Identifier of the table to reconnect to.
    pub table_id: TableId,
    /// Scoped reconnect token issued when the player originally joined the table.
    pub reconnect_token: ReconnectToken,
}

/// Server confirmation restoring a reconnected player's full table and zero-leakage match view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reconnected {
    /// Latest table seating and metadata snapshot.
    pub table: TableSnapshot,
    /// Seat reclaimed by the player.
    pub your_seat: Seat,
    /// Latest authoritative turn sequence number.
    pub turn_seq: u64,
    /// Viewer-scoped, zero-leakage [`PlayerView`] for [`Self::your_seat`].
    pub view: PlayerView,
    /// Optional Unix timestamp in milliseconds when the active turn timer expires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_turn_deadline_ms: Option<u64>,
}

/// Live connection and AI-takeover lifecycle state of a seated human player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SeatConnectionStatus {
    /// Player is actively connected to the table.
    Connected,
    /// Player disconnected and is within the reconnect grace window before AI takeover.
    DisconnectedGrace {
        /// Unix timestamp in milliseconds when the reconnect grace window expires.
        grace_ends_ms: u64,
    },
    /// Reconnect grace window expired and a server-side AI bot has taken over temporarily.
    AiTakeover {
        /// Difficulty label of the stand-in AI bot (e.g. `"medium"`).
        ai_difficulty: String,
    },
    /// Disconnected human player reconnected and reclaimed control from the stand-in AI bot.
    Reclaimed,
}

/// Server push notifying all table participants of a seat's connection or AI-takeover state change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerConnectionChanged {
    /// Identifier of the table.
    pub table_id: TableId,
    /// Seat whose connection status changed.
    pub seat: Seat,
    /// Updated connection / AI-takeover status.
    pub status: SeatConnectionStatus,
}

/// Server push notifying a player of newly unlocked server-verified achievements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchievementsUnlocked {
    /// Table where the unlock occurred, if triggered during a match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_id: Option<TableId>,
    /// Newly unlocked achievements in evaluation order.
    pub unlocks: Vec<AchievementUnlock>,
    /// Updated rarest online achievement badge for the player's profile/table nameplate, if changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_rarest_badge: Option<RarestBadgeSelection>,
}
