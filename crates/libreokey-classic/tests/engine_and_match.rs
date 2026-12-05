//! Integration and randomized simulation tests for ClassicOkey state machine and ClassicMatch.

use std::collections::HashSet;

use libreokey_classic::{
    ClassicAction, ClassicConfig, ClassicError, ClassicEvent, ClassicMatch, ClassicOkey,
    ClassicRoundSummary, ClassicState, DEFAULT_STARTING_SCORE, FinishKind, MatchResult,
    MatchScores, RoundOutcome, ScoreDeltas, TurnPhase, WinningHand, validate_pairs_hand,
    validate_standard_hand, win_penalty,
};
use libreokey_core::{
    Deck, GameRng, HandSpec, Indicator, InitialDeal, OkeyVariant, PlayMode, RoundStart,
    STANDARD_DECK_SIZE, Seat, SeededRng, Team, Tile, TileColor, TileId, TileNumber, VariantId,
    VariantRegistry,
};

fn tile(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

/// Builds a valid deterministic `ClassicState` where `starting_seat` has the exact 15 tiles
/// provided, `indicator` is set explicitly, and the remaining tiles from a standard 106-tile deck
/// are distributed to the other 3 seats (14 each) and the stock (48 tiles).
fn state_with_starting_hand(
    config: ClassicConfig,
    starting_seat: Seat,
    indicator_tile: Tile,
    starting_hand: Vec<Tile>,
) -> ClassicState {
    assert_eq!(starting_hand.len(), 15);
    let indicator = Indicator::new(indicator_tile).expect("valid indicator");

    let mut used_ids: HashSet<TileId> = HashSet::new();
    assert!(used_ids.insert(indicator_tile.id()));
    for t in &starting_hand {
        assert!(used_ids.insert(t.id()), "duplicate id in starting_hand");
    }

    let mut remaining: Vec<Tile> = Deck::standard_106()
        .tiles()
        .iter()
        .copied()
        .filter(|t| !used_ids.contains(&t.id()))
        .collect();
    assert_eq!(remaining.len(), STANDARD_DECK_SIZE - 1 - 15);

    let mut hands: [Vec<Tile>; 4] = Default::default();
    hands[starting_seat.index()] = starting_hand;
    for seat in Seat::ALL {
        if seat != starting_seat {
            let split_at = remaining.len() - 14;
            hands[seat.index()] = remaining.split_off(split_at);
        }
    }

    let deal = InitialDeal {
        indicator,
        starting_seat,
        hands,
    };
    let stock = Deck::from_tiles(remaining).expect("valid stock");
    ClassicState::from_deal(config, deal, stock).expect("valid custom state")
}

/// Returns a standard 14-tile winning hand (all distinct IDs from a standard deck) using no
/// wildcards when indicator is `Black 9` (real okey = `Black 10`, IDs 48 and 100 in standard deck).
fn standard_winning_14_from_deck() -> Vec<Tile> {
    let deck = Deck::standard_106();
    let pick = |color: TileColor, number: u8, copy: usize| -> Tile {
        deck.tiles()
            .iter()
            .copied()
            .filter(|t| t.face().map(|f| (f.color, f.number.value())) == Some((color, number)))
            .nth(copy)
            .expect("tile exists in standard deck")
    };

    vec![
        pick(TileColor::Red, 1, 0),
        pick(TileColor::Red, 2, 0),
        pick(TileColor::Red, 3, 0),
        pick(TileColor::Red, 4, 0),
        pick(TileColor::Blue, 12, 0),
        pick(TileColor::Blue, 13, 0),
        pick(TileColor::Blue, 1, 0),
        pick(TileColor::Yellow, 5, 0),
        pick(TileColor::Blue, 5, 0),
        pick(TileColor::Black, 5, 0),
        pick(TileColor::Red, 8, 0),
        pick(TileColor::Yellow, 8, 0),
        pick(TileColor::Blue, 8, 0),
        pick(TileColor::Black, 8, 0),
    ]
}

/// Returns a 7-pairs winning 14-tile hand from a standard deck (distinct from Black 9 / Black 10).
fn pairs_winning_14_from_deck() -> Vec<Tile> {
    let deck = Deck::standard_106();
    let pick_both = |color: TileColor, number: u8| -> Vec<Tile> {
        deck.tiles()
            .iter()
            .copied()
            .filter(|t| t.face().map(|f| (f.color, f.number.value())) == Some((color, number)))
            .collect()
    };

    let mut hand = Vec::with_capacity(14);
    for (c, n) in [
        (TileColor::Red, 1),
        (TileColor::Red, 4),
        (TileColor::Yellow, 2),
        (TileColor::Yellow, 6),
        (TileColor::Blue, 3),
        (TileColor::Blue, 7),
        (TileColor::Black, 11),
    ] {
        hand.extend(pick_both(c, n));
    }
    hand
}

fn find_tile_in_standard_deck(color: TileColor, number: u8, copy: usize) -> Tile {
    Deck::standard_106()
        .tiles()
        .iter()
        .copied()
        .filter(|t| t.face().map(|f| (f.color, f.number.value())) == Some((color, number)))
        .nth(copy)
        .expect("tile in standard deck")
}

#[test]
fn descriptor_registers_cleanly_and_start_round_is_deterministic() {
    let variant = ClassicOkey;
    let desc = variant.descriptor();
    assert_eq!(desc.id.as_str(), VariantId::CLASSIC);
    assert!(desc.supports_mode(PlayMode::Solo));
    assert!(desc.supports_mode(PlayMode::Partnership));
    assert_eq!(desc.hand_spec, HandSpec::classic());

    let mut registry = VariantRegistry::new();
    registry.register(desc.clone()).unwrap();
    assert_eq!(registry.get("classic"), Some(&desc));

    let config = ClassicConfig::solo();
    let mut rng1 = SeededRng::from_u64(4242);
    let mut rng2 = SeededRng::from_u64(4242);

    let r1 = variant.start_round(&config, Seat::East, &mut rng1).unwrap();
    let r2 = variant.start_round(&config, Seat::East, &mut rng2).unwrap();
    assert_eq!(r1, r2);

    assert_eq!(r1.state.starting_seat(), Seat::East);
    assert_eq!(r1.state.current_turn(), Seat::East);
    assert_eq!(r1.state.phase(), TurnPhase::MustDiscard);
    assert_eq!(r1.state.stock_remaining(), 48);
    assert_eq!(r1.state.rack(Seat::East).tile_count(), 15);
    assert_eq!(r1.state.rack(Seat::North).tile_count(), 14);
    assert_eq!(r1.state.rack(Seat::West).tile_count(), 14);
    assert_eq!(r1.state.rack(Seat::South).tile_count(), 14);
    assert_eq!(variant.round_summary(&r1.state), None);
}

#[test]
fn scoring_matrix_covers_normal_pairs_okey_and_false_okey_in_solo_and_partnership() {
    assert_eq!(win_penalty(FinishKind::Standard, false), 2);
    assert_eq!(win_penalty(FinishKind::Pairs, false), 4);
    assert_eq!(win_penalty(FinishKind::Standard, true), 4);
    assert_eq!(win_penalty(FinishKind::Pairs, true), 8);

    let ind_tile = find_tile_in_standard_deck(TileColor::Black, 9, 0);
    let real_okey = find_tile_in_standard_deck(TileColor::Black, 10, 0);
    let normal_discard = find_tile_in_standard_deck(TileColor::Yellow, 13, 0);
    let false_okey = Tile::false_okey(TileId(104));

    let cases = [
        (
            PlayMode::Solo,
            standard_winning_14_from_deck(),
            normal_discard,
            FinishKind::Standard,
            false,
            2,
            ScoreDeltas::Solo {
                deltas: [0, -2, -2, -2],
            },
        ),
        (
            PlayMode::Solo,
            pairs_winning_14_from_deck(),
            normal_discard,
            FinishKind::Pairs,
            false,
            4,
            ScoreDeltas::Solo {
                deltas: [0, -4, -4, -4],
            },
        ),
        (
            PlayMode::Solo,
            standard_winning_14_from_deck(),
            real_okey,
            FinishKind::Standard,
            true,
            4,
            ScoreDeltas::Solo {
                deltas: [0, -4, -4, -4],
            },
        ),
        (
            PlayMode::Solo,
            pairs_winning_14_from_deck(),
            real_okey,
            FinishKind::Pairs,
            true,
            8,
            ScoreDeltas::Solo {
                deltas: [0, -8, -8, -8],
            },
        ),
        // Discarding a FALSE okey does NOT trigger the 2x real-Okey multiplier!
        (
            PlayMode::Solo,
            standard_winning_14_from_deck(),
            false_okey,
            FinishKind::Standard,
            false,
            2,
            ScoreDeltas::Solo {
                deltas: [0, -2, -2, -2],
            },
        ),
        (
            PlayMode::Partnership,
            standard_winning_14_from_deck(),
            normal_discard,
            FinishKind::Standard,
            false,
            2,
            ScoreDeltas::Partnership {
                team_a: 0,
                team_b: -2,
            },
        ),
        (
            PlayMode::Partnership,
            pairs_winning_14_from_deck(),
            real_okey,
            FinishKind::Pairs,
            true,
            8,
            ScoreDeltas::Partnership {
                team_a: 0,
                team_b: -8,
            },
        ),
    ];

    for (mode, mut hand14, discard, expected_kind, expected_okey, expected_pen, expected_deltas) in
        cases
    {
        hand14.push(discard);
        let config = ClassicConfig {
            play_mode: mode,
            starting_score: DEFAULT_STARTING_SCORE,
            allow_indicator_declaration: true,
        };
        let mut state = state_with_starting_hand(config, Seat::South, ind_tile, hand14);

        assert!(
            state
                .legal_finish_tiles(Seat::South)
                .contains(&discard.id())
        );

        let events = ClassicOkey
            .apply_action(
                &mut state,
                Seat::South,
                ClassicAction::FinishRound {
                    discard_tile: discard.id(),
                },
            )
            .expect("valid finish");

        assert_eq!(state.phase(), TurnPhase::Finished);
        assert_eq!(state.rack(Seat::South).tile_count(), 14);
        assert_eq!(events.len(), 1);
        let ClassicEvent::RoundEnded { summary } = &events[0] else {
            panic!("expected RoundEnded event");
        };
        assert_eq!(ClassicOkey.round_summary(&state).as_ref(), Some(summary));
        assert_eq!(summary.score_deltas, expected_deltas);
        match &summary.outcome {
            RoundOutcome::Won {
                winner,
                winning_team,
                finish_kind,
                discarded_okey,
                discarded_tile,
                win_penalty,
                ..
            } => {
                assert_eq!(*winner, Seat::South);
                assert_eq!(*winning_team, Team::TeamA);
                assert_eq!(*finish_kind, expected_kind);
                assert_eq!(*discarded_okey, expected_okey);
                assert_eq!(*discarded_tile, discard);
                assert_eq!(*win_penalty, expected_pen);
            }
            RoundOutcome::DrawStockExhausted => panic!("expected win"),
        }
    }
}

#[test]
fn gosterge_declaration_rules_timing_stacking_and_errors() {
    let ind_tile = find_tile_in_standard_deck(TileColor::Black, 9, 0);
    let matching_ind = find_tile_in_standard_deck(TileColor::Black, 9, 1);

    // 1. Starting seat holds matching indicator and declares before finishing -> -1 + -2 = -3
    let mut hand = standard_winning_14_from_deck();
    hand.push(matching_ind);
    let mut state = state_with_starting_hand(ClassicConfig::solo(), Seat::South, ind_tile, hand);

    assert!(state.can_declare_indicator(Seat::South));
    let ev = ClassicOkey
        .apply_action(&mut state, Seat::South, ClassicAction::DeclareIndicator)
        .unwrap();
    assert_eq!(
        ev,
        vec![ClassicEvent::IndicatorDeclared {
            seat: Seat::South,
            tile: matching_ind,
        }]
    );
    assert_eq!(state.indicator_declared_by(), Some(Seat::South));
    assert_eq!(state.phase(), TurnPhase::MustDiscard);

    // Second declaration in same round is rejected
    assert_eq!(
        ClassicOkey.validate_action(&state, Seat::South, &ClassicAction::DeclareIndicator),
        Err(ClassicError::IndicatorAlreadyDeclared {
            declared_by: Seat::South
        })
    );

    let finish_ev = ClassicOkey
        .apply_action(
            &mut state,
            Seat::South,
            ClassicAction::FinishRound {
                discard_tile: matching_ind.id(),
            },
        )
        .unwrap();
    let ClassicEvent::RoundEnded { summary } = &finish_ev[0] else {
        panic!("expected RoundEnded");
    };
    assert_eq!(summary.indicator_declared_by, Some(Seat::South));
    assert_eq!(
        summary.score_deltas,
        ScoreDeltas::Solo {
            deltas: [0, -3, -3, -3]
        }
    );

    // 2. Disabled in config -> rejected
    let mut hand_disabled = standard_winning_14_from_deck();
    hand_disabled.push(matching_ind);
    let disabled_cfg = ClassicConfig {
        play_mode: PlayMode::Solo,
        starting_score: 20,
        allow_indicator_declaration: false,
    };
    let disabled_state =
        state_with_starting_hand(disabled_cfg, Seat::South, ind_tile, hand_disabled);
    assert_eq!(
        ClassicOkey.validate_action(
            &disabled_state,
            Seat::South,
            &ClassicAction::DeclareIndicator
        ),
        Err(ClassicError::IndicatorDeclarationDisabled)
    );

    // 3. Partnership mode: East (TeamB) declares gösterge on first turn before drawing,
    //    then South (TeamA) wins on next turn -> TeamA gets -1, TeamB gets -2.
    let mut south_hand = standard_winning_14_from_deck();
    let extra_south = find_tile_in_standard_deck(TileColor::Yellow, 13, 0);
    south_hand.push(extra_south);

    let mut used: HashSet<TileId> = HashSet::new();
    used.insert(ind_tile.id());
    for t in &south_hand {
        used.insert(t.id());
    }
    used.insert(matching_ind.id());

    let mut pool: Vec<Tile> = Deck::standard_106()
        .tiles()
        .iter()
        .copied()
        .filter(|t| !used.contains(&t.id()))
        .collect();

    let mut east_hand = vec![matching_ind];
    east_hand.extend(pool.split_off(pool.len() - 13));
    let north_hand = pool.split_off(pool.len() - 14);
    let west_hand = pool.split_off(pool.len() - 14);

    let deal = InitialDeal {
        indicator: Indicator::new(ind_tile).unwrap(),
        starting_seat: Seat::South,
        hands: [south_hand, east_hand, north_hand, west_hand],
    };
    let mut p_state = ClassicState::from_deal(
        ClassicConfig::partnership(),
        deal,
        Deck::from_tiles(pool).unwrap(),
    )
    .unwrap();

    // South discards extra_south -> East's first turn (MustDraw)
    ClassicOkey
        .apply_action(
            &mut p_state,
            Seat::South,
            ClassicAction::Discard(extra_south.id()),
        )
        .unwrap();
    assert_eq!(p_state.current_turn(), Seat::East);
    assert_eq!(p_state.phase(), TurnPhase::MustDraw);

    // East declares gösterge BEFORE drawing!
    ClassicOkey
        .apply_action(&mut p_state, Seat::East, ClassicAction::DeclareIndicator)
        .unwrap();
    assert_eq!(p_state.phase(), TurnPhase::MustDraw);

    // Cycle turns back to South so South can finish
    for seat in [Seat::East, Seat::North, Seat::West] {
        ClassicOkey
            .apply_action(&mut p_state, seat, ClassicAction::DrawFromStock)
            .unwrap();
        let discard_id = p_state.rack(seat).tiles().next().unwrap().id();
        ClassicOkey
            .apply_action(&mut p_state, seat, ClassicAction::Discard(discard_id))
            .unwrap();
    }

    // Now it's South's second turn; South draws from stock and finishes by discarding drawn tile
    let draw_ev = ClassicOkey
        .apply_action(&mut p_state, Seat::South, ClassicAction::DrawFromStock)
        .unwrap();
    let ClassicEvent::TileDrawnFromStock { tile: drawn, .. } = draw_ev[0] else {
        panic!("expected draw event");
    };
    let end_ev = ClassicOkey
        .apply_action(
            &mut p_state,
            Seat::South,
            ClassicAction::FinishRound {
                discard_tile: drawn.id(),
            },
        )
        .unwrap();
    let ClassicEvent::RoundEnded { summary } = &end_ev[0] else {
        panic!("expected RoundEnded");
    };
    assert_eq!(
        summary.score_deltas,
        ScoreDeltas::Partnership {
            team_a: -1,
            team_b: -2,
        }
    );

    // 4. Indicator window closes after a seat's first discard
    let mut window_hand = standard_winning_14_from_deck();
    window_hand.push(matching_ind);
    let mut w_state = state_with_starting_hand(
        ClassicConfig::solo(),
        Seat::South,
        ind_tile,
        window_hand.clone(),
    );
    // South discards a non-indicator tile without declaring gösterge
    let non_ind_id = window_hand[0].id();
    ClassicOkey
        .apply_action(
            &mut w_state,
            Seat::South,
            ClassicAction::Discard(non_ind_id),
        )
        .unwrap();
    for seat in [Seat::East, Seat::North, Seat::West] {
        ClassicOkey
            .apply_action(&mut w_state, seat, ClassicAction::DrawFromStock)
            .unwrap();
        let d = w_state.rack(seat).tiles().next().unwrap().id();
        ClassicOkey
            .apply_action(&mut w_state, seat, ClassicAction::Discard(d))
            .unwrap();
    }
    assert_eq!(w_state.current_turn(), Seat::South);
    assert_eq!(
        ClassicOkey.validate_action(&w_state, Seat::South, &ClassicAction::DeclareIndicator),
        Err(ClassicError::IndicatorWindowClosed { seat: Seat::South })
    );
}

#[test]
fn stock_exhaustion_ends_round_in_draw_with_zero_deductions() {
    let mut rng = SeededRng::from_u64(9001);
    let RoundStart { mut state, .. } = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut rng)
        .unwrap();

    // Starting seat discards first
    let first_discard = state.rack(Seat::South).tiles().next().unwrap().id();
    ClassicOkey
        .apply_action(
            &mut state,
            Seat::South,
            ClassicAction::Discard(first_discard),
        )
        .unwrap();

    // Draw all 48 remaining tiles from stock and discard without finishing
    let mut last_events = Vec::new();
    for _ in 0..48 {
        let seat = state.current_turn();
        assert_eq!(state.phase(), TurnPhase::MustDraw);
        ClassicOkey
            .apply_action(&mut state, seat, ClassicAction::DrawFromStock)
            .unwrap();
        let d = state.rack(seat).tiles().next().unwrap().id();
        last_events = ClassicOkey
            .apply_action(&mut state, seat, ClassicAction::Discard(d))
            .unwrap();
    }

    assert_eq!(state.stock_remaining(), 0);
    assert_eq!(state.phase(), TurnPhase::Finished);
    assert_eq!(last_events.len(), 2);
    assert!(matches!(last_events[0], ClassicEvent::TileDiscarded { .. }));
    let ClassicEvent::RoundEnded { summary } = &last_events[1] else {
        panic!("expected RoundEnded on final discard");
    };
    assert_eq!(summary.outcome, RoundOutcome::DrawStockExhausted);
    assert_eq!(
        summary.score_deltas,
        ScoreDeltas::Solo {
            deltas: [0, 0, 0, 0]
        }
    );

    // Further actions rejected after finished
    let after = state.clone();
    assert_eq!(
        ClassicOkey.apply_action(&mut state, Seat::South, ClassicAction::DrawFromStock),
        Err(ClassicError::RoundAlreadyFinished)
    );
    assert_eq!(state, after);
}

#[test]
fn draw_from_discard_and_illegal_actions_leave_state_unchanged() {
    let mut rng = SeededRng::from_u64(555);
    let RoundStart { mut state, .. } = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut rng)
        .unwrap();

    // Wrong seat
    let snapshot = state.clone();
    assert_eq!(
        ClassicOkey.apply_action(&mut state, Seat::East, ClassicAction::DrawFromStock),
        Err(ClassicError::NotYourTurn {
            expected: Seat::South,
            actual: Seat::East,
        })
    );
    assert_eq!(state, snapshot);

    // Wrong phase (MustDiscard cannot DrawFromStock or DrawFromDiscard)
    assert_eq!(
        ClassicOkey.apply_action(&mut state, Seat::South, ClassicAction::DrawFromStock),
        Err(ClassicError::InvalidPhase {
            phase: TurnPhase::MustDiscard
        })
    );
    assert_eq!(
        ClassicOkey.apply_action(&mut state, Seat::South, ClassicAction::DrawFromDiscard),
        Err(ClassicError::InvalidPhase {
            phase: TurnPhase::MustDiscard
        })
    );
    assert_eq!(state, snapshot);

    // Tile not in rack
    let east_tile_id = state.rack(Seat::East).tiles().next().unwrap().id();
    assert_eq!(
        ClassicOkey.apply_action(
            &mut state,
            Seat::South,
            ClassicAction::Discard(east_tile_id)
        ),
        Err(ClassicError::TileNotInRack {
            seat: Seat::South,
            tile_id: east_tile_id,
        })
    );
    assert_eq!(state, snapshot);

    // Invalid winning hand
    let south_tile = state.rack(Seat::South).tiles().next().unwrap();
    if !state
        .legal_finish_tiles(Seat::South)
        .contains(&south_tile.id())
    {
        assert_eq!(
            ClassicOkey.apply_action(
                &mut state,
                Seat::South,
                ClassicAction::FinishRound {
                    discard_tile: south_tile.id(),
                }
            ),
            Err(ClassicError::InvalidWinningHand { seat: Seat::South })
        );
        assert_eq!(state, snapshot);
    }

    // South discards -> East draws THAT exact tile from South's discard pile
    ClassicOkey
        .apply_action(
            &mut state,
            Seat::South,
            ClassicAction::Discard(south_tile.id()),
        )
        .unwrap();
    assert_eq!(state.top_discard(Seat::South), Some(south_tile));
    assert_eq!(state.current_turn(), Seat::East);
    assert_eq!(state.phase(), TurnPhase::MustDraw);

    // In MustDraw, Discard and FinishRound are illegal
    let east_id = state.rack(Seat::East).tiles().next().unwrap().id();
    let snap2 = state.clone();
    assert_eq!(
        ClassicOkey.apply_action(&mut state, Seat::East, ClassicAction::Discard(east_id)),
        Err(ClassicError::InvalidPhase {
            phase: TurnPhase::MustDraw
        })
    );
    assert_eq!(
        ClassicOkey.apply_action(
            &mut state,
            Seat::East,
            ClassicAction::FinishRound {
                discard_tile: east_id,
            }
        ),
        Err(ClassicError::InvalidPhase {
            phase: TurnPhase::MustDraw
        })
    );
    assert_eq!(state, snap2);

    // East draws from South's discard pile
    let ev = ClassicOkey
        .apply_action(&mut state, Seat::East, ClassicAction::DrawFromDiscard)
        .unwrap();
    assert_eq!(
        ev,
        vec![ClassicEvent::TileDrawnFromDiscard {
            seat: Seat::East,
            from_seat: Seat::South,
            tile: south_tile,
        }]
    );
    assert_eq!(state.top_discard(Seat::South), None);
    assert!(state.rack(Seat::East).contains(south_tile.id()));
    assert_eq!(state.rack(Seat::East).tile_count(), 15);
    assert_eq!(state.phase(), TurnPhase::MustDiscard);

    // Invalid config rejected
    let bad_cfg = ClassicConfig {
        play_mode: PlayMode::Solo,
        starting_score: 0,
        allow_indicator_declaration: true,
    };
    assert!(matches!(
        ClassicOkey.start_round(&bad_cfg, Seat::South, &mut rng),
        Err(ClassicError::InvalidConfig { .. })
    ));

    // Invalid deal (wrong hand size) rejected
    let bad_deal = InitialDeal {
        indicator: Indicator::new(tile(0, TileColor::Red, 1)).unwrap(),
        starting_seat: Seat::South,
        hands: [vec![], vec![], vec![], vec![]],
    };
    assert!(matches!(
        ClassicState::from_deal(
            ClassicConfig::solo(),
            bad_deal,
            Deck::from_tiles(vec![]).unwrap()
        ),
        Err(ClassicError::InvalidDeal { .. })
    ));
}

#[test]
fn classic_match_tracks_countdown_scores_in_solo_and_partnership() {
    // 1. Solo match with custom starting_score = 10
    let cfg = ClassicConfig {
        play_mode: PlayMode::Solo,
        starting_score: 10,
        allow_indicator_declaration: true,
    };
    let mut solo_match = ClassicMatch::new(cfg, Seat::South).unwrap();
    assert_eq!(solo_match.scores(), MatchScores::Solo { scores: [10; 4] });
    assert_eq!(solo_match.next_starting_seat(), Seat::South);
    assert!(!solo_match.is_finished());
    assert_eq!(solo_match.result(), None);

    let dummy_hand = WinningHand::Standard(Vec::new());
    let dummy_tile = tile(0, TileColor::Red, 1);

    // Round 1: South wins with Çifte (-4 to East, North, West)
    let r1 = ClassicRoundSummary::new(
        PlayMode::Solo,
        RoundOutcome::Won {
            winner: Seat::South,
            winning_team: Team::TeamA,
            finish_kind: FinishKind::Pairs,
            discarded_okey: false,
            discarded_tile: dummy_tile,
            winning_hand: dummy_hand.clone(),
            win_penalty: 4,
        },
        None,
    );
    assert_eq!(solo_match.record_round(r1).unwrap(), None);
    assert_eq!(
        solo_match.scores(),
        MatchScores::Solo {
            scores: [10, 6, 6, 6]
        }
    );
    assert_eq!(solo_match.next_starting_seat(), Seat::East);

    // Round 2: Stock exhaustion draw -> scores unchanged, starting seat still advances
    let r2 = ClassicRoundSummary::new(PlayMode::Solo, RoundOutcome::DrawStockExhausted, None);
    assert_eq!(solo_match.record_round(r2).unwrap(), None);
    assert_eq!(
        solo_match.scores(),
        MatchScores::Solo {
            scores: [10, 6, 6, 6]
        }
    );
    assert_eq!(solo_match.next_starting_seat(), Seat::North);

    // Round 3: South wins with Çifte + Okey (-8 to East, North, West -> -2 each!)
    let r3 = ClassicRoundSummary::new(
        PlayMode::Solo,
        RoundOutcome::Won {
            winner: Seat::South,
            winning_team: Team::TeamA,
            finish_kind: FinishKind::Pairs,
            discarded_okey: true,
            discarded_tile: dummy_tile,
            winning_hand: dummy_hand.clone(),
            win_penalty: 8,
        },
        None,
    );
    let result = solo_match.record_round(r3).unwrap().expect("match ended");
    assert_eq!(
        result,
        MatchResult::Solo {
            scores: [10, -2, -2, -2],
            leaders: vec![Seat::South],
            eliminated: vec![Seat::East, Seat::North, Seat::West],
        }
    );
    assert!(solo_match.is_finished());
    assert_eq!(solo_match.rounds_played(), 3);

    // Cannot record or start another round after match ended
    let mut rng = SeededRng::from_u64(1);
    assert_eq!(
        solo_match.start_next_round(&mut rng),
        Err(ClassicError::MatchAlreadyFinished)
    );
    assert_eq!(
        solo_match.record_round(ClassicRoundSummary::new(
            PlayMode::Solo,
            RoundOutcome::DrawStockExhausted,
            None
        )),
        Err(ClassicError::MatchAlreadyFinished)
    );

    // 2. Partnership match (default starting_score = 20)
    let mut team_match = ClassicMatch::new(ClassicConfig::partnership(), Seat::West).unwrap();
    assert_eq!(team_match.score_for_team(Team::TeamA), Some(20));
    assert_eq!(team_match.score_for_team(Team::TeamB), Some(20));
    assert_eq!(team_match.score_for_seat(Seat::South), 20);
    assert_eq!(team_match.score_for_seat(Seat::East), 20);

    // PlayModeMismatch rejected
    assert_eq!(
        team_match.record_round(ClassicRoundSummary::new(
            PlayMode::Solo,
            RoundOutcome::DrawStockExhausted,
            None
        )),
        Err(ClassicError::PlayModeMismatch {
            expected: PlayMode::Partnership,
            actual: PlayMode::Solo,
        })
    );

    // Three rounds of TeamA winning with Okey + Çifte (-8) drops TeamB from 20 -> 12 -> 4 -> -4
    for round in 0..3 {
        let summary = ClassicRoundSummary::new(
            PlayMode::Partnership,
            RoundOutcome::Won {
                winner: Seat::North,
                winning_team: Team::TeamA,
                finish_kind: FinishKind::Pairs,
                discarded_okey: true,
                discarded_tile: dummy_tile,
                winning_hand: dummy_hand.clone(),
                win_penalty: 8,
            },
            None,
        );
        let res = team_match.record_round(summary).unwrap();
        if round < 2 {
            assert_eq!(res, None);
        } else {
            assert_eq!(
                res,
                Some(MatchResult::Partnership {
                    team_a: 20,
                    team_b: -4,
                    winner: Some(Team::TeamA),
                })
            );
        }
    }

    // Serde roundtrip check on ClassicMatch
    let json = serde_json::to_string(&team_match).unwrap();
    let decoded: ClassicMatch = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, team_match);
}

#[test]
fn property_full_round_simulations_preserve_106_tile_conservation_and_valid_transitions() {
    for seed in 0..40u64 {
        let mut rng = SeededRng::from_u64(0x51A0_0000 + seed);
        let mode = if seed % 2 == 0 {
            PlayMode::Solo
        } else {
            PlayMode::Partnership
        };
        let config = ClassicConfig {
            play_mode: mode,
            starting_score: 20,
            allow_indicator_declaration: true,
        };
        let starting_seat = Seat::ALL[(seed as usize) % 4];
        let RoundStart { mut state, events } = ClassicOkey
            .start_round(&config, starting_seat, &mut rng)
            .unwrap();
        assert_eq!(events.len(), 1);

        let mut steps = 0usize;
        while state.phase() != TurnPhase::Finished {
            steps += 1;
            assert!(steps < 500, "round must terminate cleanly");

            // Check 106-tile conservation invariant before every action
            let mut all_ids = HashSet::new();
            assert!(all_ids.insert(state.indicator().tile().id()));
            for tile in state.stock().tiles() {
                assert!(all_ids.insert(tile.id()));
            }
            for seat in Seat::ALL {
                for tile in state.rack(seat).tiles() {
                    assert!(all_ids.insert(tile.id()));
                }
                for tile in state.discard_pile(seat) {
                    assert!(all_ids.insert(tile.id()));
                }
            }
            assert_eq!(all_ids.len(), STANDARD_DECK_SIZE);

            let seat = state.current_turn();
            if state.can_declare_indicator(seat) {
                ClassicOkey
                    .validate_action(&state, seat, &ClassicAction::DeclareIndicator)
                    .unwrap();
                ClassicOkey
                    .apply_action(&mut state, seat, ClassicAction::DeclareIndicator)
                    .unwrap();
            }

            let action = match state.phase() {
                TurnPhase::MustDraw => {
                    let can_draw_discard = state.top_discard(seat.prev()).is_some();
                    if can_draw_discard && rng.gen_range_u32(4) == 0 {
                        ClassicAction::DrawFromDiscard
                    } else {
                        ClassicAction::DrawFromStock
                    }
                }
                TurnPhase::MustDiscard => {
                    let finish_tiles = state.legal_finish_tiles(seat);
                    if let Some(&discard_tile) = finish_tiles.first() {
                        ClassicAction::FinishRound { discard_tile }
                    } else {
                        let rack_tiles: Vec<Tile> = state.rack(seat).tiles().collect();
                        let pick = rng.gen_range_u32(rack_tiles.len() as u32) as usize;
                        ClassicAction::Discard(rack_tiles[pick].id())
                    }
                }
                TurnPhase::Finished => unreachable!(),
            };

            ClassicOkey.validate_action(&state, seat, &action).unwrap();
            ClassicOkey.apply_action(&mut state, seat, action).unwrap();
        }

        let summary = ClassicOkey
            .round_summary(&state)
            .expect("finished round must have summary");
        assert_eq!(summary.play_mode, mode);

        if let RoundOutcome::Won {
            winner,
            finish_kind,
            ..
        } = &summary.outcome
        {
            let rack_tiles: Vec<Tile> = state.rack(*winner).tiles().collect();
            assert_eq!(rack_tiles.len(), 14);
            match finish_kind {
                FinishKind::Pairs => {
                    assert!(validate_pairs_hand(&rack_tiles, &state.indicator()).is_some());
                }
                FinishKind::Standard => {
                    assert!(validate_standard_hand(&rack_tiles, &state.indicator()).is_some());
                }
            }
        }

        // State JSON roundtrip
        let json = serde_json::to_string(&state).unwrap();
        let decoded: ClassicState = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, state);
    }
}

#[test]
fn finishing_after_drawing_final_stock_tile_wins_instead_of_drawing() {
    let ind_tile = find_tile_in_standard_deck(TileColor::Black, 9, 0);
    let extra = find_tile_in_standard_deck(TileColor::Yellow, 13, 0);
    let final_stock_tile = find_tile_in_standard_deck(TileColor::Black, 10, 0); // real Okey!

    // Give East the 14-tile winning hand, South starts with 15 tiles, stock has ONLY 1 tile (final_stock_tile).
    let east_hand = standard_winning_14_from_deck();
    let mut used: HashSet<TileId> = HashSet::new();
    used.insert(ind_tile.id());
    used.insert(final_stock_tile.id());
    used.insert(extra.id());
    for t in &east_hand {
        used.insert(t.id());
    }

    let mut pool: Vec<Tile> = Deck::standard_106()
        .tiles()
        .iter()
        .copied()
        .filter(|t| !used.contains(&t.id()))
        .collect();

    let mut south_hand = vec![extra];
    south_hand.extend(pool.split_off(pool.len() - 14));
    let north_hand = pool.split_off(pool.len() - 14);
    let west_hand = pool.split_off(pool.len() - 14);

    let deal = InitialDeal {
        indicator: Indicator::new(ind_tile).unwrap(),
        starting_seat: Seat::South,
        hands: [south_hand, east_hand, north_hand, west_hand],
    };
    let mut state = ClassicState::from_deal(
        ClassicConfig::solo(),
        deal,
        Deck::from_tiles(vec![final_stock_tile]).unwrap(),
    )
    .unwrap();

    // South discards -> stock still has 1 tile, so East gets to draw it!
    ClassicOkey
        .apply_action(&mut state, Seat::South, ClassicAction::Discard(extra.id()))
        .unwrap();
    assert_eq!(state.phase(), TurnPhase::MustDraw);
    assert_eq!(state.stock_remaining(), 1);

    // East draws the final stock tile (stock_remaining is now 0) and finishes by discarding that real Okey!
    ClassicOkey
        .apply_action(&mut state, Seat::East, ClassicAction::DrawFromStock)
        .unwrap();
    assert_eq!(state.stock_remaining(), 0);
    assert_eq!(state.phase(), TurnPhase::MustDiscard);

    let ev = ClassicOkey
        .apply_action(
            &mut state,
            Seat::East,
            ClassicAction::FinishRound {
                discard_tile: final_stock_tile.id(),
            },
        )
        .unwrap();
    let ClassicEvent::RoundEnded { summary } = &ev[0] else {
        panic!("expected RoundEnded");
    };
    assert!(matches!(
        summary.outcome,
        RoundOutcome::Won {
            winner: Seat::East,
            discarded_okey: true,
            win_penalty: 4,
            ..
        }
    ));
    assert_eq!(
        summary.score_deltas,
        ScoreDeltas::Solo {
            deltas: [-4, 0, -4, -4]
        }
    );
}

#[test]
fn non_starting_seat_can_declare_gosterge_after_drawing_before_first_discard() {
    let ind_tile = find_tile_in_standard_deck(TileColor::Black, 9, 0);
    let matching_ind = find_tile_in_standard_deck(TileColor::Black, 9, 1);

    // Place matching_ind on top of stock so East draws it on East's first turn and declares before discarding!
    let mut used = HashSet::new();
    used.insert(ind_tile.id());
    used.insert(matching_ind.id());
    let mut pool: Vec<Tile> = Deck::standard_106()
        .tiles()
        .iter()
        .copied()
        .filter(|t| !used.contains(&t.id()))
        .collect();

    let south_hand = pool.split_off(pool.len() - 15);
    let east_hand = pool.split_off(pool.len() - 14);
    let north_hand = pool.split_off(pool.len() - 14);
    let west_hand = pool.split_off(pool.len() - 14);
    pool.push(matching_ind); // top of stock

    let deal = InitialDeal {
        indicator: Indicator::new(ind_tile).unwrap(),
        starting_seat: Seat::South,
        hands: [south_hand, east_hand, north_hand, west_hand],
    };
    let mut state =
        ClassicState::from_deal(ClassicConfig::solo(), deal, Deck::from_tiles(pool).unwrap())
            .unwrap();

    let south_discard = state.rack(Seat::South).tiles().next().unwrap().id();
    ClassicOkey
        .apply_action(
            &mut state,
            Seat::South,
            ClassicAction::Discard(south_discard),
        )
        .unwrap();

    // East does not have matching indicator yet
    assert_eq!(
        ClassicOkey.validate_action(&state, Seat::East, &ClassicAction::DeclareIndicator),
        Err(ClassicError::MissingMatchingIndicator { seat: Seat::East })
    );

    // East draws matching_ind from stock -> now in MustDiscard before first discard -> can declare!
    ClassicOkey
        .apply_action(&mut state, Seat::East, ClassicAction::DrawFromStock)
        .unwrap();
    assert_eq!(state.phase(), TurnPhase::MustDiscard);
    assert!(state.can_declare_indicator(Seat::East));

    let ev = ClassicOkey
        .apply_action(&mut state, Seat::East, ClassicAction::DeclareIndicator)
        .unwrap();
    assert_eq!(
        ev,
        vec![ClassicEvent::IndicatorDeclared {
            seat: Seat::East,
            tile: matching_ind,
        }]
    );
}
