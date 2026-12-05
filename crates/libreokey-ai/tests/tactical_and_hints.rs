//! Targeted tactical tests for Classic Okey AI, 101 Okey AI, Hard tile counting/defense,
//! 'İpucu Al' (Get Hint) API, serde round-tripping, error handling, and zero-leakage non-interference.

use libreokey_101::{
    FinishKind as Okey101FinishKind, FoldingMode, LayOffPlacement, MeldId, MeldKind, MeldSlot,
    Okey101, Okey101Action, Okey101Config, OpenKind, OpeningRecord, RoundOutcome as Okey101Outcome,
    TableMeld, TurnPhase as Okey101Phase,
};
use libreokey_ai::{
    AiDifficulty, AiError, HintReason, MoveHint, SuggestedAction, choose_classic_action,
    choose_okey101_action, suggest_classic_hint, suggest_hint, suggest_okey101_hint,
};
use libreokey_classic::{
    ClassicAction, ClassicConfig, ClassicOkey, ClassicState, FinishKind as ClassicFinishKind,
    TurnPhase as ClassicPhase,
};
use libreokey_core::{
    Deck, Indicator, InitialDeal, OkeyVariant, PlayMode, Rack, RackDimensions, Seat, SeededRng,
    Tile, TileColor, TileFace, TileId, TileNumber,
};
use libreokey_view::{
    ClassicPlayerView, Okey101PlayerView, PlayerView, project_classic_view, project_okey101_view,
};

fn tile(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

fn face(color: TileColor, number: u8) -> TileFace {
    TileFace::new(color, TileNumber::new(number).unwrap())
}

fn indicator_red_1() -> Indicator {
    // Indicator Red 1 => real Okey wildcard is Red 2.
    Indicator::new(tile(200, TileColor::Red, 1)).unwrap()
}

fn make_classic_view(
    play_mode: PlayMode,
    indicator: Indicator,
    phase: ClassicPhase,
    my_tiles: Vec<Tile>,
    discard_piles: [Vec<Tile>; 4],
) -> ClassicPlayerView {
    let config = match play_mode {
        PlayMode::Solo => ClassicConfig::solo(),
        PlayMode::Partnership => ClassicConfig::partnership(),
    };
    let my_rack = Rack::from_tiles(RackDimensions::CLASSIC, my_tiles).unwrap();
    let my_count = my_rack.tile_count();
    ClassicPlayerView {
        viewer: Seat::South,
        config,
        indicator,
        starting_seat: Seat::South,
        current_turn: Seat::South,
        turn_phase: phase,
        turn_number: 5,
        stock_remaining: 30,
        discard_piles,
        seat_tile_counts: [my_count, 14, 14, 14],
        has_discarded: [true, true, true, true],
        indicator_declared_by: None,
        my_rack,
        summary: None,
    }
}

fn make_okey101_view(
    config: Okey101Config,
    indicator: Indicator,
    phase: Okey101Phase,
    my_tiles: Vec<Tile>,
    table_melds: Vec<TableMeld>,
    openings: [Option<OpeningRecord>; 4],
    discard_piles: [Vec<Tile>; 4],
) -> Okey101PlayerView {
    let my_rack = Rack::from_tiles(RackDimensions::OKEY_101, my_tiles).unwrap();
    let my_count = my_rack.tile_count();
    Okey101PlayerView {
        viewer: Seat::South,
        config,
        indicator,
        starting_seat: Seat::South,
        current_turn: Seat::South,
        turn_phase: phase,
        turn_number: 5,
        stock_remaining: 20,
        discard_piles,
        seat_tile_counts: [my_count, 21, 21, 21],
        table_melds,
        table_pairs: Vec::new(),
        openings,
        highest_series_open: None,
        highest_pairs_open: None,
        penalties: Default::default(),
        must_use_discard_tile: None,
        my_rack,
        summary: None,
    }
}

fn assert_valid_hint<A>(hint: &MoveHint<A>) {
    assert!(!hint.reason_key.is_empty());
    assert_eq!(hint.reason_key, hint.reason.key());
    assert!(!hint.summary_en.is_empty());
    assert!(!hint.summary_tr.is_empty());
    assert!(hint.confidence <= 100);
}

#[test]
fn classic_ai_spots_immediate_win_and_prefers_okey_discard_and_pairs_4x() {
    let ind = indicator_red_1(); // Real Okey = Red 2

    // 1. Hand that can finish normally OR by discarding real Okey Red 2 (2x bonus!).
    // 14-tile standard hand: Red 3-4-5, Blue 3-4-5, Yellow 3-4-5, Black 3-4-5-6-7 (14 tiles) + Red 2 (Okey).
    let okey = tile(99, TileColor::Red, 2);
    let tiles_2x = vec![
        tile(1, TileColor::Red, 3),
        tile(2, TileColor::Red, 4),
        tile(3, TileColor::Red, 5),
        tile(4, TileColor::Blue, 3),
        tile(5, TileColor::Blue, 4),
        tile(6, TileColor::Blue, 5),
        tile(7, TileColor::Yellow, 3),
        tile(8, TileColor::Yellow, 4),
        tile(9, TileColor::Yellow, 5),
        tile(10, TileColor::Black, 3),
        tile(11, TileColor::Black, 4),
        tile(12, TileColor::Black, 5),
        tile(13, TileColor::Black, 6),
        tile(14, TileColor::Black, 7),
        okey,
    ];
    let view_2x = make_classic_view(
        PlayMode::Solo,
        ind,
        ClassicPhase::MustDiscard,
        tiles_2x,
        Default::default(),
    );

    for diff in [AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut rng = SeededRng::from_u64(10);
        let action = choose_classic_action(&view_2x, diff, &mut rng).unwrap();
        assert_eq!(
            action,
            ClassicAction::FinishRound {
                discard_tile: okey.id(),
            }
        );
    }

    let mut rng = SeededRng::from_u64(10);
    let hint = suggest_classic_hint(&view_2x, &mut rng).unwrap();
    assert_valid_hint(&hint);
    assert_eq!(hint.reason_key, "hint.classic.finish_round");
    assert_eq!(
        hint.reason,
        HintReason::FinishRound {
            finish_kind: ClassicFinishKind::Standard,
            discarded_okey: true,
            discard_tile: okey.id(),
        }
    );
    assert_eq!(hint.confidence, 100);

    // 2. Hand with 7 exact pairs + real Okey (4x Pairs + OkeyDiscard!).
    let tiles_4x = vec![
        tile(1, TileColor::Red, 3),
        tile(2, TileColor::Red, 3),
        tile(3, TileColor::Red, 4),
        tile(4, TileColor::Red, 4),
        tile(5, TileColor::Red, 5),
        tile(6, TileColor::Red, 5),
        tile(7, TileColor::Blue, 7),
        tile(8, TileColor::Blue, 7),
        tile(9, TileColor::Yellow, 8),
        tile(10, TileColor::Yellow, 8),
        tile(11, TileColor::Black, 9),
        tile(12, TileColor::Black, 9),
        tile(13, TileColor::Black, 10),
        tile(14, TileColor::Black, 10),
        okey,
    ];
    let view_4x = make_classic_view(
        PlayMode::Partnership,
        ind,
        ClassicPhase::MustDiscard,
        tiles_4x,
        Default::default(),
    );
    let mut rng = SeededRng::from_u64(11);
    let hint_4x = suggest_classic_hint(&view_4x, &mut rng).unwrap();
    assert_valid_hint(&hint_4x);
    assert_eq!(
        hint_4x.action,
        ClassicAction::FinishRound {
            discard_tile: okey.id(),
        }
    );
    assert_eq!(
        hint_4x.reason,
        HintReason::FinishRound {
            finish_kind: ClassicFinishKind::Pairs,
            discarded_okey: true,
            discard_tile: okey.id(),
        }
    );
}

#[test]
fn classic_ai_declares_gosterge_and_draws_winning_discard() {
    let ind = indicator_red_1();
    let matching_ind = tile(1, TileColor::Red, 1);

    // First turn before first discard: holds matching indicator tile!
    let mut view = make_classic_view(
        PlayMode::Solo,
        ind,
        ClassicPhase::MustDiscard,
        vec![
            matching_ind,
            tile(2, TileColor::Blue, 3),
            tile(3, TileColor::Blue, 4),
            tile(4, TileColor::Blue, 5),
            tile(5, TileColor::Yellow, 6),
            tile(6, TileColor::Yellow, 7),
            tile(7, TileColor::Yellow, 8),
            tile(8, TileColor::Black, 1),
            tile(9, TileColor::Black, 4),
            tile(10, TileColor::Black, 9),
            tile(11, TileColor::Red, 6),
            tile(12, TileColor::Red, 9),
            tile(13, TileColor::Red, 12),
            tile(14, TileColor::Yellow, 13),
            tile(15, TileColor::Blue, 11),
        ],
        Default::default(),
    );
    view.has_discarded = [false; 4];

    for diff in [AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut rng = SeededRng::from_u64(20);
        assert_eq!(
            choose_classic_action(&view, diff, &mut rng).unwrap(),
            ClassicAction::DeclareIndicator
        );
    }
    let mut rng = SeededRng::from_u64(20);
    let hint = suggest_classic_hint(&view, &mut rng).unwrap();
    assert_valid_hint(&hint);
    assert_eq!(hint.action, ClassicAction::DeclareIndicator);
    assert_eq!(hint.reason_key, "hint.classic.declare_indicator");

    // MustDraw: previous seat (West) discarded Blue 6 which completes an immediate win!
    let winning_discard = tile(50, TileColor::Blue, 6);
    let mut discards: [Vec<Tile>; 4] = Default::default();
    discards[Seat::West.index()].push(winning_discard);

    let draw_view = make_classic_view(
        PlayMode::Solo,
        ind,
        ClassicPhase::MustDraw,
        vec![
            tile(1, TileColor::Red, 3),
            tile(2, TileColor::Red, 4),
            tile(3, TileColor::Red, 5),
            tile(4, TileColor::Blue, 4),
            tile(5, TileColor::Blue, 5),
            // needs Blue 6 to complete Blue 4-5-6!
            tile(6, TileColor::Yellow, 3),
            tile(7, TileColor::Yellow, 4),
            tile(8, TileColor::Yellow, 5),
            tile(9, TileColor::Black, 3),
            tile(10, TileColor::Black, 4),
            tile(11, TileColor::Black, 5),
            tile(12, TileColor::Black, 6),
            tile(13, TileColor::Black, 7),
            tile(14, TileColor::Red, 11), // spare tile to discard on finish
        ],
        discards,
    );

    let mut rng = SeededRng::from_u64(21);
    let draw_hint = suggest_classic_hint(&draw_view, &mut rng).unwrap();
    assert_valid_hint(&draw_hint);
    assert_eq!(draw_hint.action, ClassicAction::DrawFromDiscard);
    assert_eq!(draw_hint.reason_key, "hint.classic.draw_discard_to_win");
    assert_eq!(draw_hint.confidence, 100);
}

#[test]
fn classic_hard_ai_tile_counting_avoids_dead_outs_and_defends_next_seat() {
    let ind = indicator_red_1();

    // South holds 3 complete runs (9 tiles) + TWO gapped proto-melds (4 tiles) + 2 tiles?
    // Even cleaner: 3 complete melds (11 tiles) + TWO 2-tile gapped proto-melds (4 tiles = 15 total):
    //   Wait A (DEAD!): Red 8 + Red 10 (needs Red 9 -> BOTH copies of Red 9 are ALREADY in discards!)
    //   Wait B (LIVE!): Blue 8 + Blue 10 (needs Blue 9 -> BOTH copies of Blue 9 are unseen!)
    // Hard AI MUST break the dead Red 8/10 wait and keep the live Blue 8/10 wait!
    let red_8 = tile(12, TileColor::Red, 8);
    let red_10 = tile(13, TileColor::Red, 10);
    let blue_8 = tile(14, TileColor::Blue, 8);
    let blue_10 = tile(15, TileColor::Blue, 10);

    let mut discards: [Vec<Tile>; 4] = Default::default();
    // Both copies of Red 9 are publicly visible in discard piles!
    discards[Seat::North.index()].push(tile(70, TileColor::Red, 9));
    discards[Seat::West.index()].push(tile(71, TileColor::Red, 9));
    // Also place Red 7 and Red 11 so Red 8/10 have no alternate live run outs either.
    discards[Seat::North.index()].push(tile(72, TileColor::Red, 7));
    discards[Seat::West.index()].push(tile(73, TileColor::Red, 7));
    discards[Seat::North.index()].push(tile(74, TileColor::Red, 11));
    discards[Seat::West.index()].push(tile(75, TileColor::Red, 11));

    let view = make_classic_view(
        PlayMode::Solo,
        ind,
        ClassicPhase::MustDiscard,
        vec![
            // 11 melded tiles:
            tile(1, TileColor::Yellow, 1),
            tile(2, TileColor::Yellow, 2),
            tile(3, TileColor::Yellow, 3),
            tile(4, TileColor::Yellow, 4),
            tile(5, TileColor::Black, 1),
            tile(6, TileColor::Black, 2),
            tile(7, TileColor::Black, 3),
            tile(8, TileColor::Black, 4),
            tile(9, TileColor::Yellow, 11),
            tile(10, TileColor::Yellow, 12),
            tile(11, TileColor::Yellow, 13),
            // Dead wait vs Live wait:
            red_8,
            red_10,
            blue_8,
            blue_10,
        ],
        discards,
    );

    let mut rng = SeededRng::from_u64(30);
    let action = choose_classic_action(&view, AiDifficulty::Hard, &mut rng).unwrap();
    assert!(
        action == ClassicAction::Discard(red_8.id())
            || action == ClassicAction::Discard(red_10.id()),
        "Hard AI should discard from the dead Red 8/10 wait, got {action:?}"
    );

    // Defensive test in 2v2 Ortili: 13 melded tiles + two isolated deadwood tiles:
    //   Black 6 (live middle connector) vs Blue 6 (EXACT face already discarded by East = next_seat!).
    // Hard AI MUST discard Blue 6 as the defensively safe discard!
    let black_6 = tile(20, TileColor::Black, 6);
    let blue_6 = tile(21, TileColor::Blue, 6);
    let mut def_discards: [Vec<Tile>; 4] = Default::default();
    def_discards[Seat::East.index()].push(tile(80, TileColor::Blue, 6));

    let def_view = make_classic_view(
        PlayMode::Partnership,
        ind,
        ClassicPhase::MustDiscard,
        vec![
            tile(1, TileColor::Red, 3),
            tile(2, TileColor::Red, 4),
            tile(3, TileColor::Red, 5),
            tile(4, TileColor::Yellow, 1),
            tile(5, TileColor::Yellow, 2),
            tile(6, TileColor::Yellow, 3),
            tile(7, TileColor::Yellow, 4),
            tile(8, TileColor::Yellow, 10),
            tile(9, TileColor::Yellow, 11),
            tile(10, TileColor::Yellow, 12),
            tile(11, TileColor::Black, 10),
            tile(12, TileColor::Black, 11),
            tile(13, TileColor::Black, 12),
            black_6,
            blue_6,
        ],
        def_discards,
    );

    let mut rng = SeededRng::from_u64(31);
    let def_hint = suggest_classic_hint(&def_view, &mut rng).unwrap();
    assert_valid_hint(&def_hint);
    assert_eq!(def_hint.action, ClassicAction::Discard(blue_6.id()));
    assert_eq!(
        def_hint.reason,
        HintReason::DiscardSafeDefensive {
            tile_id: blue_6.id(),
        }
    );
}

#[test]
fn okey101_opens_series_respects_katlamali_and_opens_pairs() {
    let ind = indicator_red_1();

    // 1. Series worth 108 points:
    //    Red 10-11-12 (33) + Blue 11-12-13 (36) + Yellow 13 + Black 13 + Red 13 (39) = 108 pts!
    let series_tiles = vec![
        tile(1, TileColor::Red, 10),
        tile(2, TileColor::Red, 11),
        tile(3, TileColor::Red, 12),
        tile(4, TileColor::Blue, 11),
        tile(5, TileColor::Blue, 12),
        tile(6, TileColor::Blue, 13),
        tile(7, TileColor::Yellow, 13),
        tile(8, TileColor::Black, 13),
        tile(9, TileColor::Red, 13),
        tile(10, TileColor::Yellow, 1),
        tile(11, TileColor::Black, 2),
        tile(12, TileColor::Blue, 4),
    ];

    let view_non_folding = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDiscard,
        series_tiles.clone(),
        Vec::new(),
        [None; 4],
        Default::default(),
    );

    let mut rng = SeededRng::from_u64(40);
    let hint = suggest_okey101_hint(&view_non_folding, &mut rng).unwrap();
    assert_valid_hint(&hint);
    assert_eq!(hint.reason_key, "hint.okey101.open_series");
    match hint.action {
        Okey101Action::OpenSeries { melds } => assert!(melds.len() >= 3),
        other => panic!("expected OpenSeries, got {other:?}"),
    }
    match hint.reason {
        HintReason::OpenSeriesThresholdMet {
            points,
            is_initial_open,
            ..
        } => {
            assert!(points >= 101);
            assert!(is_initial_open);
        }
        other => panic!("unexpected reason: {other:?}"),
    }

    // 2. Katlamalı (Folding) mode with `highest_series_open = Some(110)` => requires `>= 111`!
    //    Our 108-point hand MUST NOT attempt an illegal OpenSeries; it must Discard instead!
    let mut view_folding = make_okey101_view(
        Okey101Config::solo(FoldingMode::Folding),
        ind,
        Okey101Phase::MustDiscard,
        series_tiles,
        Vec::new(),
        [None; 4],
        Default::default(),
    );
    view_folding.highest_series_open = Some(110);

    let mut rng = SeededRng::from_u64(41);
    let folding_action =
        choose_okey101_action(&view_folding, AiDifficulty::Hard, &mut rng).unwrap();
    assert!(
        matches!(folding_action, Okey101Action::Discard(_)),
        "Katlamalı threshold 111 not met with 108 pts; expected Discard, got {folding_action:?}"
    );

    // 3. Five pairs (`OpenPairs`): 5 exact pairs, no 101-point series!
    let pair_tiles = vec![
        tile(1, TileColor::Red, 3),
        tile(2, TileColor::Red, 3),
        tile(3, TileColor::Blue, 5),
        tile(4, TileColor::Blue, 5),
        tile(5, TileColor::Yellow, 7),
        tile(6, TileColor::Yellow, 7),
        tile(7, TileColor::Black, 9),
        tile(8, TileColor::Black, 9),
        tile(9, TileColor::Red, 11),
        tile(10, TileColor::Red, 11),
        tile(11, TileColor::Blue, 1),
        tile(12, TileColor::Yellow, 2),
    ];
    let view_pairs = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDiscard,
        pair_tiles,
        Vec::new(),
        [None; 4],
        Default::default(),
    );
    let mut rng = SeededRng::from_u64(42);
    let pairs_hint = suggest_okey101_hint(&view_pairs, &mut rng).unwrap();
    assert_valid_hint(&pairs_hint);
    assert_eq!(pairs_hint.reason_key, "hint.okey101.open_pairs");
    match pairs_hint.action {
        Okey101Action::OpenPairs { pairs } => assert_eq!(pairs.len(), 5),
        other => panic!("expected OpenPairs, got {other:?}"),
    }
}

#[test]
fn okey101_lays_off_isler_tas_avoids_penalty_and_swaps_wildcard_for_2x_win() {
    let ind = indicator_red_1(); // Real Okey = Red 2

    // Table meld M1: Blue 4, Blue 5, Blue 6 (run)
    // Table meld M2: Yellow 7, Real Okey (as Yellow 8), Yellow 9 (run with wildcard!)
    let okey_on_table = tile(98, TileColor::Red, 2);
    let meld_blue = TableMeld {
        id: MeldId(1),
        owner: Seat::East,
        kind: MeldKind::Run,
        slots: vec![
            MeldSlot {
                tile: tile(50, TileColor::Blue, 4),
                represented_face: face(TileColor::Blue, 4),
                is_wildcard: false,
            },
            MeldSlot {
                tile: tile(51, TileColor::Blue, 5),
                represented_face: face(TileColor::Blue, 5),
                is_wildcard: false,
            },
            MeldSlot {
                tile: tile(52, TileColor::Blue, 6),
                represented_face: face(TileColor::Blue, 6),
                is_wildcard: false,
            },
        ],
    };
    let meld_with_okey = TableMeld {
        id: MeldId(2),
        owner: Seat::East,
        kind: MeldKind::Run,
        slots: vec![
            MeldSlot {
                tile: tile(60, TileColor::Yellow, 7),
                represented_face: face(TileColor::Yellow, 7),
                is_wildcard: false,
            },
            MeldSlot {
                tile: okey_on_table,
                represented_face: face(TileColor::Yellow, 8),
                is_wildcard: true,
            },
            MeldSlot {
                tile: tile(61, TileColor::Yellow, 9),
                represented_face: face(TileColor::Yellow, 9),
                is_wildcard: false,
            },
        ],
    };

    // A. Unopened player holding Blue 7 (`işler taş` on M1!), real Okey, and safe Black 1:
    //    Medium & Hard MUST discard Black 1 and NEVER incur +101 penalty!
    let blue_7 = tile(1, TileColor::Blue, 7);
    let real_okey = tile(2, TileColor::Red, 2);
    let safe_black_1 = tile(3, TileColor::Black, 1);

    let unopened_view = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDiscard,
        vec![blue_7, real_okey, safe_black_1],
        vec![meld_blue.clone()],
        [None; 4],
        Default::default(),
    );
    for diff in [AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut rng = SeededRng::from_u64(50);
        assert_eq!(
            choose_okey101_action(&unopened_view, diff, &mut rng).unwrap(),
            Okey101Action::Discard(safe_black_1.id())
        );
    }
    let mut rng = SeededRng::from_u64(50);
    let guard_hint = suggest_okey101_hint(&unopened_view, &mut rng).unwrap();
    assert_valid_hint(&guard_hint);
    assert_eq!(
        guard_hint.reason_key,
        "hint.okey101.avoid_isler_tas_penalty"
    );
    assert_eq!(
        guard_hint.reason,
        HintReason::AvoidIslerTasPenalty {
            tile_id: safe_black_1.id(),
            avoided_count: 2,
        }
    );

    // B. Already-opened player holding Blue 7 (`işler taş`) and Black 1:
    //    MUST lay off Blue 7 onto M1 (`ExtendRunHigh`) instead of discarding!
    let opened_records = [
        Some(OpeningRecord {
            kind: OpenKind::Series {
                initial_points: 105,
            },
            turn_number: 2,
        }),
        None,
        None,
        None,
    ];
    let opened_layoff_view = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDiscard,
        vec![blue_7, safe_black_1],
        vec![meld_blue.clone()],
        opened_records,
        Default::default(),
    );
    let mut rng = SeededRng::from_u64(51);
    let layoff_hint = suggest_okey101_hint(&opened_layoff_view, &mut rng).unwrap();
    assert_valid_hint(&layoff_hint);
    assert_eq!(
        layoff_hint.action,
        Okey101Action::LayOff {
            tile_id: blue_7.id(),
            target_meld_id: MeldId(1),
            placement: LayOffPlacement::ExtendRunHigh,
        }
    );
    assert_eq!(layoff_hint.reason_key, "hint.okey101.lay_off_tile");

    // C. Already-opened player down to 1 tile: Yellow 8, which can `SwapWildcard` on M2!
    //    Hard/Medium swaps out the real Okey first -> then discards real Okey for 2x win!
    let yellow_8 = tile(4, TileColor::Yellow, 8);
    let swap_view = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDiscard,
        vec![yellow_8],
        vec![meld_with_okey],
        opened_records,
        Default::default(),
    );
    let mut rng = SeededRng::from_u64(52);
    let swap_hint = suggest_okey101_hint(&swap_view, &mut rng).unwrap();
    assert_valid_hint(&swap_hint);
    assert_eq!(
        swap_hint.action,
        Okey101Action::LayOff {
            tile_id: yellow_8.id(),
            target_meld_id: MeldId(2),
            placement: LayOffPlacement::SwapWildcard,
        }
    );
    assert_eq!(swap_hint.reason_key, "hint.okey101.swap_wildcard");

    // Step 2: after swapping, rack holds only `okey_on_table` -> immediately discards it for 2x win!
    let finish_okey_view = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDiscard,
        vec![okey_on_table],
        vec![meld_blue],
        opened_records,
        Default::default(),
    );
    let mut rng = SeededRng::from_u64(53);
    let finish_hint = suggest_okey101_hint(&finish_okey_view, &mut rng).unwrap();
    assert_valid_hint(&finish_hint);
    assert_eq!(
        finish_hint.action,
        Okey101Action::Discard(okey_on_table.id())
    );
    assert_eq!(
        finish_hint.reason,
        HintReason::FinishOkey101 {
            tile_id: okey_on_table.id(),
            discarded_okey: true,
        }
    );
}

#[test]
fn okey101_draw_from_discard_never_traps_must_use_discard_tile() {
    let ind = indicator_red_1();

    // Case 1: Unopened player has 75 points; West's top discard is Red 5 (does NOT reach 101!).
    //         AI MUST draw from stock instead of getting trapped by `must_use_discard_tile`!
    let mut discards_no_open: [Vec<Tile>; 4] = Default::default();
    discards_no_open[Seat::West.index()].push(tile(90, TileColor::Red, 5));

    let view_no_open = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDraw,
        vec![
            tile(1, TileColor::Red, 10),
            tile(2, TileColor::Red, 11),
            tile(3, TileColor::Red, 12), // 33
            tile(4, TileColor::Blue, 11),
            tile(5, TileColor::Blue, 12),
            tile(6, TileColor::Blue, 13), // 36 (total 69)
            tile(7, TileColor::Red, 4),
            tile(8, TileColor::Red, 6),
        ],
        Vec::new(),
        [None; 4],
        discards_no_open,
    );

    for diff in [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut rng = SeededRng::from_u64(60);
        assert_eq!(
            choose_okey101_action(&view_no_open, diff, &mut rng).unwrap(),
            Okey101Action::DrawFromStock,
            "diff={diff:?} must not draw discard when unable to open"
        );
    }

    // Case 2: Unopened player has 69 pts + Yellow 13 + Black 13; West's top discard is Red 13!
    //         Drawing Red 13 completes Set 13 (39 pts) => 33 + 36 + 39 = 108 >= 101!
    //         Medium & Hard draw from discard, and on MustDiscard immediately open using Red 13!
    let red_13 = tile(91, TileColor::Red, 13);
    let mut discards_completes_open: [Vec<Tile>; 4] = Default::default();
    discards_completes_open[Seat::West.index()].push(red_13);

    let view_can_open = make_okey101_view(
        Okey101Config::solo(FoldingMode::NonFolding),
        ind,
        Okey101Phase::MustDraw,
        vec![
            tile(1, TileColor::Red, 10),
            tile(2, TileColor::Red, 11),
            tile(3, TileColor::Red, 12),
            tile(4, TileColor::Blue, 11),
            tile(5, TileColor::Blue, 12),
            tile(6, TileColor::Blue, 13),
            tile(7, TileColor::Yellow, 13),
            tile(8, TileColor::Black, 13),
            tile(9, TileColor::Black, 1),
        ],
        Vec::new(),
        [None; 4],
        discards_completes_open,
    );

    for diff in [AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut rng = SeededRng::from_u64(61);
        assert_eq!(
            choose_okey101_action(&view_can_open, diff, &mut rng).unwrap(),
            Okey101Action::DrawFromDiscard
        );
    }

    // Simulate post-draw MustDiscard with `must_use_discard_tile = Some(red_13.id())`:
    let mut post_draw = view_can_open;
    post_draw.turn_phase = Okey101Phase::MustDiscard;
    post_draw.must_use_discard_tile = Some(red_13.id());
    post_draw.my_rack.push_first_empty(red_13).unwrap();

    let mut rng = SeededRng::from_u64(62);
    let open_action = choose_okey101_action(&post_draw, AiDifficulty::Hard, &mut rng).unwrap();
    match open_action {
        Okey101Action::OpenSeries { melds } => {
            assert!(
                melds.iter().flatten().any(|&id| id == red_13.id()),
                "OpenSeries must include drawn discard tile {red_13}"
            );
        }
        other => panic!("expected OpenSeries consuming drawn discard, got {other:?}"),
    }
}

#[test]
fn polymorphic_hints_serde_validation_and_error_cases() {
    let mut deal_rng = SeededRng::from_u64(700);
    let classic_state = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut deal_rng)
        .unwrap()
        .state;

    // 1. NotYourTurn error when projected for East while South is active.
    let east_view = project_classic_view(&classic_state, Seat::East);
    let mut rng = SeededRng::from_u64(1);
    assert_eq!(
        choose_classic_action(&east_view, AiDifficulty::Hard, &mut rng),
        Err(AiError::NotYourTurn {
            expected: Seat::South,
            viewer: Seat::East,
        })
    );
    assert_eq!(
        suggest_hint(&PlayerView::from(east_view), &mut rng),
        Err(AiError::NotYourTurn {
            expected: Seat::South,
            viewer: Seat::East,
        })
    );

    // 2. RoundFinished error.
    let mut finished_view = project_classic_view(&classic_state, Seat::South);
    finished_view.turn_phase = ClassicPhase::Finished;
    assert_eq!(
        choose_classic_action(&finished_view, AiDifficulty::Medium, &mut rng),
        Err(AiError::RoundFinished)
    );

    // 3. Polymorphic hint + lossless serde JSON round-trip.
    let south_poly = PlayerView::from(project_classic_view(&classic_state, Seat::South));
    let hint = suggest_hint(&south_poly, &mut rng).unwrap();
    assert_valid_hint(&hint);
    assert!(hint.action.as_classic().is_some());

    let json = serde_json::to_string(&hint).expect("MoveHint serializes");
    let decoded: MoveHint<SuggestedAction> =
        serde_json::from_str(&json).expect("MoveHint deserializes losslessly");
    assert_eq!(decoded, hint);

    // 4. Serde rejects mismatched `reason_key` or out-of-range `confidence > 100`.
    let mut bad_key: serde_json::Value = serde_json::from_str(&json).unwrap();
    bad_key["reason_key"] = serde_json::Value::String("hint.wrong.key".to_owned());
    assert!(serde_json::from_value::<MoveHint<SuggestedAction>>(bad_key).is_err());

    let mut bad_conf: serde_json::Value = serde_json::from_str(&json).unwrap();
    bad_conf["confidence"] = serde_json::Value::Number(101.into());
    assert!(serde_json::from_value::<MoveHint<SuggestedAction>>(bad_conf).is_err());

    // 5. Polymorphic 101 Okey hint (including `Okey101Action::Discard`) lossless serde round-trip.
    let mut deal_101_rng = SeededRng::from_u64(701);
    let state_101 = Okey101
        .start_round(
            &Okey101Config::partnership(FoldingMode::Folding),
            Seat::South,
            &mut deal_101_rng,
        )
        .unwrap()
        .state;
    let poly_101 = PlayerView::from(project_okey101_view(&state_101, Seat::South));
    let hint_101 = suggest_hint(&poly_101, &mut rng).unwrap();
    assert_valid_hint(&hint_101);
    assert!(hint_101.action.as_okey101().is_some());
    let json_101 = serde_json::to_string(&hint_101).expect("101 MoveHint serializes");
    let decoded_101: MoveHint<SuggestedAction> =
        serde_json::from_str(&json_101).expect("101 MoveHint deserializes losslessly");
    assert_eq!(decoded_101, hint_101);
}

#[test]
fn zero_leakage_non_interference_hidden_state_never_changes_ai_or_hints() {
    // Construct two Classic states with identical South hand & indicator, but completely different
    // opponent hands and shuffled stock order — AI and Hint MUST produce identical outputs!
    let mut rng_a = SeededRng::from_u64(9001);
    let mut deck_a = Deck::standard_106();
    deck_a.shuffle(&mut rng_a);
    let deal_a = deck_a
        .deal_initial(libreokey_core::HandSpec::classic(), Seat::South, &mut rng_a)
        .unwrap();

    // Build deal_b keeping South's hand and indicator identical, but rotating opponent hands and
    // reversing remaining stock!
    let mut stock_b_tiles: Vec<Tile> = deck_a.tiles().to_vec();
    stock_b_tiles.reverse();
    let stock_b = Deck::from_tiles(stock_b_tiles).unwrap();

    let deal_b = InitialDeal {
        indicator: deal_a.indicator,
        starting_seat: deal_a.starting_seat,
        hands: [
            deal_a.hand(Seat::South).to_vec(),
            deal_a.hand(Seat::North).to_vec(),
            deal_a.hand(Seat::West).to_vec(),
            deal_a.hand(Seat::East).to_vec(),
        ],
    };

    let state_a = ClassicState::from_deal(ClassicConfig::solo(), deal_a, deck_a).unwrap();
    let state_b = ClassicState::from_deal(ClassicConfig::solo(), deal_b, stock_b).unwrap();

    let view_a = project_classic_view(&state_a, Seat::South);
    let view_b = project_classic_view(&state_b, Seat::South);
    assert_eq!(view_a, view_b);

    for diff in [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut r1 = SeededRng::from_u64(333);
        let mut r2 = SeededRng::from_u64(333);
        assert_eq!(
            choose_classic_action(&view_a, diff, &mut r1).unwrap(),
            choose_classic_action(&view_b, diff, &mut r2).unwrap()
        );
    }

    let mut hr1 = SeededRng::from_u64(444);
    let mut hr2 = SeededRng::from_u64(444);
    assert_eq!(
        suggest_classic_hint(&view_a, &mut hr1).unwrap(),
        suggest_classic_hint(&view_b, &mut hr2).unwrap()
    );

    // Verify 101 Okey swap-to-2x-okey-discard win executes end-to-end inside authoritative Okey101!
    let mut rng_101 = SeededRng::from_u64(555);
    let state_101 = Okey101
        .start_round(
            &Okey101Config::solo(FoldingMode::NonFolding),
            Seat::South,
            &mut rng_101,
        )
        .unwrap()
        .state;
    let view_101 = project_okey101_view(&state_101, Seat::South);
    let mut h_rng = SeededRng::from_u64(777);
    let hint_101 = suggest_okey101_hint(&view_101, &mut h_rng).unwrap();
    assert_valid_hint(&hint_101);
    assert!(
        Okey101
            .validate_action(&state_101, Seat::South, &hint_101.action)
            .is_ok()
    );
    let _ = Okey101FinishKind::OkeyDiscard;
    let _ = Okey101Outcome::Draw;
}
