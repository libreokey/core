//! Error types for the Klasik (Düz) Okey rule engine and match tracker.

use libreokey_core::{DeckError, PlayMode, RackError, Seat, TileId};
use thiserror::Error;

use crate::engine::TurnPhase;

/// Errors returned by the Klasik (Düz) Okey state machine and match tracker.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClassicError {
    /// Invalid configuration parameter (for example, non-positive starting score).
    #[error("invalid classic configuration: {reason}")]
    InvalidConfig {
        /// Human-readable reason explaining the invalid setting.
        reason: &'static str,
    },
    /// Action submitted after the round has already ended.
    #[error("round has already finished")]
    RoundAlreadyFinished,
    /// Action submitted by a seat that does not currently hold the turn.
    #[error("not {actual}'s turn (expected {expected})")]
    NotYourTurn {
        /// Seat expected to act.
        expected: Seat,
        /// Seat that attempted the action.
        actual: Seat,
    },
    /// Action is not permitted during the current turn phase.
    #[error("action is not allowed during phase {phase:?}")]
    InvalidPhase {
        /// Current turn phase.
        phase: TurnPhase,
    },
    /// Gösterge declaration is disabled in the table configuration.
    #[error("indicator declaration (gösterge) is disabled for this table")]
    IndicatorDeclarationDisabled,
    /// Gösterge was already declared during this round.
    #[error("indicator (gösterge) was already declared by {declared_by}")]
    IndicatorAlreadyDeclared {
        /// Seat that already declared gösterge.
        declared_by: Seat,
    },
    /// Gösterge can only be declared before the player's first discard.
    #[error("{seat} can no longer declare indicator (gösterge) after discarding")]
    IndicatorWindowClosed {
        /// Seat whose gösterge window has closed.
        seat: Seat,
    },
    /// Player attempted to declare gösterge without holding the matching indicator tile.
    #[error("{seat} does not hold the matching indicator tile")]
    MissingMatchingIndicator {
        /// Seat attempting the declaration.
        seat: Seat,
    },
    /// Center stock has no tiles left to draw.
    #[error("center stock is empty")]
    StockEmpty,
    /// Previous seat's discard pile is empty.
    #[error("discard pile of {from_seat} is empty")]
    DiscardPileEmpty {
        /// Seat whose discard pile was checked.
        from_seat: Seat,
    },
    /// Requested tile is not present on the acting seat's rack.
    #[error("tile {tile_id} is not on {seat}'s rack")]
    TileNotInRack {
        /// Acting seat.
        seat: Seat,
        /// Missing tile identifier.
        tile_id: TileId,
    },
    /// Remaining 14 tiles after discarding do not form a valid standard or 7-pairs hand.
    #[error("{seat}'s remaining 14 tiles do not form a valid winning hand")]
    InvalidWinningHand {
        /// Seat attempting to finish the round.
        seat: Seat,
    },
    /// Custom initial deal violated Klasik Okey hand-size or tile-uniqueness invariants.
    #[error("invalid initial deal: {reason}")]
    InvalidDeal {
        /// Explanation of the violated invariant.
        reason: &'static str,
    },
    /// Match has already concluded (at least one seat or team reached `<= 0`).
    #[error("match has already finished")]
    MatchAlreadyFinished,
    /// Round summary play mode did not match the match tracker's configured play mode.
    #[error("play mode mismatch: match expects {expected:?}, got {actual:?}")]
    PlayModeMismatch {
        /// Play mode configured on the match tracker.
        expected: PlayMode,
        /// Play mode present in the round summary.
        actual: PlayMode,
    },
    /// Underlying deck setup or dealing error.
    #[error("deck error: {0}")]
    Deck(#[from] DeckError),
    /// Underlying rack error.
    #[error("rack error: {0}")]
    Rack(#[from] RackError),
}
