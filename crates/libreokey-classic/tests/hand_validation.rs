//! Unit and randomized property-style tests for Klasik Okey 14-tile hand validation.

use std::collections::HashSet;

use libreokey_classic::{
    FinishKind, Meld, MeldKind, PAIRS_HAND_COUNT, TilePair, WINNING_HAND_SIZE, WinningHand,
    validate_pairs_hand, validate_standard_hand, validate_winning_hand,
};
use libreokey_core::{
    Deck, EffectiveTile, GameRng, Indicator, SeededRng, Tile, TileColor, TileFace, TileId,
    TileNumber,
};

fn num(n: u8) -> TileNumber {
    TileNumber::new(n).expect("valid tile number")
}

fn tile(id: u8, color: TileColor, number: u8) -> Tile {
    Tile::numbered(TileId(id), color, num(number))
}

fn face(color: TileColor, number: u8) -> TileFace {
    TileFace::new(color, num(number))
}

fn indicator(color: TileColor, number: u8) -> Indicator {
    Indicator::new(tile(250, color, number)).expect("numbered tile is valid indicator")
}

/// Independent verifier checking every Klasik Okey invariant on a returned standard partition.
fn assert_valid_standard_partition(input: &[Tile], ind: &Indicator, melds: &[Meld]) {
    assert_eq!(input.len(), WINNING_HAND_SIZE);
    let mut expected_ids: Vec<TileId> = input.iter().map(Tile::id).collect();
    expected_ids.sort_unstable();

    let mut actual_ids = Vec::with_capacity(WINNING_HAND_SIZE);
    for meld in melds {
        for mt in &meld.tiles {
            actual_ids.push(mt.tile.id());
            match ind.effective_tile(&mt.tile) {
                EffectiveTile::Fixed(fixed_face) => {
                    assert_eq!(
                        mt.resolved_face, fixed_face,
                        "fixed/false-okey tile {:?} resolved to wrong face {:?}",
                        mt.tile, mt.resolved_face
                    );
                }
                EffectiveTile::Wildcard => {}
            }
        }

        match meld.kind {
            MeldKind::Set => {
                assert!(
                    meld.tiles.len() == 3 || meld.tiles.len() == 4,
                    "set must have 3 or 4 tiles, got {}",
                    meld.tiles.len()
                );
                let number = meld.tiles[0].resolved_face.number;
                let mut colors = HashSet::new();
                for mt in &meld.tiles {
                    assert_eq!(mt.resolved_face.number, number, "set numbers must match");
                    assert!(
                        colors.insert(mt.resolved_face.color),
                        "set colors must be distinct"
                    );
                }
            }
            MeldKind::Run => {
                assert!(
                    (3..=13).contains(&meld.tiles.len()),
                    "run length must be in 3..=13, got {}",
                    meld.tiles.len()
                );
                let color = meld.tiles[0].resolved_face.color;
                let mut seen_numbers = HashSet::new();
                for (i, mt) in meld.tiles.iter().enumerate() {
                    assert_eq!(mt.resolved_face.color, color, "run colors must match");
                    let n = mt.resolved_face.number.value();
                    assert!(
                        seen_numbers.insert(n),
                        "duplicate number {n} in run {:?}",
                        meld.tiles
                    );
                    if i > 0 {
                        let prev = meld.tiles[i - 1].resolved_face.number.value();
                        if prev == 13 {
                            // Wrap-around 13 -> 1 is ONLY legal as the very last tile (forbids 13-1-2).
                            assert_eq!(n, 1, "after 13 only 1 is allowed");
                            assert_eq!(
                                i,
                                meld.tiles.len() - 1,
                                "13-1 wrap-around must terminate at 1 (13-1-2 is forbidden)"
                            );
                        } else {
                            assert_eq!(
                                n,
                                prev + 1,
                                "run numbers must be consecutive: {prev} -> {n}"
                            );
                        }
                    }
                }
            }
        }
    }

    actual_ids.sort_unstable();
    assert_eq!(
        actual_ids, expected_ids,
        "meld partition must use exact multiset of input tiles"
    );
}

/// Independent verifier checking every Klasik Okey invariant on a returned 7-pairs partition.
fn assert_valid_pairs_partition(
    input: &[Tile],
    ind: &Indicator,
    pairs: &[TilePair; PAIRS_HAND_COUNT],
) {
    assert_eq!(input.len(), WINNING_HAND_SIZE);
    let mut expected_ids: Vec<TileId> = input.iter().map(Tile::id).collect();
    expected_ids.sort_unstable();

    let mut actual_ids = Vec::with_capacity(WINNING_HAND_SIZE);
    for pair in pairs {
        let [a, b] = pair.tiles;
        actual_ids.push(a.id());
        actual_ids.push(b.id());

        match (ind.effective_tile(&a), ind.effective_tile(&b)) {
            (EffectiveTile::Fixed(fa), EffectiveTile::Fixed(fb)) => {
                assert_eq!(fa, fb, "fixed pair faces must match");
                assert_eq!(pair.resolved_face, Some(fa));
            }
            (EffectiveTile::Fixed(f), EffectiveTile::Wildcard)
            | (EffectiveTile::Wildcard, EffectiveTile::Fixed(f)) => {
                assert_eq!(pair.resolved_face, Some(f));
            }
            (EffectiveTile::Wildcard, EffectiveTile::Wildcard) => {
                assert_eq!(pair.resolved_face, None);
            }
        }
    }

    actual_ids.sort_unstable();
    assert_eq!(actual_ids, expected_ids);
}

#[test]
fn standard_hand_validates_sets_runs_and_12_13_1_wrap_around() {
    let ind = indicator(TileColor::Black, 9); // real okey is Black 10 (unused here)

    // 4-set (7s) + 3-run (Red 12-13-1 wrap) + 4-run (Blue 1-2-3-4) + 3-set (5s) = 14 tiles
    let hand = vec![
        tile(1, TileColor::Red, 7),
        tile(2, TileColor::Yellow, 7),
        tile(3, TileColor::Blue, 7),
        tile(4, TileColor::Black, 7),
        tile(5, TileColor::Red, 12),
        tile(6, TileColor::Red, 13),
        tile(7, TileColor::Red, 1),
        tile(8, TileColor::Blue, 1),
        tile(9, TileColor::Blue, 2),
        tile(10, TileColor::Blue, 3),
        tile(11, TileColor::Blue, 4),
        tile(12, TileColor::Red, 5),
        tile(13, TileColor::Yellow, 5),
        tile(14, TileColor::Blue, 5),
    ];

    let melds = validate_standard_hand(&hand, &ind).expect("hand must be valid");
    assert_valid_standard_partition(&hand, &ind, &melds);
}

#[test]
fn standard_hand_allows_long_wrap_around_and_split_double_ones() {
    let ind = indicator(TileColor::Black, 9);

    // Red 1..=11 (11 tiles) + Red 12-13-1 (3 tiles) = 14 tiles using both copies of Red 1
    let mut hand: Vec<Tile> = (1..=13).map(|n| tile(n, TileColor::Red, n)).collect();
    hand.push(tile(14, TileColor::Red, 1));

    let melds = validate_standard_hand(&hand, &ind).expect("1..=11 + 12-13-1 is valid");
    assert_valid_standard_partition(&hand, &ind, &melds);

    // Length-13 wrap-around run (2..=13 + 1) cannot stand alone with 14 tiles unless split;
    // test 11-tile wrap (4..=13 + 1) + 3-set (Yellow/Blue/Black 8) = 14 tiles.
    let mut wrap_hand: Vec<Tile> = (4..=13).map(|n| tile(n, TileColor::Red, n)).collect();
    wrap_hand.push(tile(20, TileColor::Red, 1));
    wrap_hand.push(tile(21, TileColor::Yellow, 8));
    wrap_hand.push(tile(22, TileColor::Blue, 8));
    wrap_hand.push(tile(23, TileColor::Black, 8));

    let melds = validate_standard_hand(&wrap_hand, &ind).expect("4..=13-1 + 3-set is valid");
    assert_valid_standard_partition(&wrap_hand, &ind, &melds);
}

#[test]
fn standard_hand_rejects_13_1_2_wrap_around_and_duplicate_numbers() {
    let ind = indicator(TileColor::Black, 9);

    // 13-1-2 wrap-around must be rejected
    let bad_wrap = vec![
        tile(1, TileColor::Red, 13),
        tile(2, TileColor::Red, 1),
        tile(3, TileColor::Red, 2),
        tile(4, TileColor::Yellow, 5),
        tile(5, TileColor::Blue, 5),
        tile(6, TileColor::Black, 5),
        tile(7, TileColor::Blue, 7),
        tile(8, TileColor::Blue, 8),
        tile(9, TileColor::Blue, 9),
        tile(10, TileColor::Blue, 10),
        tile(11, TileColor::Yellow, 10),
        tile(12, TileColor::Yellow, 11),
        tile(13, TileColor::Yellow, 12),
        tile(14, TileColor::Yellow, 13),
    ];
    assert!(validate_standard_hand(&bad_wrap, &ind).is_none());

    // 12-13-1-2 must also be rejected
    let bad_wrap_4 = vec![
        tile(1, TileColor::Red, 12),
        tile(2, TileColor::Red, 13),
        tile(3, TileColor::Red, 1),
        tile(4, TileColor::Red, 2),
        tile(5, TileColor::Yellow, 5),
        tile(6, TileColor::Blue, 5),
        tile(7, TileColor::Black, 5),
        tile(8, TileColor::Blue, 7),
        tile(9, TileColor::Blue, 8),
        tile(10, TileColor::Blue, 9),
        tile(11, TileColor::Yellow, 10),
        tile(12, TileColor::Yellow, 11),
        tile(13, TileColor::Yellow, 12),
        tile(14, TileColor::Yellow, 13),
    ];
    assert!(validate_standard_hand(&bad_wrap_4, &ind).is_none());

    // Red 1..=13 + duplicate Red 13 cannot be partitioned into valid runs
    let mut dup_13: Vec<Tile> = (1..=13).map(|n| tile(n, TileColor::Red, n)).collect();
    dup_13.push(tile(14, TileColor::Red, 13));
    assert!(validate_standard_hand(&dup_13, &ind).is_none());

    // Duplicate color in a set (Red 5, Red 5, Blue 5) must be rejected
    let dup_set_color = vec![
        tile(1, TileColor::Red, 5),
        tile(2, TileColor::Red, 5),
        tile(3, TileColor::Blue, 5),
        tile(4, TileColor::Yellow, 1),
        tile(5, TileColor::Yellow, 2),
        tile(6, TileColor::Yellow, 3),
        tile(7, TileColor::Blue, 7),
        tile(8, TileColor::Blue, 8),
        tile(9, TileColor::Blue, 9),
        tile(10, TileColor::Blue, 10),
        tile(11, TileColor::Black, 1),
        tile(12, TileColor::Black, 2),
        tile(13, TileColor::Black, 3),
        tile(14, TileColor::Black, 4),
    ];
    assert!(validate_standard_hand(&dup_set_color, &ind).is_none());

    // Wrong hand size (13 tiles) must be rejected
    assert!(validate_standard_hand(&bad_wrap[..13], &ind).is_none());
}

#[test]
fn standard_hand_handles_one_and_two_real_okeys_accurately() {
    // Indicator is Yellow 6 -> Real Okey is Yellow 7
    let ind = indicator(TileColor::Yellow, 6);
    let okey1 = tile(100, TileColor::Yellow, 7);
    let okey2 = tile(101, TileColor::Yellow, 7);

    // 1 wildcard completing 12-W-1 wrap-around run
    let hand_one_okey = vec![
        tile(1, TileColor::Red, 12),
        okey1,
        tile(2, TileColor::Red, 1),
        tile(3, TileColor::Blue, 4),
        tile(4, TileColor::Blue, 5),
        tile(5, TileColor::Blue, 6),
        tile(6, TileColor::Blue, 7),
        tile(7, TileColor::Red, 9),
        tile(8, TileColor::Yellow, 9),
        tile(9, TileColor::Black, 9),
        tile(10, TileColor::Black, 1),
        tile(11, TileColor::Black, 2),
        tile(12, TileColor::Black, 3),
        tile(13, TileColor::Black, 4),
    ];
    let melds = validate_standard_hand(&hand_one_okey, &ind).expect("12-W-1 must be valid");
    assert_valid_standard_partition(&hand_one_okey, &ind, &melds);

    // 1 wildcard STILL cannot make 13-W-2 valid!
    let illegal_13_w_2 = vec![
        tile(1, TileColor::Red, 13),
        okey1,
        tile(2, TileColor::Red, 2),
        tile(3, TileColor::Blue, 4),
        tile(4, TileColor::Blue, 5),
        tile(5, TileColor::Blue, 6),
        tile(6, TileColor::Blue, 7),
        tile(7, TileColor::Red, 9),
        tile(8, TileColor::Yellow, 9),
        tile(9, TileColor::Black, 9),
        tile(10, TileColor::Black, 1),
        tile(11, TileColor::Black, 2),
        tile(12, TileColor::Black, 3),
        tile(13, TileColor::Black, 4),
    ];
    assert!(validate_standard_hand(&illegal_13_w_2, &ind).is_none());

    // 2 wildcards in a single set (Red 11 + W + W) + normal melds
    let two_okeys_in_set = vec![
        tile(1, TileColor::Red, 11),
        okey1,
        okey2,
        tile(2, TileColor::Blue, 4),
        tile(3, TileColor::Blue, 5),
        tile(4, TileColor::Blue, 6),
        tile(5, TileColor::Blue, 7),
        tile(6, TileColor::Red, 9),
        tile(7, TileColor::Yellow, 9),
        tile(8, TileColor::Black, 9),
        tile(9, TileColor::Black, 1),
        tile(10, TileColor::Black, 2),
        tile(11, TileColor::Black, 3),
        tile(12, TileColor::Black, 4),
    ];
    let melds = validate_standard_hand(&two_okeys_in_set, &ind).expect("single + 2 okeys is valid");
    assert_valid_standard_partition(&two_okeys_in_set, &ind, &melds);

    // 2 wildcards split across two melds, one completing Red 13-1 wrap and one filling a 4-set
    let two_okeys_split = vec![
        tile(1, TileColor::Red, 13),
        tile(2, TileColor::Red, 1),
        okey1, // Red 12
        tile(3, TileColor::Red, 8),
        tile(4, TileColor::Blue, 8),
        tile(5, TileColor::Black, 8),
        okey2, // Yellow 8
        tile(6, TileColor::Yellow, 1),
        tile(7, TileColor::Yellow, 2),
        tile(8, TileColor::Yellow, 3),
        tile(9, TileColor::Yellow, 4),
        tile(10, TileColor::Black, 10),
        tile(11, TileColor::Black, 11),
        tile(12, TileColor::Black, 12),
    ];
    let melds = validate_standard_hand(&two_okeys_split, &ind).expect("split 2 okeys is valid");
    assert_valid_standard_partition(&two_okeys_split, &ind, &melds);
}

#[test]
fn standard_hand_treats_false_okeys_as_fixed_okey_face_including_13_to_1_wrap() {
    // Indicator is Black 13 -> Okey face is Black 1!
    let ind = indicator(TileColor::Black, 13);
    let false1 = Tile::false_okey(TileId(104));
    let false2 = Tile::false_okey(TileId(105));
    let real_okey = tile(100, TileColor::Black, 1);

    // false1 acts as Black 1 in 12-13-1; false2 acts as Black 1 in set {Black 1, Red 1, Blue 1}
    let valid_both_false = vec![
        tile(1, TileColor::Black, 12),
        tile(2, TileColor::Black, 13),
        false1,
        false2,
        tile(3, TileColor::Red, 1),
        tile(4, TileColor::Blue, 1),
        tile(5, TileColor::Yellow, 4),
        tile(6, TileColor::Yellow, 5),
        tile(7, TileColor::Yellow, 6),
        tile(8, TileColor::Yellow, 7),
        tile(9, TileColor::Red, 9),
        tile(10, TileColor::Yellow, 9),
        tile(11, TileColor::Blue, 9),
        tile(12, TileColor::Black, 9),
    ];
    let melds =
        validate_standard_hand(&valid_both_false, &ind).expect("false okeys act as Black 1");
    assert_valid_standard_partition(&valid_both_false, &ind, &melds);

    // False okey CANNOT act as an arbitrary wildcard (e.g. Yellow 8)
    let false_as_wildcard = vec![
        tile(1, TileColor::Yellow, 7),
        false1, // fixed Black 1, NOT Yellow 8!
        tile(2, TileColor::Yellow, 9),
        tile(3, TileColor::Blue, 4),
        tile(4, TileColor::Blue, 5),
        tile(5, TileColor::Blue, 6),
        tile(6, TileColor::Blue, 7),
        tile(7, TileColor::Red, 9),
        tile(8, TileColor::Yellow, 9),
        tile(9, TileColor::Black, 9),
        tile(10, TileColor::Red, 1),
        tile(11, TileColor::Red, 2),
        tile(12, TileColor::Red, 3),
        tile(13, TileColor::Red, 4),
    ];
    assert!(validate_standard_hand(&false_as_wildcard, &ind).is_none());

    // False okey (Black 1) + Real Okey (wildcard as Yellow 1) + Red 1 forms a valid set
    let false_plus_real = vec![
        false1,
        real_okey,
        tile(1, TileColor::Red, 1),
        tile(2, TileColor::Blue, 4),
        tile(3, TileColor::Blue, 5),
        tile(4, TileColor::Blue, 6),
        tile(5, TileColor::Blue, 7),
        tile(6, TileColor::Red, 9),
        tile(7, TileColor::Yellow, 9),
        tile(8, TileColor::Black, 9),
        tile(9, TileColor::Yellow, 10),
        tile(10, TileColor::Yellow, 11),
        tile(11, TileColor::Yellow, 12),
        tile(12, TileColor::Yellow, 13),
    ];
    let melds =
        validate_standard_hand(&false_plus_real, &ind).expect("false + real okey set valid");
    assert_valid_standard_partition(&false_plus_real, &ind, &melds);
}

#[test]
fn pairs_hand_handles_0_1_2_wildcards_false_okeys_and_dual_valid_hands() {
    // Indicator is Red 4 -> Real Okey is Red 5; False Okey has effective face Red 5
    let ind = indicator(TileColor::Red, 4);
    let okey1 = tile(100, TileColor::Red, 5);
    let okey2 = tile(101, TileColor::Red, 5);
    let false1 = Tile::false_okey(TileId(104));
    let false2 = Tile::false_okey(TileId(105));

    // 0 wildcards, including two false okeys pairing as Red 5
    let pairs_0w = vec![
        tile(1, TileColor::Red, 1),
        tile(2, TileColor::Red, 1),
        tile(3, TileColor::Blue, 3),
        tile(4, TileColor::Blue, 3),
        tile(5, TileColor::Yellow, 7),
        tile(6, TileColor::Yellow, 7),
        tile(7, TileColor::Black, 10),
        tile(8, TileColor::Black, 10),
        tile(9, TileColor::Black, 12),
        tile(10, TileColor::Black, 12),
        tile(11, TileColor::Red, 13),
        tile(12, TileColor::Red, 13),
        false1,
        false2,
    ];
    let res = validate_pairs_hand(&pairs_0w, &ind).expect("7 pairs with 2 false okeys is valid");
    assert_valid_pairs_partition(&pairs_0w, &ind, &res);

    // 1 wildcard pairing with 1 false okey
    let mut pairs_1w = pairs_0w.clone();
    pairs_1w[13] = okey1;
    let res = validate_pairs_hand(&pairs_1w, &ind).expect("false okey + real okey pair is valid");
    assert_valid_pairs_partition(&pairs_1w, &ind, &res);

    // 2 wildcards pairing with EACH OTHER on top of 6 pairs
    let mut pairs_2w_together = pairs_0w.clone();
    pairs_2w_together[12] = okey1;
    pairs_2w_together[13] = okey2;
    let res = validate_pairs_hand(&pairs_2w_together, &ind)
        .expect("6 pairs + 2 wildcards paired together is valid");
    assert_valid_pairs_partition(&pairs_2w_together, &ind, &res);
    assert!(res.iter().any(|p| p.resolved_face.is_none()));

    // 2 wildcards pairing with 2 distinct singletons
    let mut pairs_2w_split = pairs_0w.clone();
    pairs_2w_split[11] = okey1; // pairs with Red 13
    pairs_2w_split[13] = okey2; // pairs with false1 (Red 5)
    let res = validate_pairs_hand(&pairs_2w_split, &ind)
        .expect("5 pairs + 2 singletons + 2 wildcards is valid");
    assert_valid_pairs_partition(&pairs_2w_split, &ind, &res);

    // 1 wildcard cannot fix 3 singletons
    let mut invalid_pairs = pairs_0w.clone();
    invalid_pairs[1] = tile(20, TileColor::Blue, 9);
    invalid_pairs[3] = okey1;
    assert!(validate_pairs_hand(&invalid_pairs, &ind).is_none());

    // Hand that is valid BOTH as 7 pairs AND as standard runs (2x Red 1-2-3-4 + 2x Blue 5-6-7)
    let dual_hand = vec![
        tile(1, TileColor::Red, 1),
        tile(2, TileColor::Red, 1),
        tile(3, TileColor::Red, 2),
        tile(4, TileColor::Red, 2),
        tile(5, TileColor::Red, 3),
        tile(6, TileColor::Red, 3),
        tile(7, TileColor::Red, 4),
        tile(8, TileColor::Red, 4),
        tile(9, TileColor::Blue, 5),
        tile(10, TileColor::Blue, 5),
        tile(11, TileColor::Blue, 6),
        tile(12, TileColor::Blue, 6),
        tile(13, TileColor::Blue, 7),
        tile(14, TileColor::Blue, 7),
    ];
    assert!(validate_standard_hand(&dual_hand, &ind).is_some());
    assert!(validate_pairs_hand(&dual_hand, &ind).is_some());
    let winning = validate_winning_hand(&dual_hand, &ind).expect("dual hand must win");
    assert_eq!(winning.finish_kind(), FinishKind::Pairs);
    assert!(matches!(winning, WinningHand::Pairs(_)));
}

#[test]
fn property_generated_valid_standard_hands_always_validate_and_pass_verifier() {
    let mut rng = SeededRng::from_u64(0xC1A5_51C1);

    // All valid partition shapes of 14 into sizes >= 3
    const SHAPES: &[&[usize]] = &[
        &[3, 3, 3, 5],
        &[3, 3, 4, 4],
        &[3, 4, 7],
        &[3, 5, 6],
        &[4, 4, 6],
        &[4, 5, 5],
        &[3, 11],
        &[4, 10],
        &[5, 9],
        &[6, 8],
        &[7, 7],
    ];
    const RUN_SEQ: [u8; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 1];

    for trial in 0..500u64 {
        let ind_color = TileColor::ALL[rng.gen_range_u32(4) as usize];
        let ind_num = (rng.gen_range_u32(13) + 1) as u8;
        let ind = indicator(ind_color, ind_num);
        let okey_face = ind.okey_face();

        let shape = SHAPES[rng.gen_range_u32(SHAPES.len() as u32) as usize];
        let mut faces: Vec<TileFace> = Vec::with_capacity(14);
        let mut face_counts = [0u8; 52];

        let mut built_ok = true;
        for &len in shape {
            let mut placed = false;
            for _attempt in 0..50 {
                let candidate: Vec<TileFace> =
                    if (len == 3 || len == 4) && rng.gen_range_u32(2) == 0 {
                        let n = (rng.gen_range_u32(13) + 1) as u8;
                        let mut colors = TileColor::ALL.to_vec();
                        rng.shuffle(&mut colors);
                        colors[..len].iter().map(|&c| face(c, n)).collect()
                    } else {
                        let c = TileColor::ALL[rng.gen_range_u32(4) as usize];
                        let max_start = 14 - len;
                        let start = rng.gen_range_u32((max_start + 1) as u32) as usize;
                        RUN_SEQ[start..start + len]
                            .iter()
                            .map(|&n| face(c, n))
                            .collect()
                    };

                // Respect standard 106-tile deck multiplicity (max 2 copies of any face)
                let fits = candidate.iter().all(|f| {
                    let idx = (match f.color {
                        TileColor::Red => 0,
                        TileColor::Yellow => 1,
                        TileColor::Blue => 2,
                        TileColor::Black => 3,
                    }) * 13
                        + (f.number.value() as usize - 1);
                    face_counts[idx] < 2
                });
                if fits {
                    for f in candidate {
                        let idx = (match f.color {
                            TileColor::Red => 0,
                            TileColor::Yellow => 1,
                            TileColor::Blue => 2,
                            TileColor::Black => 3,
                        }) * 13
                            + (f.number.value() as usize - 1);
                        face_counts[idx] += 1;
                        faces.push(f);
                    }
                    placed = true;
                    break;
                }
            }
            if !placed {
                built_ok = false;
                break;
            }
        }
        if !built_ok {
            continue;
        }

        // Convert faces into physical tiles: any tile matching `okey_face` becomes a false okey
        // so it preserves that fixed face; then randomly substitute 0, 1, or 2 slots with real Okeys.
        let mut next_false_id = 104u8;
        let mut tiles: Vec<Tile> = faces
            .iter()
            .enumerate()
            .map(|(i, &f)| {
                if f == okey_face {
                    let id = TileId(next_false_id);
                    next_false_id += 1;
                    Tile::false_okey(id)
                } else {
                    Tile::numbered(TileId(i as u8), f.color, f.number)
                }
            })
            .collect();

        let wildcards_to_inject = rng.gen_range_u32(3) as usize; // 0, 1, or 2
        let mut positions: Vec<usize> = (0..14).collect();
        rng.shuffle(&mut positions);
        for (w, &pos) in positions.iter().take(wildcards_to_inject).enumerate() {
            tiles[pos] = Tile::numbered(TileId(200 + w as u8), okey_face.color, okey_face.number);
        }

        rng.shuffle(&mut tiles);

        let melds = validate_standard_hand(&tiles, &ind).unwrap_or_else(|| {
            panic!("trial {trial}: generated valid standard hand failed validation: {tiles:?}")
        });
        assert_valid_standard_partition(&tiles, &ind, &melds);
    }
}

#[test]
fn property_generated_valid_pairs_hands_always_validate_and_pass_verifier() {
    let mut rng = SeededRng::from_u64(0x9A1B_5777);

    for trial in 0..300u64 {
        let ind_color = TileColor::ALL[rng.gen_range_u32(4) as usize];
        let ind_num = (rng.gen_range_u32(13) + 1) as u8;
        let ind = indicator(ind_color, ind_num);
        let okey_face = ind.okey_face();

        let mut all_faces: Vec<TileFace> = Vec::with_capacity(52);
        for c in TileColor::ALL {
            for n in TileNumber::ALL {
                all_faces.push(TileFace::new(c, n));
            }
        }
        rng.shuffle(&mut all_faces);

        let mut tiles = Vec::with_capacity(14);
        let mut next_id = 0u8;
        for &f in &all_faces[..7] {
            for _ in 0..2 {
                if f == okey_face {
                    tiles.push(Tile::false_okey(TileId(next_id)));
                } else {
                    tiles.push(Tile::numbered(TileId(next_id), f.color, f.number));
                }
                next_id += 1;
            }
        }

        // Inject 0, 1, or 2 wildcards (either replacing 2 tiles of the same pair or 2 different pairs)
        let wildcards_to_inject = rng.gen_range_u32(3) as usize;
        if wildcards_to_inject == 1 {
            let idx = rng.gen_range_u32(14) as usize;
            tiles[idx] = Tile::numbered(TileId(200), okey_face.color, okey_face.number);
        } else if wildcards_to_inject == 2 {
            if rng.gen_range_u32(2) == 0 {
                // Replace a full pair with two wildcards
                let pair_idx = (rng.gen_range_u32(7) as usize) * 2;
                tiles[pair_idx] = Tile::numbered(TileId(200), okey_face.color, okey_face.number);
                tiles[pair_idx + 1] =
                    Tile::numbered(TileId(201), okey_face.color, okey_face.number);
            } else {
                // Replace one tile in two distinct pairs
                let p1 = (rng.gen_range_u32(7) as usize) * 2;
                let p2 = ((p1 / 2 + 1 + rng.gen_range_u32(6) as usize) % 7) * 2;
                tiles[p1] = Tile::numbered(TileId(200), okey_face.color, okey_face.number);
                tiles[p2] = Tile::numbered(TileId(201), okey_face.color, okey_face.number);
            }
        }

        rng.shuffle(&mut tiles);
        let pairs = validate_pairs_hand(&tiles, &ind).unwrap_or_else(|| {
            panic!("trial {trial}: generated valid pairs hand failed validation: {tiles:?}")
        });
        assert_valid_pairs_partition(&tiles, &ind, &pairs);
    }
}

#[test]
fn property_one_wildcard_solver_matches_exhaustive_52_face_oracle() {
    let mut rng = SeededRng::from_u64(0x0BAC_1E01);
    let ind = indicator(TileColor::Red, 12); // okey face is Red 13
    let okey_face = ind.okey_face();

    for trial in 0..200u64 {
        // Build a near-winning 13-tile fixed hand (4 random small chunks + random perturbations)
        // plus 1 real Okey wildcard, so both positive and negative cases occur frequently.
        let mut deck = Deck::standard_106();
        deck.shuffle(&mut rng);

        let mut hand: Vec<Tile> = Vec::with_capacity(14);
        // Take 12 tiles from a sorted subset of the deck (increasing overlap/near-melds)
        let mut pool: Vec<Tile> = deck
            .tiles()
            .iter()
            .copied()
            .filter(|t| !ind.is_real_okey(t))
            .collect();
        if trial % 2 == 0 {
            // Cluster around a narrow number band to trigger dense backtracking
            pool.retain(|t| match ind.effective_tile(t) {
                EffectiveTile::Fixed(f) => f.number.value() <= 6 || f.number.value() >= 11,
                EffectiveTile::Wildcard => false,
            });
        }
        rng.shuffle(&mut pool);
        hand.extend_from_slice(&pool[..13]);
        hand.push(Tile::numbered(
            TileId(220),
            okey_face.color,
            okey_face.number,
        ));

        let fast_result = validate_standard_hand(&hand, &ind);
        if let Some(ref melds) = fast_result {
            assert_valid_standard_partition(&hand, &ind, melds);
        }

        // Exhaustive oracle: replace the single wildcard with every one of the 52 fixed faces
        // and check whether 0-wildcard validation accepts any substitution.
        let mut oracle_valid = false;
        let mut substituted = hand.clone();
        'outer: for color in TileColor::ALL {
            for number in TileNumber::ALL {
                let candidate_face = TileFace::new(color, number);
                substituted[13] = if candidate_face == okey_face {
                    Tile::false_okey(TileId(220))
                } else {
                    Tile::numbered(TileId(220), color, number)
                };
                if validate_standard_hand(&substituted, &ind).is_some() {
                    oracle_valid = true;
                    break 'outer;
                }
            }
        }

        assert_eq!(
            fast_result.is_some(),
            oracle_valid,
            "trial {trial}: 1-wildcard solver disagreed with 52-face oracle for hand {hand:?}"
        );
    }
}

#[test]
fn property_random_dealt_hands_never_produce_invalid_partitions() {
    let mut rng = SeededRng::from_u64(0xDEAF_CAFE);

    for _ in 0..1000 {
        let mut deck = Deck::standard_106();
        deck.shuffle(&mut rng);
        let ind = deck.draw_indicator(&mut rng).expect("indicator");
        let hand = deck.draw_n(14).expect("14 tiles");

        if let Some(melds) = validate_standard_hand(&hand, &ind) {
            assert_valid_standard_partition(&hand, &ind, &melds);
        }
        if let Some(pairs) = validate_pairs_hand(&hand, &ind) {
            assert_valid_pairs_partition(&hand, &ind, &pairs);
        }
    }
}

#[test]
fn standard_hand_backtracks_when_greedy_set_would_break_run() {
    // Indicator is Black 9 -> Real Okey is Black 10
    let ind = indicator(TileColor::Black, 9);
    let okey = tile(100, TileColor::Black, 10);

    // Red 3-4-5-6-7-8 + Yellow 5 + Blue 5 + Okey (must complete Yellow/Blue/Black 5, NOT steal Red 5)
    // + Yellow 10-11-12-13 + Black 1-2-3? Wait: 6 + 3 + 5 = 14 tiles!
    let hand = vec![
        tile(1, TileColor::Red, 3),
        tile(2, TileColor::Red, 4),
        tile(3, TileColor::Red, 5),
        tile(4, TileColor::Red, 6),
        tile(5, TileColor::Red, 7),
        tile(6, TileColor::Red, 8),
        tile(7, TileColor::Yellow, 5),
        tile(8, TileColor::Blue, 5),
        okey,
        tile(9, TileColor::Yellow, 9),
        tile(10, TileColor::Yellow, 10),
        tile(11, TileColor::Yellow, 11),
        tile(12, TileColor::Yellow, 12),
        tile(13, TileColor::Yellow, 13),
    ];
    let melds = validate_standard_hand(&hand, &ind).expect("backtracking must preserve Red run");
    assert_valid_standard_partition(&hand, &ind, &melds);
}
