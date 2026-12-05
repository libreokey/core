//! Hand-structure evaluation and meld/pair partitioning for Klasik Okey and 101 Okey.
//!
//! All functions operate purely on a player's own rack tiles, the public [`Indicator`], and
//! optional public [`VisibleTileTracker`] statistics — never accessing hidden game state.

use libreokey_101::{validate_meld, validate_pair};
use libreokey_classic::{WinningHand, validate_winning_hand};
use libreokey_core::{EffectiveTile, Indicator, Tile, TileColor, TileId};

use crate::tile_counting::{VisibleTileTracker, face_index};

/// Circular-tail number sequence for Klasik Okey runs (`12-13-1` allowed, `13-1-2` forbidden).
const CLASSIC_RUN_NUMBERS: [u8; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 1];

/// Bitmasks of the 4 colors with popcount 3 or 4 representing valid set (`per`) color combinations.
const SET_COLOR_MASKS: [u8; 5] = [0b0111, 0b1011, 0b1101, 0b1110, 0b1111];

/// Maximum recursive branch expansions for Klasik hand evaluation (keeps latency sub-millisecond).
const CLASSIC_EVAL_NODE_LIMIT: usize = 1_500;

/// Maximum recursive branch expansions for full 101 Okey series partitioning.
const OKEY101_SEARCH_NODE_LIMIT: usize = 8_000;

/// Tighter node budget when scoring 20+ discard candidates for 101 Okey hand potential.
const OKEY101_EVAL_NODE_LIMIT: usize = 500;

/// Result of evaluating a Klasik Okey hand (typically 14 tiles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClassicHandEval {
    /// Unified hand strength score (`max(standard_score, pairs_score)` or winning bonus).
    pub total_score: i32,
    /// Hand strength when played as Standard (sets and runs).
    pub standard_score: i32,
    /// Hand strength when played as Çifte (7 pairs).
    pub pairs_score: i32,
    /// Maximum tiles placed into valid standard melds.
    pub melded_tiles: usize,
    /// Number of valid pairs achievable (including wildcards).
    pub pair_count: usize,
    /// Whether this 14-tile hand is already a legal winning hand.
    pub is_winning: bool,
}

/// Evaluates the strength of a Klasik Okey hand (14 tiles when evaluating post-discard states).
///
/// When `tracker` is `Some`, proto-melds and pair waits are weighted by publicly live outs
/// (`Hard` difficulty). When `None`, uniform weights are used (`Medium` difficulty).
pub(crate) fn evaluate_classic_hand(
    tiles: &[Tile],
    indicator: &Indicator,
    tracker: Option<&VisibleTileTracker>,
) -> ClassicHandEval {
    if tiles.len() == libreokey_classic::WINNING_HAND_SIZE
        && let Some(winning) = validate_winning_hand(tiles, indicator)
    {
        let (total_score, standard_score, pairs_score, pair_count) = match winning {
            WinningHand::Pairs(_) => (100_000, 0, 100_000, 7),
            WinningHand::Standard(_) => (90_000, 90_000, 0, 0),
        };
        return ClassicHandEval {
            total_score,
            standard_score,
            pairs_score,
            melded_tiles: 14,
            pair_count,
            is_winning: true,
        };
    }

    let mut counts = [0u8; 52];
    let mut wildcards: u8 = 0;
    let mut fixed_count: usize = 0;

    for &tile in tiles {
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                counts[face_index(face)] += 1;
                fixed_count += 1;
            }
            EffectiveTile::Wildcard => {
                wildcards = wildcards.saturating_add(1);
            }
        }
    }

    // 1. Standard hand search (runs of length 3..=5 + sets of size 3..=4).
    let mut best_standard = i32::MIN;
    let mut best_melded = 0usize;
    let mut deadwood = Vec::with_capacity(tiles.len());
    let mut nodes = 0usize;

    search_classic_standard(
        &mut counts,
        wildcards,
        fixed_count,
        0,
        0,
        &mut deadwood,
        tracker,
        &mut nodes,
        &mut best_standard,
        &mut best_melded,
    );

    if best_standard == i32::MIN {
        best_standard = score_classic_deadwood(&[], wildcards, tracker);
    }

    // 2. Çifte (7 pairs) evaluation.
    let (pairs_score, pair_count) = evaluate_classic_pairs(&counts, wildcards, tracker);

    ClassicHandEval {
        total_score: best_standard.max(pairs_score),
        standard_score: best_standard,
        pairs_score,
        melded_tiles: best_melded,
        pair_count,
        is_winning: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn search_classic_standard(
    counts: &mut [u8; 52],
    wildcards_left: u8,
    remaining_fixed: usize,
    melded_tiles: usize,
    meld_score: i32,
    deadwood: &mut Vec<usize>,
    tracker: Option<&VisibleTileTracker>,
    nodes: &mut usize,
    best_score: &mut i32,
    best_melded: &mut usize,
) {
    if *nodes >= CLASSIC_EVAL_NODE_LIMIT {
        return;
    }
    *nodes += 1;

    // Optimistic upper bound: every remaining fixed tile melds (+100) plus wildcards (+135 each)
    // plus generous proto-meld headroom for deadwood.
    let upper_bound = meld_score
        + (remaining_fixed as i32) * 100
        + i32::from(wildcards_left) * 135
        + (deadwood.len() as i32) * 35;
    if upper_bound <= *best_score {
        return;
    }

    let Some(first_idx) = counts.iter().position(|&c| c > 0) else {
        let leaf_score = meld_score + score_classic_deadwood(deadwood, wildcards_left, tracker);
        if leaf_score > *best_score {
            *best_score = leaf_score;
            *best_melded = melded_tiles;
        }
        return;
    };

    let color_idx = first_idx / 13;
    let num_idx = first_idx % 13;
    let required_bit = 1u8 << color_idx;

    // Branch A: Try all valid sets (size 3 or 4) containing `first_idx`.
    for mask in SET_COLOR_MASKS {
        if (mask & required_bit) == 0 {
            continue;
        }
        let size = mask.count_ones() as usize;
        let mut needed_w = 0u8;
        let mut used = [0usize; 4];
        let mut used_len = 0usize;

        for c in 0..4 {
            if (mask & (1u8 << c)) != 0 {
                let idx = c * 13 + num_idx;
                if counts[idx] > 0 {
                    used[used_len] = idx;
                    used_len += 1;
                } else {
                    needed_w += 1;
                }
            }
        }
        if needed_w > wildcards_left || used_len == 0 {
            continue;
        }
        if needed_w >= 2 && size > 3 {
            continue;
        }

        for &idx in &used[..used_len] {
            counts[idx] -= 1;
        }
        let added_score = (used_len as i32) * 100 + i32::from(needed_w) * 90;
        search_classic_standard(
            counts,
            wildcards_left - needed_w,
            remaining_fixed - used_len,
            melded_tiles + size,
            meld_score + added_score,
            deadwood,
            tracker,
            nodes,
            best_score,
            best_melded,
        );
        for &idx in &used[..used_len] {
            counts[idx] += 1;
        }
    }

    // Branch B: Try all valid runs of length 3..=5 containing `first_idx`.
    // Every run of length >= 6 decomposes into lengths 3, 4, and 5 without losing melded tiles.
    let positions: &[usize] = if num_idx == 0 { &[0, 13] } else { &[num_idx] };
    for &pos in positions {
        for len in 3..=5usize {
            let min_start = pos.saturating_sub(len - 1);
            let max_start = pos.min(14 - len);
            for start in min_start..=max_start {
                let mut needed_w = 0u8;
                let mut used = [0usize; 5];
                let mut used_len = 0usize;
                for &n in &CLASSIC_RUN_NUMBERS[start..start + len] {
                    let idx = color_idx * 13 + (n as usize - 1);
                    if counts[idx] > 0 {
                        used[used_len] = idx;
                        used_len += 1;
                    } else {
                        needed_w += 1;
                        if needed_w > wildcards_left {
                            break;
                        }
                    }
                }
                if needed_w > wildcards_left || used_len == 0 {
                    continue;
                }
                if needed_w >= 2 && len > 3 {
                    continue;
                }

                for &idx in &used[..used_len] {
                    counts[idx] -= 1;
                }
                let added_score = (used_len as i32) * 100 + i32::from(needed_w) * 90;
                search_classic_standard(
                    counts,
                    wildcards_left - needed_w,
                    remaining_fixed - used_len,
                    melded_tiles + len,
                    meld_score + added_score,
                    deadwood,
                    tracker,
                    nodes,
                    best_score,
                    best_melded,
                );
                for &idx in &used[..used_len] {
                    counts[idx] += 1;
                }
            }
        }
    }

    // Branch C: Leave one copy of `first_idx` unmelded (as deadwood / proto-meld material).
    counts[first_idx] -= 1;
    deadwood.push(first_idx);
    search_classic_standard(
        counts,
        wildcards_left,
        remaining_fixed - 1,
        melded_tiles,
        meld_score,
        deadwood,
        tracker,
        nodes,
        best_score,
        best_melded,
    );
    deadwood.pop();
    counts[first_idx] += 1;
}

fn score_classic_deadwood(
    deadwood: &[usize],
    wildcards_left: u8,
    tracker: Option<&VisibleTileTracker>,
) -> i32 {
    // Unused wildcards retain strong flexibility (and enable 2x winning Okey discards).
    let mut score = i32::from(wildcards_left) * 130;

    let n = deadwood.len();
    let mut pairs: Vec<(i32, usize, usize)> = Vec::new();

    for (i, &a) in deadwood.iter().enumerate() {
        let ca = a / 13;
        let na = (a % 13) as u8 + 1;
        for (j, &b) in deadwood.iter().enumerate().skip(i + 1) {
            let cb = b / 13;
            let nb = (b % 13) as u8 + 1;

            if ca == cb {
                let (lo, hi) = if na <= nb { (na, nb) } else { (nb, na) };
                if hi == lo + 1 {
                    let s = match tracker {
                        Some(t) => {
                            let outs = t.live_outs_for_run_pair(TileColor::ALL[ca], lo, hi, true);
                            if outs == 0 {
                                2
                            } else {
                                12 + i32::from(outs) * 11
                            }
                        }
                        None => {
                            if lo == 1 {
                                30
                            } else {
                                44
                            }
                        }
                    };
                    pairs.push((s, i, j));
                } else if hi == lo + 2 {
                    let s = match tracker {
                        Some(t) => {
                            let outs = t.live_outs_for_run_pair(TileColor::ALL[ca], lo, hi, true);
                            if outs == 0 {
                                1
                            } else {
                                8 + i32::from(outs) * 12
                            }
                        }
                        None => 24,
                    };
                    pairs.push((s, i, j));
                } else if lo == 1 && (hi == 13 || hi == 12) {
                    let s = match tracker {
                        Some(t) => {
                            let outs = t.live_outs_for_run_pair(TileColor::ALL[ca], lo, hi, true);
                            if outs == 0 {
                                1
                            } else {
                                8 + i32::from(outs) * 11
                            }
                        }
                        None => 22,
                    };
                    pairs.push((s, i, j));
                }
            } else if na == nb {
                let s = match tracker {
                    Some(t) => {
                        let outs = t.live_outs_for_set_pair(ca, cb, (na - 1) as usize);
                        if outs == 0 {
                            2
                        } else {
                            10 + i32::from(outs) * 10
                        }
                    }
                    None => 40,
                };
                pairs.push((s, i, j));
            }
        }
    }

    pairs.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut used = vec![false; n];
    for (pair_score, i, j) in pairs {
        if !used[i] && !used[j] {
            used[i] = true;
            used[j] = true;
            score += pair_score;
        }
    }

    for (i, &idx) in deadwood.iter().enumerate() {
        if used[i] {
            continue;
        }
        let num = (idx % 13) as u8 + 1;
        let base = if (4..=10).contains(&num) {
            4
        } else if num == 1 || num == 13 {
            0
        } else {
            2
        };
        let live_bonus = match tracker {
            Some(t) => {
                let c_base = (idx / 13) * 13;
                let mut adj_outs = 0i32;
                if num > 1 {
                    adj_outs += i32::from(t.remaining_fixed_idx(c_base + (num as usize - 2)));
                } else {
                    adj_outs += i32::from(t.remaining_fixed_idx(c_base + 12));
                }
                if num < 13 {
                    adj_outs += i32::from(t.remaining_fixed_idx(c_base + (num as usize)));
                } else {
                    adj_outs += i32::from(t.remaining_fixed_idx(c_base));
                }
                adj_outs
            }
            None => 0,
        };
        score += base + live_bonus;
    }

    score
}

fn evaluate_classic_pairs(
    counts: &[u8; 52],
    wildcards: u8,
    tracker: Option<&VisibleTileTracker>,
) -> (i32, usize) {
    let mut exact_pairs = 0usize;
    let mut singletons = Vec::new();

    for (idx, &c) in counts.iter().enumerate() {
        exact_pairs += (c / 2) as usize;
        if c % 2 == 1 {
            singletons.push(idx);
        }
    }

    let wc = wildcards as usize;
    let wc_paired_with_singletons = wc.min(singletons.len());
    let wc_left = wc - wc_paired_with_singletons;
    let wc_pairs = wc_left / 2;
    let total_pairs = exact_pairs + wc_paired_with_singletons + wc_pairs;

    let mut score = (exact_pairs as i32) * 175
        + ((wc_paired_with_singletons + wc_pairs) as i32) * 150
        + ((wc_left % 2) as i32) * 130;

    if total_pairs >= 6 {
        score += 280;
    } else if total_pairs == 5 {
        score += 120;
    }

    if let Some(t) = tracker {
        let mut live_singletons: Vec<i32> = singletons
            .iter()
            .map(|&idx| {
                if t.remaining_fixed_idx(idx) > 0 {
                    18
                } else {
                    -14
                }
            })
            .collect();
        live_singletons.sort_unstable();
        for &val in live_singletons.iter().skip(wc_paired_with_singletons) {
            score += val;
        }
    }

    (score, total_pairs)
}

/// A validated candidate `OpenSeries` plan for 101 Okey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeriesPlan {
    /// Disjoint valid meld groups (each validated via [`libreokey_101::validate_meld`]).
    pub melds: Vec<Vec<TileId>>,
    /// Exact sum of `ValidatedMeld::points` across all groups.
    pub total_points: u16,
    /// Total number of tiles removed from the rack.
    pub total_tiles: usize,
    /// `true` if `required_tile` was specified and is included in `melds`.
    pub uses_required_tile: bool,
}

/// A validated candidate `OpenPairs` plan for 101 Okey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PairsPlan {
    /// Disjoint valid pairs (each validated via [`libreokey_101::validate_pair`]).
    pub pairs: Vec<[TileId; 2]>,
    /// `true` if `required_tile` was specified and is included in `pairs`.
    pub uses_required_tile: bool,
}

/// Finds a high-scoring valid `OpenSeries` plan from `tiles` meeting `min_points` and (if given)
/// strictly containing `required_tile`.
///
/// When `preserve_winning_okey_discard` is `true` and reserving 1 real Okey leaves only that single
/// real Okey on the rack while still satisfying `min_points` and `required_tile`, the reserved plan
/// is preferred so the player can discard the real Okey for a `2x`/`4x` bonus win.
pub(crate) fn find_best_series_plan(
    tiles: &[Tile],
    indicator: &Indicator,
    required_tile: Option<TileId>,
    min_points: u16,
    preserve_winning_okey_discard: bool,
) -> Option<SeriesPlan> {
    if tiles.len() < 3 {
        return None;
    }

    if preserve_winning_okey_discard {
        let real_okey_to_hold = tiles
            .iter()
            .copied()
            .find(|t| indicator.is_real_okey(t) && Some(t.id()) != required_tile);
        if let Some(held_okey) = real_okey_to_hold {
            let remaining: Vec<Tile> = tiles
                .iter()
                .copied()
                .filter(|t| t.id() != held_okey.id())
                .collect();
            if let Some(reserved_plan) = solve_series_plan_inner(
                &remaining,
                indicator,
                required_tile,
                min_points,
                OKEY101_SEARCH_NODE_LIMIT,
            ) && reserved_plan.total_tiles == remaining.len()
            {
                return Some(reserved_plan);
            }
        }
    }

    solve_series_plan_inner(
        tiles,
        indicator,
        required_tile,
        min_points,
        OKEY101_SEARCH_NODE_LIMIT,
    )
}

/// Fast point-only series upper estimator used when scoring 20+ discard candidates in 101 Okey.
fn best_series_points_fast(counts: &mut [u8; 52], wildcards: u8, fixed_sum: u16) -> u16 {
    let mut current = Vec::new();
    let mut best_groups = None;
    let mut best_points = 0u16;
    let mut best_tiles = 0usize;
    let mut nodes = 0usize;

    let mut ctx = SeriesSearchCtx {
        required_face: None,
        required_is_wildcard: false,
        initial_wildcards: wildcards,
        min_points: 1,
        node_limit: OKEY101_EVAL_NODE_LIMIT,
        nodes: &mut nodes,
        best_points: &mut best_points,
        best_tiles: &mut best_tiles,
        best_groups: &mut best_groups,
    };

    search_101_series(
        counts,
        wildcards,
        fixed_sum,
        0,
        0,
        false,
        &mut current,
        &mut ctx,
    );

    best_points
}

fn solve_series_plan_inner(
    tiles: &[Tile],
    indicator: &Indicator,
    required_tile: Option<TileId>,
    min_points: u16,
    node_limit: usize,
) -> Option<SeriesPlan> {
    let mut face_buckets: [Vec<Tile>; 52] = std::array::from_fn(|_| Vec::new());
    let mut counts = [0u8; 52];
    let mut wildcards: Vec<Tile> = Vec::new();
    let mut required_face: Option<usize> = None;
    let mut required_is_wildcard = false;

    for &tile in tiles {
        let is_req = Some(tile.id()) == required_tile;
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                let idx = face_index(face);
                face_buckets[idx].push(tile);
                counts[idx] += 1;
                if is_req {
                    required_face = Some(idx);
                }
            }
            EffectiveTile::Wildcard => {
                wildcards.push(tile);
                if is_req {
                    required_is_wildcard = true;
                }
            }
        }
    }

    if required_tile.is_some() && required_face.is_none() && !required_is_wildcard {
        return None;
    }

    // Ensure `required_tile` sits at the end of its bucket so `.pop()` consumes it first.
    if let Some(req_id) = required_tile {
        if let Some(idx) = required_face
            && let Some(pos) = face_buckets[idx].iter().position(|t| t.id() == req_id)
        {
            let last = face_buckets[idx].len() - 1;
            face_buckets[idx].swap(pos, last);
        } else if required_is_wildcard
            && let Some(pos) = wildcards.iter().position(|t| t.id() == req_id)
        {
            let last = wildcards.len() - 1;
            wildcards.swap(pos, last);
        }
    }

    let initial_wildcards = u8::try_from(wildcards.len()).unwrap_or(u8::MAX);
    let remaining_fixed_sum: u16 = counts
        .iter()
        .enumerate()
        .map(|(idx, &c)| u16::from(c) * u16::from((idx % 13) as u8 + 1))
        .sum();

    let mut current: Vec<MeldChoice> = Vec::new();
    let mut best_groups: Option<Vec<MeldChoice>> = None;
    let mut best_points: u16 = 0;
    let mut best_tiles: usize = 0;
    let mut nodes: usize = 0;

    let mut ctx = SeriesSearchCtx {
        required_face,
        required_is_wildcard,
        initial_wildcards,
        min_points,
        node_limit,
        nodes: &mut nodes,
        best_points: &mut best_points,
        best_tiles: &mut best_tiles,
        best_groups: &mut best_groups,
    };

    search_101_series(
        &mut counts,
        initial_wildcards,
        remaining_fixed_sum,
        0,
        0,
        false,
        &mut current,
        &mut ctx,
    );

    let chosen = best_groups?;

    // Reconstruct concrete TileId groups and verify every meld via `libreokey_101::validate_meld`.
    let mut melds: Vec<Vec<TileId>> = Vec::with_capacity(chosen.len());
    let mut total_points: u16 = 0;
    let mut total_tiles: usize = 0;
    let mut uses_req = false;

    for choice in chosen {
        let mut group_tiles = Vec::with_capacity(choice.len);
        for &idx in &choice.fixed_indices[..choice.fixed_len] {
            let tile = face_buckets[idx].pop()?;
            if Some(tile.id()) == required_tile {
                uses_req = true;
            }
            group_tiles.push(tile);
        }
        for _ in 0..choice.wildcards_used {
            let wc = wildcards.pop()?;
            if Some(wc.id()) == required_tile {
                uses_req = true;
            }
            group_tiles.push(wc);
        }
        let validated = validate_meld(&group_tiles, indicator).ok()?;
        total_points = total_points.saturating_add(validated.points);
        total_tiles += group_tiles.len();
        melds.push(group_tiles.into_iter().map(|t| t.id()).collect());
    }

    if melds.is_empty() || total_points < min_points {
        return None;
    }
    if required_tile.is_some() && !uses_req {
        return None;
    }

    Some(SeriesPlan {
        melds,
        total_points,
        total_tiles,
        uses_required_tile: uses_req,
    })
}

#[derive(Debug, Clone, Copy)]
struct MeldChoice {
    fixed_indices: [usize; 5],
    fixed_len: usize,
    wildcards_used: u8,
    len: usize,
}

struct SeriesSearchCtx<'a> {
    required_face: Option<usize>,
    required_is_wildcard: bool,
    initial_wildcards: u8,
    min_points: u16,
    node_limit: usize,
    nodes: &'a mut usize,
    best_points: &'a mut u16,
    best_tiles: &'a mut usize,
    best_groups: &'a mut Option<Vec<MeldChoice>>,
}

#[allow(clippy::too_many_arguments)]
fn search_101_series(
    counts: &mut [u8; 52],
    wildcards_left: u8,
    remaining_fixed_sum: u16,
    current_points: u16,
    current_tiles: usize,
    used_required_face: bool,
    current: &mut Vec<MeldChoice>,
    ctx: &mut SeriesSearchCtx<'_>,
) {
    if *ctx.nodes >= ctx.node_limit {
        return;
    }
    *ctx.nodes += 1;

    if let Some(req_idx) = ctx.required_face
        && !used_required_face
        && counts[req_idx] == 0
    {
        return;
    }

    let max_possible = current_points
        .saturating_add(remaining_fixed_sum)
        .saturating_add(u16::from(wildcards_left) * 13);

    if max_possible < ctx.min_points {
        return;
    }
    if ctx.best_groups.is_some() && max_possible < *ctx.best_points {
        return;
    }

    let req_ok = if ctx.required_face.is_some() {
        used_required_face
    } else if ctx.required_is_wildcard {
        wildcards_left < ctx.initial_wildcards
    } else {
        true
    };

    if !current.is_empty() && req_ok && current_points >= ctx.min_points {
        let is_better = match ctx.best_groups {
            None => true,
            Some(_) => {
                current_points > *ctx.best_points
                    || (current_points == *ctx.best_points && current_tiles > *ctx.best_tiles)
            }
        };
        if is_better {
            *ctx.best_points = current_points;
            *ctx.best_tiles = current_tiles;
            *ctx.best_groups = Some(current.clone());
        }
    }

    let Some(pivot_idx) = highest_nonzero_face(counts) else {
        return;
    };

    let color_idx = pivot_idx / 13;
    let num_idx = pivot_idx % 13;
    let num_val = (num_idx as u8) + 1;
    let required_bit = 1u8 << color_idx;

    // 1. Try sets (size 4 then size 3) containing `pivot_idx`.
    for &mask in SET_COLOR_MASKS.iter().rev() {
        if (mask & required_bit) == 0 {
            continue;
        }
        let size = mask.count_ones() as usize;
        let mut needed_w = 0u8;
        let mut used = [0usize; 5];
        let mut used_len = 0usize;
        let mut used_sum = 0u16;
        let mut hits_req = used_required_face;

        for c in 0..4 {
            if (mask & (1u8 << c)) != 0 {
                let idx = c * 13 + num_idx;
                if counts[idx] > 0 {
                    used[used_len] = idx;
                    used_len += 1;
                    used_sum += u16::from(num_val);
                    if Some(idx) == ctx.required_face {
                        hits_req = true;
                    }
                } else {
                    needed_w += 1;
                }
            }
        }

        if needed_w > wildcards_left || used_len == 0 {
            continue;
        }
        if needed_w >= 2 && size > 3 {
            continue;
        }

        let meld_points = u16::from(num_val) * (size as u16);
        for &idx in &used[..used_len] {
            counts[idx] -= 1;
        }
        current.push(MeldChoice {
            fixed_indices: used,
            fixed_len: used_len,
            wildcards_used: needed_w,
            len: size,
        });

        search_101_series(
            counts,
            wildcards_left - needed_w,
            remaining_fixed_sum - used_sum,
            current_points + meld_points,
            current_tiles + size,
            hits_req,
            current,
            ctx,
        );

        current.pop();
        for &idx in &used[..used_len] {
            counts[idx] += 1;
        }
    }

    // 2. Try linear 101 runs (length 5 down to 3, strictly within 1..=13) containing `pivot_idx`.
    for len in (3..=5usize).rev() {
        let min_start = (num_idx + 1).saturating_sub(len);
        let max_start = num_idx.min(13 - len);
        for start in (min_start..=max_start).rev() {
            let mut needed_w = 0u8;
            let mut used = [0usize; 5];
            let mut used_len = 0usize;
            let mut used_sum = 0u16;
            let mut meld_points = 0u16;
            let mut hits_req = used_required_face;

            for offset in 0..len {
                let n_idx = start + offset;
                let n_val = (n_idx as u16) + 1;
                meld_points += n_val;
                let idx = color_idx * 13 + n_idx;
                if counts[idx] > 0 {
                    used[used_len] = idx;
                    used_len += 1;
                    used_sum += n_val;
                    if Some(idx) == ctx.required_face {
                        hits_req = true;
                    }
                } else {
                    needed_w += 1;
                    if needed_w > wildcards_left {
                        break;
                    }
                }
            }

            if needed_w > wildcards_left || used_len == 0 {
                continue;
            }
            if needed_w >= 2 && len > 3 {
                continue;
            }

            for &idx in &used[..used_len] {
                counts[idx] -= 1;
            }
            current.push(MeldChoice {
                fixed_indices: used,
                fixed_len: used_len,
                wildcards_used: needed_w,
                len,
            });

            search_101_series(
                counts,
                wildcards_left - needed_w,
                remaining_fixed_sum - used_sum,
                current_points + meld_points,
                current_tiles + len,
                hits_req,
                current,
                ctx,
            );

            current.pop();
            for &idx in &used[..used_len] {
                counts[idx] += 1;
            }
        }
    }

    // 3. Skip one copy of `pivot_idx` (leave it on the rack).
    counts[pivot_idx] -= 1;
    search_101_series(
        counts,
        wildcards_left,
        remaining_fixed_sum - u16::from(num_val),
        current_points,
        current_tiles,
        used_required_face,
        current,
        ctx,
    );
    counts[pivot_idx] += 1;
}

#[inline]
fn highest_nonzero_face(counts: &[u8; 52]) -> Option<usize> {
    for num_idx in (0..13).rev() {
        for c in 0..4 {
            let idx = c * 13 + num_idx;
            if counts[idx] > 0 {
                return Some(idx);
            }
        }
    }
    None
}

/// Finds a maximal valid `OpenPairs` plan from `tiles` meeting `min_pairs` and (if given)
/// strictly containing `required_tile`.
pub(crate) fn find_best_pairs_plan(
    tiles: &[Tile],
    indicator: &Indicator,
    required_tile: Option<TileId>,
    min_pairs: usize,
    preserve_winning_okey_discard: bool,
) -> Option<PairsPlan> {
    if tiles.len() < 2 {
        return None;
    }

    if preserve_winning_okey_discard {
        let held_okey = tiles
            .iter()
            .copied()
            .find(|t| indicator.is_real_okey(t) && Some(t.id()) != required_tile);
        if let Some(okey) = held_okey {
            let remaining: Vec<Tile> = tiles
                .iter()
                .copied()
                .filter(|t| t.id() != okey.id())
                .collect();
            if let Some(plan) =
                solve_pairs_plan_inner(&remaining, indicator, required_tile, min_pairs)
                && plan.pairs.len() * 2 == remaining.len()
            {
                return Some(plan);
            }
        }
    }

    solve_pairs_plan_inner(tiles, indicator, required_tile, min_pairs)
}

fn solve_pairs_plan_inner(
    tiles: &[Tile],
    indicator: &Indicator,
    required_tile: Option<TileId>,
    min_pairs: usize,
) -> Option<PairsPlan> {
    let mut face_buckets: [Vec<Tile>; 52] = std::array::from_fn(|_| Vec::new());
    let mut wildcards: Vec<Tile> = Vec::new();
    let mut required_face: Option<usize> = None;
    let mut required_is_wildcard = false;

    for &tile in tiles {
        let is_req = Some(tile.id()) == required_tile;
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                let idx = face_index(face);
                face_buckets[idx].push(tile);
                if is_req {
                    required_face = Some(idx);
                }
            }
            EffectiveTile::Wildcard => {
                wildcards.push(tile);
                if is_req {
                    required_is_wildcard = true;
                }
            }
        }
    }

    if required_tile.is_some() && required_face.is_none() && !required_is_wildcard {
        return None;
    }

    let mut pairs: Vec<[TileId; 2]> = Vec::new();
    let mut uses_req = false;

    // 1. Handle required tile explicitly first if present.
    if let Some(req_id) = required_tile {
        if let Some(idx) = required_face {
            if let Some(pos) = face_buckets[idx].iter().position(|t| t.id() == req_id) {
                let req_tile = face_buckets[idx].remove(pos);
                if let Some(mate) = face_buckets[idx].pop() {
                    validate_pair([req_tile, mate], indicator).ok()?;
                    pairs.push([req_tile.id(), mate.id()]);
                    uses_req = true;
                } else {
                    let wc = wildcards.pop()?;
                    validate_pair([req_tile, wc], indicator).ok()?;
                    pairs.push([req_tile.id(), wc.id()]);
                    uses_req = true;
                }
            }
        } else if required_is_wildcard
            && let Some(pos) = wildcards.iter().position(|t| t.id() == req_id)
        {
            let req_wc = wildcards.remove(pos);
            let mut paired = false;
            for num_idx in (0..13).rev() {
                for c in 0..4 {
                    let idx = c * 13 + num_idx;
                    if face_buckets[idx].len() % 2 == 1 {
                        let mate = face_buckets[idx].pop().expect("odd bucket non-empty");
                        validate_pair([mate, req_wc], indicator).ok()?;
                        pairs.push([mate.id(), req_wc.id()]);
                        uses_req = true;
                        paired = true;
                        break;
                    }
                }
                if paired {
                    break;
                }
            }
            if !paired {
                if let Some(wc2) = wildcards.pop() {
                    validate_pair([req_wc, wc2], indicator).ok()?;
                    pairs.push([req_wc.id(), wc2.id()]);
                    uses_req = true;
                } else {
                    let mut fallback = false;
                    for bucket in face_buckets.iter_mut().rev() {
                        if let Some(mate) = bucket.pop() {
                            validate_pair([mate, req_wc], indicator).ok()?;
                            pairs.push([mate.id(), req_wc.id()]);
                            uses_req = true;
                            fallback = true;
                            break;
                        }
                    }
                    if !fallback {
                        return None;
                    }
                }
            }
        }
    }

    // 2. Pair all natural identical faces (highest numbers first).
    let mut singletons: Vec<(u8, Tile)> = Vec::new();
    for num_idx in (0..13).rev() {
        for c in 0..4 {
            let idx = c * 13 + num_idx;
            while face_buckets[idx].len() >= 2 {
                let b = face_buckets[idx].pop().expect("len >= 2");
                let a = face_buckets[idx].pop().expect("len >= 1");
                validate_pair([a, b], indicator).ok()?;
                pairs.push([a.id(), b.id()]);
            }
            if let Some(single) = face_buckets[idx].pop() {
                singletons.push(((num_idx as u8) + 1, single));
            }
        }
    }

    // 3. Pair remaining wildcards with highest-value singletons.
    for (_val, single) in singletons {
        let Some(wc) = wildcards.pop() else {
            break;
        };
        validate_pair([single, wc], indicator).ok()?;
        pairs.push([single.id(), wc.id()]);
    }

    // 4. Pair any remaining wildcards with each other.
    while wildcards.len() >= 2 {
        let b = wildcards.pop().expect("len >= 2");
        let a = wildcards.pop().expect("len >= 1");
        validate_pair([a, b], indicator).ok()?;
        pairs.push([a.id(), b.id()]);
    }

    if pairs.is_empty() || pairs.len() < min_pairs {
        return None;
    }
    if required_tile.is_some() && !uses_req {
        return None;
    }

    Some(PairsPlan {
        pairs,
        uses_required_tile: uses_req,
    })
}

/// Evaluates how strong a 101 Okey rack is to keep after discarding a candidate tile.
///
/// Higher score = better rack to keep.
pub(crate) fn evaluate_okey101_rack_keep_score(
    tiles: &[Tile],
    indicator: &Indicator,
    has_opened: bool,
    opened_pairs: bool,
    urgent_shed: bool,
    tracker: Option<&VisibleTileTracker>,
) -> i32 {
    let mut counts = [0u8; 52];
    let mut wildcards = 0u8;
    let mut fixed_sum = 0u16;

    for &tile in tiles {
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                counts[face_index(face)] += 1;
                fixed_sum += u16::from(face.number.value());
            }
            EffectiveTile::Wildcard => {
                wildcards = wildcards.saturating_add(1);
            }
        }
    }

    if has_opened {
        let sum_weight = if urgent_shed { 12 } else { 8 };
        let mut score = -i32::from(fixed_sum) * sum_weight + i32::from(wildcards) * 95;

        if opened_pairs {
            for (idx, &c) in counts.iter().enumerate() {
                if c >= 2 {
                    score += 45;
                } else if c == 1 {
                    let live = tracker.map_or(1, |t| t.remaining_fixed_idx(idx));
                    if live > 0 {
                        score += 14;
                    }
                }
            }
        } else {
            score += score_101_synergy(&counts, tracker, false);
        }

        score
    } else {
        let series_points = i32::from(best_series_points_fast(&mut counts, wildcards, fixed_sum));
        let synergy = score_101_synergy(&counts, tracker, true);

        let exact_pairs: i32 = counts.iter().map(|&c| i32::from(c / 2)).sum();
        let pair_live_bonus: i32 = match tracker {
            Some(t) => counts
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == 1)
                .map(|(idx, _)| {
                    if t.remaining_fixed_idx(idx) > 0 {
                        6
                    } else {
                        -4
                    }
                })
                .sum(),
            None => 0,
        };

        let wc_i32 = i32::from(wildcards);
        let series_track = series_points * 12 + synergy + wc_i32 * 140;
        let pairs_track =
            (exact_pairs + wc_i32) * 165 + pair_live_bonus + if exact_pairs >= 4 { 140 } else { 0 };

        let urgency_adj = if urgent_shed {
            -i32::from(fixed_sum) * 2
        } else {
            0
        };

        series_track.max(pairs_track) + urgency_adj
    }
}

/// Computes linear 101 Okey proto-meld connectivity (adjacent/gapped runs in `1..=13` and sets),
/// weighting by tile face value (since higher tiles help reach 101!) and live outs on Hard.
fn score_101_synergy(
    counts: &[u8; 52],
    tracker: Option<&VisibleTileTracker>,
    value_weighted: bool,
) -> i32 {
    let mut score = 0i32;

    for c in 0..4 {
        let base = c * 13;
        let color = TileColor::ALL[c];
        for n in 0..12 {
            if counts[base + n] > 0 && counts[base + n + 1] > 0 {
                let val_boost = if value_weighted {
                    ((n as i32) + 2) * 2
                } else {
                    10
                };
                let live_mult = match tracker {
                    Some(t) => {
                        let outs =
                            t.live_outs_for_run_pair(color, (n as u8) + 1, (n as u8) + 2, false);
                        if outs == 0 { 0 } else { i32::from(outs) + 1 }
                    }
                    None => 3,
                };
                score += val_boost * live_mult;
            }
            if n < 11
                && counts[base + n] > 0
                && counts[base + n + 2] > 0
                && counts[base + n + 1] == 0
            {
                let val_boost = if value_weighted { (n as i32) + 2 } else { 6 };
                let live_mult = match tracker {
                    Some(t) => {
                        let outs =
                            t.live_outs_for_run_pair(color, (n as u8) + 1, (n as u8) + 3, false);
                        if outs == 0 { 0 } else { i32::from(outs) + 1 }
                    }
                    None => 2,
                };
                score += val_boost * live_mult;
            }
        }
    }

    for n in 0..13 {
        let mut colors_present = [false; 4];
        let mut count = 0usize;
        for c in 0..4 {
            if counts[c * 13 + n] > 0 {
                colors_present[c] = true;
                count += 1;
            }
        }
        if count == 2 {
            let mut present_idx = [0usize; 2];
            let mut k = 0;
            for (c, &has) in colors_present.iter().enumerate() {
                if has {
                    present_idx[k] = c;
                    k += 1;
                }
            }
            let val_boost = if value_weighted {
                ((n as i32) + 1) * 2
            } else {
                9
            };
            let live_mult = match tracker {
                Some(t) => {
                    let outs = t.live_outs_for_set_pair(present_idx[0], present_idx[1], n);
                    if outs == 0 { 0 } else { i32::from(outs) + 1 }
                }
                None => 3,
            };
            score += val_boost * live_mult;
        }
    }

    score
}

/// Simple local connectivity score for a single tile on a rack (used by `Easy` difficulty).
pub(crate) fn simple_local_tile_synergy(
    tile: Tile,
    rack_tiles: &[Tile],
    indicator: &Indicator,
    allow_wrap: bool,
) -> i32 {
    let EffectiveTile::Fixed(face) = indicator.effective_tile(&tile) else {
        return 500;
    };

    let mut synergy = 0i32;
    let num = face.number.value();

    for &other in rack_tiles {
        if other.id() == tile.id() {
            continue;
        }
        let EffectiveTile::Fixed(of) = indicator.effective_tile(&other) else {
            continue;
        };
        if of == face {
            synergy += 8;
        } else if of.color == face.color {
            let diff = of.number.value().abs_diff(num);
            if diff == 1 {
                synergy += 16;
            } else if diff == 2 {
                synergy += 7;
            } else if allow_wrap
                && ((num == 1 && of.number.value() == 13) || (num == 13 && of.number.value() == 1))
            {
                synergy += 12;
            }
        } else if of.number == face.number {
            synergy += 14;
        }
    }

    synergy
}
