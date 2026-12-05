//! Integration tests for the 101 Okey client move-guard pre-check API (`guard`).

use libreokey_101::{
    DiscardRiskReason, LayOffPlacement, LayOffTarget, MeldId, Okey101, Okey101Action,
    Okey101Config, Okey101Error, check_discard_risk, list_risky_discards,
};
use libreokey_core::{
    Deck, Indicator, InitialDeal, OkeyVariant, RackError, Seat, Tile, TileColor, TileId, TileNumber,
};

fn t(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
}

fn indicator_blue_9() -> Indicator {
    // Indicator = Blue 9 -> real Okey = Blue 10.
    Indicator::new(t(200, TileColor::Blue, 9)).unwrap()
}

#[test]
fn move_guard_detects_safe_isler_tas_multi_target_and_non_winning_okey() {
    let engine = Okey101::new();
    let ind = indicator_blue_9();
    let okey_on_table = t(50, TileColor::Blue, 10);
    let okey_in_hand = t(51, TileColor::Blue, 10);

    // M1: [Red 9, Okey(Red 10), Red 11] (30)
    // M2: [Yellow 12, Blue 12, Black 12] (36)
    // M3: [Yellow 11, Yellow 12, Yellow 13] (36) -> sum 102
    // Red 12 fits BOTH M1 (ExtendRunHigh) AND M2 (ExtendSet)!
    let deal = InitialDeal {
        indicator: ind,
        starting_seat: Seat::South,
        hands: [
            vec![
                t(1, TileColor::Red, 9),
                okey_on_table,
                t(3, TileColor::Red, 11),
                t(4, TileColor::Yellow, 12),
                t(5, TileColor::Blue, 12),
                t(6, TileColor::Black, 12),
                t(7, TileColor::Yellow, 11),
                t(8, TileColor::Yellow, 12),
                t(9, TileColor::Yellow, 13),
                t(10, TileColor::Black, 1),
                t(11, TileColor::Black, 2), // kept on rack so round stays active
            ],
            // East (UNOPENED!) holds:
            // - Red 12 (TileId 20): playable on M1 (ExtendRunHigh) AND M2 (ExtendSet)!
            // - Red 10 (TileId 21): playable on M1 (SwapWildcard)!
            // - okey_in_hand (TileId 51): real Okey (non-winning -> +101)!
            // - Black 3 (TileId 22): completely safe!
            vec![
                t(20, TileColor::Red, 12),
                t(21, TileColor::Red, 10),
                okey_in_hand,
                t(22, TileColor::Black, 3),
            ],
            vec![t(30, TileColor::Black, 4)],
            vec![t(40, TileColor::Black, 5)],
        ],
    };
    let stock =
        Deck::from_tiles(vec![t(90, TileColor::Blue, 2), t(91, TileColor::Blue, 3)]).unwrap();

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

    // 1. Safe tile on East's rack
    let safe = check_discard_risk(&state, Seat::East, TileId(22)).unwrap();
    assert!(safe.is_safe);
    assert_eq!(safe.expected_penalty, 0);
    assert!(!safe.is_playable_on_table);
    assert!(safe.playable_targets.is_empty());
    assert!(!safe.is_real_okey_discard);
    assert!(!safe.would_finish_round);
    assert!(safe.reasons.is_empty());

    // 2. Multi-target işler taş (Red 12 fits M1 ExtendRunHigh AND M2 ExtendSet), single 101 penalty!
    let multi = check_discard_risk(&state, Seat::East, TileId(20)).unwrap();
    assert!(!multi.is_safe);
    assert_eq!(multi.expected_penalty, 101);
    assert!(multi.is_playable_on_table);
    assert!(!multi.is_real_okey_discard);
    assert!(!multi.would_finish_round);
    assert_eq!(
        multi.playable_targets,
        vec![
            LayOffTarget {
                meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunHigh,
            },
            LayOffTarget {
                meld_id: MeldId(2),
                placement: LayOffPlacement::ExtendSet,
            },
        ]
    );
    assert_eq!(
        multi.reasons,
        vec![
            DiscardRiskReason::PlayableOnTableMeld { meld_id: MeldId(1) },
            DiscardRiskReason::PlayableOnTableMeld { meld_id: MeldId(2) },
        ]
    );

    // 3. Wildcard-swap işler taş (Red 10 fits M1 SwapWildcard)
    let swap = check_discard_risk(&state, Seat::East, TileId(21)).unwrap();
    assert!(!swap.is_safe);
    assert_eq!(swap.expected_penalty, 101);
    assert_eq!(
        swap.playable_targets,
        vec![LayOffTarget {
            meld_id: MeldId(1),
            placement: LayOffPlacement::SwapWildcard,
        }]
    );

    // 4. Non-winning real Okey discard -> risky with DiscardingRealOkey & single 101 penalty
    let okey_risk = check_discard_risk(&state, Seat::East, okey_in_hand.id()).unwrap();
    assert!(!okey_risk.is_safe);
    assert_eq!(okey_risk.expected_penalty, 101);
    assert!(okey_risk.is_real_okey_discard);
    assert!(!okey_risk.would_finish_round);
    assert_eq!(
        okey_risk.reasons,
        vec![DiscardRiskReason::DiscardingRealOkey]
    );

    // 5. list_risky_discards highlights exactly the 3 risky tiles (excludes safe Black 3)
    let risky = list_risky_discards(&state, Seat::East);
    let risky_ids: Vec<TileId> = risky.iter().map(|r| r.tile_id).collect();
    assert_eq!(risky_ids, vec![TileId(20), TileId(21), okey_in_hand.id()]);

    // 6. Unknown tile returns TileNotFound
    assert_eq!(
        check_discard_risk(&state, Seat::East, TileId(99)),
        Err(Okey101Error::Rack(RackError::TileNotFound(TileId(99))))
    );
}

#[test]
fn move_guard_marks_winning_okey_and_winning_isler_discard_as_safe() {
    let engine = Okey101::new();
    let ind = indicator_blue_9();
    let real_okey = t(50, TileColor::Blue, 10);

    // South opens 105 leaving ONLY real_okey on rack -> discarding real_okey wins (safe!)
    let deal = InitialDeal {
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
                real_okey,
            ],
            vec![t(20, TileColor::Red, 1)],
            vec![t(30, TileColor::Yellow, 1)],
            vec![t(40, TileColor::Black, 1)],
        ],
    };
    let stock = Deck::from_tiles(vec![t(90, TileColor::Blue, 1)]).unwrap();
    let mut state = engine
        .start_round_from_deal(&Okey101Config::default(), deal, stock)
        .unwrap()
        .state;

    // Before opening, discarding real_okey is risky
    let before = check_discard_risk(&state, Seat::South, real_okey.id()).unwrap();
    assert!(!before.is_safe);
    assert!(!before.would_finish_round);
    assert_eq!(before.expected_penalty, 101);

    // Open series leaving only real_okey on South's rack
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

    // Now discarding real_okey wins the round -> SAFE bonus win!
    let after = check_discard_risk(&state, Seat::South, real_okey.id()).unwrap();
    assert!(after.is_safe);
    assert!(after.would_finish_round);
    assert!(after.is_real_okey_discard);
    assert_eq!(after.expected_penalty, 0);
    assert!(after.reasons.is_empty());
    assert!(list_risky_discards(&state, Seat::South).is_empty());
}
