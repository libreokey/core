//! Klasik (Düz) Okey rule engine supporting 4-player Solo (`Tekli`) and 2v2 Partnership
//! (`Ortili`) play modes.
//!
//! Built on top of [`libreokey_core::OkeyVariant`], this crate provides:
//! - Exact 14-tile hand validation ([`validate_standard_hand`], [`validate_pairs_hand`],
//!   [`validate_winning_hand`]) with 0/1/2 real Okey wildcards, false okeys, and `12-13-1`
//!   wrap-around rules.
//! - Complete turn state machine ([`ClassicOkey`], [`ClassicState`], [`ClassicAction`],
//!   [`ClassicEvent`], [`ClassicError`]) including gösterge declarations and stock-exhaustion
//!   draws.
//! - Countdown match scoring ([`ClassicMatch`], [`ClassicRoundSummary`], [`ScoreDeltas`]) from a
//!   configurable starting score (default `20`).

pub mod engine;
pub mod error;
pub mod hand;
pub mod scoring;

pub use engine::{
    ClassicAction, ClassicConfig, ClassicEvent, ClassicOkey, ClassicState, TurnPhase,
};
pub use error::ClassicError;
pub use hand::{
    FinishKind, Meld, MeldKind, MeldTile, PAIRS_HAND_COUNT, TilePair, WINNING_HAND_SIZE,
    WinningHand, validate_pairs_hand, validate_standard_hand, validate_winning_hand,
};
pub use scoring::{
    BASE_WIN_PENALTY, ClassicMatch, ClassicRoundSummary, DEFAULT_STARTING_SCORE,
    INDICATOR_DECLARATION_PENALTY, MatchResult, MatchScores, RoundOutcome, ScoreDeltas,
    win_penalty,
};
