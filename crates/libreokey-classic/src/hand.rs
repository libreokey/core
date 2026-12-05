//! Exact 14-tile hand validation for Klasik (Düz) Okey.
//!
//! Supports both standard hands (partitioned into valid sets/per and runs/seri) and pairs hands
//! (Çifte — 7 valid pairs), accurately handling 0, 1, or 2 real Okey wildcards as well as false
//! okeys (sahte okey) acting as the real Okey's fixed face.

use std::collections::HashSet;

use libreokey_core::{EffectiveTile, Indicator, Tile, TileColor, TileFace, TileNumber};
use serde::{Deserialize, Serialize};

/// Expected number of tiles in a completed Klasik Okey winning hand (after discarding the 15th).
pub const WINNING_HAND_SIZE: usize = 14;

/// Number of pairs required for a Çifte (7 pairs) winning hand.
pub const PAIRS_HAND_COUNT: usize = 7;

/// Circular-tail number sequence encoding all legal Klasik Okey runs:
/// any slice of length `3..=13` is a valid run (`12-13-1` allowed, `13-1-2` forbidden, no repeats).
const RUN_NUMBERS: [u8; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 1];

/// Bitmasks of the 4 colors with popcount 3 or 4 representing valid set (per) color combinations.
const SET_COLOR_MASKS: [u8; 5] = [0b0111, 0b1011, 0b1101, 0b1110, 0b1111];

/// A physical tile inside a validated meld together with the effective face it fulfills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MeldTile {
    /// Physical tile from the player's hand.
    pub tile: Tile,
    /// Effective `(color, number)` face fulfilled by this tile (resolving wildcards and false okeys).
    pub resolved_face: TileFace,
}

/// Kind of valid meld in a standard Klasik Okey winning hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeldKind {
    /// Set (Per): 3 or 4 tiles of the same number and distinct colors.
    Set,
    /// Run (Seri): 3 to 13 consecutive tiles of the same color (`12-13-1` allowed, `13-1-2` forbidden).
    Run,
}

/// A validated meld (set or run) in a standard Klasik Okey hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meld {
    /// Whether this meld is a set (per) or a run (seri).
    pub kind: MeldKind,
    /// Ordered tiles forming this meld.
    pub tiles: Vec<MeldTile>,
}

/// A validated pair of two tiles sharing the same effective face in a Çifte (7 pairs) hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TilePair {
    /// The two physical tiles forming the pair.
    pub tiles: [Tile; 2],
    /// Shared effective face of the pair, or `None` when two real Okey wildcards pair with each other.
    pub resolved_face: Option<TileFace>,
}

/// How a winning Klasik Okey hand was formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishKind {
    /// Standard partition into valid sets (per) and runs (seri) (`1x` base multiplier).
    Standard,
    /// Seven valid pairs — Çifte (`2x` multiplier).
    Pairs,
}

/// Validated 14-tile winning hand partition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "groups", rename_all = "snake_case")]
pub enum WinningHand {
    /// Valid standard partition into sets and runs.
    Standard(Vec<Meld>),
    /// Valid Çifte partition into seven pairs.
    Pairs([TilePair; PAIRS_HAND_COUNT]),
}

impl WinningHand {
    /// Returns the [`FinishKind`] corresponding to this winning hand.
    pub const fn finish_kind(&self) -> FinishKind {
        match self {
            Self::Standard(_) => FinishKind::Standard,
            Self::Pairs(_) => FinishKind::Pairs,
        }
    }
}

#[inline]
const fn color_index(color: TileColor) -> usize {
    match color {
        TileColor::Red => 0,
        TileColor::Yellow => 1,
        TileColor::Blue => 2,
        TileColor::Black => 3,
    }
}

#[inline]
const fn face_index(face: TileFace) -> usize {
    color_index(face.color) * 13 + (face.number.value() as usize - 1)
}

#[inline]
const fn index_to_face(idx: usize) -> TileFace {
    TileFace::new(TileColor::ALL[idx / 13], TileNumber::ALL[idx % 13])
}

/// Validates whether `tiles` (must be 14 tiles) can be partitioned into valid Klasik Okey sets
/// (per) and runs (seri) under `indicator`.
///
/// Handles 0, 1, or 2 (or more) real Okey wildcards and resolves false okey tiles to
/// `indicator.okey_face()`. Supports wrap-around runs ending in `1` (e.g. `12-13-1`) while
/// rejecting illegal wrap-arounds (`13-1-2`) and duplicate numbers within a run.
///
/// Returns `Some(melds)` containing a valid partition of all 14 tiles, or `None` if no valid
/// standard partition exists.
pub fn validate_standard_hand(tiles: &[Tile], indicator: &Indicator) -> Option<Vec<Meld>> {
    if tiles.len() != WINNING_HAND_SIZE {
        return None;
    }

    let mut face_buckets: [Vec<Tile>; 52] = std::array::from_fn(|_| Vec::new());
    let mut counts = [0u8; 52];
    let mut wildcards = Vec::new();

    for &tile in tiles {
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                let idx = face_index(face);
                face_buckets[idx].push(tile);
                counts[idx] += 1;
            }
            EffectiveTile::Wildcard => {
                wildcards.push(tile);
            }
        }
    }

    let wildcards_count = u8::try_from(wildcards.len()).ok()?;
    let mut failed = HashSet::new();
    let mut chosen = Vec::new();

    if !solve_standard(
        &mut counts,
        wildcards_count,
        WINNING_HAND_SIZE,
        &mut failed,
        &mut chosen,
    ) {
        return None;
    }

    // Reconstruct physical tile assignments in the exact same order melds were chosen.
    let mut melds = Vec::with_capacity(chosen.len());
    for (kind, faces) in chosen {
        let mut meld_tiles = Vec::with_capacity(faces.len());
        for face in faces {
            let idx = face_index(face);
            let tile = face_buckets[idx]
                .pop()
                .or_else(|| wildcards.pop())
                .expect("validated partition must match exact input tile count");
            meld_tiles.push(MeldTile {
                tile,
                resolved_face: face,
            });
        }
        melds.push(Meld {
            kind,
            tiles: meld_tiles,
        });
    }

    debug_assert!(face_buckets.iter().all(Vec::is_empty));
    debug_assert!(wildcards.is_empty());

    Some(melds)
}

fn solve_standard(
    counts: &mut [u8; 52],
    wildcards_left: u8,
    remaining: usize,
    failed: &mut HashSet<([u8; 52], u8)>,
    out: &mut Vec<(MeldKind, Vec<TileFace>)>,
) -> bool {
    if remaining == 0 {
        return true;
    }
    if remaining < 3 {
        return false;
    }
    if remaining >= 6 && failed.contains(&(*counts, wildcards_left)) {
        return false;
    }

    let Some(first_idx) = counts.iter().position(|&c| c > 0) else {
        // Synthetic case where all remaining tiles are wildcards (`remaining >= 3`).
        return solve_all_wildcards(remaining, out);
    };

    let color_idx = first_idx / 13;
    let num_idx = first_idx % 13;
    let color = TileColor::ALL[color_idx];
    let number = TileNumber::ALL[num_idx];

    // 1. Try all valid sets (per) of size 3 or 4 containing `first_idx`.
    // By the Wildcard Swapping Lemma, whenever a fixed tile for a face in the candidate meld is
    // still available in `counts`, using it instead of spending a wildcard is without loss of
    // generality.
    let required_bit = 1u8 << color_idx;
    for mask in SET_COLOR_MASKS {
        if (mask & required_bit) == 0 {
            continue;
        }
        let size = mask.count_ones() as usize;
        if size > remaining {
            continue;
        }
        let rem_after = remaining - size;
        if rem_after == 1 || rem_after == 2 {
            continue;
        }

        let mut needed_wildcards = 0u8;
        let mut used_indices = [0usize; 4];
        let mut used_len = 0usize;
        for c in 0..4 {
            if (mask & (1u8 << c)) != 0 {
                let idx = c * 13 + num_idx;
                if counts[idx] > 0 {
                    used_indices[used_len] = idx;
                    used_len += 1;
                } else {
                    needed_wildcards += 1;
                }
            }
        }
        if needed_wildcards > wildcards_left {
            continue;
        }

        for &idx in &used_indices[..used_len] {
            counts[idx] -= 1;
        }
        let mut faces = Vec::with_capacity(size);
        for c in 0..4 {
            if (mask & (1u8 << c)) != 0 {
                faces.push(TileFace::new(TileColor::ALL[c], number));
            }
        }
        out.push((MeldKind::Set, faces));

        if solve_standard(
            counts,
            wildcards_left - needed_wildcards,
            rem_after,
            failed,
            out,
        ) {
            return true;
        }

        out.pop();
        for &idx in &used_indices[..used_len] {
            counts[idx] += 1;
        }
    }

    // 2. Try all valid runs (seri) of length 3..=13 containing `(color, number)`.
    // Number `1` may appear at index `0` (`1-2-3...`) or index `13` (`...12-13-1`).
    let positions: &[usize] = if num_idx == 0 { &[0, 13] } else { &[num_idx] };
    for &pos in positions {
        let min_start = pos.saturating_sub(12);
        for start in min_start..=pos {
            let min_end = (pos + 1).max(start + 3);
            let max_end = (start + 13).min(14);
            for end in min_end..=max_end {
                let len = end - start;
                if len > remaining {
                    continue;
                }
                let rem_after = remaining - len;
                if rem_after == 1 || rem_after == 2 {
                    continue;
                }

                let mut needed_wildcards = 0u8;
                let mut used_indices = [0usize; 13];
                let mut used_len = 0usize;
                for &n in &RUN_NUMBERS[start..end] {
                    let idx = color_idx * 13 + (n as usize - 1);
                    if counts[idx] > 0 {
                        used_indices[used_len] = idx;
                        used_len += 1;
                    } else {
                        needed_wildcards += 1;
                        if needed_wildcards > wildcards_left {
                            break;
                        }
                    }
                }
                if needed_wildcards > wildcards_left {
                    continue;
                }

                for &idx in &used_indices[..used_len] {
                    counts[idx] -= 1;
                }
                let faces = RUN_NUMBERS[start..end]
                    .iter()
                    .map(|&n| TileFace::new(color, TileNumber::ALL[n as usize - 1]))
                    .collect();
                out.push((MeldKind::Run, faces));

                if solve_standard(
                    counts,
                    wildcards_left - needed_wildcards,
                    rem_after,
                    failed,
                    out,
                ) {
                    return true;
                }

                out.pop();
                for &idx in &used_indices[..used_len] {
                    counts[idx] += 1;
                }
            }
        }
    }

    if remaining >= 6 {
        failed.insert((*counts, wildcards_left));
    }
    false
}

fn solve_all_wildcards(remaining: usize, out: &mut Vec<(MeldKind, Vec<TileFace>)>) -> bool {
    if remaining < 3 {
        return false;
    }
    let chunks: &[usize] = if remaining <= 13 {
        &[remaining]
    } else {
        // `remaining == 14` (only possible with 14 synthetic wildcards): split into 7 + 7.
        &[7, 7]
    };
    for &len in chunks {
        let faces = (0..len)
            .map(|i| TileFace::new(TileColor::Red, TileNumber::ALL[i]))
            .collect();
        out.push((MeldKind::Run, faces));
    }
    true
}

/// Validates whether `tiles` (must be 14 tiles) form a valid Çifte (7 pairs) winning hand under
/// `indicator`.
///
/// Two tiles form a valid pair if they share the same effective face (including false okeys
/// resolving to `indicator.okey_face()`), or if a real Okey wildcard pairs with any single tile
/// or with another real Okey wildcard.
///
/// Returns `Some([TilePair; 7])` when valid, or `None` otherwise.
pub fn validate_pairs_hand(
    tiles: &[Tile],
    indicator: &Indicator,
) -> Option<[TilePair; PAIRS_HAND_COUNT]> {
    if tiles.len() != WINNING_HAND_SIZE {
        return None;
    }

    let mut face_buckets: [Vec<Tile>; 52] = std::array::from_fn(|_| Vec::new());
    let mut wildcards = Vec::new();

    for &tile in tiles {
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                face_buckets[face_index(face)].push(tile);
            }
            EffectiveTile::Wildcard => {
                wildcards.push(tile);
            }
        }
    }

    let mut pairs = Vec::with_capacity(PAIRS_HAND_COUNT);
    let mut singletons = Vec::new();

    for (idx, bucket) in face_buckets.iter_mut().enumerate() {
        let face = index_to_face(idx);
        while bucket.len() >= 2 {
            let b = bucket.pop().expect("len >= 2");
            let a = bucket.pop().expect("len >= 1");
            pairs.push(TilePair {
                tiles: [a, b],
                resolved_face: Some(face),
            });
        }
        if let Some(single) = bucket.pop() {
            singletons.push((face, single));
        }
    }

    if wildcards.len() < singletons.len() {
        return None;
    }

    for (face, tile) in singletons {
        let wildcard = wildcards
            .pop()
            .expect("wildcard count checked >= singletons");
        pairs.push(TilePair {
            tiles: [tile, wildcard],
            resolved_face: Some(face),
        });
    }

    // Remaining wildcards must be even because total tiles is 14.
    if !wildcards.len().is_multiple_of(2) {
        return None;
    }
    while wildcards.len() >= 2 {
        let b = wildcards.pop().expect("len >= 2");
        let a = wildcards.pop().expect("len >= 1");
        pairs.push(TilePair {
            tiles: [a, b],
            resolved_face: None,
        });
    }

    pairs.try_into().ok()
}

/// Validates a 14-tile hand for Klasik Okey, checking Çifte (7 pairs) first because it yields the
/// higher `2x` score multiplier, and falling back to standard sets/runs validation.
pub fn validate_winning_hand(tiles: &[Tile], indicator: &Indicator) -> Option<WinningHand> {
    if let Some(pairs) = validate_pairs_hand(tiles, indicator) {
        return Some(WinningHand::Pairs(pairs));
    }
    validate_standard_hand(tiles, indicator).map(WinningHand::Standard)
}
