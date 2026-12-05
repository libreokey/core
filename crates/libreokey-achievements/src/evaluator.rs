//! Deterministic achievement evaluation from Klasik Okey, 101 Okey, and meta progression events.

use std::collections::BTreeSet;

use libreokey_101::{
    FoldingMode, LayOffPlacement, Okey101Event, Okey101RoundSummary, OpenKind,
    RoundOutcome as Okey101RoundOutcome, ScoreDeltas as Okey101ScoreDeltas,
};
use libreokey_classic::{
    ClassicEvent, ClassicRoundSummary, FinishKind as ClassicFinishKind,
    RoundOutcome as ClassicRoundOutcome,
};
use libreokey_core::{PlayMode, Seat};
use serde::{Deserialize, Serialize};

use crate::catalog::{AchievementId, AchievementScope, AchievementTier};

/// Minimum initial series opening sum required in Katlamalı (`Folding`) mode to unlock
/// [`AchievementId::Okey101KatlamaliOpener`].
pub const KATLAMALI_HIGH_OPEN_THRESHOLD: u16 = 130;

/// Minimum initial pairs count required to unlock [`AchievementId::Okey101FivePairsOpen`].
pub const FIVE_PAIRS_OPEN_THRESHOLD: usize = 5;

/// Case-insensitive AI difficulty label that qualifies for [`AchievementId::SingleplayerHardAiWin`].
pub const HARD_AI_DIFFICULTY_LABEL: &str = "hard";

/// Play environment and verification scope for a round or match.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum MatchScope {
    /// Offline single-player table against local AI opponents.
    OfflineSinglePlayer {
        /// Optional AI difficulty label (e.g. `"easy"`, `"medium"`, `"hard"`).
        ai_difficulty: Option<String>,
    },
    /// Offline local pass-and-play (Hotseat) table on a single device.
    OfflineHotseat,
    /// Server-verified casual/public online table.
    OnlineCasual,
    /// Server-verified online friend table (room code / private table).
    OnlineFriendTable,
    /// Server-verified online Ranked matchmaking table.
    OnlineRanked,
}

impl MatchScope {
    /// Returns `true` if this scope is server-verified online play.
    pub const fn is_online(&self) -> bool {
        matches!(
            self,
            Self::OnlineCasual | Self::OnlineFriendTable | Self::OnlineRanked
        )
    }

    /// Returns `true` if this scope is local offline play.
    pub const fn is_local(&self) -> bool {
        !self.is_online()
    }

    /// Returns `true` if this scope represents an offline single-player match against Hard AI.
    pub fn is_hard_ai(&self) -> bool {
        matches!(
            self,
            Self::OfflineSinglePlayer {
                ai_difficulty: Some(label),
            } if label.trim().eq_ignore_ascii_case(HARD_AI_DIFFICULTY_LABEL)
        )
    }

    /// Returns `true` if an achievement with `achievement_scope` may be unlocked in this match scope.
    ///
    /// - [`AchievementScope::OnlineVerified`] is strictly restricted to online scopes.
    /// - [`AchievementScope::LocalSinglePlayer`] is strictly restricted to local offline scopes.
    /// - [`AchievementScope::Both`] is allowed in both local and online scopes.
    pub const fn allows_achievement_scope(&self, achievement_scope: AchievementScope) -> bool {
        match achievement_scope {
            AchievementScope::LocalSinglePlayer => self.is_local(),
            AchievementScope::OnlineVerified => self.is_online(),
            AchievementScope::Both => true,
        }
    }
}

/// Context identifying the match environment, play mode, and target player seat under evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchContext {
    /// Verification and play-environment scope for this match.
    pub scope: MatchScope,
    /// Play mode for the table (`Solo` or `Partnership` / 2v2 Ortili).
    pub play_mode: PlayMode,
    /// Seat belonging to the player whose progress is being evaluated.
    pub target_seat: Seat,
}

impl MatchContext {
    /// Creates a new [`MatchContext`].
    pub const fn new(scope: MatchScope, play_mode: PlayMode, target_seat: Seat) -> Self {
        Self {
            scope,
            play_mode,
            target_seat,
        }
    }
}

/// Persistent per-player achievement unlock state and cumulative milestone counters.
///
/// Authoritative servers store an online-only instance per player account, while clients
/// store a local instance for offline single-player and Hotseat sessions.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProgressState {
    /// Already-unlocked achievements (enforces strict idempotency).
    pub unlocked: BTreeSet<AchievementId>,
    /// Cumulative Klasik (Düz) Okey round wins.
    pub classic_wins: u32,
    /// Cumulative 101 Okey round wins.
    pub okey101_wins: u32,
    /// Cumulative 2v2 Ortili (partnership) round wins across Klasik and 101 Okey.
    pub partnership_wins: u32,
    /// Cumulative server-verified online round wins across all variants.
    pub online_wins: u32,
    /// Current consecutive server-verified online round win streak (resets to `0` on online loss;
    /// preserved on stock-exhaustion draws).
    pub current_online_win_streak: u32,
    /// Highest consecutive server-verified online win streak ever achieved.
    pub best_online_win_streak: u32,
    /// Cumulative server-verified online friend-table rounds completed.
    pub online_friend_table_rounds: u32,
    /// Cumulative server-verified online Ranked round wins.
    pub online_ranked_wins: u32,
    /// Cumulative server-verified online training/placement matches completed.
    pub online_training_matches_completed: u32,
    /// Distinct interactive tutorial tracks completed locally.
    pub completed_tutorials: BTreeSet<String>,
}

impl PlayerProgressState {
    /// Creates an empty [`PlayerProgressState`] with no unlocks and all counters at zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if `id` has already been unlocked.
    pub fn is_unlocked(&self, id: AchievementId) -> bool {
        self.unlocked.contains(&id)
    }

    /// Returns a read-only reference to the set of unlocked [`AchievementId`]s.
    pub fn unlocked_ids(&self) -> &BTreeSet<AchievementId> {
        &self.unlocked
    }

    /// Returns the current progress value for `id` (clamped at its `target_progress` if unlocked).
    pub fn progress_for(&self, id: AchievementId) -> u32 {
        let target = id.definition().target_progress;
        if self.is_unlocked(id) {
            return target;
        }
        let raw = match id {
            AchievementId::FirstClassicWin | AchievementId::ClassicVeteran10 => self.classic_wins,
            AchievementId::Okey101FirstWin | AchievementId::Okey101Veteran10 => self.okey101_wins,
            AchievementId::PartnershipSynergy | AchievementId::PartnershipChampions10 => {
                self.partnership_wins
            }
            AchievementId::OnlineFirstVictory | AchievementId::OnlineVeteran50 => self.online_wins,
            AchievementId::OnlineWinStreak3 | AchievementId::OnlineWinStreak5 => {
                self.best_online_win_streak
            }
            AchievementId::OnlineSocialHost | AchievementId::OnlineSocialRegular10 => {
                self.online_friend_table_rounds
            }
            AchievementId::OnlineRankedPlacement => self.online_training_matches_completed,
            AchievementId::OnlineRankedFirstWin => self.online_ranked_wins,
            AchievementId::TutorialGraduate => self.completed_tutorials.len() as u32,
            AchievementId::ClassicPairsFinish
            | AchievementId::ClassicOkeyDiscardFinish
            | AchievementId::ClassicDoubleOkeyPairs
            | AchievementId::ClassicGostergeDeclarer
            | AchievementId::Okey101EldenFinish
            | AchievementId::Okey101OkeyDiscardFinish
            | AchievementId::Okey101EldenOkeyMaster
            | AchievementId::Okey101CleanRound
            | AchievementId::Okey101WildcardSwap
            | AchievementId::Okey101KatlamaliOpener
            | AchievementId::Okey101FivePairsOpen
            | AchievementId::SingleplayerHardAiWin => 0,
        };
        raw.min(target)
    }
}

/// Notification payload emitted when a player newly unlocks an achievement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchievementUnlock {
    /// Identifier of the newly unlocked achievement.
    pub id: AchievementId,
    /// Scope classification of the unlocked achievement.
    pub scope: AchievementScope,
    /// Prestige tier of the unlocked achievement.
    pub tier: AchievementTier,
    /// Progress counter value at the moment of unlock (`>= target_progress`).
    pub progress: u32,
    /// Target progress threshold required for this achievement.
    pub target_progress: u32,
}

/// Non-round progression events evaluated outside a single Klasik or 101 round.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum MetaAchievementEvent {
    /// Player completed an interactive local tutorial track (e.g. `"basic"`, `"advanced"`).
    TutorialCompleted {
        /// Stable identifier for the completed tutorial track.
        tutorial_id: String,
    },
    /// Player completed a server-verified online training/placement match toward Ranked access.
    OnlineTrainingMatchCompleted,
    /// Player hosted or completed a server-verified online friend-table session.
    OnlineFriendTableCompleted,
}

/// Deterministically evaluates a completed Klasik (Düz) Okey round against `progress` and returns
/// all newly unlocked achievements in canonical [`AchievementId`] order.
///
/// Guarantees:
/// - **Idempotent**: achievements already present in `progress.unlocked` are never returned again.
/// - **Scope-enforced**: `OnlineVerified` achievements only unlock in online scopes and
///   `LocalSinglePlayer` achievements only unlock in local scopes.
/// - **Deterministic**: pure function of `(context, events, summary, progress)` with zero RNG or
///   wall-clock dependencies.
pub fn evaluate_classic_round(
    context: &MatchContext,
    events: &[ClassicEvent],
    summary: &ClassicRoundSummary,
    progress: &mut PlayerProgressState,
) -> Vec<AchievementUnlock> {
    let mut unlocks = Vec::new();
    let target_seat = context.target_seat;

    let declared_gosterge = summary.indicator_declared_by == Some(target_seat)
        || events.iter().any(|event| {
            matches!(
                event,
                ClassicEvent::IndicatorDeclared { seat, .. } if *seat == target_seat
            )
        });
    if declared_gosterge {
        try_unlock(
            AchievementId::ClassicGostergeDeclarer,
            &context.scope,
            1,
            progress,
            &mut unlocks,
        );
    }

    let is_partnership =
        summary.play_mode == PlayMode::Partnership || context.play_mode == PlayMode::Partnership;

    let (is_side_win, is_draw) = match &summary.outcome {
        ClassicRoundOutcome::DrawStockExhausted => (false, true),
        ClassicRoundOutcome::Won {
            winner,
            winning_team,
            finish_kind,
            discarded_okey,
            ..
        } => {
            let is_personal_win = *winner == target_seat;
            let side_won = if is_partnership {
                *winning_team == target_seat.team()
            } else {
                is_personal_win
            };

            if side_won {
                progress.classic_wins = progress.classic_wins.saturating_add(1);
                try_unlock(
                    AchievementId::FirstClassicWin,
                    &context.scope,
                    progress.classic_wins,
                    progress,
                    &mut unlocks,
                );
                try_unlock(
                    AchievementId::ClassicVeteran10,
                    &context.scope,
                    progress.classic_wins,
                    progress,
                    &mut unlocks,
                );

                if is_partnership {
                    progress.partnership_wins = progress.partnership_wins.saturating_add(1);
                    try_unlock(
                        AchievementId::PartnershipSynergy,
                        &context.scope,
                        progress.partnership_wins,
                        progress,
                        &mut unlocks,
                    );
                    try_unlock(
                        AchievementId::PartnershipChampions10,
                        &context.scope,
                        progress.partnership_wins,
                        progress,
                        &mut unlocks,
                    );
                }

                if is_personal_win {
                    let is_pairs = matches!(finish_kind, ClassicFinishKind::Pairs);
                    if is_pairs {
                        try_unlock(
                            AchievementId::ClassicPairsFinish,
                            &context.scope,
                            1,
                            progress,
                            &mut unlocks,
                        );
                    }
                    if *discarded_okey {
                        try_unlock(
                            AchievementId::ClassicOkeyDiscardFinish,
                            &context.scope,
                            1,
                            progress,
                            &mut unlocks,
                        );
                    }
                    if is_pairs && *discarded_okey {
                        try_unlock(
                            AchievementId::ClassicDoubleOkeyPairs,
                            &context.scope,
                            1,
                            progress,
                            &mut unlocks,
                        );
                    }
                }
            }

            (side_won, false)
        }
    };

    evaluate_shared_round_milestones(context, is_side_win, is_draw, progress, &mut unlocks);
    unlocks.sort_by_key(|u| u.id);
    unlocks
}

/// Deterministically evaluates a completed 101 Okey round against `progress` and returns all
/// newly unlocked achievements in canonical [`AchievementId`] order.
///
/// Guarantees:
/// - **Idempotent**: achievements already present in `progress.unlocked` are never returned again.
/// - **Scope-enforced**: `OnlineVerified` achievements only unlock in online scopes and
///   `LocalSinglePlayer` achievements only unlock in local scopes.
/// - **Deterministic**: pure function of `(context, events, summary, progress)` with zero RNG or
///   wall-clock dependencies.
pub fn evaluate_okey101_round(
    context: &MatchContext,
    events: &[Okey101Event],
    summary: &Okey101RoundSummary,
    progress: &mut PlayerProgressState,
) -> Vec<AchievementUnlock> {
    let mut unlocks = Vec::new();
    let target_seat = context.target_seat;
    let breakdown = &summary.breakdowns[target_seat.index()];

    let swapped_wildcard = events.iter().any(|event| {
        matches!(
            event,
            Okey101Event::TileLaidOff {
                seat,
                placement: LayOffPlacement::SwapWildcard,
                ..
            } if *seat == target_seat
        )
    });
    if swapped_wildcard {
        try_unlock(
            AchievementId::Okey101WildcardSwap,
            &context.scope,
            1,
            progress,
            &mut unlocks,
        );
    }

    let opened_five_pairs = matches!(
        breakdown.opened,
        Some(OpenKind::Pairs { initial_pairs }) if initial_pairs >= FIVE_PAIRS_OPEN_THRESHOLD
    ) || events.iter().any(|event| {
        matches!(
            event,
            Okey101Event::PairsOpened {
                seat,
                pair_count,
                is_initial_open: true,
            } if *seat == target_seat && *pair_count >= FIVE_PAIRS_OPEN_THRESHOLD
        )
    });
    if opened_five_pairs {
        try_unlock(
            AchievementId::Okey101FivePairsOpen,
            &context.scope,
            1,
            progress,
            &mut unlocks,
        );
    }

    let is_katlamali = events.iter().any(|event| {
        matches!(
            event,
            Okey101Event::RoundStarted {
                folding: FoldingMode::Folding,
                ..
            }
        )
    });
    let opened_high_series = matches!(
        breakdown.opened,
        Some(OpenKind::Series { initial_points }) if initial_points >= KATLAMALI_HIGH_OPEN_THRESHOLD
    ) || events.iter().any(|event| {
        matches!(
            event,
            Okey101Event::SeriesOpened {
                seat,
                total_points,
                is_initial_open: true,
                ..
            } if *seat == target_seat && *total_points >= KATLAMALI_HIGH_OPEN_THRESHOLD
        )
    });
    if is_katlamali && opened_high_series {
        try_unlock(
            AchievementId::Okey101KatlamaliOpener,
            &context.scope,
            1,
            progress,
            &mut unlocks,
        );
    }

    let is_partnership = matches!(summary.deltas, Okey101ScoreDeltas::Partnership { .. })
        || context.play_mode == PlayMode::Partnership;

    let (is_side_win, is_draw) = match &summary.outcome {
        Okey101RoundOutcome::Draw => (false, true),
        Okey101RoundOutcome::Win {
            winner,
            winning_team,
            finish_kind,
            ..
        } => {
            let is_personal_win = *winner == target_seat;
            let side_won = if is_partnership {
                winning_team.unwrap_or_else(|| winner.team()) == target_seat.team()
            } else {
                is_personal_win
            };

            if side_won {
                progress.okey101_wins = progress.okey101_wins.saturating_add(1);
                try_unlock(
                    AchievementId::Okey101FirstWin,
                    &context.scope,
                    progress.okey101_wins,
                    progress,
                    &mut unlocks,
                );
                try_unlock(
                    AchievementId::Okey101Veteran10,
                    &context.scope,
                    progress.okey101_wins,
                    progress,
                    &mut unlocks,
                );

                if is_partnership {
                    progress.partnership_wins = progress.partnership_wins.saturating_add(1);
                    try_unlock(
                        AchievementId::PartnershipSynergy,
                        &context.scope,
                        progress.partnership_wins,
                        progress,
                        &mut unlocks,
                    );
                    try_unlock(
                        AchievementId::PartnershipChampions10,
                        &context.scope,
                        progress.partnership_wins,
                        progress,
                        &mut unlocks,
                    );
                }

                let has_in_round_penalty = breakdown.in_round_penalties > 0
                    || events.iter().any(|event| {
                        matches!(
                            event,
                            Okey101Event::PenaltyApplied(record)
                                if record.seat == target_seat && record.points > 0
                        )
                    });
                if !has_in_round_penalty {
                    try_unlock(
                        AchievementId::Okey101CleanRound,
                        &context.scope,
                        1,
                        progress,
                        &mut unlocks,
                    );
                }

                if is_personal_win {
                    if finish_kind.is_elden() {
                        try_unlock(
                            AchievementId::Okey101EldenFinish,
                            &context.scope,
                            1,
                            progress,
                            &mut unlocks,
                        );
                    }
                    if finish_kind.is_okey_discard() {
                        try_unlock(
                            AchievementId::Okey101OkeyDiscardFinish,
                            &context.scope,
                            1,
                            progress,
                            &mut unlocks,
                        );
                    }
                    if finish_kind.is_elden() && finish_kind.is_okey_discard() {
                        try_unlock(
                            AchievementId::Okey101EldenOkeyMaster,
                            &context.scope,
                            1,
                            progress,
                            &mut unlocks,
                        );
                    }
                }
            }

            (side_won, false)
        }
    };

    evaluate_shared_round_milestones(context, is_side_win, is_draw, progress, &mut unlocks);
    unlocks.sort_by_key(|u| u.id);
    unlocks
}

/// Deterministically evaluates a non-round [`MetaAchievementEvent`] (tutorials, Ranked placement
/// training matches, friend table completions) against `progress`.
pub fn evaluate_meta_event(
    event: &MetaAchievementEvent,
    progress: &mut PlayerProgressState,
) -> Vec<AchievementUnlock> {
    let mut unlocks = Vec::new();

    match event {
        MetaAchievementEvent::TutorialCompleted { tutorial_id } => {
            let trimmed = tutorial_id.trim();
            if !trimmed.is_empty() {
                progress.completed_tutorials.insert(trimmed.to_owned());
                let scope = MatchScope::OfflineSinglePlayer {
                    ai_difficulty: None,
                };
                try_unlock(
                    AchievementId::TutorialGraduate,
                    &scope,
                    progress.completed_tutorials.len() as u32,
                    progress,
                    &mut unlocks,
                );
            }
        }
        MetaAchievementEvent::OnlineTrainingMatchCompleted => {
            progress.online_training_matches_completed =
                progress.online_training_matches_completed.saturating_add(1);
            try_unlock(
                AchievementId::OnlineRankedPlacement,
                &MatchScope::OnlineCasual,
                progress.online_training_matches_completed,
                progress,
                &mut unlocks,
            );
        }
        MetaAchievementEvent::OnlineFriendTableCompleted => {
            progress.online_friend_table_rounds =
                progress.online_friend_table_rounds.saturating_add(1);
            try_unlock(
                AchievementId::OnlineSocialHost,
                &MatchScope::OnlineFriendTable,
                progress.online_friend_table_rounds,
                progress,
                &mut unlocks,
            );
            try_unlock(
                AchievementId::OnlineSocialRegular10,
                &MatchScope::OnlineFriendTable,
                progress.online_friend_table_rounds,
                progress,
                &mut unlocks,
            );
        }
    }

    unlocks.sort_by_key(|u| u.id);
    unlocks
}

fn evaluate_shared_round_milestones(
    context: &MatchContext,
    is_side_win: bool,
    is_draw: bool,
    progress: &mut PlayerProgressState,
    unlocks: &mut Vec<AchievementUnlock>,
) {
    if is_side_win && context.scope.is_hard_ai() {
        try_unlock(
            AchievementId::SingleplayerHardAiWin,
            &context.scope,
            1,
            progress,
            unlocks,
        );
    }

    if !context.scope.is_online() {
        return;
    }

    if matches!(context.scope, MatchScope::OnlineFriendTable) {
        progress.online_friend_table_rounds = progress.online_friend_table_rounds.saturating_add(1);
        try_unlock(
            AchievementId::OnlineSocialHost,
            &context.scope,
            progress.online_friend_table_rounds,
            progress,
            unlocks,
        );
        try_unlock(
            AchievementId::OnlineSocialRegular10,
            &context.scope,
            progress.online_friend_table_rounds,
            progress,
            unlocks,
        );
    }

    if is_side_win {
        progress.online_wins = progress.online_wins.saturating_add(1);
        progress.current_online_win_streak = progress.current_online_win_streak.saturating_add(1);
        progress.best_online_win_streak = progress
            .best_online_win_streak
            .max(progress.current_online_win_streak);

        try_unlock(
            AchievementId::OnlineFirstVictory,
            &context.scope,
            progress.online_wins,
            progress,
            unlocks,
        );
        try_unlock(
            AchievementId::OnlineWinStreak3,
            &context.scope,
            progress.current_online_win_streak,
            progress,
            unlocks,
        );
        try_unlock(
            AchievementId::OnlineWinStreak5,
            &context.scope,
            progress.current_online_win_streak,
            progress,
            unlocks,
        );
        try_unlock(
            AchievementId::OnlineVeteran50,
            &context.scope,
            progress.online_wins,
            progress,
            unlocks,
        );

        if matches!(context.scope, MatchScope::OnlineRanked) {
            progress.online_ranked_wins = progress.online_ranked_wins.saturating_add(1);
            try_unlock(
                AchievementId::OnlineRankedFirstWin,
                &context.scope,
                progress.online_ranked_wins,
                progress,
                unlocks,
            );
        }
    } else if !is_draw {
        progress.current_online_win_streak = 0;
    }
}

fn try_unlock(
    id: AchievementId,
    match_scope: &MatchScope,
    progress_value: u32,
    progress: &mut PlayerProgressState,
    unlocks: &mut Vec<AchievementUnlock>,
) {
    let def = id.definition();
    if !match_scope.allows_achievement_scope(def.scope) {
        return;
    }
    if progress_value < def.target_progress {
        return;
    }
    if progress.unlocked.insert(id) {
        unlocks.push(AchievementUnlock {
            id,
            scope: def.scope,
            tier: def.tier,
            progress: progress_value,
            target_progress: def.target_progress,
        });
    }
}
