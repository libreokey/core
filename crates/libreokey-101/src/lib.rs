//! 101 Okey rule engine supporting Katlamasız (`NonFolding`, default) and Katlamalı (`Folding`)
//! modes, 4-player Solo (`Tekli`) and 2v2 Partnership (`Ortili`) play modes, and a client
//! move-guard pre-check API.
//!
//! Built on top of [`libreokey_core::OkeyVariant`], this crate provides:
//! - Linear 101 run (`seri`, strictly `1..=13` without `12-13-1` wrap), 3/4-tile set (`per`), and
//!   pair (`çift`) validation with exact point scoring ([`validate_run`], [`validate_set`],
//!   [`validate_meld`], [`validate_pair`]) and table lay-off/wildcard-swap support ([`TableMeld`]).
//! - Complete turn state machine ([`Okey101`], [`Okey101State`], [`Okey101Action`],
//!   [`Okey101Event`], [`Okey101Error`]) with Katlamasız/Katlamalı opening thresholds, discard
//!   draw obligations, `+101` in-round foul penalties, `elden bitme`, Okey-discard finishes, and
//!   stock-exhaustion draws.
//! - Solo and 2v2 Partnership (`Ortili`) round-end scoring ([`Okey101RoundSummary`],
//!   [`SeatScoreBreakdown`], [`ScoreDeltas`]).
//! - Client move-guard pre-check API ([`check_discard_risk`], [`evaluate_discard_risk`],
//!   [`list_risky_discards`], [`DiscardRiskContext`], [`DiscardRiskReport`]) to warn players
//!   before discarding an `işler taş` or non-winning real Okey.

pub mod config;
pub mod engine;
pub mod error;
pub mod guard;
pub mod meld;
pub mod scoring;

pub use config::{
    DEFAULT_FOUL_PENALTY, DEFAULT_MIN_PAIRS_OPEN, DEFAULT_MIN_SERIES_OPEN,
    DEFAULT_UNOPENED_PENALTY, DEFAULT_WIN_BONUS, FoldingMode, Okey101Config,
};
pub use engine::{Okey101, Okey101Action, Okey101Event, Okey101State, TurnPhase};
pub use error::Okey101Error;
pub use guard::{
    DiscardRiskContext, DiscardRiskReason, DiscardRiskReport, LayOffTarget, check_discard_risk,
    evaluate_discard_risk, list_risky_discards,
};
pub use meld::{
    LayOffPlacement, MeldId, MeldKind, MeldSlot, PairMeld, TableMeld, ValidatedMeld, ValidatedPair,
    validate_meld, validate_pair, validate_run, validate_run_with_start, validate_set,
};
pub use scoring::{
    FinishKind, Okey101RoundSummary, OpenKind, OpeningRecord, PenaltyReason, PenaltyRecord,
    RoundOutcome, ScoreDeltas, SeatScoreBreakdown, compute_round_summary,
};
