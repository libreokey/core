//! Achievement catalog, rarity selection, and deterministic rule-engine event triggers for
//! LibreOkey.
//!
//! This crate defines:
//! - A rich catalog of single-player (local) and server-verified online achievements covering
//!   Klasik (Düz) Okey, 101 Okey (Katlamasız & Katlamalı), 2v2 Ortili partnerships, tutorials,
//!   friend tables, and Ranked milestones ([`AchievementCatalog`], [`AchievementDefinition`],
//!   [`AchievementId`], [`all_achievements`]).
//! - Deterministic rarest online achievement badge selection ([`RarityTier`], [`UnlockRate`],
//!   [`RarestBadgeSelection`], [`select_rarest_online_badge`]) for profiles and online tables.
//! - Pure, idempotent, scope-enforced achievement evaluators consuming authoritative domain events
//!   and round summaries from `libreokey-classic` and `libreokey-101` ([`evaluate_classic_round`],
//!   [`evaluate_okey101_round`], [`evaluate_meta_event`]).

pub mod catalog;
pub mod error;
pub mod evaluator;

pub use catalog::{
    AchievementCatalog, AchievementCategory, AchievementDefinition, AchievementId,
    AchievementScope, AchievementTier, RarestBadgeSelection, RarityTier, UnlockRate,
    all_achievements, select_rarest_online_badge,
};
pub use error::AchievementError;
pub use evaluator::{
    AchievementUnlock, FIVE_PAIRS_OPEN_THRESHOLD, HARD_AI_DIFFICULTY_LABEL,
    KATLAMALI_HIGH_OPEN_THRESHOLD, MatchContext, MatchScope, MetaAchievementEvent,
    PlayerProgressState, evaluate_classic_round, evaluate_meta_event, evaluate_okey101_round,
};
