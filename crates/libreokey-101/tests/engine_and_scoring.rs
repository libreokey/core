//! Integration tests for the 101 Okey turn state machine, penalties, multipliers, and Solo/2v2 scoring.

use libreokey_101::{
    FinishKind, FoldingMode, LayOffPlacement, MeldId, Okey101, Okey101Action, Okey101Config,
    Okey101Error, Okey101Event, Okey101State, PenaltyReason, RoundOutcome, ScoreDeltas, TurnPhase,
};
use libreokey_core::{
    Deck, Indicator, InitialDeal, OkeyVariant, PlayMode, Seat, SeededRng, Team, Tile, TileColor,
    TileId, TileNumber, VariantId, VariantRegistry,
};

fn t(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

fn indicator_blue_9() -> Indicator {
    // Indicator = Blue 9 -> real Okey = Blue 10.
    Indicator::new(t(200, TileColor::Blue, 9)).unwrap()
}

#[test]
fn okey101_variant_descriptor_and_standard_deal_invariants() {
    let engine = Okey101::new();
    let desc = engine.descriptor();
    assert_eq!(desc.id.as_str(), VariantId::OKEY_101);
    assert!(desc.supports_mode(PlayMode::Solo));
    assert!(desc.supports_mode(PlayMode::Partnership));

    let mut registry = VariantRegistry::new();
    registry.register(desc).unwrap();
    assert!(registry.contains(VariantId::OKEY_101));

    let mut rng1 = SeededRng::from_u64(101);
    let mut rng2 = SeededRng::from_u64(101);
    let cfg = Okey101Config::default();

    let start1 = engine.start_round(&cfg, Seat::East, &mut rng1).unwrap();
    let start2 = engine.start_round(&cfg, Seat::East, &mut rng2).unwrap();
    assert_eq!(start1.state, start2.state);

    let s = start1.state;
    assert_eq!(s.current_turn(), Seat::East);
    assert_eq!(s.phase(), TurnPhase::MustDiscard);
    assert_eq!(s.rack(Seat::East).tile_count(), 22);
    assert_eq!(s.rack(Seat::North).tile_count(), 21);
    assert_eq!(s.rack(Seat::West).tile_count(), 21);
    assert_eq!(s.rack(Seat::South).tile_count(), 21);
    assert_eq!(s.stock_remaining(), 20);

    // Invalid config is rejected
    let mut bad_cfg = cfg.clone();
    bad_cfg.win_bonus = 10;
    assert!(matches!(
        engine.start_round(&bad_cfg, Seat::South, &mut rng1),
        Err(Okey101Error::InvalidConfig(_))
    ));

    // Serde round-trip of authoritative state
    let json = serde_json::to_string(&s).unwrap();
    let decoded: Okey101State = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, s);
}

#[test]
fn draw_from_discard_enforces_opening_and_playing_taken_tile() {
    let engine = Okey101::new();
    let ind = indicator_blue_9();

    // South discards Red 13; East opens without using Red 13 first (blocked on discard), then
    // lays off Red 13 onto their opened run to satisfy the obligation.
    let south = vec![t(1, TileColor::Red, 13), t(2, TileColor::Yellow, 2)];
    let east = vec![
        t(10, TileColor::Red, 10),
        t(11, TileColor::Red, 11),
        t(12, TileColor::Red, 12), // 33 -> can open without Red 13, then lay off Red 13!
        t(13, TileColor::Yellow, 11),
        t(14, TileColor::Yellow, 12),
        t(15, TileColor::Yellow, 13), // 36
        t(16, TileColor::Black, 10),
        t(17, TileColor::Black, 11),
        t(18, TileColor::Black, 12), // 33 -> total 102
        t(19, TileColor::Blue, 1),
        t(20, TileColor::Blue, 2),
    ];
    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            south,
            east,
            vec![t(30, TileColor::Red, 1)],
            vec![t(40, TileColor::Red, 2)],
        ],
    };
    let stock =
        Deck::from_tiles(vec![t(90, TileColor::Black, 1), t(91, TileColor::Black, 2)]).unwrap();

    let mut state = engine
        .start_round_from_deal(&Okey101Config::default(), deal, stock)
        .unwrap()
        .state;

    // South discards Red 13 (TileId 1)
    engine
        .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(1)))
        .unwrap();

    // East draws Red 13 from South's discard pile
    engine
        .apply_action(&mut state, Seat::East, Okey101Action::DrawFromDiscard)
        .unwrap();
    assert_eq!(state.turn_drawn_from_discard(), Some(TileId(1)));

    // Trying to discard without opening fails
    assert_eq!(
        engine.apply_action(&mut state, Seat::East, Okey101Action::Discard(TileId(19))),
        Err(Okey101Error::MustOpenAfterDrawingDiscard)
    );

    // East opens 102 WITHOUT including Red 13 yet
    engine
        .apply_action(
            &mut state,
            Seat::East,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(10), TileId(11), TileId(12)],
                    vec![TileId(13), TileId(14), TileId(15)],
                    vec![TileId(16), TileId(17), TileId(18)],
                ],
            },
        )
        .unwrap();
    assert!(!state.turn_used_discard_tile());

    // Trying to discard before playing TileId(1) onto the table still fails
    assert_eq!(
        engine.apply_action(&mut state, Seat::East, Okey101Action::Discard(TileId(19))),
        Err(Okey101Error::MustUseDrawnDiscardTile(TileId(1)))
    );

    // Laying off TileId(1) (Red 13) onto M1 high satisfies the obligation
    engine
        .apply_action(
            &mut state,
            Seat::East,
            Okey101Action::LayOff {
                tile_id: TileId(1),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunHigh,
            },
        )
        .unwrap();
    assert!(state.turn_used_discard_tile());

    // Now East can cleanly discard TileId(19)
    engine
        .apply_action(&mut state, Seat::East, Okey101Action::Discard(TileId(19)))
        .unwrap();
    assert_eq!(state.current_turn(), Seat::North);
}

#[test]
fn elden_bitme_okey_discard_multipliers_and_meld_out_without_discard() {
    let engine = Okey101::new();
    let ind = indicator_blue_9();
    let real_okey = t(50, TileColor::Blue, 10);

    // Case 1: Elden bitme + normal discard -> winner -202, unopened losers +404
    let deal_elden = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                t(1, TileColor::Red, 11),
                t(2, TileColor::Red, 12),
                t(3, TileColor::Red, 13),
                t(4, TileColor::Yellow, 11),
                t(5, TileColor::Yellow, 12),
                t(6, TileColor::Yellow, 13),
                t(7, TileColor::Black, 10),
                t(8, TileColor::Black, 11),
                t(9, TileColor::Black, 12),
                t(10, TileColor::Blue, 1), // normal final discard
            ],
            vec![t(20, TileColor::Red, 5)],
            vec![t(30, TileColor::Yellow, 5)],
            vec![t(40, TileColor::Black, 5)],
        ],
    };
    let mut st = engine
        .start_round_from_deal(
            &Okey101Config::default(),
            deal_elden,
            Deck::from_tiles(vec![t(99, TileColor::Red, 1)]).unwrap(),
        )
        .unwrap()
        .state;

    engine
        .apply_action(
            &mut st,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(1), TileId(2), TileId(3)],
                    vec![TileId(4), TileId(5), TileId(6)],
                    vec![TileId(7), TileId(8), TileId(9)],
                ],
            },
        )
        .unwrap();
    engine
        .apply_action(&mut st, Seat::South, Okey101Action::Discard(TileId(10)))
        .unwrap();

    let summary = engine.round_summary(&st).unwrap();
    assert!(matches!(
        summary.outcome,
        RoundOutcome::Win {
            winner: Seat::South,
            finish_kind: FinishKind::Elden,
            ..
        }
    ));
    assert_eq!(
        summary.deltas,
        ScoreDeltas::Solo {
            seats: [-202, 404, 404, 404]
        }
    );

    // Case 2: Elden bitme + real Okey discard -> 4x (-404 winner, +808 unopened losers)
    let deal_4x = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                t(1, TileColor::Red, 11),
                t(2, TileColor::Red, 12),
                t(3, TileColor::Red, 13),
                t(4, TileColor::Yellow, 11),
                t(5, TileColor::Yellow, 12),
                t(6, TileColor::Yellow, 13),
                t(7, TileColor::Black, 10),
                t(8, TileColor::Black, 11),
                t(9, TileColor::Black, 12),
                real_okey, // winning Okey discard!
            ],
            vec![t(20, TileColor::Red, 5)],
            vec![t(30, TileColor::Yellow, 5)],
            vec![t(40, TileColor::Black, 5)],
        ],
    };
    let mut st4 = engine
        .start_round_from_deal(
            &Okey101Config::default(),
            deal_4x,
            Deck::from_tiles(vec![t(99, TileColor::Red, 1)]).unwrap(),
        )
        .unwrap()
        .state;

    engine
        .apply_action(
            &mut st4,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(1), TileId(2), TileId(3)],
                    vec![TileId(4), TileId(5), TileId(6)],
                    vec![TileId(7), TileId(8), TileId(9)],
                ],
            },
        )
        .unwrap();
    let events = engine
        .apply_action(
            &mut st4,
            Seat::South,
            Okey101Action::Discard(real_okey.id()),
        )
        .unwrap();
    // Winning by discarding real Okey must NOT emit a PenaltyApplied event!
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Okey101Event::PenaltyApplied(_)))
    );

    let summary4 = engine.round_summary(&st4).unwrap();
    assert!(matches!(
        summary4.outcome,
        RoundOutcome::Win {
            winner: Seat::South,
            finish_kind: FinishKind::EldenOkeyDiscard,
            ..
        }
    ));
    assert_eq!(
        summary4.deltas,
        ScoreDeltas::Solo {
            seats: [-404, 808, 808, 808]
        }
    );

    // Case 3: Melding all remaining tiles with 0 left on rack wins immediately (winning_discard: None)
    let deal_zero = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                t(1, TileColor::Red, 11),
                t(2, TileColor::Red, 12),
                t(3, TileColor::Red, 13),
                t(4, TileColor::Yellow, 11),
                t(5, TileColor::Yellow, 12),
                t(6, TileColor::Yellow, 13),
                t(7, TileColor::Black, 10),
                t(8, TileColor::Black, 11),
                t(9, TileColor::Black, 12),
            ],
            vec![t(20, TileColor::Red, 5)],
            vec![t(30, TileColor::Yellow, 5)],
            vec![t(40, TileColor::Black, 5)],
        ],
    };
    let mut st0 = engine
        .start_round_from_deal(
            &Okey101Config::default(),
            deal_zero,
            Deck::from_tiles(vec![t(99, TileColor::Red, 1)]).unwrap(),
        )
        .unwrap()
        .state;

    engine
        .apply_action(
            &mut st0,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(1), TileId(2), TileId(3)],
                    vec![TileId(4), TileId(5), TileId(6)],
                    vec![TileId(7), TileId(8), TileId(9)],
                ],
            },
        )
        .unwrap();
    assert!(st0.is_finished());
    assert!(matches!(
        engine.round_summary(&st0).unwrap().outcome,
        RoundOutcome::Win {
            winner: Seat::South,
            finish_kind: FinishKind::Elden,
            winning_discard: None,
            ..
        }
    ));
}

#[test]
fn in_round_penalties_wildcard_swap_and_2v2_partnership_scoring() {
    let engine = Okey101::new();
    let ind = indicator_blue_9();
    let real_okey_1 = t(50, TileColor::Blue, 10);
    let real_okey_2 = t(51, TileColor::Blue, 10);

    // Partnership (2v2 Ortili): TeamA = South + North, TeamB = East + West
    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            // South opens on turn 1 with a wildcard inside Red 10, Okey(=Red 11), Red 12 (33)
            // + Yellow 11-12-13 (36) + Black 11-12-13 (36) = 105, keeps Red 11 (swaps on later turn!) + Blue 2
            vec![
                t(1, TileColor::Red, 10),
                real_okey_1,
                t(3, TileColor::Red, 12),
                t(4, TileColor::Yellow, 11),
                t(5, TileColor::Yellow, 12),
                t(6, TileColor::Yellow, 13),
                t(7, TileColor::Black, 11),
                t(8, TileColor::Black, 12),
                t(9, TileColor::Black, 13),
                t(10, TileColor::Red, 11), // will swap wildcard on turn 5
                t(11, TileColor::Blue, 2), // safe discard turn 1
            ],
            // East stays unopened, discards Red 13 (işler taş onto South's Red 10-11-12!) -> +101 penalty!
            vec![t(20, TileColor::Red, 13), t(21, TileColor::Yellow, 4)],
            // North opens with 5 pairs (2x loser multiplier) and keeps Blue 7 (=7) + safe discard
            vec![
                t(30, TileColor::Red, 1),
                t(31, TileColor::Red, 1),
                t(32, TileColor::Red, 2),
                t(33, TileColor::Red, 2),
                t(34, TileColor::Yellow, 3),
                t(35, TileColor::Yellow, 3),
                t(36, TileColor::Blue, 4),
                t(37, TileColor::Blue, 4),
                t(38, TileColor::Black, 5),
                t(39, TileColor::Black, 5),
                t(40, TileColor::Blue, 7),
                t(41, TileColor::Yellow, 1),
            ],
            // West opens series and discards real_okey_2 without finishing -> +101 penalty, keeps Black 6
            vec![
                t(60, TileColor::Blue, 11),
                t(61, TileColor::Blue, 12),
                t(62, TileColor::Blue, 13),
                t(63, TileColor::Yellow, 10),
                t(64, TileColor::Yellow, 11),
                t(65, TileColor::Yellow, 12),
                t(66, TileColor::Red, 8),
                t(67, TileColor::Yellow, 8),
                t(68, TileColor::Blue, 8),
                t(69, TileColor::Black, 8),
                real_okey_2,
                t(70, TileColor::Black, 6),
            ],
        ],
    };

    let stock = Deck::from_tiles(vec![
        t(94, TileColor::Yellow, 9),
        t(93, TileColor::Red, 9),   // drawn by South on turn 5
        t(92, TileColor::Black, 3), // drawn by West on turn 4
        t(91, TileColor::Black, 2), // drawn by North on turn 3
        t(90, TileColor::Black, 1), // drawn by East on turn 2
    ])
    .unwrap();

    let cfg = Okey101Config::partnership(FoldingMode::NonFolding);
    let mut state = engine
        .start_round_from_deal(&cfg, deal, stock)
        .unwrap()
        .state;

    // Turn 1: South opens 105 (meld M1 is Red 10, Okey(Red 11), Red 12) and discards Blue 2
    engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(1), real_okey_1.id(), TileId(3)],
                    vec![TileId(4), TileId(5), TileId(6)],
                    vec![TileId(7), TileId(8), TileId(9)],
                ],
            },
        )
        .unwrap();
    assert!(state.has_team_opened(Team::TeamA));
    assert!(state.has_partner_opened(Seat::North));
    assert!(!state.has_team_opened(Team::TeamB));

    engine
        .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(11)))
        .unwrap();

    // Turn 2: East draws Black 1, cannot lay off while unopened, discards Red 13 (işler taş) -> +101
    engine
        .apply_action(&mut state, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();
    assert_eq!(
        engine.validate_action(
            &state,
            Seat::East,
            &Okey101Action::LayOff {
                tile_id: TileId(20),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunHigh,
            },
        ),
        Err(Okey101Error::MustOpenBeforeLayOff(Seat::East))
    );
    let east_events = engine
        .apply_action(&mut state, Seat::East, Okey101Action::Discard(TileId(20)))
        .unwrap();
    assert!(east_events.iter().any(|e| matches!(
        e,
        Okey101Event::PenaltyApplied(rec)
            if rec.seat == Seat::East
                && rec.points == 101
                && rec.reason == PenaltyReason::DiscardedPlayableTile {
                    tile_id: TileId(20),
                    target_meld_id: MeldId(1),
                }
    )));

    // Turn 3: North draws Black 2, opens 5 pairs, discards Yellow 1 (leaves Blue 7 + Black 2 = 9)
    engine
        .apply_action(&mut state, Seat::North, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(
            &mut state,
            Seat::North,
            Okey101Action::OpenPairs {
                pairs: vec![
                    [TileId(30), TileId(31)],
                    [TileId(32), TileId(33)],
                    [TileId(34), TileId(35)],
                    [TileId(36), TileId(37)],
                    [TileId(38), TileId(39)],
                ],
            },
        )
        .unwrap();
    engine
        .apply_action(&mut state, Seat::North, Okey101Action::Discard(TileId(41)))
        .unwrap();

    // Turn 4: West draws Black 3, opens 101 series, discards real_okey_2 -> +101 penalty! (leaves Black 6 + Black 3 = 9)
    engine
        .apply_action(&mut state, Seat::West, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(
            &mut state,
            Seat::West,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(60), TileId(61), TileId(62)],
                    vec![TileId(63), TileId(64), TileId(65)],
                    vec![TileId(66), TileId(67), TileId(68), TileId(69)],
                ],
            },
        )
        .unwrap();
    let west_events = engine
        .apply_action(
            &mut state,
            Seat::West,
            Okey101Action::Discard(real_okey_2.id()),
        )
        .unwrap();
    assert!(west_events.iter().any(|e| matches!(
        e,
        Okey101Event::PenaltyApplied(rec)
            if rec.seat == Seat::West
                && rec.points == 101
                && rec.reason == PenaltyReason::DiscardedRealOkey {
                    tile_id: real_okey_2.id(),
                }
    )));
    assert_eq!(state.team_penalty_points(Team::TeamB), 202);

    // Turn 5: South draws Red 9, lays off Red 9 onto M1 low, swaps Red 11 into M1 retrieving real_okey_1,
    // and finishes by discarding real_okey_1 -> OkeyDiscard finish (2x, NOT elden)!
    engine
        .apply_action(&mut state, Seat::South, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::LayOff {
                tile_id: TileId(93),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunLow,
            },
        )
        .unwrap();
    let swap_events = engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::LayOff {
                tile_id: TileId(10),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::SwapWildcard,
            },
        )
        .unwrap();
    assert!(swap_events.iter().any(|e| matches!(
        e,
        Okey101Event::TileLaidOff {
            retrieved_wildcard: Some(id),
            ..
        } if *id == real_okey_1.id()
    )));
    assert!(state.rack(Seat::South).contains(real_okey_1.id()));

    engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::Discard(real_okey_1.id()),
        )
        .unwrap();

    let summary = engine.round_summary(&state).unwrap();
    assert!(matches!(
        summary.outcome,
        RoundOutcome::Win {
            winner: Seat::South,
            winning_team: Some(Team::TeamA),
            finish_kind: FinishKind::OkeyDiscard,
            winner_opened_with_pairs: false,
            ..
        }
    ));

    // Verify exact individual & partnership scores:
    // - South (winner, OkeyDiscard 2x): -202
    // - East (unopened, OkeyDiscard 2x = 404, + 101 işler penalty): 505
    // - North (opened pairs 2x * OkeyDiscard 2x = 4x on Blue 7 + Black 2 = 9): 36
    // - West (opened series, OkeyDiscard 2x on Black 6 + Black 3 = 9 => 18, + 101 Okey discard penalty): 119
    // TeamA = -202 + 36 = -166; TeamB = 505 + 119 = 624
    assert_eq!(
        summary.deltas,
        ScoreDeltas::Partnership {
            team_a: -166,
            team_b: 624,
            seats: [-202, 505, 36, 119],
        }
    );
    assert_eq!(summary.deltas.for_team(Team::TeamA), Some(-166));
    assert_eq!(summary.deltas.for_team(Team::TeamB), Some(624));
}

#[test]
fn leftover_okey_in_opened_loser_hand_and_stock_exhaustion_draw() {
    let engine = Okey101::new();
    let ind = indicator_blue_9();
    let real_okey = t(50, TileColor::Blue, 10);

    // Test 1: Opened loser holding a real Okey + Red 5 pays 5 + 101 = 106 on a normal win.
    let deal_okey_hand = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                t(1, TileColor::Red, 11),
                t(2, TileColor::Red, 12),
                t(3, TileColor::Red, 13),
                t(4, TileColor::Yellow, 11),
                t(5, TileColor::Yellow, 12),
                t(6, TileColor::Yellow, 13),
                t(7, TileColor::Black, 10),
                t(8, TileColor::Black, 11),
                t(9, TileColor::Black, 12),
                t(10, TileColor::Blue, 2),
                t(11, TileColor::Blue, 3),
            ],
            vec![
                t(21, TileColor::Red, 11),
                t(22, TileColor::Red, 12),
                t(23, TileColor::Red, 13),
                t(24, TileColor::Yellow, 11),
                t(25, TileColor::Yellow, 12),
                t(26, TileColor::Yellow, 13),
                t(27, TileColor::Black, 10),
                t(28, TileColor::Black, 11),
                t(29, TileColor::Black, 12),
                real_okey,
                t(30, TileColor::Red, 5),
            ],
            vec![t(40, TileColor::Yellow, 1)],
            vec![t(45, TileColor::Yellow, 2)],
        ],
    };
    let stock = Deck::from_tiles(vec![
        t(94, TileColor::Red, 10), // South draws on turn 5 -> lays off onto Red 11-12-13, discards Blue 3 to win!
        t(93, TileColor::Yellow, 4), // West draws
        t(92, TileColor::Yellow, 3), // North draws
        t(91, TileColor::Blue, 1), // East draws & discards
    ])
    .unwrap();

    let mut st = engine
        .start_round_from_deal(&Okey101Config::default(), deal_okey_hand, stock)
        .unwrap()
        .state;

    // Turn 1: South opens and discards Blue 2
    engine
        .apply_action(
            &mut st,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(1), TileId(2), TileId(3)],
                    vec![TileId(4), TileId(5), TileId(6)],
                    vec![TileId(7), TileId(8), TileId(9)],
                ],
            },
        )
        .unwrap();
    engine
        .apply_action(&mut st, Seat::South, Okey101Action::Discard(TileId(10)))
        .unwrap();

    // Turn 2: East draws Blue 1, opens 105, discards Blue 1 (keeping real_okey + Red 5)
    engine
        .apply_action(&mut st, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(
            &mut st,
            Seat::East,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(21), TileId(22), TileId(23)],
                    vec![TileId(24), TileId(25), TileId(26)],
                    vec![TileId(27), TileId(28), TileId(29)],
                ],
            },
        )
        .unwrap();
    engine
        .apply_action(&mut st, Seat::East, Okey101Action::Discard(TileId(91)))
        .unwrap();

    // Turn 3 & 4: North & West draw and discard
    engine
        .apply_action(&mut st, Seat::North, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(&mut st, Seat::North, Okey101Action::Discard(TileId(92)))
        .unwrap();
    engine
        .apply_action(&mut st, Seat::West, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(&mut st, Seat::West, Okey101Action::Discard(TileId(93)))
        .unwrap();

    // Turn 5: South draws Red 10, lays off onto M1 low, discards Blue 3 -> Normal win!
    engine
        .apply_action(&mut st, Seat::South, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(
            &mut st,
            Seat::South,
            Okey101Action::LayOff {
                tile_id: TileId(94),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunLow,
            },
        )
        .unwrap();
    engine
        .apply_action(&mut st, Seat::South, Okey101Action::Discard(TileId(11)))
        .unwrap();

    let summary = engine.round_summary(&st).unwrap();
    assert!(matches!(
        summary.outcome,
        RoundOutcome::Win {
            winner: Seat::South,
            finish_kind: FinishKind::Normal,
            ..
        }
    ));
    let east_bd = summary.breakdowns[Seat::East.index()];
    assert_eq!(east_bd.remaining_tiles_value, 5);
    assert_eq!(east_bd.leftover_okey_count, 1);
    assert_eq!(east_bd.leftover_okey_penalty, 101);
    assert_eq!(east_bd.total_delta, 106);
    assert_eq!(
        summary.deltas,
        ScoreDeltas::Solo {
            seats: [-101, 106, 202, 202]
        }
    );

    // Test 2: Stock exhaustion ends in RoundOutcome::Draw with clean remaining/unopened penalties
    let draw_deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![t(1, TileColor::Red, 1), t(2, TileColor::Red, 2)],
            vec![t(3, TileColor::Yellow, 3)],
            vec![t(4, TileColor::Blue, 4)],
            vec![t(5, TileColor::Black, 5)],
        ],
    };
    let one_tile_stock = Deck::from_tiles(vec![t(80, TileColor::Red, 6)]).unwrap();
    let mut dst = engine
        .start_round_from_deal(&Okey101Config::default(), draw_deal, one_tile_stock)
        .unwrap()
        .state;

    // South discards -> stock still has 1 tile -> East draws last tile -> East discards -> Draw!
    engine
        .apply_action(&mut dst, Seat::South, Okey101Action::Discard(TileId(1)))
        .unwrap();
    engine
        .apply_action(&mut dst, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();
    assert_eq!(dst.stock_remaining(), 0);
    let draw_events = engine
        .apply_action(&mut dst, Seat::East, Okey101Action::Discard(TileId(3)))
        .unwrap();
    assert!(dst.is_finished());
    assert!(matches!(
        engine.round_summary(&dst).unwrap().outcome,
        RoundOutcome::Draw
    ));
    assert!(
        draw_events
            .iter()
            .any(|e| matches!(e, Okey101Event::RoundFinished(_)))
    );
    assert_eq!(
        engine.round_summary(&dst).unwrap().deltas,
        ScoreDeltas::Solo {
            seats: [202, 202, 202, 202]
        }
    );
}
