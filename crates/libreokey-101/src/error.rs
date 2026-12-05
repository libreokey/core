//! Error types for the 101 Okey rule engine, meld validation, and move-guard pre-checks.

use libreokey_core::{DeckError, RackError, Seat, TileId};
use thiserror::Error;

use crate::meld::{LayOffPlacement, MeldId};

/// Errors returned by 101 Okey meld validation, turn transitions, and pre-check helpers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Okey101Error {
    /// Configuration contained an invalid rule parameter.
    #[error("invalid 101 Okey configuration: {0}")]
    InvalidConfig(String),
    /// Action submitted after the round has already concluded.
    #[error("round has already finished")]
    RoundFinished,
    /// Action submitted by a seat other than the active turn holder.
    #[error("not your turn: expected {expected}, got {actual}")]
    NotYourTurn {
        /// Seat that currently holds the turn.
        expected: Seat,
        /// Seat that attempted the action.
        actual: Seat,
    },
    /// Action is illegal in the current turn phase.
    #[error("invalid action for current turn phase: {0}")]
    InvalidPhase(&'static str),
    /// Attempted to draw from an empty stock pile.
    #[error("stock pile is empty")]
    StockEmpty,
    /// Attempted to draw from the previous player's discard pile when it is empty.
    #[error("previous seat {0} has no discard tile available")]
    NoDiscardAvailable(Seat),
    /// Player drew from the discard pile while unopened and tried to discard without opening.
    #[error("must open hand this turn after drawing from discard")]
    MustOpenAfterDrawingDiscard,
    /// Player drew `tile_id` from the discard pile and tried to end the turn without playing it
    /// onto the table (in an opening meld/pair or lay-off).
    #[error("must play tile {0} drawn from discard onto the table before discarding")]
    MustUseDrawnDiscardTile(TileId),
    /// Attempted to open with an empty list of melds or pairs.
    #[error("must supply at least one meld or pair when opening")]
    EmptyOpening,
    /// Duplicate physical tile supplied within an opening or meld.
    #[error("duplicate tile id {0} in submission")]
    DuplicateTileId(TileId),
    /// Meld is neither a valid 101 linear run nor a valid 3/4-tile set.
    #[error("invalid 101 meld: {0}")]
    InvalidMeld(&'static str),
    /// Pair does not consist of two matching faces (or valid wildcard substitution).
    #[error("invalid 101 pair: {0}")]
    InvalidPair(&'static str),
    /// Initial series opening sum is below the active Katlamasız/Katlamalı threshold.
    #[error("insufficient opening points: got {actual}, required at least {required}")]
    InsufficientOpeningPoints {
        /// Sum of submitted meld face values.
        actual: u16,
        /// Minimum required points (`101` or `highest_series_open + 1` in Katlamalı).
        required: u16,
    },
    /// Initial pairs opening count is below the active Katlamasız/Katlamalı threshold.
    #[error("insufficient opening pairs: got {actual}, required at least {required}")]
    InsufficientOpeningPairs {
        /// Number of submitted valid pairs.
        actual: usize,
        /// Minimum required pairs (`5` or `highest_pairs_open + 1` in Katlamalı).
        required: usize,
    },
    /// Player who already opened with series attempted to open pairs.
    #[error("cannot open pairs after already opening with series")]
    CannotOpenPairsAfterSeries,
    /// Player attempted to lay off (`işleme`) onto a table meld before opening their own hand.
    #[error("seat {0} must open before laying off tiles onto table melds")]
    MustOpenBeforeLayOff(Seat),
    /// Referenced table meld does not exist.
    #[error("table meld {0} was not found")]
    MeldNotFound(MeldId),
    /// Tile cannot be placed onto the target table meld using the requested placement.
    #[error("cannot lay off tile {tile_id} onto meld {meld_id} with placement {placement:?}")]
    InvalidLayOff {
        /// Physical tile attempted to be laid off.
        tile_id: TileId,
        /// Target table meld identifier.
        meld_id: MeldId,
        /// Requested lay-off placement.
        placement: LayOffPlacement,
    },
    /// Underlying deck operation error.
    #[error("deck error: {0}")]
    Deck(#[from] DeckError),
    /// Underlying rack operation error.
    #[error("rack error: {0}")]
    Rack(#[from] RackError),
}
