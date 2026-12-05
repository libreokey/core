//! Rigorous zero-information-leakage, non-interference, event-redaction, move-guard parity,
//! and serde roundtrip tests for `libreokey-view`.

use std::collections::HashSet;

use libreokey_101::{
    FoldingMode, LayOffPlacement, MeldId, Okey101, Okey101Action, Okey101Config, Okey101Error,
    Okey101Event, Okey101State, TurnPhase as Okey101TurnPhase, check_discard_risk,
    list_risky_discards,
};
use libreokey_classic::{
    ClassicAction, ClassicConfig, ClassicEvent, ClassicOkey, ClassicState,
    TurnPhase as ClassicTurnPhase,
};
use libreokey_core::{
    Deck, HandSpec, Indicator, InitialDeal, OkeyVariant, RackError, Seat, SeededRng, Team, Tile,
    TileColor, TileId, TileNumber, VariantId,
};
use libreokey_view::{
    ClassicPlayerEvent, ClassicPlayerView, FilterPlayerEvent, Okey101PlayerEvent,
    Okey101PlayerView, PlayerEvent, PlayerView, ProjectPlayerView, filter_classic_event,
    filter_classic_events, filter_events, filter_okey101_event, filter_okey101_events,
    project_classic_view, project_okey101_view,
};
use serde_json::Value;

fn tile(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

/// Recursively collects every `TileId`-bearing field value in a serialized JSON tree.
fn collect_tile_ids_in_json(value: &Value, out: &mut HashSet<u8>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if matches!(
                    k.as_str(),
                    "id" | "tile_id" | "must_use_discard_tile" | "retrieved_wildcard"
                ) && let Some(n) = v.as_u64()
                    && let Ok(byte) = u8::try_from(n)
                {
                    out.insert(byte);
                }
                collect_tile_ids_in_json(v, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_tile_ids_in_json(item, out);
            }
        }
        _ => {}
    }
}

/// Recursively collects EVERY unsigned integer occurring anywhere in a serialized JSON document.
fn collect_all_numbers_in_json(value: &Value, out: &mut HashSet<u64>) {
    match value {
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                out.insert(u);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_all_numbers_in_json(item, out);
            }
        }
        Value::Object(map) => {
            for v in map.values() {
                collect_all_numbers_in_json(v, out);
            }
        }
        _ => {}
    }
}

fn deal_classic_with_seed(seed: u64, starting_seat: Seat) -> (InitialDeal, Deck) {
    let mut deck = Deck::standard_106();
    let mut rng = SeededRng::from_u64(seed);
    deck.shuffle(&mut rng);
    let deal = deck
        .deal_initial(HandSpec::classic(), starting_seat, &mut rng)
        .unwrap();
    (deal, deck)
}

fn deal_okey101_with_seed(seed: u64, starting_seat: Seat) -> (InitialDeal, Deck) {
    let mut deck = Deck::standard_106();
    let mut rng = SeededRng::from_u64(seed);
    deck.shuffle(&mut rng);
    let deal = deck
        .deal_initial(HandSpec::okey_101(), starting_seat, &mut rng)
        .unwrap();
    (deal, deck)
}

#[test]
fn classic_stock_permutation_invariance_is_byte_for_byte_identical() {
    let (deal, stock_a) = deal_classic_with_seed(42, Seat::South);

    // Build an identical deal with reversed stock order and another with a differently shuffled stock.
    let mut reversed_tiles = stock_a.tiles().to_vec();
    reversed_tiles.reverse();
    let stock_reversed = Deck::from_tiles(reversed_tiles).unwrap();

    let mut stock_shuffled = stock_a.clone();
    let mut shuffle_rng = SeededRng::from_u64(9999);
    stock_shuffled.shuffle(&mut shuffle_rng);
    assert_ne!(stock_a.tiles(), stock_reversed.tiles());
    assert_ne!(stock_a.tiles(), stock_shuffled.tiles());

    let cfg = ClassicConfig::solo();
    let mut state_a = ClassicState::from_deal(cfg.clone(), deal.clone(), stock_a).unwrap();
    let mut state_rev = ClassicState::from_deal(cfg.clone(), deal.clone(), stock_reversed).unwrap();
    let mut state_shuf = ClassicState::from_deal(cfg, deal, stock_shuffled).unwrap();

    // Perform identical public actions (South discards, East draws South's discard, East discards).
    let south_discard = state_a.rack(Seat::South).tiles().next().unwrap().id();
    let east_discard = state_a.rack(Seat::East).tiles().next().unwrap().id();
    for state in [&mut state_a, &mut state_rev, &mut state_shuf] {
        ClassicOkey
            .apply_action(state, Seat::South, ClassicAction::Discard(south_discard))
            .unwrap();
        ClassicOkey
            .apply_action(state, Seat::East, ClassicAction::DrawFromDiscard)
            .unwrap();
        ClassicOkey
            .apply_action(state, Seat::East, ClassicAction::Discard(east_discard))
            .unwrap();
    }

    for viewer in Seat::ALL {
        let view_a = state_a.project_view(viewer);
        let view_rev = state_rev.project_view(viewer);
        let view_shuf = state_shuf.project_view(viewer);

        assert_eq!(view_a, view_rev);
        assert_eq!(view_a, view_shuf);

        let json_a = serde_json::to_string(&view_a).unwrap();
        let json_rev = serde_json::to_string(&view_rev).unwrap();
        let json_shuf = serde_json::to_string(&view_shuf).unwrap();
        assert_eq!(json_a, json_rev);
        assert_eq!(json_a, json_shuf);

        let poly_a = serde_json::to_string(&PlayerView::from(view_a)).unwrap();
        let poly_rev = serde_json::to_string(&PlayerView::from(view_rev)).unwrap();
        assert_eq!(poly_a, poly_rev);
    }
}

#[test]
fn classic_opponent_rack_and_stock_swap_invariance() {
    let (deal_a, stock_a) = deal_classic_with_seed(1337, Seat::East);
    let cfg = ClassicConfig::partnership();

    for viewer in Seat::ALL {
        let others: Vec<Seat> = Seat::ALL.into_iter().filter(|&s| s != viewer).collect();
        let opp1 = others[0];
        let opp2 = others[1];
        let opp3 = others[2];

        // Swap hidden tiles between opp1 and opp2, and swap hidden tiles between opp3 and stock.
        let mut deal_b = deal_a.clone();
        let mut stock_b_tiles = stock_a.tiles().to_vec();

        // Swap first 5 tiles between opp1 and opp2 (preserving exact hand lengths).
        for i in 0..5 {
            let t1 = deal_b.hands[opp1.index()][i];
            let t2 = deal_b.hands[opp2.index()][i];
            deal_b.hands[opp1.index()][i] = t2;
            deal_b.hands[opp2.index()][i] = t1;
        }
        // Swap 6 tiles between opp3 and hidden stock (preserving both hand size and stock_remaining).
        for i in 0..6 {
            let from_opp = deal_b.hands[opp3.index()][i];
            let from_stock = stock_b_tiles[i];
            deal_b.hands[opp3.index()][i] = from_stock;
            stock_b_tiles[i] = from_opp;
        }
        stock_b_tiles.reverse();
        let stock_b = Deck::from_tiles(stock_b_tiles).unwrap();

        let state_a =
            ClassicState::from_deal(cfg.clone(), deal_a.clone(), stock_a.clone()).unwrap();
        let mut state_b = ClassicState::from_deal(cfg.clone(), deal_b, stock_b).unwrap();

        // Also rearrange an opponent's rack slots visually — must remain invisible to `viewer`.
        let indicator = state_b.indicator();
        state_b.rack_mut(opp1).sort_for_runs(Some(&indicator));

        let view_a = project_classic_view(&state_a, viewer);
        let view_b = project_classic_view(&state_b, viewer);
        assert_eq!(view_a, view_b);
        assert_eq!(
            serde_json::to_string(&view_a).unwrap(),
            serde_json::to_string(&view_b).unwrap()
        );

        // Sanity check: opponents' own views DO differ because their racks actually changed.
        assert_ne!(state_a.project_view(opp1), state_b.project_view(opp1));
        assert_ne!(state_a.project_view(opp3), state_b.project_view(opp3));
    }
}

#[test]
fn okey101_stock_permutation_and_opponent_swap_invariance() {
    let engine = Okey101::new();
    let cfg = Okey101Config::partnership(FoldingMode::Folding);
    let ind = Indicator::new(tile(200, TileColor::Blue, 9)).unwrap();

    // South has an openable 102-point series + extra tiles; East/North/West have hidden tiles.
    let make_state = |east_hand: Vec<Tile>,
                      north_hand: Vec<Tile>,
                      west_hand: Vec<Tile>,
                      stock_tiles: Vec<Tile>| {
        let south_hand = vec![
            tile(1, TileColor::Red, 10),
            tile(2, TileColor::Red, 11),
            tile(3, TileColor::Red, 12), // 33
            tile(4, TileColor::Yellow, 11),
            tile(5, TileColor::Yellow, 12),
            tile(6, TileColor::Yellow, 13), // 36
            tile(7, TileColor::Black, 10),
            tile(8, TileColor::Black, 11),
            tile(9, TileColor::Black, 12), // 33 -> total 102
            tile(10, TileColor::Red, 13),  // işler taş -> triggers +101 penalty when discarded
            tile(11, TileColor::Blue, 1),  // kept on rack
        ];
        let deal = InitialDeal {
            indicator: ind,
            starting_seat: Seat::South,
            hands: [south_hand, east_hand, north_hand, west_hand],
        };
        let mut state = engine
            .start_round_from_deal(&cfg, deal, Deck::from_tiles(stock_tiles).unwrap())
            .unwrap()
            .state;

        // Public actions: South opens series, discards Red 13 (penalty +101), East draws Red 13 from discard.
        engine
            .apply_action(
                &mut state,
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
            .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(10)))
            .unwrap();
        engine
            .apply_action(&mut state, Seat::East, Okey101Action::DrawFromDiscard)
            .unwrap();
        state
    };

    let east_a = vec![tile(20, TileColor::Blue, 2), tile(21, TileColor::Blue, 3)];
    let north_a = vec![tile(30, TileColor::Red, 4), tile(31, TileColor::Red, 5)];
    let west_a = vec![
        tile(40, TileColor::Yellow, 6),
        tile(41, TileColor::Yellow, 7),
    ];
    let stock_a = vec![
        tile(80, TileColor::Black, 2),
        tile(81, TileColor::Black, 3),
        tile(82, TileColor::Black, 4),
    ];

    // Variant 1: reversed stock only -> invariant for ALL 4 seats.
    let mut stock_rev = stock_a.clone();
    stock_rev.reverse();
    let state_a = make_state(
        east_a.clone(),
        north_a.clone(),
        west_a.clone(),
        stock_a.clone(),
    );
    let state_rev = make_state(east_a.clone(), north_a.clone(), west_a.clone(), stock_rev);

    for viewer in Seat::ALL {
        let va = state_a.project_view(viewer);
        let vr = state_rev.project_view(viewer);
        assert_eq!(va, vr);
        assert_eq!(
            serde_json::to_string(&va).unwrap(),
            serde_json::to_string(&vr).unwrap()
        );
        // `must_use_discard_tile` holds only the publicly drawn Red 13 (TileId 10).
        assert_eq!(va.must_use_discard_tile, Some(TileId(10)));
    }

    // Variant 2: swap hidden tiles across East, North, West, and stock -> invariant for South!
    let east_b = vec![tile(30, TileColor::Red, 4), tile(80, TileColor::Black, 2)];
    let north_b = vec![tile(40, TileColor::Yellow, 6), tile(21, TileColor::Blue, 3)];
    let west_b = vec![tile(20, TileColor::Blue, 2), tile(82, TileColor::Black, 4)];
    let stock_b = vec![
        tile(41, TileColor::Yellow, 7),
        tile(31, TileColor::Red, 5),
        tile(81, TileColor::Black, 3),
    ];
    let state_swapped = make_state(east_b, north_b, west_b, stock_b);

    let south_a = project_okey101_view(&state_a, Seat::South);
    let south_b = project_okey101_view(&state_swapped, Seat::South);
    assert_eq!(south_a, south_b);
    assert_eq!(
        serde_json::to_string(&south_a).unwrap(),
        serde_json::to_string(&south_b).unwrap()
    );
    assert_eq!(
        serde_json::to_string(&PlayerView::from(south_a)).unwrap(),
        serde_json::to_string(&PlayerView::from(south_b)).unwrap()
    );

    // Sanity check: swapped opponents observe their changed racks.
    assert_ne!(
        state_a.project_view(Seat::East),
        state_swapped.project_view(Seat::East)
    );
    assert_ne!(
        state_a.project_view(Seat::North),
        state_swapped.project_view(Seat::North)
    );
    assert_ne!(
        state_a.project_view(Seat::West),
        state_swapped.project_view(Seat::West)
    );
}

#[test]
fn no_hidden_tile_id_appears_in_serialized_classic_view_or_events() {
    let mut rng = SeededRng::from_u64(2026);
    let start = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut rng)
        .unwrap();
    let mut state = start.state;
    let mut all_events: Vec<ClassicEvent> = start.events;

    // Play a full cycle of 4 turns using stock draws so every seat draws a private tile and discards one.
    for step in 0..4 {
        let seat = state.current_turn();
        if step > 0 {
            let draw_events = ClassicOkey
                .apply_action(&mut state, seat, ClassicAction::DrawFromStock)
                .unwrap();
            all_events.extend(draw_events);
        }
        // Discard the FIRST tile currently on rack (leaving the newly stock-drawn tile hidden on rack!).
        let discard_id = state.rack(seat).tiles().next().unwrap().id();
        let discard_events = ClassicOkey
            .apply_action(&mut state, seat, ClassicAction::Discard(discard_id))
            .unwrap();
        all_events.extend(discard_events);
    }

    for viewer in Seat::ALL {
        // Every tile remaining in opponents' racks (never revealed because all discards were removed)
        // AND every tile remaining in the closed stock is strictly hidden from `viewer`.
        let mut hidden_ids: HashSet<u8> = state
            .stock()
            .tiles()
            .iter()
            .map(|t| t.id().value())
            .collect();
        for seat in Seat::ALL {
            if seat != viewer {
                for t in state.rack(seat).tiles() {
                    hidden_ids.insert(t.id().value());
                }
            }
        }
        assert!(!hidden_ids.is_empty());

        let view = PlayerView::from(state.project_view(viewer));
        let view_json: Value = serde_json::to_value(&view).unwrap();
        let mut leaked_view_ids = HashSet::new();
        collect_tile_ids_in_json(&view_json, &mut leaked_view_ids);
        for hidden_id in &hidden_ids {
            assert!(
                !leaked_view_ids.contains(hidden_id),
                "Classic PlayerView for {viewer} leaked hidden TileId({hidden_id})"
            );
        }

        let filtered_events: Vec<PlayerEvent> = filter_classic_events(&all_events, viewer)
            .into_iter()
            .map(PlayerEvent::from)
            .collect();
        let events_json: Value = serde_json::to_value(&filtered_events).unwrap();
        let mut leaked_event_ids = HashSet::new();
        collect_tile_ids_in_json(&events_json, &mut leaked_event_ids);
        for hidden_id in &hidden_ids {
            assert!(
                !leaked_event_ids.contains(hidden_id),
                "Classic filtered events for {viewer} leaked hidden TileId({hidden_id})"
            );
        }
    }
}

#[test]
fn no_hidden_tile_id_appears_in_serialized_okey101_view_or_events_even_on_raw_number_scan() {
    let engine = Okey101::new();
    let cfg = Okey101Config::default();
    let ind = Indicator::new(tile(150, TileColor::Red, 5)).unwrap();

    // Place unmistakable high TileIds (210..=235) exclusively in opponents' racks and closed stock
    // so even a raw integer scan across the entire JSON document cannot match them.
    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                tile(1, TileColor::Blue, 1),
                tile(2, TileColor::Blue, 2),
                tile(3, TileColor::Blue, 3),
            ],
            vec![
                tile(210, TileColor::Yellow, 4),
                tile(211, TileColor::Yellow, 5),
                tile(212, TileColor::Yellow, 6),
            ],
            vec![
                tile(220, TileColor::Black, 7),
                tile(221, TileColor::Black, 8),
            ],
            vec![tile(230, TileColor::Red, 9), tile(231, TileColor::Red, 10)],
        ],
    };
    let stock = Deck::from_tiles(vec![
        tile(240, TileColor::Blue, 7),
        tile(241, TileColor::Blue, 8),
        tile(242, TileColor::Blue, 9),
    ])
    .unwrap();

    let start = engine.start_round_from_deal(&cfg, deal, stock).unwrap();
    let mut state = start.state;
    let mut events = start.events;

    // South discards TileId(1); East draws from stock (gets TileId(242) privately!), then discards TileId(210) publicly.
    events.extend(
        engine
            .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(1)))
            .unwrap(),
    );
    events.extend(
        engine
            .apply_action(&mut state, Seat::East, Okey101Action::DrawFromStock)
            .unwrap(),
    );
    events.extend(
        engine
            .apply_action(&mut state, Seat::East, Okey101Action::Discard(TileId(210)))
            .unwrap(),
    );

    // For South, all remaining tiles on East/North/West racks and in stock are strictly hidden
    // (211, 212, 220, 221, 230, 231, 240, 241, AND 242 which East drew from stock!).
    let hidden_for_south: HashSet<u64> = [211, 212, 220, 221, 230, 231, 240, 241, 242]
        .into_iter()
        .collect();

    let view_south = PlayerView::from(state.project_view(Seat::South));
    let view_json: Value = serde_json::to_value(&view_south).unwrap();
    let mut all_view_numbers = HashSet::new();
    collect_all_numbers_in_json(&view_json, &mut all_view_numbers);
    for hidden in &hidden_for_south {
        assert!(
            !all_view_numbers.contains(hidden),
            "101 PlayerView JSON for South contained hidden number {hidden}"
        );
    }

    let events_south: Vec<PlayerEvent> = filter_okey101_events(&events, Seat::South)
        .into_iter()
        .map(PlayerEvent::from)
        .collect();
    let events_json: Value = serde_json::to_value(&events_south).unwrap();
    let mut all_event_numbers = HashSet::new();
    collect_all_numbers_in_json(&events_json, &mut all_event_numbers);
    for hidden in &hidden_for_south {
        assert!(
            !all_event_numbers.contains(hidden),
            "101 filtered events JSON for South contained hidden number {hidden}"
        );
    }

    // Meanwhile, East (the drawer) DOES observe TileId(242) in both their own view and draw event.
    let east_view = state.project_view(Seat::East);
    assert!(east_view.my_rack.contains(TileId(242)));
    let east_events = filter_okey101_events(&events, Seat::East);
    assert!(east_events.iter().any(|ev| matches!(
        ev,
        Okey101PlayerEvent::TileDrawnFromStock {
            seat: Seat::East,
            tile_id: Some(TileId(242)),
            ..
        }
    )));
}

#[test]
fn classic_event_redaction_reveals_stock_draw_only_to_drawing_seat() {
    let mut rng = SeededRng::from_u64(77);
    let start = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut rng)
        .unwrap();
    let mut state = start.state;

    // South discards first tile, then East draws from stock.
    let south_first = state.rack(Seat::South).tiles().next().unwrap().id();
    let discard_events = ClassicOkey
        .apply_action(&mut state, Seat::South, ClassicAction::Discard(south_first))
        .unwrap();
    let draw_events = ClassicOkey
        .apply_action(&mut state, Seat::East, ClassicAction::DrawFromStock)
        .unwrap();

    let raw_draw = &draw_events[0];
    let expected_tile = match raw_draw {
        ClassicEvent::TileDrawnFromStock {
            seat: Seat::East,
            tile,
            ..
        } => *tile,
        other => panic!("expected TileDrawnFromStock, got {other:?}"),
    };

    for viewer in Seat::ALL {
        let filtered = filter_classic_event(raw_draw, viewer);
        assert_eq!(filtered, raw_draw.filter_for_seat(viewer));
        match filtered {
            ClassicPlayerEvent::TileDrawnFromStock {
                seat,
                tile,
                stock_remaining,
            } => {
                assert_eq!(seat, Seat::East);
                assert_eq!(stock_remaining, state.stock_remaining());
                if viewer == Seat::East {
                    assert_eq!(tile, Some(expected_tile));
                } else {
                    assert_eq!(tile, None);
                }
            }
            other => panic!("unexpected filtered variant: {other:?}"),
        }

        // Public discard remains visible to all seats identically.
        let filtered_discards = filter_events(&discard_events, viewer);
        assert_eq!(
            filtered_discards,
            filter_classic_events(&discard_events, viewer)
        );
        assert!(matches!(
            filtered_discards[0],
            ClassicPlayerEvent::TileDiscarded {
                seat: Seat::South,
                tile
            } if tile.id() == south_first
        ));
    }
}

#[test]
fn okey101_event_redaction_and_public_table_events() {
    let engine = Okey101::new();
    let cfg = Okey101Config::default();
    let (deal, stock) = deal_okey101_with_seed(555, Seat::South);
    let mut state = engine
        .start_round_from_deal(&cfg, deal, stock)
        .unwrap()
        .state;

    let south_discard = state.rack(Seat::South).tiles().next().unwrap().id();
    let discard_ev = engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::Discard(south_discard),
        )
        .unwrap();
    let draw_ev = engine
        .apply_action(&mut state, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();

    let drawn_id = match &draw_ev[0] {
        Okey101Event::TileDrawnFromStock {
            seat: Seat::East,
            tile_id,
            ..
        } => *tile_id,
        other => panic!("expected TileDrawnFromStock, got {other:?}"),
    };

    for viewer in Seat::ALL {
        let filtered = filter_okey101_event(&draw_ev[0], viewer);
        assert_eq!(filtered, draw_ev[0].filter_for_seat(viewer));
        match filtered {
            Okey101PlayerEvent::TileDrawnFromStock {
                seat,
                tile_id,
                stock_remaining,
            } => {
                assert_eq!(seat, Seat::East);
                assert_eq!(stock_remaining, state.stock_remaining());
                if viewer == Seat::East {
                    assert_eq!(tile_id, Some(drawn_id));
                } else {
                    assert_eq!(tile_id, None);
                }
            }
            other => panic!("unexpected filtered variant: {other:?}"),
        }

        // Public discard + TurnAdvanced remain visible to everyone.
        let filtered_batch = filter_events(&discard_ev, viewer);
        assert_eq!(filtered_batch, filter_okey101_events(&discard_ev, viewer));
        assert!(matches!(
            filtered_batch[0],
            Okey101PlayerEvent::TileDiscarded {
                seat: Seat::South,
                tile_id
            } if tile_id == south_discard
        ));
        assert!(matches!(
            filtered_batch[1],
            Okey101PlayerEvent::TurnAdvanced {
                next_seat: Seat::East,
                turn_number: 2
            }
        ));
    }
}

#[test]
fn okey101_player_view_discard_risks_match_authoritative_move_guard() {
    let engine = Okey101::new();
    let ind = Indicator::new(tile(200, TileColor::Blue, 9)).unwrap(); // Real Okey = Blue 10
    let okey_on_table = tile(50, TileColor::Blue, 10);
    let okey_in_hand = tile(51, TileColor::Blue, 10);

    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                tile(1, TileColor::Red, 9),
                okey_on_table,
                tile(3, TileColor::Red, 11),
                tile(4, TileColor::Yellow, 12),
                tile(5, TileColor::Blue, 12),
                tile(6, TileColor::Black, 12),
                tile(7, TileColor::Yellow, 11),
                tile(8, TileColor::Yellow, 12),
                tile(9, TileColor::Yellow, 13),
                tile(10, TileColor::Black, 1),
                tile(11, TileColor::Black, 2),
            ],
            vec![
                tile(20, TileColor::Red, 12),  // işler taş on M1 and M2
                tile(21, TileColor::Red, 10),  // SwapWildcard on M1
                okey_in_hand,                  // non-winning real Okey
                tile(22, TileColor::Black, 3), // safe
            ],
            vec![tile(30, TileColor::Black, 4)],
            vec![tile(40, TileColor::Black, 5)],
        ],
    };
    let stock = Deck::from_tiles(vec![
        tile(90, TileColor::Blue, 2),
        tile(91, TileColor::Blue, 3),
    ])
    .unwrap();
    let mut state = engine
        .start_round_from_deal(&Okey101Config::default(), deal, stock)
        .unwrap()
        .state;

    engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(1), okey_on_table.id(), TileId(3)],
                    vec![TileId(4), TileId(5), TileId(6)],
                    vec![TileId(7), TileId(8), TileId(9)],
                ],
            },
        )
        .unwrap();
    engine
        .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(10)))
        .unwrap();

    for viewer in Seat::ALL {
        let view = state.project_view(viewer);
        assert_eq!(view.discard_risks(), list_risky_discards(&state, viewer));
        for rack_tile in view.my_rack.tiles() {
            assert_eq!(
                view.check_discard_risk(rack_tile.id()),
                check_discard_risk(&state, viewer, rack_tile.id())
            );
        }
    }

    // Querying an opponent's TileId against East's view fails with TileNotFound (proving it's not present).
    let east_view = state.project_view(Seat::East);
    assert_eq!(
        east_view.check_discard_risk(TileId(30)),
        Err(Okey101Error::Rack(RackError::TileNotFound(TileId(30))))
    );
    assert_eq!(east_view.discard_risks().len(), 3);
    assert_eq!(
        east_view.drawable_discard().map(|t| t.id()),
        Some(TileId(10))
    );
    assert!(east_view.has_seat_opened(Seat::South));
    assert!(east_view.has_team_opened(Team::TeamA));
    assert!(east_view.has_partner_opened(Seat::North));
    assert!(!east_view.has_seat_opened(Seat::East));
}

#[test]
fn classic_player_view_helpers_and_indicator_declaration_parity() {
    let (deal, stock) = deal_classic_with_seed(100, Seat::South);
    let mut state = ClassicState::from_deal(ClassicConfig::solo(), deal, stock).unwrap();

    // Check can_declare_indicator parity across all seats.
    for seat in Seat::ALL {
        let view = state.project_view(seat);
        assert_eq!(
            view.can_declare_indicator(),
            state.can_declare_indicator(seat)
        );
        assert_eq!(view.is_my_turn(), seat == Seat::South);
        assert!(!view.is_finished());
        assert_eq!(view.outcome(), None);
        assert_eq!(view.tile_count(Seat::South), 15);
        assert_eq!(view.tile_count(Seat::East), 14);
    }

    // project_all_views returns all 4 views in Seat::ALL order with identical public fields.
    let all_views = state.project_all_views();
    for (idx, seat) in Seat::ALL.into_iter().enumerate() {
        assert_eq!(all_views[idx].viewer, seat);
        assert_eq!(all_views[idx].indicator, state.indicator());
        assert_eq!(all_views[idx].stock_remaining, state.stock_remaining());
        assert_eq!(all_views[idx].my_rack, *state.rack(seat));
    }

    // Discard once so East sees drawable_discard().
    let discard_tile = state.rack(Seat::South).tiles().next().unwrap();
    ClassicOkey
        .apply_action(
            &mut state,
            Seat::South,
            ClassicAction::Discard(discard_tile.id()),
        )
        .unwrap();
    let east_view = state.project_view(Seat::East);
    assert_eq!(east_view.drawable_discard(), Some(discard_tile));
    assert_eq!(east_view.turn_phase, ClassicTurnPhase::MustDraw);
    assert!(east_view.has_discarded[Seat::South.index()]);
}

#[test]
fn serde_roundtrip_for_all_views_and_filtered_events() {
    // 1. Classic view + events roundtrip
    let mut rng = SeededRng::from_u64(31415);
    let start = ClassicOkey
        .start_round(&ClassicConfig::partnership(), Seat::North, &mut rng)
        .unwrap();
    let mut classic_state = start.state;
    let mut classic_events = start.events;
    let first_discard = classic_state.rack(Seat::North).tiles().next().unwrap().id();
    classic_events.extend(
        ClassicOkey
            .apply_action(
                &mut classic_state,
                Seat::North,
                ClassicAction::Discard(first_discard),
            )
            .unwrap(),
    );
    classic_events.extend(
        ClassicOkey
            .apply_action(&mut classic_state, Seat::West, ClassicAction::DrawFromStock)
            .unwrap(),
    );

    let classic_view = classic_state.project_view(Seat::South);
    let json = serde_json::to_string(&classic_view).unwrap();
    let decoded: ClassicPlayerView = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, classic_view);

    let poly_classic = PlayerView::from(classic_view.clone());
    assert_eq!(poly_classic.variant_id(), VariantId::CLASSIC);
    assert_eq!(poly_classic.viewer(), Seat::South);
    assert_eq!(poly_classic.starting_seat(), Seat::North);
    assert_eq!(poly_classic.current_turn(), Seat::West);
    assert!(poly_classic.as_classic().is_some());
    assert!(poly_classic.as_okey101().is_none());
    let poly_json = serde_json::to_string(&poly_classic).unwrap();
    assert!(poly_json.contains("\"variant\":\"classic\""));
    let poly_decoded: PlayerView = serde_json::from_str(&poly_json).unwrap();
    assert_eq!(poly_decoded, poly_classic);

    for viewer in [Seat::West, Seat::South] {
        for ev in filter_classic_events(&classic_events, viewer) {
            let ev_json = serde_json::to_string(&ev).unwrap();
            let ev_decoded: ClassicPlayerEvent = serde_json::from_str(&ev_json).unwrap();
            assert_eq!(ev_decoded, ev);

            let poly_ev = PlayerEvent::from(ev);
            assert_eq!(poly_ev.variant_id(), VariantId::CLASSIC);
            assert!(poly_ev.as_classic().is_some());
            assert!(poly_ev.as_okey101().is_none());
            let poly_ev_json = serde_json::to_string(&poly_ev).unwrap();
            let poly_ev_decoded: PlayerEvent = serde_json::from_str(&poly_ev_json).unwrap();
            assert_eq!(poly_ev_decoded, poly_ev);
        }
    }

    // 2. 101 Okey view + events roundtrip (including pairs opening, lay-off, penalty, and finish)
    let engine = Okey101::new();
    let ind = Indicator::new(tile(200, TileColor::Blue, 9)).unwrap();
    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                tile(1, TileColor::Red, 11),
                tile(2, TileColor::Red, 12),
                tile(3, TileColor::Red, 13),
                tile(4, TileColor::Yellow, 11),
                tile(5, TileColor::Yellow, 12),
                tile(6, TileColor::Yellow, 13),
                tile(7, TileColor::Black, 10),
                tile(8, TileColor::Black, 11),
                tile(9, TileColor::Black, 12),
                tile(10, TileColor::Black, 13),
                tile(11, TileColor::Blue, 1),
            ],
            vec![
                tile(20, TileColor::Red, 1),
                tile(21, TileColor::Red, 1),
                tile(22, TileColor::Yellow, 2),
                tile(23, TileColor::Yellow, 2),
                tile(24, TileColor::Blue, 3),
                tile(25, TileColor::Blue, 3),
                tile(26, TileColor::Black, 4),
                tile(27, TileColor::Black, 4),
                tile(28, TileColor::Red, 5),
                tile(29, TileColor::Red, 5),
                tile(30, TileColor::Blue, 6),
            ],
            vec![tile(40, TileColor::Yellow, 1)],
            vec![tile(50, TileColor::Black, 1)],
        ],
    };
    let stock = Deck::from_tiles(vec![
        tile(90, TileColor::Red, 2),
        tile(91, TileColor::Red, 3),
    ])
    .unwrap();
    let start_101 = engine
        .start_round_from_deal(&Okey101Config::default(), deal, stock)
        .unwrap();
    let mut state_101: Okey101State = start_101.state;
    let mut events_101: Vec<Okey101Event> = start_101.events;

    // South opens series, lays off Black 13 onto M3, discards Blue 1.
    events_101.extend(
        engine
            .apply_action(
                &mut state_101,
                Seat::South,
                Okey101Action::OpenSeries {
                    melds: vec![
                        vec![TileId(1), TileId(2), TileId(3)],
                        vec![TileId(4), TileId(5), TileId(6)],
                        vec![TileId(7), TileId(8), TileId(9)],
                    ],
                },
            )
            .unwrap(),
    );
    events_101.extend(
        engine
            .apply_action(
                &mut state_101,
                Seat::South,
                Okey101Action::LayOff {
                    tile_id: TileId(10),
                    target_meld_id: MeldId(3),
                    placement: LayOffPlacement::ExtendRunHigh,
                },
            )
            .unwrap(),
    );
    // Discard Blue 1 -> South finishes and wins! Wait: let's keep one extra tile first or test East opening pairs before South wins.
    // Actually South has 1 tile left (TileId 11), so discarding it finishes the round cleanly!
    let view_mid = state_101.project_view(Seat::East);
    assert_eq!(view_mid.turn_phase, Okey101TurnPhase::MustDiscard);
    assert_eq!(view_mid.table_melds.len(), 3);
    assert!(view_mid.table_meld(MeldId(3)).is_some());
    assert_eq!(view_mid.highest_series_open, Some(105));
    assert_eq!(view_mid.required_series_open_points(), 101);
    assert_eq!(view_mid.required_pairs_open_count(), 5);
    assert_eq!(view_mid.in_round_penalties(), [0, 0, 0, 0]);
    assert_eq!(view_mid.team_penalty_points(Team::TeamA), 0);

    events_101.extend(
        engine
            .apply_action(
                &mut state_101,
                Seat::South,
                Okey101Action::Discard(TileId(11)),
            )
            .unwrap(),
    );
    assert!(state_101.is_finished());

    let view_end = state_101.project_view(Seat::East);
    assert!(view_end.is_finished());
    assert!(view_end.outcome().is_some());

    let json_101 = serde_json::to_string(&view_end).unwrap();
    let decoded_101: Okey101PlayerView = serde_json::from_str(&json_101).unwrap();
    assert_eq!(decoded_101, view_end);

    let poly_101 = PlayerView::from(view_end.clone());
    assert_eq!(poly_101.variant_id(), VariantId::OKEY_101);
    assert!(poly_101.is_finished());
    assert!(!poly_101.is_my_turn());
    assert!(poly_101.as_okey101().is_some());
    assert!(poly_101.as_classic().is_none());
    let poly_101_json = serde_json::to_string(&poly_101).unwrap();
    assert!(poly_101_json.contains("\"variant\":\"okey101\""));
    let poly_101_decoded: PlayerView = serde_json::from_str(&poly_101_json).unwrap();
    assert_eq!(poly_101_decoded, poly_101);

    for ev in filter_okey101_events(&events_101, Seat::East) {
        let ev_json = serde_json::to_string(&ev).unwrap();
        let ev_decoded: Okey101PlayerEvent = serde_json::from_str(&ev_json).unwrap();
        assert_eq!(ev_decoded, ev);

        let poly_ev = PlayerEvent::from(ev);
        assert_eq!(poly_ev.variant_id(), VariantId::OKEY_101);
        assert!(poly_ev.as_okey101().is_some());
        assert!(poly_ev.as_classic().is_none());
        let poly_ev_json = serde_json::to_string(&poly_ev).unwrap();
        let poly_ev_decoded: PlayerEvent = serde_json::from_str(&poly_ev_json).unwrap();
        assert_eq!(poly_ev_decoded, poly_ev);
    }
}

#[test]
fn projection_and_event_traits_are_extensible_to_future_variants() {
    struct FutureVariantState {
        secret_deck: Vec<u8>,
        public_pot: i32,
        hands: [Vec<u8>; 4],
    }

    #[derive(Debug, PartialEq, Eq)]
    struct FuturePlayerView {
        viewer: Seat,
        public_pot: i32,
        deck_remaining: usize,
        my_hand: Vec<u8>,
    }

    impl ProjectPlayerView for FutureVariantState {
        type View = FuturePlayerView;

        fn project_view(&self, viewer: Seat) -> Self::View {
            FuturePlayerView {
                viewer,
                public_pot: self.public_pot,
                deck_remaining: self.secret_deck.len(),
                my_hand: self.hands[viewer.index()].clone(),
            }
        }
    }

    enum FutureEvent {
        SecretDraw { seat: Seat, tile: u8 },
    }

    #[derive(Debug, PartialEq, Eq)]
    enum FuturePlayerEvent {
        SecretDraw { seat: Seat, tile: Option<u8> },
    }

    impl FilterPlayerEvent for FutureEvent {
        type PlayerEvent = FuturePlayerEvent;

        fn filter_for_seat(&self, viewer: Seat) -> Self::PlayerEvent {
            match *self {
                FutureEvent::SecretDraw { seat, tile } => FuturePlayerEvent::SecretDraw {
                    seat,
                    tile: (seat == viewer).then_some(tile),
                },
            }
        }
    }

    let state = FutureVariantState {
        secret_deck: vec![99, 98, 97],
        public_pot: 250,
        hands: [vec![1], vec![2], vec![3], vec![4]],
    };
    let all = state.project_all_views();
    assert_eq!(all[Seat::North.index()].my_hand, vec![3]);
    assert_eq!(all[Seat::North.index()].deck_remaining, 3);

    let events = vec![FutureEvent::SecretDraw {
        seat: Seat::North,
        tile: 77,
    }];
    assert_eq!(
        filter_events(&events, Seat::North),
        vec![FuturePlayerEvent::SecretDraw {
            seat: Seat::North,
            tile: Some(77)
        }]
    );
    assert_eq!(
        filter_events(&events, Seat::South),
        vec![FuturePlayerEvent::SecretDraw {
            seat: Seat::North,
            tile: None
        }]
    );
}

#[test]
fn remaining_event_variants_and_discard_obligation_lifecycle() {
    // 1. Classic IndicatorDeclared, TileDrawnFromDiscard, and RoundEnded(DrawStockExhausted)
    let ind = Indicator::new(tile(200, TileColor::Red, 7)).unwrap();
    let matching_ind = tile(201, TileColor::Red, 7);

    let mut south = vec![matching_ind];
    for i in 1..=14u8 {
        south.push(tile(i, TileColor::Blue, (i % 13) + 1));
    }
    let east: Vec<Tile> = (20..34u8)
        .map(|i| tile(i, TileColor::Yellow, (i % 13) + 1))
        .collect();
    let north: Vec<Tile> = (40..54u8)
        .map(|i| tile(i, TileColor::Black, (i % 13) + 1))
        .collect();
    let west: Vec<Tile> = (60..74u8)
        .map(|i| tile(i, TileColor::Red, (i % 13) + 1))
        .collect();

    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [south, east, north, west],
    };
    // Empty stock -> discarding ends the round immediately with DrawStockExhausted
    let mut cstate = ClassicState::from_deal(
        ClassicConfig::solo(),
        deal,
        Deck::from_tiles(vec![tile(99, TileColor::Blue, 5)]).unwrap(),
    )
    .unwrap();
    assert!(cstate.project_view(Seat::South).can_declare_indicator());
    assert!(!cstate.project_view(Seat::East).can_declare_indicator());

    let mut cevents = ClassicOkey
        .apply_action(&mut cstate, Seat::South, ClassicAction::DeclareIndicator)
        .unwrap();
    assert_eq!(
        cstate.project_view(Seat::East).indicator_declared_by,
        Some(Seat::South)
    );
    cevents.extend(
        ClassicOkey
            .apply_action(&mut cstate, Seat::South, ClassicAction::Discard(TileId(1)))
            .unwrap(),
    );
    cevents.extend(
        ClassicOkey
            .apply_action(&mut cstate, Seat::East, ClassicAction::DrawFromDiscard)
            .unwrap(),
    );
    // Exhaust stock by having East discard, North draw last stock tile, North discard
    cevents.extend(
        ClassicOkey
            .apply_action(&mut cstate, Seat::East, ClassicAction::Discard(TileId(20)))
            .unwrap(),
    );
    cevents.extend(
        ClassicOkey
            .apply_action(&mut cstate, Seat::North, ClassicAction::DrawFromStock)
            .unwrap(),
    );
    cevents.extend(
        ClassicOkey
            .apply_action(&mut cstate, Seat::North, ClassicAction::Discard(TileId(40)))
            .unwrap(),
    );
    assert!(cstate.project_view(Seat::West).is_finished());
    assert!(cstate.project_view(Seat::West).outcome().is_some());

    let west_classic_evs = filter_classic_events(&cevents, Seat::West);
    assert!(west_classic_evs.iter().any(|e| matches!(
        e,
        ClassicPlayerEvent::IndicatorDeclared {
            seat: Seat::South,
            ..
        }
    )));
    assert!(west_classic_evs.iter().any(|e| matches!(
        e,
        ClassicPlayerEvent::TileDrawnFromDiscard {
            seat: Seat::East,
            from_seat: Seat::South,
            ..
        }
    )));
    assert!(west_classic_evs.iter().any(|e| matches!(
        e,
        ClassicPlayerEvent::TileDrawnFromStock {
            seat: Seat::North,
            tile: None,
            stock_remaining: 0
        }
    )));
    assert!(
        west_classic_evs
            .iter()
            .any(|e| matches!(e, ClassicPlayerEvent::RoundEnded { .. }))
    );

    // 2. 101 Okey PairsOpened, TileDrawnFromDiscard, PenaltyApplied, and must_use_discard_tile clearing
    let engine = Okey101::new();
    let ind_101 = Indicator::new(tile(200, TileColor::Blue, 9)).unwrap(); // Okey = Blue 10
    let okey = tile(100, TileColor::Blue, 10);
    let deal_101 = InitialDeal {
        indicator: ind_101,
        starting_seat: Seat::South,
        hands: [
            // South discards Blue 1 (safe) on turn 1; holds okey for penalty test later
            vec![
                tile(1, TileColor::Blue, 1),
                okey,
                tile(2, TileColor::Red, 2),
            ],
            // East holds 4 pairs + one Blue 1 -> takes South's Blue 1 to complete 5th pair and open!
            vec![
                tile(20, TileColor::Blue, 1),
                tile(21, TileColor::Red, 3),
                tile(22, TileColor::Red, 3),
                tile(23, TileColor::Yellow, 4),
                tile(24, TileColor::Yellow, 4),
                tile(25, TileColor::Black, 5),
                tile(26, TileColor::Black, 5),
                tile(27, TileColor::Red, 6),
                tile(28, TileColor::Red, 6),
                tile(29, TileColor::Yellow, 9),
            ],
            vec![tile(40, TileColor::Black, 1), tile(41, TileColor::Black, 2)],
            vec![tile(50, TileColor::Red, 8), tile(51, TileColor::Red, 9)],
        ],
    };
    let stock_101 = Deck::from_tiles(vec![
        tile(90, TileColor::Yellow, 1),
        tile(91, TileColor::Yellow, 2),
        tile(92, TileColor::Yellow, 3),
        tile(93, TileColor::Yellow, 4),
        tile(94, TileColor::Yellow, 5),
    ])
    .unwrap();
    let mut s101 = engine
        .start_round_from_deal(&Okey101Config::default(), deal_101, stock_101)
        .unwrap()
        .state;
    let mut ev101 = Vec::new();

    // South discards non-winning real Okey -> triggers PenaltyApplied (+101)
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::South, Okey101Action::Discard(okey.id()))
            .unwrap(),
    );
    assert_eq!(
        s101.project_view(Seat::North)
            .total_penalty_points(Seat::South),
        101
    );
    assert_eq!(
        s101.project_view(Seat::North).in_round_penalties(),
        [101, 0, 0, 0]
    );
    assert_eq!(
        s101.project_view(Seat::North).penalties(Seat::South).len(),
        1
    );

    // East draws from stock, discards Yellow 9; North draws/discards; West draws/discards; South discards Blue 1
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::East, Okey101Action::DrawFromStock)
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::East, Okey101Action::Discard(TileId(29)))
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::North, Okey101Action::DrawFromStock)
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::North, Okey101Action::Discard(TileId(40)))
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::West, Okey101Action::DrawFromStock)
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::West, Okey101Action::Discard(TileId(50)))
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::South, Okey101Action::DrawFromStock)
            .unwrap(),
    );
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::South, Okey101Action::Discard(TileId(1)))
            .unwrap(),
    );

    // East takes Blue 1 (TileId 1) from South's discard -> must_use_discard_tile == Some(TileId(1))
    assert_eq!(s101.project_view(Seat::East).must_use_discard_tile, None);
    ev101.extend(
        engine
            .apply_action(&mut s101, Seat::East, Okey101Action::DrawFromDiscard)
            .unwrap(),
    );
    assert_eq!(
        s101.project_view(Seat::East).must_use_discard_tile,
        Some(TileId(1))
    );
    assert_eq!(
        s101.project_view(Seat::West).must_use_discard_tile,
        Some(TileId(1))
    );

    // East opens 5 pairs including TileId(1) -> must_use_discard_tile clears to None and table_pairs has 5 pairs!
    ev101.extend(
        engine
            .apply_action(
                &mut s101,
                Seat::East,
                Okey101Action::OpenPairs {
                    pairs: vec![
                        [TileId(1), TileId(20)],
                        [TileId(21), TileId(22)],
                        [TileId(23), TileId(24)],
                        [TileId(25), TileId(26)],
                        [TileId(27), TileId(28)],
                    ],
                },
            )
            .unwrap(),
    );
    let north_view = s101.project_view(Seat::North);
    assert_eq!(north_view.must_use_discard_tile, None);
    assert_eq!(north_view.table_pairs.len(), 5);
    assert_eq!(north_view.highest_pairs_open, Some(5));
    assert!(north_view.opening(Seat::East).is_some());

    let filtered = filter_okey101_events(&ev101, Seat::North);
    assert!(
        filtered
            .iter()
            .any(|e| matches!(e, Okey101PlayerEvent::PenaltyApplied(_)))
    );
    assert!(filtered.iter().any(|e| matches!(
        e,
        Okey101PlayerEvent::TileDrawnFromDiscard {
            seat: Seat::East,
            tile_id: TileId(1),
            ..
        }
    )));
    assert!(filtered.iter().any(|e| matches!(
        e,
        Okey101PlayerEvent::PairsOpened {
            seat: Seat::East,
            pair_count: 5,
            is_initial_open: true
        }
    )));

    for ev in &filtered {
        let json = serde_json::to_string(ev).unwrap();
        let decoded: Okey101PlayerEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(&decoded, ev);
    }
}
