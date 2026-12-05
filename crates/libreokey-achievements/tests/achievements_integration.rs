//! Integration tests for the LibreOkey achievement catalog, rarity selector, and evaluators.

use std::collections::{BTreeMap, BTreeSet};

use libreokey_101::{
    FinishKind as Okey101FinishKind, FoldingMode, LayOffPlacement, MeldId, Okey101Event,
    Okey101RoundSummary, OpenKind, PenaltyReason, PenaltyRecord,
    RoundOutcome as Okey101RoundOutcome, ScoreDeltas as Okey101ScoreDeltas, SeatScoreBreakdown,
};
use libreokey_achievements::{
    AchievementCatalog, AchievementCategory, AchievementDefinition, AchievementId,
    AchievementScope, AchievementTier, AchievementUnlock, MatchContext, MatchScope,
    MetaAchievementEvent, PlayerProgressState, RarestBadgeSelection, RarityTier, UnlockRate,
    all_achievements, evaluate_classic_round, evaluate_meta_event, evaluate_okey101_round,
    select_rarest_online_badge,
};
use libreokey_classic::{
    ClassicEvent, ClassicRoundSummary, FinishKind as ClassicFinishKind,
    RoundOutcome as ClassicRoundOutcome, WinningHand, win_penalty,
};
use libreokey_core::{Indicator, PlayMode, Seat, Tile, TileColor, TileId, TileNumber};

fn tile(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

fn sample_indicator() -> Indicator {
    Indicator::new(tile(0, TileColor::Red, 5)).unwrap()
}

fn classic_win_summary(
    play_mode: PlayMode,
    winner: Seat,
    finish_kind: ClassicFinishKind,
    discarded_okey: bool,
    indicator_declared_by: Option<Seat>,
) -> ClassicRoundSummary {
    let discarded_tile = tile(10, TileColor::Red, if discarded_okey { 6 } else { 9 });
    let winning_hand = WinningHand::Standard(Vec::new());
    let outcome = ClassicRoundOutcome::Won {
        winner,
        winning_team: winner.team(),
        finish_kind,
        discarded_okey,
        discarded_tile,
        winning_hand,
        win_penalty: win_penalty(finish_kind, discarded_okey),
    };
    ClassicRoundSummary::new(play_mode, outcome, indicator_declared_by)
}

fn classic_draw_summary(
    play_mode: PlayMode,
    indicator_declared_by: Option<Seat>,
) -> ClassicRoundSummary {
    ClassicRoundSummary::new(
        play_mode,
        ClassicRoundOutcome::DrawStockExhausted,
        indicator_declared_by,
    )
}

fn empty_101_breakdown(seat: Seat) -> SeatScoreBreakdown {
    SeatScoreBreakdown {
        seat,
        opened: None,
        remaining_tiles_value: 0,
        leftover_okey_count: 0,
        leftover_okey_penalty: 0,
        hand_multiplier: 1,
        hand_delta: 0,
        in_round_penalties: 0,
        total_delta: 0,
    }
}

fn okey101_summary(
    play_mode: PlayMode,
    outcome: Okey101RoundOutcome,
    mut breakdowns: [SeatScoreBreakdown; 4],
) -> Okey101RoundSummary {
    let mut seat_deltas = [0i32; 4];
    for seat in Seat::ALL {
        let b = &mut breakdowns[seat.index()];
        b.total_delta = b.hand_delta + b.in_round_penalties;
        seat_deltas[seat.index()] = b.total_delta;
    }
    let deltas = match play_mode {
        PlayMode::Solo => Okey101ScoreDeltas::Solo { seats: seat_deltas },
        PlayMode::Partnership => Okey101ScoreDeltas::Partnership {
            team_a: seat_deltas[Seat::South.index()] + seat_deltas[Seat::North.index()],
            team_b: seat_deltas[Seat::East.index()] + seat_deltas[Seat::West.index()],
            seats: seat_deltas,
        },
    };
    Okey101RoundSummary {
        outcome,
        breakdowns,
        deltas,
    }
}

fn unlock_ids(unlocks: &[AchievementUnlock]) -> Vec<AchievementId> {
    unlocks.iter().map(|u| u.id).collect()
}

#[test]
fn catalog_integrity_scopes_and_categories() {
    let catalog = AchievementCatalog::standard();
    let all = all_achievements();
    assert_eq!(catalog.len(), all.len());

    let mut ids = BTreeSet::new();
    for def in all {
        assert!(ids.insert(def.id), "duplicate achievement id {:?}", def.id);
        assert!(!def.title_key.is_empty());
        assert!(!def.description_key.is_empty());
        assert!(!def.badge_icon.is_empty());
        assert!(def.target_progress >= 1);
    }

    // Verify all scopes and categories are represented.
    assert!(
        catalog
            .by_scope(AchievementScope::LocalSinglePlayer)
            .count()
            >= 2
    );
    assert!(catalog.by_scope(AchievementScope::OnlineVerified).count() >= 5);
    assert!(catalog.by_scope(AchievementScope::Both).count() >= 10);

    for category in [
        AchievementCategory::Classic,
        AchievementCategory::Okey101,
        AchievementCategory::Partnership,
        AchievementCategory::Mastery,
        AchievementCategory::Social,
        AchievementCategory::Ranked,
    ] {
        assert!(
            catalog.by_category(category).count() >= 1,
            "category {category:?} should have at least one achievement"
        );
    }

    // Local-only achievements must never be online-eligible.
    for def in catalog.online_eligible() {
        assert_ne!(def.scope, AchievementScope::LocalSinglePlayer);
    }
}

#[test]
fn classic_win_variants_gosterge_partnership_and_draw() {
    let solo_ctx = MatchContext::new(
        MatchScope::OfflineSinglePlayer {
            ai_difficulty: Some("medium".to_owned()),
        },
        PlayMode::Solo,
        Seat::South,
    );

    // 1. Normal Solo win
    let mut progress = PlayerProgressState::new();
    let summary = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Standard,
        false,
        None,
    );
    let unlocks = evaluate_classic_round(&solo_ctx, &[], &summary, &mut progress);
    assert_eq!(unlock_ids(&unlocks), vec![AchievementId::FirstClassicWin]);
    assert_eq!(progress.classic_wins, 1);

    // 2. Çifte (7 pairs) finish
    let pairs_summary = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Pairs,
        false,
        None,
    );
    let unlocks = evaluate_classic_round(&solo_ctx, &[], &pairs_summary, &mut progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![AchievementId::ClassicPairsFinish]
    );

    // 3. Okey discard finish
    let okey_summary = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Standard,
        true,
        None,
    );
    let unlocks = evaluate_classic_round(&solo_ctx, &[], &okey_summary, &mut progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![AchievementId::ClassicOkeyDiscardFinish]
    );

    // 4. 4x Çifte + Okey discard on a fresh player unlocks all four at once in canonical order
    let mut fresh = PlayerProgressState::new();
    let double_summary = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Pairs,
        true,
        Some(Seat::South),
    );
    let gosterge_event = ClassicEvent::IndicatorDeclared {
        seat: Seat::South,
        tile: tile(1, TileColor::Red, 5),
    };
    let unlocks = evaluate_classic_round(&solo_ctx, &[gosterge_event], &double_summary, &mut fresh);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![
            AchievementId::FirstClassicWin,
            AchievementId::ClassicPairsFinish,
            AchievementId::ClassicOkeyDiscardFinish,
            AchievementId::ClassicDoubleOkeyPairs,
            AchievementId::ClassicGostergeDeclarer,
        ]
    );

    // 5. Stock-exhaustion draw yields NO win achievements, but still awards gösterge if declared
    let mut draw_progress = PlayerProgressState::new();
    let draw_summary = classic_draw_summary(PlayMode::Solo, Some(Seat::South));
    let unlocks = evaluate_classic_round(&solo_ctx, &[], &draw_summary, &mut draw_progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![AchievementId::ClassicGostergeDeclarer]
    );
    assert_eq!(draw_progress.classic_wins, 0);

    let mut plain_draw_progress = PlayerProgressState::new();
    let plain_draw = classic_draw_summary(PlayMode::Solo, None);
    let unlocks = evaluate_classic_round(&solo_ctx, &[], &plain_draw, &mut plain_draw_progress);
    assert!(unlocks.is_empty());

    // 6. 2v2 Ortili partnership win: partner (North) finishes with Çifte;
    // South gets PartnershipSynergy + FirstClassicWin, NOT personal ClassicPairsFinish!
    let partner_ctx = MatchContext::new(
        MatchScope::OfflineHotseat,
        PlayMode::Partnership,
        Seat::South,
    );
    let partner_win = classic_win_summary(
        PlayMode::Partnership,
        Seat::North,
        ClassicFinishKind::Pairs,
        true,
        None,
    );
    let mut partner_progress = PlayerProgressState::new();
    let unlocks = evaluate_classic_round(&partner_ctx, &[], &partner_win, &mut partner_progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![
            AchievementId::FirstClassicWin,
            AchievementId::PartnershipSynergy,
        ]
    );
    assert_eq!(partner_progress.partnership_wins, 1);
    assert!(!partner_progress.is_unlocked(AchievementId::ClassicPairsFinish));
    assert!(!partner_progress.is_unlocked(AchievementId::ClassicOkeyDiscardFinish));
}

#[test]
fn okey101_triggers_elden_okey_swap_pairs_katlamali_and_penalties() {
    let ctx = MatchContext::new(
        MatchScope::OfflineSinglePlayer {
            ai_difficulty: Some("easy".to_owned()),
        },
        PlayMode::Solo,
        Seat::South,
    );

    // 1. Elden + Okey discard 4x finish + SwapWildcard + Katlamalı high open >= 130 + Clean round
    let mut breakdowns = Seat::ALL.map(empty_101_breakdown);
    breakdowns[Seat::South.index()].opened = Some(OpenKind::Series {
        initial_points: 135,
    });
    let summary = okey101_summary(
        PlayMode::Solo,
        Okey101RoundOutcome::Win {
            winner: Seat::South,
            winning_team: None,
            finish_kind: Okey101FinishKind::EldenOkeyDiscard,
            winner_opened_with_pairs: false,
            winning_discard: Some(tile(20, TileColor::Red, 6)),
        },
        breakdowns,
    );
    let events = vec![
        Okey101Event::RoundStarted {
            starting_seat: Seat::South,
            indicator: sample_indicator(),
            folding: FoldingMode::Folding,
            play_mode: PlayMode::Solo,
        },
        Okey101Event::SeriesOpened {
            seat: Seat::South,
            meld_ids: vec![MeldId(1), MeldId(2)],
            total_points: 135,
            is_initial_open: true,
        },
        Okey101Event::TileLaidOff {
            seat: Seat::South,
            tile_id: TileId(14),
            target_meld_id: MeldId(1),
            placement: LayOffPlacement::SwapWildcard,
            retrieved_wildcard: Some(TileId(20)),
        },
    ];
    let mut progress = PlayerProgressState::new();
    let unlocks = evaluate_okey101_round(&ctx, &events, &summary, &mut progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![
            AchievementId::Okey101FirstWin,
            AchievementId::Okey101EldenFinish,
            AchievementId::Okey101OkeyDiscardFinish,
            AchievementId::Okey101EldenOkeyMaster,
            AchievementId::Okey101CleanRound,
            AchievementId::Okey101WildcardSwap,
            AchievementId::Okey101KatlamaliOpener,
        ]
    );

    // 2. Non-swap lay-off and Katlamasız (NonFolding) high open do NOT unlock SwapWildcard / KatlamaliOpener;
    //    in-round penalty blocks Okey101CleanRound; 5 pairs open unlocks Okey101FivePairsOpen.
    let mut penalized_breakdowns = Seat::ALL.map(empty_101_breakdown);
    penalized_breakdowns[Seat::South.index()].opened = Some(OpenKind::Pairs { initial_pairs: 5 });
    penalized_breakdowns[Seat::South.index()].in_round_penalties = 101;
    let penalized_summary = okey101_summary(
        PlayMode::Solo,
        Okey101RoundOutcome::Win {
            winner: Seat::South,
            winning_team: None,
            finish_kind: Okey101FinishKind::Normal,
            winner_opened_with_pairs: true,
            winning_discard: Some(tile(21, TileColor::Blue, 3)),
        },
        penalized_breakdowns,
    );
    let non_folding_events = vec![
        Okey101Event::RoundStarted {
            starting_seat: Seat::South,
            indicator: sample_indicator(),
            folding: FoldingMode::NonFolding,
            play_mode: PlayMode::Solo,
        },
        Okey101Event::PairsOpened {
            seat: Seat::South,
            pair_count: 5,
            is_initial_open: true,
        },
        Okey101Event::TileLaidOff {
            seat: Seat::South,
            tile_id: TileId(22),
            target_meld_id: MeldId(1),
            placement: LayOffPlacement::ExtendRunHigh,
            retrieved_wildcard: None,
        },
        Okey101Event::PenaltyApplied(PenaltyRecord {
            seat: Seat::South,
            points: 101,
            reason: PenaltyReason::DiscardedRealOkey {
                tile_id: TileId(20),
            },
            turn_number: 4,
        }),
    ];
    let mut progress2 = PlayerProgressState::new();
    let unlocks2 = evaluate_okey101_round(
        &ctx,
        &non_folding_events,
        &penalized_summary,
        &mut progress2,
    );
    assert_eq!(
        unlock_ids(&unlocks2),
        vec![
            AchievementId::Okey101FirstWin,
            AchievementId::Okey101FivePairsOpen,
        ]
    );
    assert!(!progress2.is_unlocked(AchievementId::Okey101CleanRound));
    assert!(!progress2.is_unlocked(AchievementId::Okey101WildcardSwap));
    assert!(!progress2.is_unlocked(AchievementId::Okey101KatlamaliOpener));

    // 3. Katlamalı open with 129 points is below 130 threshold and does NOT unlock KatlamaliOpener.
    let mut below_threshold = Seat::ALL.map(empty_101_breakdown);
    below_threshold[Seat::South.index()].opened = Some(OpenKind::Series {
        initial_points: 129,
    });
    let draw_summary = okey101_summary(PlayMode::Solo, Okey101RoundOutcome::Draw, below_threshold);
    let katlamali_129_events = vec![
        Okey101Event::RoundStarted {
            starting_seat: Seat::South,
            indicator: sample_indicator(),
            folding: FoldingMode::Folding,
            play_mode: PlayMode::Solo,
        },
        Okey101Event::SeriesOpened {
            seat: Seat::South,
            meld_ids: vec![MeldId(1)],
            total_points: 129,
            is_initial_open: true,
        },
    ];
    let mut progress3 = PlayerProgressState::new();
    let unlocks3 =
        evaluate_okey101_round(&ctx, &katlamali_129_events, &draw_summary, &mut progress3);
    assert!(unlocks3.is_empty());

    // 4. 101 2v2 Ortili partnership win unlocks PartnershipSynergy for partner
    let partner_ctx =
        MatchContext::new(MatchScope::OnlineCasual, PlayMode::Partnership, Seat::West);
    let partner_summary = okey101_summary(
        PlayMode::Partnership,
        Okey101RoundOutcome::Win {
            winner: Seat::East,
            winning_team: Some(Seat::East.team()),
            finish_kind: Okey101FinishKind::Elden,
            winner_opened_with_pairs: false,
            winning_discard: None,
        },
        Seat::ALL.map(empty_101_breakdown),
    );
    let mut partner_progress = PlayerProgressState::new();
    let unlocks4 =
        evaluate_okey101_round(&partner_ctx, &[], &partner_summary, &mut partner_progress);
    assert_eq!(
        unlock_ids(&unlocks4),
        vec![
            AchievementId::Okey101FirstWin,
            AchievementId::Okey101CleanRound,
            AchievementId::PartnershipSynergy,
            AchievementId::OnlineFirstVictory,
        ]
    );
    assert!(!partner_progress.is_unlocked(AchievementId::Okey101EldenFinish));
}

#[test]
fn scope_enforcement_blocks_cross_scope_achievements() {
    let win_summary = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Standard,
        false,
        None,
    );

    // Offline Hard AI win unlocks SingleplayerHardAiWin + FirstClassicWin, NEVER OnlineFirstVictory
    let hard_ai_ctx = MatchContext::new(
        MatchScope::OfflineSinglePlayer {
            ai_difficulty: Some("Hard".to_owned()),
        },
        PlayMode::Solo,
        Seat::South,
    );
    let mut offline_progress = PlayerProgressState::new();
    let unlocks = evaluate_classic_round(&hard_ai_ctx, &[], &win_summary, &mut offline_progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![
            AchievementId::FirstClassicWin,
            AchievementId::SingleplayerHardAiWin,
        ]
    );
    assert_eq!(offline_progress.online_wins, 0);
    assert_eq!(offline_progress.current_online_win_streak, 0);
    assert!(!offline_progress.is_unlocked(AchievementId::OnlineFirstVictory));

    // Offline Hotseat never unlocks online or Hard AI achievements
    let hotseat_ctx = MatchContext::new(MatchScope::OfflineHotseat, PlayMode::Solo, Seat::South);
    let mut hotseat_progress = PlayerProgressState::new();
    let unlocks = evaluate_classic_round(&hotseat_ctx, &[], &win_summary, &mut hotseat_progress);
    assert_eq!(unlock_ids(&unlocks), vec![AchievementId::FirstClassicWin]);
    assert!(!hotseat_progress.is_unlocked(AchievementId::SingleplayerHardAiWin));
    assert!(!hotseat_progress.is_unlocked(AchievementId::OnlineFirstVictory));

    // Online Ranked unlocks OnlineFirstVictory + OnlineRankedFirstWin, NEVER SingleplayerHardAiWin
    let ranked_ctx = MatchContext::new(MatchScope::OnlineRanked, PlayMode::Solo, Seat::South);
    let mut online_progress = PlayerProgressState::new();
    let unlocks = evaluate_classic_round(&ranked_ctx, &[], &win_summary, &mut online_progress);
    assert_eq!(
        unlock_ids(&unlocks),
        vec![
            AchievementId::FirstClassicWin,
            AchievementId::OnlineFirstVictory,
            AchievementId::OnlineRankedFirstWin,
        ]
    );
    assert!(!online_progress.is_unlocked(AchievementId::SingleplayerHardAiWin));
}

#[test]
fn idempotency_streaks_cumulative_milestones_and_meta_events() {
    let friend_ctx = MatchContext::new(MatchScope::OnlineFriendTable, PlayMode::Solo, Seat::South);
    let win = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Standard,
        false,
        None,
    );
    let loss = classic_win_summary(
        PlayMode::Solo,
        Seat::East,
        ClassicFinishKind::Standard,
        false,
        None,
    );
    let draw = classic_draw_summary(PlayMode::Solo, None);

    let mut progress = PlayerProgressState::new();

    // Determinism check: identical clones produce identical unlock sequences
    let mut clone_a = progress.clone();
    let mut clone_b = progress.clone();
    let a = evaluate_classic_round(&friend_ctx, &[], &win, &mut clone_a);
    let b = evaluate_classic_round(&friend_ctx, &[], &win, &mut clone_b);
    assert_eq!(a, b);
    assert_eq!(clone_a, clone_b);

    // Win 1 -> FirstClassicWin, OnlineFirstVictory, OnlineSocialHost
    let u1 = evaluate_classic_round(&friend_ctx, &[], &win, &mut progress);
    assert_eq!(
        unlock_ids(&u1),
        vec![
            AchievementId::FirstClassicWin,
            AchievementId::OnlineFirstVictory,
            AchievementId::OnlineSocialHost,
        ]
    );

    // Win 2 -> idempotent (no duplicate FirstClassicWin / OnlineFirstVictory / OnlineSocialHost)
    let u2 = evaluate_classic_round(&friend_ctx, &[], &win, &mut progress);
    assert!(u2.is_empty());
    assert_eq!(progress.current_online_win_streak, 2);

    // Loss -> resets current_online_win_streak to 0
    let u_loss = evaluate_classic_round(&friend_ctx, &[], &loss, &mut progress);
    assert!(u_loss.is_empty());
    assert_eq!(progress.current_online_win_streak, 0);
    assert_eq!(progress.best_online_win_streak, 2);

    // 2 wins + stock-exhaustion draw + 1 win -> streak reaches 3 (draw preserves streak!)
    assert!(evaluate_classic_round(&friend_ctx, &[], &win, &mut progress).is_empty());
    assert!(evaluate_classic_round(&friend_ctx, &[], &win, &mut progress).is_empty());
    assert_eq!(progress.current_online_win_streak, 2);
    assert!(evaluate_classic_round(&friend_ctx, &[], &draw, &mut progress).is_empty());
    assert_eq!(progress.current_online_win_streak, 2);

    let u_streak3 = evaluate_classic_round(&friend_ctx, &[], &win, &mut progress);
    assert_eq!(
        unlock_ids(&u_streak3),
        vec![AchievementId::OnlineWinStreak3]
    );

    // 2 more consecutive wins -> streak reaches 5 -> unlocks OnlineWinStreak5
    assert!(evaluate_classic_round(&friend_ctx, &[], &win, &mut progress).is_empty());
    let u_streak5 = evaluate_classic_round(&friend_ctx, &[], &win, &mut progress);
    assert_eq!(
        unlock_ids(&u_streak5),
        vec![AchievementId::OnlineWinStreak5]
    );
    assert_eq!(progress.current_online_win_streak, 5);
    assert_eq!(progress.best_online_win_streak, 5);

    // Continue winning to reach 10 classic wins, 10 friend-table rounds, and 50 online wins
    let mut unlocked_classic_10 = false;
    let mut unlocked_social_10 = false;
    let mut unlocked_veteran_50 = false;
    for _ in 0..50 {
        let unlocks = evaluate_classic_round(&friend_ctx, &[], &win, &mut progress);
        for u in unlocks {
            match u.id {
                AchievementId::ClassicVeteran10 => {
                    assert!(!unlocked_classic_10, "ClassicVeteran10 unlocked twice");
                    unlocked_classic_10 = true;
                }
                AchievementId::OnlineSocialRegular10 => {
                    assert!(!unlocked_social_10, "OnlineSocialRegular10 unlocked twice");
                    unlocked_social_10 = true;
                }
                AchievementId::OnlineVeteran50 => {
                    assert!(!unlocked_veteran_50, "OnlineVeteran50 unlocked twice");
                    unlocked_veteran_50 = true;
                }
                other => panic!("unexpected unlock {other:?}"),
            }
        }
    }
    assert!(unlocked_classic_10);
    assert!(unlocked_social_10);
    assert!(unlocked_veteran_50);
    assert_eq!(
        progress.progress_for(AchievementId::OnlineVeteran50),
        AchievementId::OnlineVeteran50.definition().target_progress
    );

    // Meta events: TutorialGraduate (deduplicated) and OnlineRankedPlacement (10 matches)
    let mut meta_progress = PlayerProgressState::new();
    let t1 = evaluate_meta_event(
        &MetaAchievementEvent::TutorialCompleted {
            tutorial_id: "basic".to_owned(),
        },
        &mut meta_progress,
    );
    assert_eq!(unlock_ids(&t1), vec![AchievementId::TutorialGraduate]);
    // Replaying same tutorial is idempotent
    let t2 = evaluate_meta_event(
        &MetaAchievementEvent::TutorialCompleted {
            tutorial_id: "basic".to_owned(),
        },
        &mut meta_progress,
    );
    assert!(t2.is_empty());
    assert_eq!(meta_progress.completed_tutorials.len(), 1);

    for i in 1..=10 {
        let unlocks = evaluate_meta_event(
            &MetaAchievementEvent::OnlineTrainingMatchCompleted,
            &mut meta_progress,
        );
        if i < 10 {
            assert!(unlocks.is_empty());
            assert_eq!(
                meta_progress.progress_for(AchievementId::OnlineRankedPlacement),
                i
            );
        } else {
            assert_eq!(
                unlock_ids(&unlocks),
                vec![AchievementId::OnlineRankedPlacement]
            );
        }
    }
    // 11th training match does not re-unlock
    assert!(
        evaluate_meta_event(
            &MetaAchievementEvent::OnlineTrainingMatchCompleted,
            &mut meta_progress
        )
        .is_empty()
    );
}

#[test]
fn rarest_online_badge_selection_excludes_offline_and_breaks_ties_deterministically() {
    // 1. Offline-only achievements are strictly excluded even with ultra-low unlock rates
    let unlocked: BTreeSet<AchievementId> = [
        AchievementId::SingleplayerHardAiWin,
        AchievementId::TutorialGraduate,
        AchievementId::OnlineFirstVictory,
        AchievementId::OnlineWinStreak5,
    ]
    .into_iter()
    .collect();

    let rates: BTreeMap<AchievementId, UnlockRate> = [
        (
            AchievementId::SingleplayerHardAiWin,
            UnlockRate::from_counts(1, 10_000), // 0.01% — must be ignored (LocalSinglePlayer)
        ),
        (
            AchievementId::TutorialGraduate,
            UnlockRate::from_counts(2, 10_000), // 0.02% — must be ignored (LocalSinglePlayer)
        ),
        (
            AchievementId::OnlineFirstVictory,
            UnlockRate::from_counts(6_000, 10_000), // 60% Common
        ),
        (
            AchievementId::OnlineWinStreak5,
            UnlockRate::from_counts(350, 10_000), // 3.5% VeryRare
        ),
    ]
    .into_iter()
    .collect();

    let selected = select_rarest_online_badge(&unlocked, &rates).unwrap();
    assert_eq!(selected.achievement_id, AchievementId::OnlineWinStreak5);
    assert_eq!(selected.rarity, RarityTier::VeryRare);
    assert_eq!(selected.tier, AchievementTier::Gold);

    // 2. Only offline achievements unlocked -> None
    let offline_only: BTreeSet<AchievementId> = [
        AchievementId::SingleplayerHardAiWin,
        AchievementId::TutorialGraduate,
    ]
    .into_iter()
    .collect();
    assert_eq!(select_rarest_online_badge(&offline_only, &rates), None);

    // 3. Tie-breaker 1: equal unlock rate -> higher AchievementTier wins (Platinum > Gold > Bronze)
    let tier_tie_unlocked: BTreeSet<AchievementId> = [
        AchievementId::OnlineFirstVictory, // Bronze
        AchievementId::OnlineWinStreak5,   // Gold
        AchievementId::OnlineVeteran50,    // Platinum
    ]
    .into_iter()
    .collect();
    let equal_rate = UnlockRate::from_bps(250); // 2.50%
    let tier_tie_rates: BTreeMap<AchievementId, UnlockRate> = [
        (AchievementId::OnlineFirstVictory, equal_rate),
        (AchievementId::OnlineWinStreak5, equal_rate),
        (AchievementId::OnlineVeteran50, equal_rate),
    ]
    .into_iter()
    .collect();
    let selected = select_rarest_online_badge(&tier_tie_unlocked, &tier_tie_rates).unwrap();
    assert_eq!(selected.achievement_id, AchievementId::OnlineVeteran50);
    assert_eq!(selected.tier, AchievementTier::Platinum);

    // 4. Tie-breaker 2: equal unlock rate AND equal tier -> lexicographically smaller id slug wins
    // Both ClassicPairsFinish ("classic_pairs_finish") and OnlineWinStreak3 ("online_win_streak_3")
    // are Silver tier; "classic_pairs_finish" < "online_win_streak_3".
    let id_tie_unlocked: BTreeSet<AchievementId> = [
        AchievementId::OnlineWinStreak3,
        AchievementId::ClassicPairsFinish,
    ]
    .into_iter()
    .collect();
    let id_tie_rates: BTreeMap<AchievementId, UnlockRate> = [
        (
            AchievementId::OnlineWinStreak3,
            UnlockRate::from_counts(5, 100),
        ),
        (
            AchievementId::ClassicPairsFinish,
            UnlockRate::from_counts(50, 1000), // mathematically identical 5%
        ),
    ]
    .into_iter()
    .collect();
    let selected = select_rarest_online_badge(&id_tie_unlocked, &id_tie_rates).unwrap();
    assert_eq!(selected.achievement_id, AchievementId::ClassicPairsFinish);
    assert_eq!(selected.rarity, RarityTier::Rare);

    // 5. Measured rate beats missing/unmeasured rate; catalog method matches free function
    let partial_rates: BTreeMap<AchievementId, UnlockRate> = [(
        AchievementId::OnlineFirstVictory,
        UnlockRate::from_bps(5_000),
    )]
    .into_iter()
    .collect();
    let catalog = AchievementCatalog::standard();
    let from_catalog = catalog.select_rarest_online_badge(&tier_tie_unlocked, &partial_rates);
    let from_free = select_rarest_online_badge(&tier_tie_unlocked, &partial_rates);
    assert_eq!(from_catalog, from_free);
    assert_eq!(
        from_catalog.unwrap().achievement_id,
        AchievementId::OnlineFirstVictory
    );
}

#[test]
fn serde_roundtrip_definitions_progress_unlocks_and_badges() {
    // All standard definitions roundtrip cleanly
    for def in all_achievements() {
        let json = serde_json::to_string(def).unwrap();
        let decoded: AchievementDefinition = serde_json::from_str(&json).unwrap();
        assert_eq!(&decoded, def);
    }

    // Progress state roundtrip
    let mut progress = PlayerProgressState::new();
    let ctx = MatchContext::new(MatchScope::OnlineRanked, PlayMode::Solo, Seat::South);
    let win = classic_win_summary(
        PlayMode::Solo,
        Seat::South,
        ClassicFinishKind::Pairs,
        true,
        Some(Seat::South),
    );
    let unlocks = evaluate_classic_round(&ctx, &[], &win, &mut progress);
    assert!(!unlocks.is_empty());

    let ctx_json = serde_json::to_string(&ctx).unwrap();
    assert_eq!(
        serde_json::from_str::<MatchContext>(&ctx_json).unwrap(),
        ctx
    );

    let progress_json = serde_json::to_string(&progress).unwrap();
    assert_eq!(
        serde_json::from_str::<PlayerProgressState>(&progress_json).unwrap(),
        progress
    );

    let unlocks_json = serde_json::to_string(&unlocks).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<AchievementUnlock>>(&unlocks_json).unwrap(),
        unlocks
    );

    let meta_event = MetaAchievementEvent::TutorialCompleted {
        tutorial_id: "advanced".to_owned(),
    };
    let meta_json = serde_json::to_string(&meta_event).unwrap();
    assert_eq!(
        serde_json::from_str::<MetaAchievementEvent>(&meta_json).unwrap(),
        meta_event
    );

    let rates: BTreeMap<AchievementId, UnlockRate> = [(
        AchievementId::ClassicDoubleOkeyPairs,
        UnlockRate::from_counts(4, 1000),
    )]
    .into_iter()
    .collect();
    let badge = select_rarest_online_badge(progress.unlocked_ids(), &rates).unwrap();
    let badge_json = serde_json::to_string(&badge).unwrap();
    assert_eq!(
        serde_json::from_str::<RarestBadgeSelection>(&badge_json).unwrap(),
        badge
    );
}

#[test]
fn real_classic_engine_round_triggers_double_okey_pairs_and_gosterge() {
    use libreokey_classic::{ClassicAction, ClassicConfig, ClassicOkey, ClassicState};
    use libreokey_core::{Deck, InitialDeal, OkeyVariant, TileFace};

    let full_deck = Deck::standard_106();
    let mut pool: Vec<Tile> = full_deck.tiles().to_vec();

    let take_face = |pool: &mut Vec<Tile>, color: TileColor, num: u8| -> Tile {
        let face = TileFace::new(color, TileNumber::new(num).unwrap());
        let pos = pool
            .iter()
            .position(|t| t.face() == Some(face))
            .expect("tile must exist in standard 106 deck");
        pool.remove(pos)
    };

    // Indicator is Red 5 -> real Okey wildcard is Red 6
    let indicator_tile = take_face(&mut pool, TileColor::Red, 5);
    let indicator = Indicator::new(indicator_tile).unwrap();

    // South holds 7 valid pairs (including the second Red 5 for gösterge + one Red 6 wildcard)
    // plus the second Red 6 wildcard as the 15th tile to discard for the 4x win!
    let mut south_hand = vec![
        take_face(&mut pool, TileColor::Red, 5), // matches indicator (gösterge!)
        take_face(&mut pool, TileColor::Red, 6), // real Okey pairing with Red 5
        take_face(&mut pool, TileColor::Red, 1),
        take_face(&mut pool, TileColor::Red, 1),
        take_face(&mut pool, TileColor::Red, 2),
        take_face(&mut pool, TileColor::Red, 2),
        take_face(&mut pool, TileColor::Red, 3),
        take_face(&mut pool, TileColor::Red, 3),
        take_face(&mut pool, TileColor::Red, 4),
        take_face(&mut pool, TileColor::Red, 4),
        take_face(&mut pool, TileColor::Blue, 7),
        take_face(&mut pool, TileColor::Blue, 7),
        take_face(&mut pool, TileColor::Black, 9),
        take_face(&mut pool, TileColor::Black, 9),
    ];
    let okey_discard = take_face(&mut pool, TileColor::Red, 6);
    south_hand.push(okey_discard);

    let east_hand: Vec<Tile> = pool.drain(0..14).collect();
    let north_hand: Vec<Tile> = pool.drain(0..14).collect();
    let west_hand: Vec<Tile> = pool.drain(0..14).collect();
    let stock = Deck::from_tiles(pool).unwrap();

    let deal = InitialDeal {
        indicator,
        starting_seat: Seat::South,
        hands: [south_hand, east_hand, north_hand, west_hand],
    };

    let mut state = ClassicState::from_deal(ClassicConfig::solo(), deal, stock).unwrap();
    let mut events = Vec::new();
    events.extend(
        ClassicOkey
            .apply_action(&mut state, Seat::South, ClassicAction::DeclareIndicator)
            .unwrap(),
    );
    events.extend(
        ClassicOkey
            .apply_action(
                &mut state,
                Seat::South,
                ClassicAction::FinishRound {
                    discard_tile: okey_discard.id(),
                },
            )
            .unwrap(),
    );

    let summary = ClassicOkey
        .round_summary(&state)
        .expect("round must be finished");
    let ctx = MatchContext::new(MatchScope::OnlineRanked, PlayMode::Solo, Seat::South);
    let mut progress = PlayerProgressState::new();
    let unlocks = evaluate_classic_round(&ctx, &events, &summary, &mut progress);

    assert_eq!(
        unlock_ids(&unlocks),
        vec![
            AchievementId::FirstClassicWin,
            AchievementId::ClassicPairsFinish,
            AchievementId::ClassicOkeyDiscardFinish,
            AchievementId::ClassicDoubleOkeyPairs,
            AchievementId::ClassicGostergeDeclarer,
            AchievementId::OnlineFirstVictory,
            AchievementId::OnlineRankedFirstWin,
        ]
    );
}
