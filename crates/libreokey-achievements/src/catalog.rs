//! Achievement catalog definitions, scopes, tiers, and deterministic rarest online badge selection.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::AchievementError;

/// Strongly typed identifier for every achievement in the LibreOkey catalog.
///
/// Serializes to and from stable `snake_case` slugs so database records, server APIs, and
/// client localization tables stay decoupled from Rust variant formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementId {
    /// Win your first Klasik (Düz) Okey round.
    FirstClassicWin,
    /// Win a Klasik Okey round with Çifte (7 pairs).
    ClassicPairsFinish,
    /// Win a Klasik Okey round by discarding a real Okey wildcard.
    ClassicOkeyDiscardFinish,
    /// Win a Klasik Okey round with both Çifte (7 pairs) and a real Okey discard (`4x` penalty).
    ClassicDoubleOkeyPairs,
    /// Declare gösterge by revealing the matching indicator tile before your first discard.
    ClassicGostergeDeclarer,
    /// Win 10 Klasik Okey rounds.
    ClassicVeteran10,
    /// Win your first 101 Okey round.
    Okey101FirstWin,
    /// Win a 101 Okey round via Elden Bitme (open and finish on the same turn).
    Okey101EldenFinish,
    /// Win a 101 Okey round by discarding a real Okey wildcard.
    Okey101OkeyDiscardFinish,
    /// Win a 101 Okey round via Elden Bitme AND discarding a real Okey wildcard (`4x` finish).
    Okey101EldenOkeyMaster,
    /// Win a 101 Okey round with zero in-round foul penalties.
    Okey101CleanRound,
    /// Retrieve a real Okey wildcard from an opened table meld (`SwapWildcard` / Okey Çalma).
    Okey101WildcardSwap,
    /// Open in Katlamalı (`Folding`) mode with an initial series total of at least 130 points.
    Okey101KatlamaliOpener,
    /// Initially open a 101 Okey hand with 5 or more pairs (`çift`).
    Okey101FivePairsOpen,
    /// Win 10 rounds of 101 Okey.
    Okey101Veteran10,
    /// Win a 2v2 Ortili (partnership) round in Klasik or 101 Okey.
    PartnershipSynergy,
    /// Win 10 rounds in 2v2 Ortili (partnership) mode.
    PartnershipChampions10,
    /// Win your first server-verified online round.
    OnlineFirstVictory,
    /// Win 3 consecutive server-verified online rounds.
    OnlineWinStreak3,
    /// Win 5 consecutive server-verified online rounds.
    OnlineWinStreak5,
    /// Win 50 server-verified online rounds.
    OnlineVeteran50,
    /// Complete a server-verified online friend-table round.
    OnlineSocialHost,
    /// Complete 10 server-verified online friend-table rounds.
    OnlineSocialRegular10,
    /// Complete 10 server-verified online training/placement matches for Ranked play.
    OnlineRankedPlacement,
    /// Win your first server-verified Ranked round.
    OnlineRankedFirstWin,
    /// Defeat Hard AI opponents in an offline single-player round.
    SingleplayerHardAiWin,
    /// Complete an interactive tutorial track locally.
    TutorialGraduate,
}

impl AchievementId {
    /// All built-in achievement identifiers in canonical catalog order.
    pub const ALL: [Self; 27] = [
        Self::FirstClassicWin,
        Self::ClassicPairsFinish,
        Self::ClassicOkeyDiscardFinish,
        Self::ClassicDoubleOkeyPairs,
        Self::ClassicGostergeDeclarer,
        Self::ClassicVeteran10,
        Self::Okey101FirstWin,
        Self::Okey101EldenFinish,
        Self::Okey101OkeyDiscardFinish,
        Self::Okey101EldenOkeyMaster,
        Self::Okey101CleanRound,
        Self::Okey101WildcardSwap,
        Self::Okey101KatlamaliOpener,
        Self::Okey101FivePairsOpen,
        Self::Okey101Veteran10,
        Self::PartnershipSynergy,
        Self::PartnershipChampions10,
        Self::OnlineFirstVictory,
        Self::OnlineWinStreak3,
        Self::OnlineWinStreak5,
        Self::OnlineVeteran50,
        Self::OnlineSocialHost,
        Self::OnlineSocialRegular10,
        Self::OnlineRankedPlacement,
        Self::OnlineRankedFirstWin,
        Self::SingleplayerHardAiWin,
        Self::TutorialGraduate,
    ];

    /// Returns the stable `snake_case` string slug for this achievement.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirstClassicWin => "first_classic_win",
            Self::ClassicPairsFinish => "classic_pairs_finish",
            Self::ClassicOkeyDiscardFinish => "classic_okey_discard_finish",
            Self::ClassicDoubleOkeyPairs => "classic_double_okey_pairs",
            Self::ClassicGostergeDeclarer => "classic_gosterge_declarer",
            Self::ClassicVeteran10 => "classic_veteran_10",
            Self::Okey101FirstWin => "okey101_first_win",
            Self::Okey101EldenFinish => "okey101_elden_finish",
            Self::Okey101OkeyDiscardFinish => "okey101_okey_discard_finish",
            Self::Okey101EldenOkeyMaster => "okey101_elden_okey_master",
            Self::Okey101CleanRound => "okey101_clean_round",
            Self::Okey101WildcardSwap => "okey101_wildcard_swap",
            Self::Okey101KatlamaliOpener => "okey101_katlamali_opener",
            Self::Okey101FivePairsOpen => "okey101_five_pairs_open",
            Self::Okey101Veteran10 => "okey101_veteran_10",
            Self::PartnershipSynergy => "partnership_synergy",
            Self::PartnershipChampions10 => "partnership_champions_10",
            Self::OnlineFirstVictory => "online_first_victory",
            Self::OnlineWinStreak3 => "online_win_streak_3",
            Self::OnlineWinStreak5 => "online_win_streak_5",
            Self::OnlineVeteran50 => "online_veteran_50",
            Self::OnlineSocialHost => "online_social_host",
            Self::OnlineSocialRegular10 => "online_social_regular_10",
            Self::OnlineRankedPlacement => "online_ranked_placement",
            Self::OnlineRankedFirstWin => "online_ranked_first_win",
            Self::SingleplayerHardAiWin => "singleplayer_hard_ai_win",
            Self::TutorialGraduate => "tutorial_graduate",
        }
    }

    /// Returns the static catalog [`AchievementDefinition`] for this identifier.
    pub fn definition(self) -> &'static AchievementDefinition {
        let index = self as usize;
        &STANDARD_ACHIEVEMENTS[index]
    }
}

impl fmt::Display for AchievementId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AchievementId {
    type Err = AchievementError;

    fn from_str(slug: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|id| id.as_str() == slug)
            .ok_or_else(|| AchievementError::UnknownAchievementId(slug.to_owned()))
    }
}

/// Verification and play-environment scope for an achievement.
///
/// Separates local offline/single-player feats from server-verified online achievements so
/// profiles and online tables only display server-verified online achievement badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementScope {
    /// Earned exclusively in local offline contexts (single-player vs AI, tutorials, Hotseat).
    /// Never eligible for online profile badges.
    LocalSinglePlayer,
    /// Earned exclusively on an authoritative server in online multiplayer contexts.
    OnlineVerified,
    /// Gameplay feat that may be earned in local play or verified on an authoritative server.
    Both,
}

impl AchievementScope {
    /// Returns `true` if this achievement can be earned and verified in online matches
    /// (and is therefore eligible for rarest online badge display when server-verified).
    pub const fn is_online_eligible(self) -> bool {
        matches!(self, Self::OnlineVerified | Self::Both)
    }

    /// Returns `true` if this achievement can be evaluated in local offline contexts.
    pub const fn is_local_eligible(self) -> bool {
        matches!(self, Self::LocalSinglePlayer | Self::Both)
    }
}

/// Thematic category grouping achievements in client UIs and catalogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementCategory {
    /// Klasik (Düz) Okey achievements.
    Classic,
    /// 101 Okey achievements.
    Okey101,
    /// 2v2 Ortili (partnership) achievements across variants.
    Partnership,
    /// General mastery, AI challenges, tutorials, and win streaks.
    Mastery,
    /// Friend tables and social multiplayer milestones.
    Social,
    /// Online Ranked placement and competitive milestones.
    Ranked,
}

/// Prestige tier of an achievement (`Bronze < Silver < Gold < Platinum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementTier {
    /// Entry-level milestone.
    Bronze,
    /// Intermediate achievement.
    Silver,
    /// High-skill or major milestone achievement.
    Gold,
    /// Pinnacle mastery achievement.
    Platinum,
}

/// Static metadata describing a single achievement in the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AchievementDefinition {
    /// Unique stable achievement identifier.
    pub id: AchievementId,
    /// Localization key for the achievement's display title (e.g. `"achievement.first_classic_win.title"`).
    pub title_key: Cow<'static, str>,
    /// Localization key for the achievement's display description.
    pub description_key: Cow<'static, str>,
    /// Scope distinguishing offline-only vs server-verified online achievements.
    pub scope: AchievementScope,
    /// UI category grouping.
    pub category: AchievementCategory,
    /// Prestige tier (`Bronze`, `Silver`, `Gold`, or `Platinum`).
    pub tier: AchievementTier,
    /// Icon asset key displayed for this achievement's badge.
    pub badge_icon: Cow<'static, str>,
    /// Whether this achievement is hidden/secret until unlocked.
    pub hidden: bool,
    /// Cumulative target count required for unlock (`1` for one-shot feats).
    pub target_progress: u32,
}

/// Canonical built-in achievement definitions aligned with [`AchievementId::ALL`].
static STANDARD_ACHIEVEMENTS: [AchievementDefinition; 27] = [
    AchievementDefinition {
        id: AchievementId::FirstClassicWin,
        title_key: Cow::Borrowed("achievement.first_classic_win.title"),
        description_key: Cow::Borrowed("achievement.first_classic_win.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Classic,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_classic_first_win"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::ClassicPairsFinish,
        title_key: Cow::Borrowed("achievement.classic_pairs_finish.title"),
        description_key: Cow::Borrowed("achievement.classic_pairs_finish.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Classic,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_classic_pairs"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::ClassicOkeyDiscardFinish,
        title_key: Cow::Borrowed("achievement.classic_okey_discard_finish.title"),
        description_key: Cow::Borrowed("achievement.classic_okey_discard_finish.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Classic,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_classic_okey_discard"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::ClassicDoubleOkeyPairs,
        title_key: Cow::Borrowed("achievement.classic_double_okey_pairs.title"),
        description_key: Cow::Borrowed("achievement.classic_double_okey_pairs.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Classic,
        tier: AchievementTier::Platinum,
        badge_icon: Cow::Borrowed("badge_classic_double_okey_pairs"),
        hidden: true,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::ClassicGostergeDeclarer,
        title_key: Cow::Borrowed("achievement.classic_gosterge_declarer.title"),
        description_key: Cow::Borrowed("achievement.classic_gosterge_declarer.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Classic,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_classic_gosterge"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::ClassicVeteran10,
        title_key: Cow::Borrowed("achievement.classic_veteran_10.title"),
        description_key: Cow::Borrowed("achievement.classic_veteran_10.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Classic,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_classic_veteran_10"),
        hidden: false,
        target_progress: 10,
    },
    AchievementDefinition {
        id: AchievementId::Okey101FirstWin,
        title_key: Cow::Borrowed("achievement.okey101_first_win.title"),
        description_key: Cow::Borrowed("achievement.okey101_first_win.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_okey101_first_win"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101EldenFinish,
        title_key: Cow::Borrowed("achievement.okey101_elden_finish.title"),
        description_key: Cow::Borrowed("achievement.okey101_elden_finish.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Gold,
        badge_icon: Cow::Borrowed("badge_okey101_elden"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101OkeyDiscardFinish,
        title_key: Cow::Borrowed("achievement.okey101_okey_discard_finish.title"),
        description_key: Cow::Borrowed("achievement.okey101_okey_discard_finish.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_okey101_okey_discard"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101EldenOkeyMaster,
        title_key: Cow::Borrowed("achievement.okey101_elden_okey_master.title"),
        description_key: Cow::Borrowed("achievement.okey101_elden_okey_master.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Platinum,
        badge_icon: Cow::Borrowed("badge_okey101_elden_okey_master"),
        hidden: true,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101CleanRound,
        title_key: Cow::Borrowed("achievement.okey101_clean_round.title"),
        description_key: Cow::Borrowed("achievement.okey101_clean_round.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_okey101_clean_round"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101WildcardSwap,
        title_key: Cow::Borrowed("achievement.okey101_wildcard_swap.title"),
        description_key: Cow::Borrowed("achievement.okey101_wildcard_swap.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_okey101_wildcard_swap"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101KatlamaliOpener,
        title_key: Cow::Borrowed("achievement.okey101_katlamali_opener.title"),
        description_key: Cow::Borrowed("achievement.okey101_katlamali_opener.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Gold,
        badge_icon: Cow::Borrowed("badge_okey101_katlamali_opener"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101FivePairsOpen,
        title_key: Cow::Borrowed("achievement.okey101_five_pairs_open.title"),
        description_key: Cow::Borrowed("achievement.okey101_five_pairs_open.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_okey101_five_pairs"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::Okey101Veteran10,
        title_key: Cow::Borrowed("achievement.okey101_veteran_10.title"),
        description_key: Cow::Borrowed("achievement.okey101_veteran_10.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Okey101,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_okey101_veteran_10"),
        hidden: false,
        target_progress: 10,
    },
    AchievementDefinition {
        id: AchievementId::PartnershipSynergy,
        title_key: Cow::Borrowed("achievement.partnership_synergy.title"),
        description_key: Cow::Borrowed("achievement.partnership_synergy.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Partnership,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_partnership_synergy"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::PartnershipChampions10,
        title_key: Cow::Borrowed("achievement.partnership_champions_10.title"),
        description_key: Cow::Borrowed("achievement.partnership_champions_10.description"),
        scope: AchievementScope::Both,
        category: AchievementCategory::Partnership,
        tier: AchievementTier::Gold,
        badge_icon: Cow::Borrowed("badge_partnership_champions_10"),
        hidden: false,
        target_progress: 10,
    },
    AchievementDefinition {
        id: AchievementId::OnlineFirstVictory,
        title_key: Cow::Borrowed("achievement.online_first_victory.title"),
        description_key: Cow::Borrowed("achievement.online_first_victory.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Mastery,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_online_first_victory"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::OnlineWinStreak3,
        title_key: Cow::Borrowed("achievement.online_win_streak_3.title"),
        description_key: Cow::Borrowed("achievement.online_win_streak_3.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Mastery,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_online_streak_3"),
        hidden: false,
        target_progress: 3,
    },
    AchievementDefinition {
        id: AchievementId::OnlineWinStreak5,
        title_key: Cow::Borrowed("achievement.online_win_streak_5.title"),
        description_key: Cow::Borrowed("achievement.online_win_streak_5.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Mastery,
        tier: AchievementTier::Gold,
        badge_icon: Cow::Borrowed("badge_online_streak_5"),
        hidden: false,
        target_progress: 5,
    },
    AchievementDefinition {
        id: AchievementId::OnlineVeteran50,
        title_key: Cow::Borrowed("achievement.online_veteran_50.title"),
        description_key: Cow::Borrowed("achievement.online_veteran_50.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Mastery,
        tier: AchievementTier::Platinum,
        badge_icon: Cow::Borrowed("badge_online_veteran_50"),
        hidden: false,
        target_progress: 50,
    },
    AchievementDefinition {
        id: AchievementId::OnlineSocialHost,
        title_key: Cow::Borrowed("achievement.online_social_host.title"),
        description_key: Cow::Borrowed("achievement.online_social_host.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Social,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_online_social_host"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::OnlineSocialRegular10,
        title_key: Cow::Borrowed("achievement.online_social_regular_10.title"),
        description_key: Cow::Borrowed("achievement.online_social_regular_10.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Social,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_online_social_regular_10"),
        hidden: false,
        target_progress: 10,
    },
    AchievementDefinition {
        id: AchievementId::OnlineRankedPlacement,
        title_key: Cow::Borrowed("achievement.online_ranked_placement.title"),
        description_key: Cow::Borrowed("achievement.online_ranked_placement.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Ranked,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_online_ranked_placement"),
        hidden: false,
        target_progress: 10,
    },
    AchievementDefinition {
        id: AchievementId::OnlineRankedFirstWin,
        title_key: Cow::Borrowed("achievement.online_ranked_first_win.title"),
        description_key: Cow::Borrowed("achievement.online_ranked_first_win.description"),
        scope: AchievementScope::OnlineVerified,
        category: AchievementCategory::Ranked,
        tier: AchievementTier::Silver,
        badge_icon: Cow::Borrowed("badge_online_ranked_first_win"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::SingleplayerHardAiWin,
        title_key: Cow::Borrowed("achievement.singleplayer_hard_ai_win.title"),
        description_key: Cow::Borrowed("achievement.singleplayer_hard_ai_win.description"),
        scope: AchievementScope::LocalSinglePlayer,
        category: AchievementCategory::Mastery,
        tier: AchievementTier::Gold,
        badge_icon: Cow::Borrowed("badge_singleplayer_hard_ai"),
        hidden: false,
        target_progress: 1,
    },
    AchievementDefinition {
        id: AchievementId::TutorialGraduate,
        title_key: Cow::Borrowed("achievement.tutorial_graduate.title"),
        description_key: Cow::Borrowed("achievement.tutorial_graduate.description"),
        scope: AchievementScope::LocalSinglePlayer,
        category: AchievementCategory::Mastery,
        tier: AchievementTier::Bronze,
        badge_icon: Cow::Borrowed("badge_tutorial_graduate"),
        hidden: false,
        target_progress: 1,
    },
];

/// Returns the static slice of all built-in LibreOkey achievement definitions in canonical order.
pub fn all_achievements() -> &'static [AchievementDefinition] {
    &STANDARD_ACHIEVEMENTS
}

/// Active-player unlock rate for an achievement, stored as exact player counts for
/// deterministic cross-platform comparison without floating-point drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UnlockRate {
    /// Number of active players who have unlocked this achievement.
    pub unlocked_players: u64,
    /// Total number of active players in the cohort.
    pub active_players: u64,
}

impl UnlockRate {
    /// Represents a 100% unlock rate (`10_000 / 10_000` basis points).
    pub const FULL: Self = Self {
        unlocked_players: 10_000,
        active_players: 10_000,
    };

    /// Constructs an [`UnlockRate`] from exact active-player counts.
    ///
    /// When `active_players > 0`, `unlocked_players` is clamped to `active_players`.
    pub const fn from_counts(unlocked_players: u64, active_players: u64) -> Self {
        let clamped = if active_players > 0 && unlocked_players > active_players {
            active_players
        } else {
            unlocked_players
        };
        Self {
            unlocked_players: clamped,
            active_players,
        }
    }

    /// Constructs an [`UnlockRate`] from basis points (`0..=10_000`, where `100` = `1.00%`).
    pub const fn from_bps(basis_points: u16) -> Self {
        let clamped = if basis_points > 10_000 {
            10_000
        } else {
            basis_points
        };
        Self {
            unlocked_players: clamped as u64,
            active_players: 10_000,
        }
    }

    /// Returns the unlock percentage in `0.0..=100.0` (or `0.0` when `active_players == 0`).
    pub fn percentage(self) -> f64 {
        if self.active_players == 0 {
            return 0.0;
        }
        let unlocked = self.unlocked_players.min(self.active_players) as f64;
        (unlocked * 100.0) / (self.active_players as f64)
    }

    /// Returns the unlock rate rounded down to integer basis points (`0..=10_000`).
    pub const fn basis_points(self) -> u16 {
        if self.active_players == 0 {
            return 10_000;
        }
        let unlocked = if self.unlocked_players > self.active_players {
            self.active_players
        } else {
            self.unlocked_players
        };
        ((unlocked as u128 * 10_000) / (self.active_players as u128)) as u16
    }

    /// Compares two unlock rates in ascending order (lower / rarer rate compares [`Ordering::Less`]).
    ///
    /// Entries with `active_players == 0` (unmeasured cohorts) sort after any measured rate.
    pub const fn cmp_rate(self, other: Self) -> Ordering {
        match (self.active_players == 0, other.active_players == 0) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                let lhs_u = if self.unlocked_players > self.active_players {
                    self.active_players
                } else {
                    self.unlocked_players
                };
                let rhs_u = if other.unlocked_players > other.active_players {
                    other.active_players
                } else {
                    other.unlocked_players
                };
                let lhs = (lhs_u as u128) * (other.active_players as u128);
                let rhs = (rhs_u as u128) * (self.active_players as u128);
                if lhs < rhs {
                    Ordering::Less
                } else if lhs > rhs {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            }
        }
    }
}

/// Rarity classification derived from an achievement's active-player unlock rate.
///
/// Ordered from most common to rarest (`Common < Uncommon < Rare < VeryRare < UltraRare`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RarityTier {
    /// Unlocked by `>= 40%` of active players.
    Common,
    /// Unlocked by `>= 15%` and `< 40%` of active players.
    Uncommon,
    /// Unlocked by `>= 5%` and `< 15%` of active players.
    Rare,
    /// Unlocked by `>= 1%` and `< 5%` of active players.
    VeryRare,
    /// Unlocked by `< 1%` of active players.
    UltraRare,
}

impl RarityTier {
    /// Classifies an [`UnlockRate`] into its corresponding [`RarityTier`] using exact integer math.
    pub const fn from_unlock_rate(rate: UnlockRate) -> Self {
        if rate.active_players == 0 {
            return Self::Common;
        }
        let unlocked = if rate.unlocked_players > rate.active_players {
            rate.active_players
        } else {
            rate.unlocked_players
        };
        let u100 = (unlocked as u128) * 100;
        let active = rate.active_players as u128;
        if u100 < active {
            Self::UltraRare
        } else if u100 < active * 5 {
            Self::VeryRare
        } else if u100 < active * 15 {
            Self::Rare
        } else if u100 < active * 40 {
            Self::Uncommon
        } else {
            Self::Common
        }
    }

    /// Returns the localization key for this rarity tier label.
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Common => "achievement.rarity.common",
            Self::Uncommon => "achievement.rarity.uncommon",
            Self::Rare => "achievement.rarity.rare",
            Self::VeryRare => "achievement.rarity.very_rare",
            Self::UltraRare => "achievement.rarity.ultra_rare",
        }
    }
}

/// Selected rarest server-verified online achievement badge for player profiles and online tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RarestBadgeSelection {
    /// Identifier of the selected rarest online achievement.
    pub achievement_id: AchievementId,
    /// Badge icon key to display on the player's profile and table nameplate.
    pub badge_icon: Cow<'static, str>,
    /// Prestige tier of the selected achievement.
    pub tier: AchievementTier,
    /// Computed rarity tier based on active-player unlock rate.
    pub rarity: RarityTier,
    /// Active-player unlock rate used to rank this badge.
    pub unlock_rate: UnlockRate,
}

/// Validated registry of [`AchievementDefinition`] entries keyed by [`AchievementId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementCatalog {
    definitions: BTreeMap<AchievementId, AchievementDefinition>,
}

impl AchievementCatalog {
    /// Builds the standard LibreOkey achievement catalog containing all built-in definitions.
    pub fn standard() -> Self {
        let definitions = STANDARD_ACHIEVEMENTS
            .iter()
            .cloned()
            .map(|def| (def.id, def))
            .collect();
        Self { definitions }
    }

    /// Builds a validated [`AchievementCatalog`] from custom definitions.
    ///
    /// Rejects duplicate IDs, empty localization keys or badge icons, and `target_progress == 0`.
    pub fn from_definitions(
        definitions: impl IntoIterator<Item = AchievementDefinition>,
    ) -> Result<Self, AchievementError> {
        let mut map = BTreeMap::new();
        for def in definitions {
            if def.title_key.trim().is_empty() {
                return Err(AchievementError::EmptyMetadataField {
                    id: def.id,
                    field: "title_key",
                });
            }
            if def.description_key.trim().is_empty() {
                return Err(AchievementError::EmptyMetadataField {
                    id: def.id,
                    field: "description_key",
                });
            }
            if def.badge_icon.trim().is_empty() {
                return Err(AchievementError::EmptyMetadataField {
                    id: def.id,
                    field: "badge_icon",
                });
            }
            if def.target_progress == 0 {
                return Err(AchievementError::InvalidTargetProgress(def.id));
            }
            if map.contains_key(&def.id) {
                return Err(AchievementError::DuplicateAchievementId(def.id));
            }
            map.insert(def.id, def);
        }
        Ok(Self { definitions: map })
    }

    /// Looks up a definition by its strongly typed [`AchievementId`].
    pub fn get(&self, id: AchievementId) -> Option<&AchievementDefinition> {
        self.definitions.get(&id)
    }

    /// Looks up a definition by its `snake_case` string slug.
    pub fn get_by_slug(&self, slug: &str) -> Option<&AchievementDefinition> {
        let id = AchievementId::from_str(slug).ok()?;
        self.get(id)
    }

    /// Iterates over all definitions in deterministic [`AchievementId`] order.
    pub fn all(&self) -> impl Iterator<Item = &AchievementDefinition> {
        self.definitions.values()
    }

    /// Iterates over all definitions matching `scope`.
    pub fn by_scope(
        &self,
        scope: AchievementScope,
    ) -> impl Iterator<Item = &AchievementDefinition> {
        self.definitions
            .values()
            .filter(move |def| def.scope == scope)
    }

    /// Iterates over all definitions matching `category`.
    pub fn by_category(
        &self,
        category: AchievementCategory,
    ) -> impl Iterator<Item = &AchievementDefinition> {
        self.definitions
            .values()
            .filter(move |def| def.category == category)
    }

    /// Iterates over all achievements eligible for server-verified online play.
    pub fn online_eligible(&self) -> impl Iterator<Item = &AchievementDefinition> {
        self.definitions
            .values()
            .filter(|def| def.scope.is_online_eligible())
    }

    /// Returns the total number of achievements in this catalog.
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// Returns `true` if this catalog contains no definitions.
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    /// Deterministically selects a player's rarest server-verified online achievement badge.
    ///
    /// Rules:
    /// 1. Only achievements present in `unlocked` whose catalog definition has
    ///    [`AchievementScope::is_online_eligible`] (`OnlineVerified` or `Both`) are considered;
    ///    [`AchievementScope::LocalSinglePlayer`] achievements are always excluded.
    /// 2. Lowest active-player [`UnlockRate`] wins (rarest achievement). Achievements missing
    ///    from `unlock_rates` default to [`UnlockRate::FULL`] (`100%`) so measured rare badges
    ///    always take precedence.
    /// 3. Ties on equal unlock rate are broken deterministically by highest [`AchievementTier`]
    ///    (`Platinum > Gold > Silver > Bronze`), then by canonical `id.as_str()` ascending.
    pub fn select_rarest_online_badge(
        &self,
        unlocked: &BTreeSet<AchievementId>,
        unlock_rates: &BTreeMap<AchievementId, UnlockRate>,
    ) -> Option<RarestBadgeSelection> {
        unlocked
            .iter()
            .filter_map(|&id| {
                let def = self.get(id)?;
                if !def.scope.is_online_eligible() {
                    return None;
                }
                let rate = unlock_rates.get(&id).copied().unwrap_or(UnlockRate::FULL);
                Some((def, rate))
            })
            .min_by(|(def_a, rate_a), (def_b, rate_b)| {
                rate_a
                    .cmp_rate(*rate_b)
                    .then_with(|| def_b.tier.cmp(&def_a.tier))
                    .then_with(|| def_a.id.as_str().cmp(def_b.id.as_str()))
            })
            .map(|(def, unlock_rate)| RarestBadgeSelection {
                achievement_id: def.id,
                badge_icon: def.badge_icon.clone(),
                tier: def.tier,
                rarity: RarityTier::from_unlock_rate(unlock_rate),
                unlock_rate,
            })
    }
}

impl Default for AchievementCatalog {
    fn default() -> Self {
        Self::standard()
    }
}

/// Deterministically selects a player's rarest server-verified online achievement badge against
/// the standard LibreOkey catalog.
///
/// See [`AchievementCatalog::select_rarest_online_badge`] for full ranking and tie-breaking rules.
pub fn select_rarest_online_badge(
    unlocked: &BTreeSet<AchievementId>,
    unlock_rates: &BTreeMap<AchievementId, UnlockRate>,
) -> Option<RarestBadgeSelection> {
    unlocked
        .iter()
        .filter_map(|&id| {
            let def = id.definition();
            if !def.scope.is_online_eligible() {
                return None;
            }
            let rate = unlock_rates.get(&id).copied().unwrap_or(UnlockRate::FULL);
            Some((def, rate))
        })
        .min_by(|(def_a, rate_a), (def_b, rate_b)| {
            rate_a
                .cmp_rate(*rate_b)
                .then_with(|| def_b.tier.cmp(&def_a.tier))
                .then_with(|| def_a.id.as_str().cmp(def_b.id.as_str()))
        })
        .map(|(def, unlock_rate)| RarestBadgeSelection {
            achievement_id: def.id,
            badge_icon: def.badge_icon.clone(),
            tier: def.tier,
            rarity: RarityTier::from_unlock_rate(unlock_rate),
            unlock_rate,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_catalog_is_complete_unique_and_valid() {
        let defs = all_achievements();
        assert_eq!(defs.len(), AchievementId::ALL.len());

        let catalog = AchievementCatalog::from_definitions(defs.iter().cloned()).unwrap();
        assert_eq!(catalog.len(), defs.len());
        assert!(!catalog.is_empty());

        let mut seen_slugs = BTreeSet::new();
        let mut seen_title_keys = BTreeSet::new();
        let mut seen_desc_keys = BTreeSet::new();

        for (index, id) in AchievementId::ALL.into_iter().enumerate() {
            let def = id.definition();
            assert_eq!(def.id, id, "STANDARD_ACHIEVEMENTS index {index} misaligned");
            assert!(seen_slugs.insert(id.as_str()), "duplicate slug for {id}");
            assert!(
                seen_title_keys.insert(def.title_key.as_ref()),
                "duplicate title_key for {id}"
            );
            assert!(
                seen_desc_keys.insert(def.description_key.as_ref()),
                "duplicate description_key for {id}"
            );
            assert_eq!(AchievementId::from_str(id.as_str()), Ok(id));
            assert_eq!(catalog.get_by_slug(id.as_str()), Some(def));
            assert!(def.target_progress >= 1);
            assert!(!def.badge_icon.is_empty());
        }
    }

    #[test]
    fn rarity_tier_boundaries_are_exact() {
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(0, 1000)),
            RarityTier::UltraRare
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(9, 1000)),
            RarityTier::UltraRare
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(10, 1000)),
            RarityTier::VeryRare
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(49, 1000)),
            RarityTier::VeryRare
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(50, 1000)),
            RarityTier::Rare
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(149, 1000)),
            RarityTier::Rare
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(150, 1000)),
            RarityTier::Uncommon
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(399, 1000)),
            RarityTier::Uncommon
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(400, 1000)),
            RarityTier::Common
        );
        assert_eq!(
            RarityTier::from_unlock_rate(UnlockRate::from_counts(0, 0)),
            RarityTier::Common
        );
    }

    #[test]
    fn catalog_validation_rejects_duplicates_and_empty_fields() {
        let first = AchievementId::FirstClassicWin.definition().clone();
        assert_eq!(
            AchievementCatalog::from_definitions([first.clone(), first.clone()]),
            Err(AchievementError::DuplicateAchievementId(
                AchievementId::FirstClassicWin
            ))
        );

        let mut bad_title = first.clone();
        bad_title.title_key = Cow::Borrowed("   ");
        assert_eq!(
            AchievementCatalog::from_definitions([bad_title]),
            Err(AchievementError::EmptyMetadataField {
                id: AchievementId::FirstClassicWin,
                field: "title_key",
            })
        );

        let mut bad_target = first;
        bad_target.target_progress = 0;
        assert_eq!(
            AchievementCatalog::from_definitions([bad_target]),
            Err(AchievementError::InvalidTargetProgress(
                AchievementId::FirstClassicWin
            ))
        );
    }
}
