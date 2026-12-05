//! Integration tests for 101 Okey meld validation, lay-offs, and Katlamasız/Katlamalı openings.

use libreokey_101::{
    FoldingMode, LayOffPlacement, MeldId, MeldKind, Okey101, Okey101Action, Okey101Config,
    Okey101Error, OpenKind, TableMeld, validate_meld, validate_pair, validate_run,
    validate_run_with_start, validate_set,
};
use libreokey_core::{
    Deck, Indicator, InitialDeal, OkeyVariant, Seat, Tile, TileColor, TileFace, TileId, TileNumber,
};

fn t(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

fn indicator_blue_9() -> Indicator {
    // Indicator = Blue 9 -> real Okey = Blue 10; false okey acts as fixed Blue 10.
    Indicator::new(t(200, TileColor::Blue, 9)).unwrap()
}

fn indicator_red_13() -> Indicator {
    // Indicator = Red 13 -> real Okey = Red 1; false okey acts as fixed Red 1.
    Indicator::new(t(201, TileColor::Red, 13)).unwrap()
}

#[test]
fn runs_are_strictly_linear_and_reject_12_13_1_wrap() {
    let ind = indicator_blue_9();

    let valid_low = validate_run(
        &[
            t(1, TileColor::Red, 1),
            t(2, TileColor::Red, 2),
            t(3, TileColor::Red, 3),
        ],
        &ind,
    )
    .unwrap();
    assert_eq!(valid_low.kind, MeldKind::Run);
    assert_eq!(valid_low.points, 6);

    let valid_high = validate_run(
        &[
            t(4, TileColor::Black, 11),
            t(5, TileColor::Black, 12),
            t(6, TileColor::Black, 13),
        ],
        &ind,
    )
    .unwrap();
    assert_eq!(valid_high.points, 36);

    // 12-13-1 wrap is strictly forbidden in 101 Okey!
    let wrap = validate_run(
        &[
            t(7, TileColor::Red, 12),
            t(8, TileColor::Red, 13),
            t(9, TileColor::Red, 1),
        ],
        &ind,
    );
    assert!(matches!(wrap, Err(Okey101Error::InvalidMeld(_))));

    // Duplicate tile IDs rejected
    let dup = validate_run(
        &[
            t(10, TileColor::Red, 4),
            t(10, TileColor::Red, 5),
            t(11, TileColor::Red, 6),
        ],
        &ind,
    );
    assert_eq!(dup, Err(Okey101Error::DuplicateTileId(TileId(10))));
}

#[test]
fn run_wildcards_choose_canonical_max_value_and_respect_false_okey_face() {
    let ind = indicator_blue_9();
    let okey1 = t(50, TileColor::Blue, 10);
    let okey2 = t(51, TileColor::Blue, 10);
    let false_okey = Tile::false_okey(TileId(104));

    // Middle gap: Red 5, Okey(=Red 6), Red 7 -> 18
    let mid = validate_run(
        &[t(1, TileColor::Red, 5), okey1, t(2, TileColor::Red, 7)],
        &ind,
    )
    .unwrap();
    assert_eq!(mid.points, 18);
    assert!(mid.slots[1].is_wildcard);
    assert_eq!(
        mid.slots[1].represented_face,
        TileFace::new(TileColor::Red, TileNumber::new(6).unwrap())
    );

    // Ambiguous ends: Red 10, Red 11, Okey -> canonical max chooses Red 12 (sum 33 > 30)
    let high_end = validate_run(
        &[t(3, TileColor::Red, 10), t(4, TileColor::Red, 11), okey1],
        &ind,
    )
    .unwrap();
    assert_eq!(high_end.points, 33);
    assert_eq!(high_end.slots[2].represented_face.number.value(), 12);

    // Explicit low-end start still available via validate_run_with_start
    let low_end = validate_run_with_start(
        &[t(3, TileColor::Red, 10), t(4, TileColor::Red, 11), okey1],
        &ind,
        TileNumber::new(9).unwrap(),
    )
    .unwrap();
    assert_eq!(low_end.points, 30);
    assert_eq!(low_end.slots[0].represented_face.number.value(), 9);

    // Clamped at 13: Red 12, Red 13, Okey -> Okey MUST be Red 11 (sum 36, cannot wrap to 1)
    let clamped = validate_run(
        &[t(5, TileColor::Red, 12), t(6, TileColor::Red, 13), okey1],
        &ind,
    )
    .unwrap();
    assert_eq!(clamped.points, 36);
    assert_eq!(clamped.slots[0].represented_face.number.value(), 11);
    assert!(clamped.slots[0].is_wildcard);

    // Two wildcards: Red 5, Okey1, Okey2, Red 8 -> 5 + 6 + 7 + 8 = 26
    let two_wc = validate_run(
        &[
            t(7, TileColor::Red, 5),
            okey1,
            okey2,
            t(8, TileColor::Red, 8),
        ],
        &ind,
    )
    .unwrap();
    assert_eq!(two_wc.points, 26);

    // False okey takes real Okey's face (Blue 10): Blue 9, FalseOkey(=Blue 10), Blue 11 -> 30
    let with_false = validate_run(
        &[
            t(9, TileColor::Blue, 9),
            false_okey,
            t(10, TileColor::Blue, 11),
        ],
        &ind,
    )
    .unwrap();
    assert_eq!(with_false.points, 30);
    assert!(!with_false.slots[1].is_wildcard);
    assert_eq!(
        with_false.slots[1].represented_face,
        TileFace::new(TileColor::Blue, TileNumber::new(10).unwrap())
    );

    // Indicator Red 13 -> FalseOkey acts as fixed Red 1
    let ind_wrap = indicator_red_13();
    let false_as_one = validate_run(
        &[
            false_okey,
            t(11, TileColor::Red, 2),
            t(12, TileColor::Red, 3),
        ],
        &ind_wrap,
    )
    .unwrap();
    assert_eq!(false_as_one.points, 6);
    assert_eq!(
        false_as_one.slots[0].represented_face,
        TileFace::new(TileColor::Red, TileNumber::new(1).unwrap())
    );
}

#[test]
fn sets_and_ambiguous_two_wildcard_melds_score_maximally() {
    let ind = indicator_blue_9();
    let okey1 = t(50, TileColor::Blue, 10);
    let okey2 = t(51, TileColor::Blue, 10);
    let false_okey = Tile::false_okey(TileId(104));

    // Standard 4-tile set of 10s using FalseOkey as Blue 10
    let set4 = validate_set(
        &[
            t(1, TileColor::Red, 10),
            t(2, TileColor::Yellow, 10),
            t(3, TileColor::Black, 10),
            false_okey,
        ],
        &ind,
    )
    .unwrap();
    assert_eq!(set4.kind, MeldKind::Set);
    assert_eq!(set4.points, 40);

    // Duplicate color in set rejected
    assert!(
        validate_set(
            &[
                t(4, TileColor::Red, 7),
                t(5, TileColor::Red, 7),
                t(6, TileColor::Blue, 7),
            ],
            &ind,
        )
        .is_err()
    );

    // Ambiguous 1 fixed + 2 wildcards:
    // For Red 10 + 2 wildcards: Run [10,11,12]=33 > Set [10,10,10]=30 -> chooses Run (33)
    let m10 = validate_meld(&[t(7, TileColor::Red, 10), okey1, okey2], &ind).unwrap();
    assert_eq!(m10.kind, MeldKind::Run);
    assert_eq!(m10.points, 33);

    // For Red 13 + 2 wildcards: Set [13,13,13]=39 > Run [11,12,13]=36 -> chooses Set (39)
    let m13 = validate_meld(&[t(8, TileColor::Red, 13), okey1, okey2], &ind).unwrap();
    assert_eq!(m13.kind, MeldKind::Set);
    assert_eq!(m13.points, 39);
}

#[test]
fn pairs_validation_handles_fixed_false_okey_and_wildcards() {
    let ind = indicator_blue_9();
    let okey1 = t(50, TileColor::Blue, 10);
    let okey2 = t(51, TileColor::Blue, 10);
    let fo1 = Tile::false_okey(TileId(104));
    let fo2 = Tile::false_okey(TileId(105));

    assert!(validate_pair([t(1, TileColor::Red, 7), t(2, TileColor::Red, 7)], &ind).is_ok());
    assert!(validate_pair([fo1, fo2], &ind).is_ok());
    assert!(validate_pair([t(3, TileColor::Yellow, 4), okey1], &ind).is_ok());
    let wc_pair = validate_pair([okey1, okey2], &ind).unwrap();
    assert_eq!(wc_pair.represented_face, None);

    // Different colors or numbers rejected
    assert!(validate_pair([t(4, TileColor::Red, 7), t(5, TileColor::Blue, 7)], &ind).is_err());
    assert!(validate_pair([t(6, TileColor::Red, 7), t(7, TileColor::Red, 8)], &ind).is_err());
    assert!(validate_pair([t(8, TileColor::Red, 7), t(8, TileColor::Red, 7)], &ind).is_err());
}

#[test]
fn table_meld_layoffs_and_wildcard_swaps_work_accurately() {
    let ind = indicator_blue_9();
    let okey = t(50, TileColor::Blue, 10);
    let false_okey = Tile::false_okey(TileId(104));

    // Run: Blue 9, Okey(=Blue 10), Blue 11
    let mut run: TableMeld = validate_run(
        &[t(1, TileColor::Blue, 9), okey, t(2, TileColor::Blue, 11)],
        &ind,
    )
    .unwrap()
    .into_table_meld(MeldId(1), Seat::South);

    // Extend low (Blue 8) and high (Blue 12, Blue 13), then reject 14/wrap (Blue 1)
    assert_eq!(
        run.apply_lay_off(
            t(3, TileColor::Blue, 8),
            LayOffPlacement::ExtendRunLow,
            &ind
        ),
        Ok(None)
    );
    assert_eq!(
        run.apply_lay_off(
            t(4, TileColor::Blue, 12),
            LayOffPlacement::ExtendRunHigh,
            &ind
        ),
        Ok(None)
    );
    assert_eq!(
        run.apply_lay_off(
            t(5, TileColor::Blue, 13),
            LayOffPlacement::ExtendRunHigh,
            &ind
        ),
        Ok(None)
    );
    assert!(
        run.apply_lay_off(
            t(6, TileColor::Blue, 1),
            LayOffPlacement::ExtendRunHigh,
            &ind
        )
        .is_err()
    );

    // Swap wildcard (=Blue 10) using FalseOkey (whose effective face IS Blue 10!)
    let retrieved = run
        .apply_lay_off(false_okey, LayOffPlacement::SwapWildcard, &ind)
        .unwrap();
    assert_eq!(retrieved, Some(okey));
    assert!(run.slots.iter().all(|s| !s.is_wildcard));

    // Set: Red 7, Blue 7, Okey (3-tile set)
    let mut set: TableMeld = validate_set(
        &[t(10, TileColor::Red, 7), t(11, TileColor::Blue, 7), okey],
        &ind,
    )
    .unwrap()
    .into_table_meld(MeldId(2), Seat::East);

    // Cannot swap wildcard from a 3-tile set with a single tile
    assert!(
        set.apply_lay_off(
            t(12, TileColor::Yellow, 7),
            LayOffPlacement::SwapWildcard,
            &ind
        )
        .is_err()
    );

    // First extend to 4 tiles with Yellow 7 (wildcard is now uniquely pinned to Black 7)
    assert_eq!(
        set.apply_lay_off(
            t(12, TileColor::Yellow, 7),
            LayOffPlacement::ExtendSet,
            &ind
        ),
        Ok(None)
    );
    assert_eq!(set.slots.len(), 4);

    // Now swap out the Okey with Black 7!
    let retrieved_from_set = set
        .apply_lay_off(
            t(13, TileColor::Black, 7),
            LayOffPlacement::SwapWildcard,
            &ind,
        )
        .unwrap();
    assert_eq!(retrieved_from_set, Some(okey));
    assert!(set.slots.iter().all(|s| !s.is_wildcard));
}

fn build_katlamali_test_deal() -> (InitialDeal, Deck) {
    let ind = indicator_blue_9();
    // South: 105-point series + extra 9-pt run + 2 remaining tiles (1 to discard, 1 kept on rack)
    let south = vec![
        t(1, TileColor::Red, 11),
        t(2, TileColor::Red, 12),
        t(3, TileColor::Red, 13),
        t(4, TileColor::Yellow, 11),
        t(5, TileColor::Yellow, 12),
        t(6, TileColor::Yellow, 13),
        t(7, TileColor::Black, 10),
        t(8, TileColor::Black, 11),
        t(9, TileColor::Black, 12),
        t(10, TileColor::Red, 2),
        t(11, TileColor::Red, 3),
        t(12, TileColor::Red, 4),
        t(13, TileColor::Black, 1), // safe discard
        t(14, TileColor::Blue, 5),  // kept on rack so round continues
    ];
    // East: 105-point or 118-point series + filler
    let east = vec![
        t(21, TileColor::Red, 11),
        t(22, TileColor::Red, 12),
        t(23, TileColor::Red, 13),
        t(24, TileColor::Yellow, 11),
        t(25, TileColor::Yellow, 12),
        t(26, TileColor::Yellow, 13),
        t(27, TileColor::Black, 10),
        t(28, TileColor::Black, 11),
        t(29, TileColor::Black, 12),
        t(30, TileColor::Black, 13), // makes 10-11-12-13 = 46 -> total 118 (> 105!)
        t(31, TileColor::Yellow, 1),
        t(32, TileColor::Blue, 6),
    ];
    // North: exact 101-point series (36 + 33 + 32 = 101) + filler
    let north = vec![
        t(41, TileColor::Blue, 11),
        t(42, TileColor::Blue, 12),
        t(43, TileColor::Blue, 13),
        t(44, TileColor::Yellow, 10),
        t(45, TileColor::Yellow, 11),
        t(46, TileColor::Yellow, 12),
        t(47, TileColor::Red, 8),
        t(48, TileColor::Yellow, 8),
        t(49, TileColor::Blue, 8),
        t(50, TileColor::Black, 8),
        t(51, TileColor::Yellow, 2),
        t(52, TileColor::Blue, 7),
    ];
    let west = vec![
        t(61, TileColor::Red, 1),
        t(62, TileColor::Red, 1),
        t(63, TileColor::Yellow, 4),
    ];

    let stock = Deck::from_tiles(vec![
        t(90, TileColor::Black, 2),
        t(91, TileColor::Black, 3),
        t(92, TileColor::Black, 4),
        t(93, TileColor::Yellow, 5),
        t(94, TileColor::Blue, 2),
        t(95, TileColor::Blue, 3),
    ])
    .unwrap();

    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [south, east, north, west],
    };
    (deal, stock)
}

#[test]
fn katlamasiz_keeps_fixed_101_threshold_even_after_higher_open() {
    let engine = Okey101::new();
    let (deal, stock) = build_katlamali_test_deal();
    let config = Okey101Config::solo(FoldingMode::NonFolding);
    let mut state = engine
        .start_round_from_deal(&config, deal, stock)
        .unwrap()
        .state;

    // South opens with 105 points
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
    assert_eq!(state.highest_series_open(), Some(105));
    // NonFolding still requires only 101!
    assert_eq!(state.required_series_open_points(), 101);

    // South adds an extra 9-point run after already opening (allowed without 101 threshold)
    engine
        .apply_action(
            &mut state,
            Seat::South,
            Okey101Action::OpenSeries {
                melds: vec![vec![TileId(10), TileId(11), TileId(12)]],
            },
        )
        .unwrap();
    assert_eq!(state.highest_series_open(), Some(105));

    // Cannot switch to OpenPairs after already opening with Series
    assert_eq!(
        engine.validate_action(
            &state,
            Seat::South,
            &Okey101Action::OpenPairs {
                pairs: vec![[TileId(13), TileId(14)]],
            },
        ),
        Err(Okey101Error::CannotOpenPairsAfterSeries)
    );

    engine
        .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(13)))
        .unwrap();

    // East draws and discards
    engine
        .apply_action(&mut state, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(&mut state, Seat::East, Okey101Action::Discard(TileId(31)))
        .unwrap();

    // North draws and opens with exact 101 (succeeds in NonFolding despite South's 105!)
    engine
        .apply_action(&mut state, Seat::North, Okey101Action::DrawFromStock)
        .unwrap();
    engine
        .apply_action(
            &mut state,
            Seat::North,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(41), TileId(42), TileId(43)],
                    vec![TileId(44), TileId(45), TileId(46)],
                    vec![TileId(47), TileId(48), TileId(49), TileId(50)],
                ],
            },
        )
        .unwrap();
    assert_eq!(
        state.opening(Seat::North).unwrap().kind,
        OpenKind::Series {
            initial_points: 101
        }
    );
}

#[test]
fn katlamali_escalates_series_and_pairs_thresholds_strictly() {
    let engine = Okey101::new();
    let (deal, stock) = build_katlamali_test_deal();
    let config = Okey101Config::solo(FoldingMode::Folding);
    let mut state = engine
        .start_round_from_deal(&config, deal, stock)
        .unwrap()
        .state;

    assert_eq!(state.required_series_open_points(), 101);
    assert_eq!(state.required_pairs_open_count(), 5);

    // South opens with 105 -> next series opener needs >= 106!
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
    assert_eq!(state.required_series_open_points(), 106);

    engine
        .apply_action(&mut state, Seat::South, Okey101Action::Discard(TileId(13)))
        .unwrap();

    // East draws and tries to open with 105 -> REJECTED in Katlamalı!
    engine
        .apply_action(&mut state, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();
    let too_low = engine.apply_action(
        &mut state,
        Seat::East,
        Okey101Action::OpenSeries {
            melds: vec![
                vec![TileId(21), TileId(22), TileId(23)],
                vec![TileId(24), TileId(25), TileId(26)],
                vec![TileId(27), TileId(28), TileId(29)],
            ],
        },
    );
    assert_eq!(
        too_low,
        Err(Okey101Error::InsufficientOpeningPoints {
            actual: 105,
            required: 106,
        })
    );

    // East includes TileId(30) (Black 13) -> total 118 >= 106 -> SUCCEEDS!
    engine
        .apply_action(
            &mut state,
            Seat::East,
            Okey101Action::OpenSeries {
                melds: vec![
                    vec![TileId(21), TileId(22), TileId(23)],
                    vec![TileId(24), TileId(25), TileId(26)],
                    vec![TileId(27), TileId(28), TileId(29), TileId(30)],
                ],
            },
        )
        .unwrap();
    assert_eq!(state.highest_series_open(), Some(118));
    assert_eq!(state.required_series_open_points(), 119);

    // Now test Katlamalı escalating pairs threshold!
    let ind = indicator_blue_9();
    let pairs_south = vec![
        t(1, TileColor::Red, 1),
        t(2, TileColor::Red, 1),
        t(3, TileColor::Red, 2),
        t(4, TileColor::Red, 2),
        t(5, TileColor::Yellow, 3),
        t(6, TileColor::Yellow, 3),
        t(7, TileColor::Blue, 4),
        t(8, TileColor::Blue, 4),
        t(9, TileColor::Black, 5),
        t(10, TileColor::Black, 5),
        t(11, TileColor::Black, 7),
        t(12, TileColor::Black, 8), // kept on rack so round continues
    ];
    let pairs_east = vec![
        t(21, TileColor::Red, 3),
        t(22, TileColor::Red, 3),
        t(23, TileColor::Red, 4),
        t(24, TileColor::Red, 4),
        t(25, TileColor::Yellow, 5),
        t(26, TileColor::Yellow, 5),
        t(27, TileColor::Blue, 6),
        t(28, TileColor::Blue, 6),
        t(29, TileColor::Black, 7),
        t(30, TileColor::Black, 7),
        t(31, TileColor::Black, 8),
        t(32, TileColor::Black, 8),
        t(33, TileColor::Yellow, 9),
        t(34, TileColor::Yellow, 10),
    ];
    let deal_pairs = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            pairs_south,
            pairs_east,
            vec![t(41, TileColor::Yellow, 1)],
            vec![t(51, TileColor::Yellow, 2)],
        ],
    };
    let stock_pairs =
        Deck::from_tiles(vec![t(80, TileColor::Blue, 1), t(81, TileColor::Blue, 2)]).unwrap();

    let mut pstate = engine
        .start_round_from_deal(&config, deal_pairs, stock_pairs)
        .unwrap()
        .state;

    // South opens 5 pairs
    engine
        .apply_action(
            &mut pstate,
            Seat::South,
            Okey101Action::OpenPairs {
                pairs: vec![
                    [TileId(1), TileId(2)],
                    [TileId(3), TileId(4)],
                    [TileId(5), TileId(6)],
                    [TileId(7), TileId(8)],
                    [TileId(9), TileId(10)],
                ],
            },
        )
        .unwrap();
    assert_eq!(pstate.highest_pairs_open(), Some(5));
    assert_eq!(pstate.required_pairs_open_count(), 6);

    engine
        .apply_action(&mut pstate, Seat::South, Okey101Action::Discard(TileId(11)))
        .unwrap();
    engine
        .apply_action(&mut pstate, Seat::East, Okey101Action::DrawFromStock)
        .unwrap();

    // East fails with 5 pairs (needs 6 in Katlamalı!)
    let err = engine.apply_action(
        &mut pstate,
        Seat::East,
        Okey101Action::OpenPairs {
            pairs: vec![
                [TileId(21), TileId(22)],
                [TileId(23), TileId(24)],
                [TileId(25), TileId(26)],
                [TileId(27), TileId(28)],
                [TileId(29), TileId(30)],
            ],
        },
    );
    assert_eq!(
        err,
        Err(Okey101Error::InsufficientOpeningPairs {
            actual: 5,
            required: 6,
        })
    );

    // East succeeds with 6 pairs!
    engine
        .apply_action(
            &mut pstate,
            Seat::East,
            Okey101Action::OpenPairs {
                pairs: vec![
                    [TileId(21), TileId(22)],
                    [TileId(23), TileId(24)],
                    [TileId(25), TileId(26)],
                    [TileId(27), TileId(28)],
                    [TileId(29), TileId(30)],
                    [TileId(31), TileId(32)],
                ],
            },
        )
        .unwrap();
    assert_eq!(pstate.highest_pairs_open(), Some(6));
    assert_eq!(pstate.required_pairs_open_count(), 7);
}
