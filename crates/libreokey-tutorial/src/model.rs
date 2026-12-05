//! Data models for tutorial tiers, identifiers, catalog descriptors, spotlight targets,
//! expected move matchers, step specifications, progress tracking, hints, and step outcomes.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use libreokey_101::{LayOffPlacement, MeldId, Okey101Action};
use libreokey_ai::{MoveHint, SuggestedAction};
use libreokey_classic::ClassicAction;
use libreokey_core::{PlayMode, Seat, TileId, VariantId};
use libreokey_view::PlayerEvent;
use serde::{Deserialize, Serialize};

use crate::error::TutorialError;

/// Learner seat used across all interactive LibreOkey tutorials (`Seat::South`).
pub const LEARNER_SEAT: Seat = Seat::South;

/// Curriculum difficulty tier grouping tutorials into **Temel** (`Basic`) and **İleri Seviye**
/// (`Advanced`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorialTier {
    /// Foundational rules and modes (**Temel Öğreticiler**).
    Basic,
    /// Tactical mastery, tile counting, Katlamalı play, and penalty avoidance
    /// (**İleri Seviye Öğreticiler**).
    Advanced,
}

impl TutorialTier {
    /// Returns the stable `snake_case` slug for this tier (`"basic"` or `"advanced"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Advanced => "advanced",
        }
    }

    /// Returns the localization key for this tier's display name.
    pub const fn name_key(self) -> &'static str {
        match self {
            Self::Basic => "tutorial.tier.basic",
            Self::Advanced => "tutorial.tier.advanced",
        }
    }

    /// Returns the Turkish display label for this tier.
    pub const fn name_tr(self) -> &'static str {
        match self {
            Self::Basic => "Temel",
            Self::Advanced => "İleri Seviye",
        }
    }

    /// Returns the English display label for this tier.
    pub const fn name_en(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Advanced => "Advanced",
        }
    }
}

impl fmt::Display for TutorialTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Strongly typed identifier for every built-in deterministic tutorial scenario.
///
/// Serializes to and from stable `snake_case` slugs so client persistence and localization tables
/// remain decoupled from Rust enum formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorialId {
    /// **Temel 1**: Klasik Okey Temelleri (gösterge, real Okey wildcard, drawing, sets/runs, finish).
    ClassicBasics,
    /// **Temel 2**: 101 Okey Temelleri (101 threshold, laying off / işleme, avoiding `+101` penalty).
    Okey101Basics,
    /// **Temel 3**: Ortili (2v2) Mod (partner at North, team scoring & cooperative play).
    PartnershipMode,
    /// **İleri 1**: Taş Sayma & Rakip Okuma (counting visible discards to avoid dead outs & feeding).
    TileCountingAndReading,
    /// **İleri 2**: Çifte Gitme & Okey Saklama (7-pair `Çifte` 2x + discarding real Okey for 4x).
    PairsAndOkeyHoarding,
    /// **İleri 3**: 101 Katlamalı & İşleme Taktikleri (exceeding previous opener, lay-off, `SwapWildcard`).
    Okey101FoldingAndLayoff,
    /// **İleri 4**: Risk/Ceza Yönetimi (`işler taş` guard, non-winning Okey traps, safe winning Okey).
    RiskAndPenaltyManagement,
}

impl TutorialId {
    /// All seven built-in tutorials in canonical curriculum order (3 Basic + 4 Advanced).
    pub const ALL: [Self; 7] = [
        Self::ClassicBasics,
        Self::Okey101Basics,
        Self::PartnershipMode,
        Self::TileCountingAndReading,
        Self::PairsAndOkeyHoarding,
        Self::Okey101FoldingAndLayoff,
        Self::RiskAndPenaltyManagement,
    ];

    /// Returns the stable `snake_case` slug for this tutorial.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClassicBasics => "classic_basics",
            Self::Okey101Basics => "okey101_basics",
            Self::PartnershipMode => "partnership_mode",
            Self::TileCountingAndReading => "tile_counting_and_reading",
            Self::PairsAndOkeyHoarding => "pairs_and_okey_hoarding",
            Self::Okey101FoldingAndLayoff => "okey101_folding_and_layoff",
            Self::RiskAndPenaltyManagement => "risk_and_penalty_management",
        }
    }

    /// Returns the curriculum tier (`Basic` or `Advanced`) for this tutorial.
    pub const fn tier(self) -> TutorialTier {
        match self {
            Self::ClassicBasics | Self::Okey101Basics | Self::PartnershipMode => {
                TutorialTier::Basic
            }
            Self::TileCountingAndReading
            | Self::PairsAndOkeyHoarding
            | Self::Okey101FoldingAndLayoff
            | Self::RiskAndPenaltyManagement => TutorialTier::Advanced,
        }
    }

    /// Returns the canonical variant slug ([`VariantId::CLASSIC`] or [`VariantId::OKEY_101`]).
    pub const fn variant_id(self) -> &'static str {
        match self {
            Self::ClassicBasics
            | Self::PartnershipMode
            | Self::TileCountingAndReading
            | Self::PairsAndOkeyHoarding => VariantId::CLASSIC,
            Self::Okey101Basics
            | Self::Okey101FoldingAndLayoff
            | Self::RiskAndPenaltyManagement => VariantId::OKEY_101,
        }
    }

    /// Returns the [`PlayMode`] configured for this tutorial.
    pub const fn play_mode(self) -> PlayMode {
        match self {
            Self::PartnershipMode => PlayMode::Partnership,
            _ => PlayMode::Solo,
        }
    }
}

impl fmt::Display for TutorialId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for TutorialId {
    type Err = TutorialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "classic_basics" => Ok(Self::ClassicBasics),
            "okey101_basics" => Ok(Self::Okey101Basics),
            "partnership_mode" => Ok(Self::PartnershipMode),
            "tile_counting_and_reading" => Ok(Self::TileCountingAndReading),
            "pairs_and_okey_hoarding" => Ok(Self::PairsAndOkeyHoarding),
            "okey101_folding_and_layoff" => Ok(Self::Okey101FoldingAndLayoff),
            "risk_and_penalty_management" => Ok(Self::RiskAndPenaltyManagement),
            other => Err(TutorialError::UnknownTutorialId(other.to_owned())),
        }
    }
}

/// Static catalog metadata describing a tutorial scenario for desktop and mobile selection menus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialDescriptor {
    /// Strongly typed tutorial identifier.
    pub id: TutorialId,
    /// Curriculum tier (`Basic` or `Advanced`).
    pub tier: TutorialTier,
    /// Canonical game variant slug (`"classic"` or `"okey101"`).
    pub variant_id: Cow<'static, str>,
    /// Table play mode (`Solo` or `Partnership`).
    pub play_mode: PlayMode,
    /// Total number of interactive learner steps in this tutorial.
    pub step_count: usize,
    /// Localization key for the tutorial title.
    pub title_key: Cow<'static, str>,
    /// Localization key for the tutorial description/summary.
    pub summary_key: Cow<'static, str>,
    /// Turkish display title.
    pub title_tr: Cow<'static, str>,
    /// English display title.
    pub title_en: Cow<'static, str>,
    /// Turkish short summary.
    pub summary_tr: Cow<'static, str>,
    /// English short summary.
    pub summary_en: Cow<'static, str>,
}

/// UI element spotlighted by desktop (`pc#3`) and mobile (`android#3`) clients alongside
/// "Şimdi buna bas / Press this now" callouts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum SpotlightTarget {
    /// Highlight a single physical tile on the learner's rack.
    RackTile {
        /// Tile identifier to highlight on the rack.
        tile_id: TileId,
    },
    /// Highlight multiple physical tiles on the learner's rack (e.g. an opening meld group).
    RackTiles {
        /// Ordered tile identifiers to highlight on the rack.
        tile_ids: Vec<TileId>,
    },
    /// Highlight the center draw stock pile.
    StockPile,
    /// Highlight a specific seat's face-up discard pile.
    DiscardPile {
        /// Seat whose discard pile should be spotlighted.
        seat: Seat,
    },
    /// Highlight the round indicator (`gösterge`) tile on the center table.
    IndicatorTile,
    /// Highlight a publicly opened 101 Okey table meld.
    TableMeld {
        /// Identifier of the opened table meld.
        meld_id: MeldId,
    },
    /// Highlight a named UI action button (e.g. `"declare_indicator"`, `"draw_stock"`,
    /// `"draw_discard"`, `"open_series"`, `"lay_off"`, `"finish_round"`, `"hint"`).
    ActionButton {
        /// Stable action button identifier recognized by client UIs.
        action_id: Cow<'static, str>,
    },
    /// Highlight the partner seat badge across the table (2v2 Ortili).
    PartnerBadge {
        /// Partner seat (typically `Seat::North` across from `Seat::South`).
        seat: Seat,
    },
}

impl SpotlightTarget {
    /// Convenience constructor for [`SpotlightTarget::ActionButton`] from a static action ID.
    pub const fn action_button(action_id: &'static str) -> Self {
        Self::ActionButton {
            action_id: Cow::Borrowed(action_id),
        }
    }
}

/// Polymorphic action submitted by a learner (or scripted opponent) during a tutorial session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "variant", content = "action", rename_all = "snake_case")]
pub enum TutorialAction {
    /// Action for a Klasik (Düz) Okey tutorial.
    Classic(ClassicAction),
    /// Action for a 101 Okey tutorial.
    Okey101(Okey101Action),
}

impl TutorialAction {
    /// Returns the canonical variant slug for this action (`"classic"` or `"okey101"`).
    pub const fn variant_id(&self) -> &'static str {
        match self {
            Self::Classic(_) => VariantId::CLASSIC,
            Self::Okey101(_) => VariantId::OKEY_101,
        }
    }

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

impl From<ClassicAction> for TutorialAction {
    fn from(action: ClassicAction) -> Self {
        Self::Classic(action)
    }
}

impl From<Okey101Action> for TutorialAction {
    fn from(action: Okey101Action) -> Self {
        Self::Okey101(action)
    }
}

impl From<SuggestedAction> for TutorialAction {
    fn from(action: SuggestedAction) -> Self {
        match action {
            SuggestedAction::Classic(a) => Self::Classic(a),
            SuggestedAction::Okey101(a) => Self::Okey101(a),
        }
    }
}

/// Deterministic matcher defining which legal action(s) satisfy a tutorial step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "match_kind", rename_all = "snake_case")]
pub enum ExpectedMove {
    /// Requires an exact [`ClassicAction`] match.
    ExactClassic {
        /// Exact Klasik Okey action required.
        action: ClassicAction,
    },
    /// Accepts any legal Klasik [`ClassicAction::Discard`] whose tile is in `allowed_tile_ids`.
    ClassicDiscardOneOf {
        /// Set of acceptable tile IDs to discard.
        allowed_tile_ids: Vec<TileId>,
    },
    /// Accepts any legal Klasik [`ClassicAction::Discard`] whose tile is NOT in `forbidden_tile_ids`.
    ClassicDiscardExcept {
        /// Disallowed tile IDs (e.g. tiles that break a meld or feed the next seat).
        forbidden_tile_ids: Vec<TileId>,
    },
    /// Accepts any legal Klasik [`ClassicAction::FinishRound`], optionally requiring a real Okey
    /// wildcard as the 15th discarded tile.
    ClassicFinish {
        /// When `true`, the discarded finishing tile must be a real Okey wildcard (`2x`/`4x`).
        require_okey_discard: bool,
    },
    /// Requires an exact [`Okey101Action`] match.
    ExactOkey101 {
        /// Exact 101 Okey action required.
        action: Okey101Action,
    },
    /// Accepts any legal 101 [`Okey101Action::OpenSeries`] meeting `min_points` and including all
    /// `required_tiles` (regardless of meld or tile ordering).
    Okey101OpenSeries {
        /// Minimum total point value required for this step's opening.
        min_points: u16,
        /// Physical tiles that must be included somewhere within the opened melds.
        required_tiles: Vec<TileId>,
    },
    /// Accepts a specific 101 [`Okey101Action::LayOff`] (`işleme` or `SwapWildcard`).
    Okey101LayOff {
        /// Tile ID being laid off from the learner's rack.
        tile_id: TileId,
        /// Opened table meld receiving the lay-off.
        target_meld_id: MeldId,
        /// Required placement mode (`ExtendRunLow`, `ExtendRunHigh`, `ExtendSet`, `SwapWildcard`).
        placement: LayOffPlacement,
    },
    /// Accepts any legal 101 [`Okey101Action::Discard`] that incurs zero foul penalty (`is_safe`),
    /// respects `forbidden_tile_ids`, and (if non-empty) belongs to `allowed_tile_ids`.
    Okey101SafeDiscard {
        /// Optional allow-list of preferred safe tiles (if empty, any safe non-forbidden tile passes).
        allowed_tile_ids: Vec<TileId>,
        /// Explicitly disallowed tile IDs for this step.
        forbidden_tile_ids: Vec<TileId>,
    },
    /// Accepts a winning 101 [`Okey101Action::Discard`] of `tile_id` (optionally requiring a real
    /// Okey discard).
    Okey101FinishDiscard {
        /// Final tile ID discarded to win the round.
        tile_id: TileId,
        /// When `true`, verifies the finishing discard is a real Okey wildcard.
        require_okey_discard: bool,
    },
}

/// Deterministic opponent or partner move executed automatically by the tutorial engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptedOpponentMove {
    /// Seat performing the scripted move.
    pub seat: Seat,
    /// Rules-legal action applied through the authoritative game engine.
    pub action: TutorialAction,
}

/// Specification of a single interactive step within a tutorial scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialStepSpec {
    /// Zero-based index of this step within the tutorial scenario.
    pub step_index: usize,
    /// Localization key for the step title.
    pub title_key: Cow<'static, str>,
    /// Localization key for the learner instruction.
    pub instruction_key: Cow<'static, str>,
    /// Localization key for the curated hint.
    pub hint_key: Cow<'static, str>,
    /// Localization key for wrong-move guidance feedback.
    pub wrong_move_key: Cow<'static, str>,
    /// Turkish step title.
    pub title_tr: Cow<'static, str>,
    /// English step title.
    pub title_en: Cow<'static, str>,
    /// Turkish learner instruction.
    pub instruction_tr: Cow<'static, str>,
    /// English learner instruction.
    pub instruction_en: Cow<'static, str>,
    /// Turkish curated hint.
    pub hint_tr: Cow<'static, str>,
    /// English curated hint.
    pub hint_en: Cow<'static, str>,
    /// Turkish guidance message displayed when the learner makes a wrong move.
    pub wrong_move_tr: Cow<'static, str>,
    /// English guidance message displayed when the learner makes a wrong move.
    pub wrong_move_en: Cow<'static, str>,
    /// UI target to highlight with a spotlight ring/overlay.
    pub spotlight: SpotlightTarget,
    /// Localization key for the guided CTA label (e.g. `"tutorial.cta.press_now"`).
    pub prompt_cta_key: Cow<'static, str>,
    /// Turkish CTA text (e.g. `"Şimdi buna bas"`).
    pub prompt_cta_tr: Cow<'static, str>,
    /// English CTA text (e.g. `"Press this now"`).
    pub prompt_cta_en: Cow<'static, str>,
    /// Rule matcher determining whether a submitted move completes this step.
    pub expected: ExpectedMove,
    /// Canonical legal move satisfying `expected` (exposed in hints and automated walkthroughs).
    pub canonical_action: TutorialAction,
    /// Deterministic opponent/partner turns executed immediately after this step succeeds.
    pub scripted_opponent_turns: Vec<ScriptedOpponentMove>,
}

/// Snapshot of a learner's progress through an active or completed tutorial session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialProgress {
    /// Active tutorial identifier.
    pub tutorial_id: TutorialId,
    /// Current zero-based step index (equals `total_steps` once completed).
    pub step_index: usize,
    /// Total number of interactive steps in the tutorial.
    pub total_steps: usize,
    /// `true` once the learner has completed all steps.
    pub completed: bool,
    /// Cumulative number of wrong moves submitted during this session.
    pub mistakes_made: u32,
    /// Cumulative number of hints requested during this session.
    pub hints_used: u32,
}

/// Curated step hint optionally paired with a live zero-leakage AI hint from [`libreokey_ai`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorialHint {
    /// Zero-based step index this hint applies to.
    pub step_index: usize,
    /// Localization key for the curated hint message.
    pub hint_key: Cow<'static, str>,
    /// Curated Turkish hint explanation.
    pub hint_tr: Cow<'static, str>,
    /// Curated English hint explanation.
    pub hint_en: Cow<'static, str>,
    /// UI element to spotlight for this hint.
    pub spotlight: SpotlightTarget,
    /// Canonical tutorial action that completes the current step (`None` if already completed).
    pub suggested_tutorial_action: Option<TutorialAction>,
    /// Optional live tactical hint computed strictly from `Seat::South`'s [`libreokey_view::PlayerView`]
    /// via [`libreokey_ai::suggest_hint`].
    pub ai_hint: Option<MoveHint<SuggestedAction>>,
}

/// Result returned by `TutorialSession::submit_action`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum StepOutcome {
    /// Learner submitted a non-matching or illegal move; game state remains untouched.
    WrongMove {
        /// Localization key for the corrective feedback message.
        feedback_key: Cow<'static, str>,
        /// Turkish corrective feedback.
        feedback_tr: Cow<'static, str>,
        /// English corrective feedback.
        feedback_en: Cow<'static, str>,
        /// UI element to spotlight so the learner sees what to press next.
        spotlight: SpotlightTarget,
        /// Localization key for this step's curated hint.
        expected_hint_key: Cow<'static, str>,
        /// Optional rule-engine validation error if the move was also rules-illegal.
        rule_error: Option<String>,
    },
    /// Learner completed the current step and advanced to `next_step_index`.
    Advanced {
        /// Zero-based index of the next active step.
        next_step_index: usize,
        /// Zero-leakage [`PlayerEvent`]s emitted by the learner's action.
        events: Vec<PlayerEvent>,
        /// Zero-leakage [`PlayerEvent`]s emitted by scripted opponent/partner follow-up turns.
        opponent_events: Vec<PlayerEvent>,
    },
    /// Learner completed the final step of the tutorial scenario.
    Completed {
        /// Localization key for the tutorial completion summary.
        summary_key: Cow<'static, str>,
        /// Turkish completion summary.
        summary_tr: Cow<'static, str>,
        /// English completion summary.
        summary_en: Cow<'static, str>,
        /// Total interactive steps completed.
        total_steps: usize,
        /// Total mistakes made during this session.
        mistakes_made: u32,
        /// Total hints requested during this session.
        hints_used: u32,
        /// Zero-leakage [`PlayerEvent`]s emitted by the learner's final action.
        events: Vec<PlayerEvent>,
        /// Zero-leakage [`PlayerEvent`]s emitted by any trailing scripted turns.
        opponent_events: Vec<PlayerEvent>,
    },
}
