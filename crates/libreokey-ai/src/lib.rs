//! Zero-information-leakage 3-difficulty AI (`Easy`, `Medium`, `Hard`) and 'İpucu Al' (Get Hint)
//! engine for LibreOkey.
//!
//! # Zero Information Leakage by Type Construction
//!
//! Every public function in this crate accepts **strictly** viewer-scoped snapshots from
//! [`libreokey_view`] ([`libreokey_view::ClassicPlayerView`],
//! [`libreokey_view::Okey101PlayerView`], or polymorphic [`PlayerView`]). Authoritative game
//! states (`ClassicState`, `Okey101State`) are never accepted anywhere in the public API,
//! guaranteeing structurally that neither AI opponents nor hint recommendations can inspect
//! opponent racks or the closed draw pile.
//!
//! # Supported Variants, Modes, and Difficulties
//!
//! - **Klasik (Düz) Okey** (`Solo` & `2v2 Partnership / Ortili`): [`choose_classic_action`] and
//!   [`suggest_classic_hint`].
//! - **101 Okey** (`Katlamasız` & `Katlamalı`, `Solo` & `2v2 Partnership / Ortili`):
//!   [`choose_okey101_action`] and [`suggest_okey101_hint`].
//! - **Polymorphic entrypoints**: [`choose_action`] and [`suggest_hint`].

pub mod classic;
mod hand_eval;
pub mod hint;
pub mod okey101;
mod tile_counting;

use libreokey_101::Okey101Action;
use libreokey_classic::ClassicAction;
use libreokey_core::{GameRng, Seat};
use libreokey_view::PlayerView;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use classic::choose_classic_action;
pub use hint::{HintReason, MoveHint, suggest_classic_hint, suggest_hint, suggest_okey101_hint};
pub use okey101::choose_okey101_action;

/// AI tactical skill level controlling heuristic depth, tile counting, and intentional noise.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AiDifficulty {
    /// Beginner-friendly play (`Kolay`) using simple local heuristics and controlled sub-optimality
    /// while remaining strictly legal.
    Easy,
    /// Solid intermediate play (`Orta`) with full hand-structure evaluation, opening/lay-off
    /// tactics, and move-guard discard safety.
    #[default]
    Medium,
    /// Strong tactical play (`Zor`) adding public visible tile counting (`Taş Sayma`), defensive
    /// discarding, 2v2 Ortili partnership awareness, and endgame optimization.
    Hard,
}

impl AiDifficulty {
    /// Returns the canonical `snake_case` difficulty slug (`"easy"`, `"medium"`, or `"hard"`).
    ///
    /// Matches achievement difficulty labels such as `libreokey_achievements::HARD_AI_DIFFICULTY_LABEL`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }
}

/// Polymorphic action returned by [`choose_action`] and [`suggest_hint`] across Okey variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "variant", content = "action", rename_all = "snake_case")]
pub enum SuggestedAction {
    /// Recommended action for a Klasik (Düz) Okey round.
    Classic(ClassicAction),
    /// Recommended action for a 101 Okey round.
    Okey101(Okey101Action),
}

impl SuggestedAction {
    /// Returns the inner [`ClassicAction`] if this is a Klasik Okey action.
    pub const fn as_classic(&self) -> Option<&ClassicAction> {
        match self {
            Self::Classic(action) => Some(action),
            Self::Okey101(_) => None,
        }
    }

    /// Returns the inner [`Okey101Action`] if this is a 101 Okey action.
    pub const fn as_okey101(&self) -> Option<&Okey101Action> {
        match self {
            Self::Classic(_) => None,
            Self::Okey101(action) => Some(action),
        }
    }
}

impl From<ClassicAction> for SuggestedAction {
    fn from(action: ClassicAction) -> Self {
        Self::Classic(action)
    }
}

impl From<Okey101Action> for SuggestedAction {
    fn from(action: Okey101Action) -> Self {
        Self::Okey101(action)
    }
}

/// Errors returned when an AI or Hint engine cannot produce a legal move from a [`PlayerView`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AiError {
    /// The round has already concluded, so no move can be chosen.
    #[error("round is already finished")]
    RoundFinished,
    /// The projected view belongs to a seat whose turn is not currently active.
    #[error("not viewer's turn: expected {expected}, viewer is {viewer}")]
    NotYourTurn {
        /// Seat whose turn is currently active.
        expected: Seat,
        /// Seat for which the view was projected.
        viewer: Seat,
    },
    /// No legal move could be constructed from the provided player view.
    #[error("no legal action available: {reason}")]
    NoLegalAction {
        /// Short explanation of why no legal action exists.
        reason: &'static str,
    },
}

/// Polymorphic AI entrypoint selecting a legal action for either Klasik Okey or 101 Okey
/// strictly from a viewer-scoped [`PlayerView`].
pub fn choose_action(
    view: &PlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<SuggestedAction, AiError> {
    match view {
        PlayerView::Classic(classic_view) => Ok(SuggestedAction::Classic(choose_classic_action(
            classic_view,
            difficulty,
            rng,
        )?)),
        PlayerView::Okey101(okey101_view) => Ok(SuggestedAction::Okey101(choose_okey101_action(
            okey101_view,
            difficulty,
            rng,
        )?)),
    }
}
