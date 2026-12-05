//! 101 Okey AI decision engine (`Easy`, `Medium`, `Hard`) supporting Katlamasız/Katlamalı and
//! Solo/2v2 Ortili modes.
//!
//! Operates strictly on [`Okey101PlayerView`] with zero access to hidden opponent hands or the
//! closed stock pile. Uses [`Okey101PlayerView::check_discard_risk`] for move-guard safety and a
//! unified discard-draw planner so `must_use_discard_tile` obligations never trap the AI.

use libreokey_101::{LayOffPlacement, MeldId, Okey101Action, OpenKind, TurnPhase};
use libreokey_core::{EffectiveTile, GameRng, PlayMode, Seat, Tile, TileId};
use libreokey_view::Okey101PlayerView;

use crate::hand_eval::{
    PairsPlan, SeriesPlan, evaluate_okey101_rack_keep_score, find_best_pairs_plan,
    find_best_series_plan, simple_local_tile_synergy,
};
use crate::hint::HintReason;
use crate::tile_counting::{VisibleTileTracker, defensive_discard_danger_okey101};
use crate::{AiDifficulty, AiError};

/// Internal decision with structured rationale used by both the AI and Hint engines.
#[derive(Debug, Clone)]
pub(crate) struct Okey101Decision {
    pub action: Okey101Action,
    pub reason: HintReason,
    pub confidence: u8,
}

/// Planned legal action that consumes (or directly enables consuming) a specific drawn discard tile.
#[derive(Debug, Clone)]
enum RequiredTilePlan {
    LayOff {
        tile_id: TileId,
        target_meld_id: MeldId,
        placement: LayOffPlacement,
    },
    OpenSeries {
        plan: SeriesPlan,
        is_initial_open: bool,
    },
    OpenPairs {
        plan: PairsPlan,
        is_initial_open: bool,
    },
}

/// Chooses a legal 101 Okey action strictly from a viewer-scoped [`Okey101PlayerView`].
pub fn choose_okey101_action(
    view: &Okey101PlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<Okey101Action, AiError> {
    Ok(decide_okey101(view, difficulty, rng)?.action)
}

pub(crate) fn decide_okey101(
    view: &Okey101PlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<Okey101Decision, AiError> {
    if view.is_finished() {
        return Err(AiError::RoundFinished);
    }
    if !view.is_my_turn() {
        return Err(AiError::NotYourTurn {
            expected: view.current_turn,
            viewer: view.viewer,
        });
    }

    match view.turn_phase {
        TurnPhase::MustDraw => decide_okey101_draw(view, difficulty, rng),
        TurnPhase::MustDiscard => decide_okey101_play_or_discard(view, difficulty, rng),
        TurnPhase::Finished => Err(AiError::RoundFinished),
    }
}

fn decide_okey101_draw(
    view: &Okey101PlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<Okey101Decision, AiError> {
    let top_discard = view.drawable_discard();
    let can_draw_stock = view.stock_remaining > 0;

    let Some(discard_tile) = top_discard else {
        if can_draw_stock {
            return Ok(Okey101Decision {
                action: Okey101Action::DrawFromStock,
                reason: HintReason::DrawStockSafe,
                confidence: 95,
            });
        }
        return Err(AiError::NoLegalAction {
            reason: "both center stock and previous discard pile are empty",
        });
    };

    let mut with_discard: Vec<Tile> = view.my_rack.tiles().collect();
    with_discard.push(discard_tile);

    let preserve_okey = difficulty != AiDifficulty::Easy;
    let plan = find_plan_for_required_tile(view, &with_discard, discard_tile.id(), preserve_okey);

    let Some(plan) = plan else {
        // NEVER draw from discard without a guaranteed legal way to open & play it!
        if can_draw_stock {
            return Ok(Okey101Decision {
                action: Okey101Action::DrawFromStock,
                reason: HintReason::DrawStockSafe,
                confidence: 92,
            });
        }
        return Err(AiError::NoLegalAction {
            reason: "stock is empty and taking the top discard cannot satisfy 101 play obligations",
        });
    };

    if !can_draw_stock {
        return Ok(Okey101Decision {
            action: Okey101Action::DrawFromDiscard,
            reason: HintReason::DrawDiscardImprovesHand { tile: discard_tile },
            confidence: 90,
        });
    }

    // Decide whether executing `plan` via `DrawFromDiscard` is tactically better than drawing stock.
    let rack_len = view.my_rack.tile_count();
    let is_discard_okey = view.indicator.is_real_okey(&discard_tile);

    let beneficial = match &plan {
        RequiredTilePlan::OpenSeries {
            is_initial_open, ..
        }
        | RequiredTilePlan::OpenPairs {
            is_initial_open, ..
        } => {
            if *is_initial_open {
                // Unopened player can immediately open their hand!
                match difficulty {
                    AiDifficulty::Easy => rng.gen_range_u32(100) < 65,
                    AiDifficulty::Medium | AiDifficulty::Hard => true,
                }
            } else {
                // Already opened and discard completes an extra meld/pair with rack tiles!
                match difficulty {
                    AiDifficulty::Easy => rng.gen_range_u32(100) < 60,
                    AiDifficulty::Medium | AiDifficulty::Hard => true,
                }
            }
        }
        RequiredTilePlan::LayOff { placement, .. } => {
            if *placement == LayOffPlacement::SwapWildcard {
                // Retrieving a real Okey wildcard from the table is almost always awesome!
                match difficulty {
                    AiDifficulty::Easy => rng.gen_range_u32(100) < 70,
                    AiDifficulty::Medium | AiDifficulty::Hard => true,
                }
            } else if is_discard_okey {
                // Drawing a real Okey only to lay it off immediately only pays off if we win now.
                rack_len == 1
            } else {
                // Taking a playable fixed discard & laying it off shrinks our rack by 1 tile
                // (we still discard 1 tile from our own rack!). Great for winning or dumping bricks.
                let has_high_safe_brick = view.my_rack.tiles().any(|t| {
                    let is_high = matches!(
                        view.indicator.effective_tile(&t),
                        EffectiveTile::Fixed(f) if f.number.value() >= 8
                    );
                    is_high
                        && view
                            .check_discard_risk(t.id())
                            .is_ok_and(|report| report.is_safe)
                });
                match difficulty {
                    AiDifficulty::Easy => rack_len == 1 || rng.gen_range_u32(100) < 35,
                    AiDifficulty::Medium | AiDifficulty::Hard => {
                        rack_len <= 6 || has_high_safe_brick || view.stock_remaining <= 16
                    }
                }
            }
        }
    };

    if beneficial {
        let confidence = match &plan {
            RequiredTilePlan::OpenSeries {
                is_initial_open: true,
                ..
            }
            | RequiredTilePlan::OpenPairs {
                is_initial_open: true,
                ..
            } => 94,
            RequiredTilePlan::LayOff {
                placement: LayOffPlacement::SwapWildcard,
                ..
            } => 96,
            _ => 86,
        };
        Ok(Okey101Decision {
            action: Okey101Action::DrawFromDiscard,
            reason: HintReason::DrawDiscardImprovesHand { tile: discard_tile },
            confidence,
        })
    } else {
        Ok(Okey101Decision {
            action: Okey101Action::DrawFromStock,
            reason: HintReason::DrawStockSafe,
            confidence: 80,
        })
    }
}

fn decide_okey101_play_or_discard(
    view: &Okey101PlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<Okey101Decision, AiError> {
    let rack_tiles: Vec<Tile> = view.my_rack.tiles().collect();
    if rack_tiles.is_empty() {
        return Err(AiError::NoLegalAction {
            reason: "rack has no tiles remaining",
        });
    }

    let has_opened = view.has_seat_opened(view.viewer);
    let opened_kind = view.opening(view.viewer).map(|r| r.kind);
    let opened_series = matches!(opened_kind, Some(OpenKind::Series { .. }));
    let opened_pairs = matches!(opened_kind, Some(OpenKind::Pairs { .. }));
    let preserve_okey = difficulty != AiDifficulty::Easy;

    // 1. Mandatory discard-draw obligation (`must_use_discard_tile`).
    if let Some(req_id) = view.must_use_discard_tile {
        let Some(plan) = find_plan_for_required_tile(view, &rack_tiles, req_id, preserve_okey)
        else {
            return Err(AiError::NoLegalAction {
                reason: "cannot satisfy must_use_discard_tile obligation",
            });
        };
        return Ok(plan_into_decision(plan, 95));
    }

    // 2. Immediate 1-tile finish when already opened!
    if has_opened && rack_tiles.len() == 1 {
        let last = rack_tiles[0];
        let is_okey = view.indicator.is_real_okey(&last);
        if is_okey {
            return Ok(Okey101Decision {
                action: Okey101Action::Discard(last.id()),
                reason: HintReason::FinishOkey101 {
                    tile_id: last.id(),
                    discarded_okey: true,
                },
                confidence: 100,
            });
        }
        // Tactical brilliance: if our last fixed tile can swap out a real Okey from the table,
        // swap first so the next action discards the real Okey for a 2x/4x bonus win!
        if difficulty != AiDifficulty::Easy
            && let Some(meld_id) = find_wildcard_swap_target(view, last)
        {
            return Ok(Okey101Decision {
                action: Okey101Action::LayOff {
                    tile_id: last.id(),
                    target_meld_id: meld_id,
                    placement: LayOffPlacement::SwapWildcard,
                },
                reason: HintReason::SwapTableWildcard {
                    tile_id: last.id(),
                    meld_id,
                },
                confidence: 99,
            });
        }
        return Ok(Okey101Decision {
            action: Okey101Action::Discard(last.id()),
            reason: HintReason::FinishOkey101 {
                tile_id: last.id(),
                discarded_okey: false,
            },
            confidence: 100,
        });
    }

    // 3. Unopened player: try to open series (>= threshold) or pairs (>= threshold).
    if !has_opened {
        let series_plan = find_best_series_plan(
            &rack_tiles,
            &view.indicator,
            None,
            view.required_series_open_points(),
            preserve_okey,
        );
        let pairs_plan = find_best_pairs_plan(
            &rack_tiles,
            &view.indicator,
            None,
            view.required_pairs_open_count(),
            preserve_okey,
        );

        match (series_plan, pairs_plan) {
            (Some(sp), Some(pp)) => {
                // Prefer Pairs only if Pairs immediately wins (leaves <= 1 tile) while Series does not.
                let pairs_wins_now = pp.pairs.len() * 2 >= rack_tiles.len().saturating_sub(1);
                let series_wins_now = sp.total_tiles >= rack_tiles.len().saturating_sub(1);
                if pairs_wins_now && !series_wins_now {
                    return Ok(plan_into_decision(
                        RequiredTilePlan::OpenPairs {
                            plan: pp,
                            is_initial_open: true,
                        },
                        94,
                    ));
                }
                return Ok(plan_into_decision(
                    RequiredTilePlan::OpenSeries {
                        plan: sp,
                        is_initial_open: true,
                    },
                    95,
                ));
            }
            (Some(sp), None) => {
                return Ok(plan_into_decision(
                    RequiredTilePlan::OpenSeries {
                        plan: sp,
                        is_initial_open: true,
                    },
                    94,
                ));
            }
            (None, Some(pp)) => {
                return Ok(plan_into_decision(
                    RequiredTilePlan::OpenPairs {
                        plan: pp,
                        is_initial_open: true,
                    },
                    90,
                ));
            }
            (None, None) => {}
        }
    } else {
        // 4. Already opened player: wildcard swaps, 2-tile finishes, follow-up melds, and lay-offs!

        // 4a. Wildcard swap (`SwapWildcard` / Okey Çalma) for any fixed tile on rack.
        let do_swap = match difficulty {
            AiDifficulty::Easy => rng.gen_range_u32(100) < 60,
            AiDifficulty::Medium | AiDifficulty::Hard => true,
        };
        if do_swap {
            for &tile in &rack_tiles {
                if !view.indicator.is_real_okey(&tile)
                    && let Some(meld_id) = find_wildcard_swap_target(view, tile)
                {
                    return Ok(Okey101Decision {
                        action: Okey101Action::LayOff {
                            tile_id: tile.id(),
                            target_meld_id: meld_id,
                            placement: LayOffPlacement::SwapWildcard,
                        },
                        reason: HintReason::SwapTableWildcard {
                            tile_id: tile.id(),
                            meld_id,
                        },
                        confidence: 97,
                    });
                }
            }
        }

        // 4b. Two-tile finish setup: 1 fixed tile + 1 real Okey.
        if rack_tiles.len() == 2 {
            let okey_opt = rack_tiles
                .iter()
                .copied()
                .find(|t| view.indicator.is_real_okey(t));
            let fixed_opt = rack_tiles
                .iter()
                .copied()
                .find(|t| !view.indicator.is_real_okey(t));
            if let (Some(okey), Some(fixed)) = (okey_opt, fixed_opt) {
                // Prefer laying off the fixed tile so we discard the real Okey for 2x win!
                if let Some((meld_id, placement)) = find_non_swap_lay_off_target(view, fixed) {
                    return Ok(Okey101Decision {
                        action: Okey101Action::LayOff {
                            tile_id: fixed.id(),
                            target_meld_id: meld_id,
                            placement,
                        },
                        reason: HintReason::LayOffPlayableTile {
                            tile_id: fixed.id(),
                            meld_id,
                            placement,
                        },
                        confidence: 99,
                    });
                }
                // Otherwise lay off the real Okey so we discard the fixed tile to win!
                if let Some((meld_id, placement)) = find_non_swap_lay_off_target(view, okey) {
                    return Ok(Okey101Decision {
                        action: Okey101Action::LayOff {
                            tile_id: okey.id(),
                            target_meld_id: meld_id,
                            placement,
                        },
                        reason: HintReason::LayOffPlayableTile {
                            tile_id: okey.id(),
                            meld_id,
                            placement,
                        },
                        confidence: 96,
                    });
                }
            }
        }

        // 4c. Follow-up `OpenSeries`: first try fixed-only melds (preserving wildcards),
        // then allow wildcards if doing so finishes the hand, sheds >= 22 points, or late game.
        let fixed_only: Vec<Tile> = rack_tiles
            .iter()
            .copied()
            .filter(|t| !view.indicator.is_real_okey(t))
            .collect();
        if let Some(sp) = find_best_series_plan(&fixed_only, &view.indicator, None, 1, false) {
            return Ok(plan_into_decision(
                RequiredTilePlan::OpenSeries {
                    plan: sp,
                    is_initial_open: false,
                },
                92,
            ));
        }
        if let Some(sp) =
            find_best_series_plan(&rack_tiles, &view.indicator, None, 1, preserve_okey)
        {
            let finishes_now = sp.total_tiles >= rack_tiles.len().saturating_sub(1);
            let sheds_heavily = sp.total_points >= 22 || view.stock_remaining <= 10;
            if finishes_now || sheds_heavily {
                return Ok(plan_into_decision(
                    RequiredTilePlan::OpenSeries {
                        plan: sp,
                        is_initial_open: false,
                    },
                    if finishes_now { 96 } else { 88 },
                ));
            }
        }

        // 4d. Follow-up `OpenPairs` (only legal if seat did NOT open with Series).
        if !opened_series {
            if let Some(pp) = find_best_pairs_plan(&fixed_only, &view.indicator, None, 1, false) {
                return Ok(plan_into_decision(
                    RequiredTilePlan::OpenPairs {
                        plan: pp,
                        is_initial_open: false,
                    },
                    90,
                ));
            }
            if let Some(pp) =
                find_best_pairs_plan(&rack_tiles, &view.indicator, None, 1, preserve_okey)
            {
                let finishes_now = pp.pairs.len() * 2 >= rack_tiles.len().saturating_sub(1);
                if finishes_now || view.stock_remaining <= 6 {
                    return Ok(plan_into_decision(
                        RequiredTilePlan::OpenPairs {
                            plan: pp,
                            is_initial_open: false,
                        },
                        90,
                    ));
                }
            }
        }

        // 4e. Fixed-tile lay-offs (`işleme`: highest face value first!).
        let mut playable_fixed: Vec<(u8, Tile, MeldId, LayOffPlacement)> = Vec::new();
        for &tile in &rack_tiles {
            if let EffectiveTile::Fixed(face) = view.indicator.effective_tile(&tile)
                && let Some((meld_id, placement)) = find_non_swap_lay_off_target(view, tile)
            {
                playable_fixed.push((face.number.value(), tile, meld_id, placement));
            }
        }
        playable_fixed.sort_by_key(|a| std::cmp::Reverse(a.0));

        if let Some(&(_, tile, meld_id, placement)) = playable_fixed.first() {
            let do_lay_off = match difficulty {
                AiDifficulty::Easy => rng.gen_range_u32(100) < 85,
                AiDifficulty::Medium | AiDifficulty::Hard => true,
            };
            if do_lay_off {
                return Ok(Okey101Decision {
                    action: Okey101Action::LayOff {
                        tile_id: tile.id(),
                        target_meld_id: meld_id,
                        placement,
                    },
                    reason: HintReason::LayOffPlayableTile {
                        tile_id: tile.id(),
                        meld_id,
                        placement,
                    },
                    confidence: 94,
                });
            }
        }

        // 4f. Endgame draw protection: if stock is empty (our discard ends the round in a draw)
        // and we have >= 2 tiles including a real Okey, lay off the real Okey to save +101 penalty!
        if view.stock_remaining == 0 && rack_tiles.len() >= 2 && difficulty != AiDifficulty::Easy {
            for &tile in &rack_tiles {
                if view.indicator.is_real_okey(&tile)
                    && let Some((meld_id, placement)) = find_non_swap_lay_off_target(view, tile)
                {
                    return Ok(Okey101Decision {
                        action: Okey101Action::LayOff {
                            tile_id: tile.id(),
                            target_meld_id: meld_id,
                            placement,
                        },
                        reason: HintReason::LayOffPlayableTile {
                            tile_id: tile.id(),
                            meld_id,
                            placement,
                        },
                        confidence: 92,
                    });
                }
            }
        }
    }

    // 5. Choose best `Discard(TileId)` using `Okey101PlayerView::check_discard_risk`.
    decide_okey101_discard(view, &rack_tiles, has_opened, opened_pairs, difficulty, rng)
}

fn decide_okey101_discard(
    view: &Okey101PlayerView,
    rack_tiles: &[Tile],
    has_opened: bool,
    opened_pairs: bool,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<Okey101Decision, AiError> {
    let mut safe_tiles: Vec<Tile> = Vec::new();
    let mut risky_tiles: Vec<(Tile, i32, bool)> = Vec::new();

    for &tile in rack_tiles {
        match view.check_discard_risk(tile.id()) {
            Ok(report) if report.is_safe => safe_tiles.push(tile),
            Ok(report) => {
                risky_tiles.push((tile, report.expected_penalty, report.is_real_okey_discard))
            }
            Err(_) => safe_tiles.push(tile),
        }
    }

    let avoided_risky_count = risky_tiles.len();

    // Easy: generally avoids risky discards (~90%), picks with simple local synergy + noise.
    if difficulty == AiDifficulty::Easy {
        let pool: Vec<Tile> =
            if !safe_tiles.is_empty() && (risky_tiles.is_empty() || rng.gen_range_u32(100) < 90) {
                safe_tiles
            } else {
                let non_okeys: Vec<Tile> = rack_tiles
                    .iter()
                    .copied()
                    .filter(|t| !view.indicator.is_real_okey(t))
                    .collect();
                if !non_okeys.is_empty() {
                    non_okeys
                } else {
                    rack_tiles.to_vec()
                }
            };

        let mut best_tile = pool[0].id();
        let mut lowest_score = i32::MAX;
        for &tile in &pool {
            let base = simple_local_tile_synergy(tile, rack_tiles, &view.indicator, false);
            let noise = rng.gen_range_u32(30) as i32;
            let score = base + noise;
            if score < lowest_score {
                lowest_score = score;
                best_tile = tile.id();
            }
        }

        return Ok(Okey101Decision {
            action: Okey101Action::Discard(best_tile),
            reason: HintReason::DiscardHighDeadwood { tile_id: best_tile },
            confidence: 65,
        });
    }

    // Medium & Hard: STRICTLY discard from `safe_tiles` whenever at least one safe tile exists!
    let using_safe_pool = !safe_tiles.is_empty();
    let candidate_pool: Vec<Tile> = if using_safe_pool {
        safe_tiles
    } else {
        // Every tile on rack is risky: pick minimal expected penalty and prefer non-Okey over Okey!
        let min_penalty = risky_tiles
            .iter()
            .map(|(_, pen, _)| *pen)
            .min()
            .unwrap_or(0);
        let non_okey_min: Vec<Tile> = risky_tiles
            .iter()
            .filter(|(_, pen, is_okey)| *pen == min_penalty && !*is_okey)
            .map(|(t, _, _)| *t)
            .collect();
        if !non_okey_min.is_empty() {
            non_okey_min
        } else {
            risky_tiles
                .iter()
                .filter(|(_, pen, _)| *pen == min_penalty)
                .map(|(t, _, _)| *t)
                .collect()
        }
    };

    let tracker =
        (difficulty == AiDifficulty::Hard).then(|| VisibleTileTracker::from_okey101_view(view));

    // Partnership (2v2 Ortili) & opponent proximity urgency.
    let partner_urgent = view.config.play_mode == PlayMode::Partnership
        && view.has_partner_opened(view.viewer)
        && view.tile_count(view.viewer.partner()) <= 5;
    let opponent_urgent = Seat::ALL.iter().any(|&s| {
        s != view.viewer
            && (view.config.play_mode == PlayMode::Solo || s.team() != view.viewer.team())
            && view.has_seat_opened(s)
            && view.tile_count(s) <= 4
    });
    let urgent_shed = partner_urgent || opponent_urgent || view.stock_remaining <= 10;

    let mut remaining = Vec::with_capacity(rack_tiles.len().saturating_sub(1));
    let mut evaluated: Vec<(Tile, i32, i32, i32)> = Vec::with_capacity(candidate_pool.len());

    for &candidate in &candidate_pool {
        remaining.clear();
        for &t in rack_tiles {
            if t.id() != candidate.id() {
                remaining.push(t);
            }
        }
        let keep_score = evaluate_okey101_rack_keep_score(
            &remaining,
            &view.indicator,
            has_opened,
            opened_pairs,
            urgent_shed,
            tracker.as_ref(),
        );
        let danger = match tracker.as_ref() {
            Some(t) => defensive_discard_danger_okey101(view, t, candidate),
            None => 0,
        };
        let combined = keep_score - danger;
        evaluated.push((candidate, combined, keep_score, danger));
    }

    let best_combined = evaluated
        .iter()
        .map(|e| e.1)
        .max()
        .expect("candidate_pool is non-empty");
    let best_keep_only = evaluated
        .iter()
        .map(|e| e.2)
        .max()
        .expect("candidate_pool is non-empty");

    let tied: Vec<_> = evaluated
        .iter()
        .copied()
        .filter(|e| e.1 == best_combined)
        .collect();
    let pick_idx = if tied.len() == 1 {
        0
    } else {
        rng.gen_range_u32(tied.len() as u32) as usize
    };
    let (chosen_tile, chosen_combined, chosen_keep, chosen_danger) = tied[pick_idx];

    let second_best = evaluated
        .iter()
        .filter(|e| e.0.id() != chosen_tile.id())
        .map(|e| e.1)
        .max()
        .unwrap_or(chosen_combined);
    let margin = (chosen_combined - second_best).max(0);
    let confidence = (72 + (margin / 8).clamp(0, 23)) as u8;

    let max_peer_danger = evaluated
        .iter()
        .filter(|e| e.0.id() != chosen_tile.id() && e.2 >= chosen_keep)
        .map(|e| e.3)
        .max()
        .unwrap_or(chosen_danger);

    let reason = if using_safe_pool && avoided_risky_count > 0 {
        HintReason::AvoidIslerTasPenalty {
            tile_id: chosen_tile.id(),
            avoided_count: avoided_risky_count,
        }
    } else if difficulty == AiDifficulty::Hard
        && (chosen_keep < best_keep_only
            || chosen_danger <= -12
            || max_peer_danger >= chosen_danger + 15)
    {
        HintReason::DiscardSafeDefensive {
            tile_id: chosen_tile.id(),
        }
    } else {
        HintReason::DiscardHighDeadwood {
            tile_id: chosen_tile.id(),
        }
    };

    Ok(Okey101Decision {
        action: Okey101Action::Discard(chosen_tile.id()),
        reason,
        confidence,
    })
}

/// Unified planner used in BOTH `MustDraw` (to verify safety before drawing from discard) and
/// `MustDiscard` (when `must_use_discard_tile` is active) so the AI can NEVER get trapped.
fn find_plan_for_required_tile(
    view: &Okey101PlayerView,
    rack_tiles: &[Tile],
    req_id: TileId,
    preserve_okey: bool,
) -> Option<RequiredTilePlan> {
    let req_tile = rack_tiles.iter().copied().find(|t| t.id() == req_id)?;
    let has_opened = view.has_seat_opened(view.viewer);
    let opened_series = matches!(
        view.opening(view.viewer).map(|r| r.kind),
        Some(OpenKind::Series { .. })
    );

    if has_opened {
        // 1. Wildcard swap with `req_tile` is highest priority!
        if !view.indicator.is_real_okey(&req_tile)
            && let Some(meld_id) = find_wildcard_swap_target(view, req_tile)
        {
            return Some(RequiredTilePlan::LayOff {
                tile_id: req_id,
                target_meld_id: meld_id,
                placement: LayOffPlacement::SwapWildcard,
            });
        }

        // 2. Complete a new series meld using `req_tile` (great for shedding rack tiles or using an Okey).
        if let Some(plan) =
            find_best_series_plan(rack_tiles, &view.indicator, Some(req_id), 1, preserve_okey)
        {
            return Some(RequiredTilePlan::OpenSeries {
                plan,
                is_initial_open: false,
            });
        }

        // 3. Lay off `req_tile` directly onto an existing table meld.
        if let Some((meld_id, placement)) = find_non_swap_lay_off_target(view, req_tile) {
            return Some(RequiredTilePlan::LayOff {
                tile_id: req_id,
                target_meld_id: meld_id,
                placement,
            });
        }

        // 4. Open a pair containing `req_tile` (only legal if seat did NOT open with Series).
        if !opened_series
            && let Some(plan) =
                find_best_pairs_plan(rack_tiles, &view.indicator, Some(req_id), 1, preserve_okey)
        {
            return Some(RequiredTilePlan::OpenPairs {
                plan,
                is_initial_open: false,
            });
        }

        None
    } else {
        // Unopened seat MUST open (series or pairs) AND play `req_tile` onto the table!
        let req_series = view.required_series_open_points();
        let req_pairs = view.required_pairs_open_count();

        // 1. Initial `OpenSeries` directly containing `req_id`.
        if let Some(plan) = find_best_series_plan(
            rack_tiles,
            &view.indicator,
            Some(req_id),
            req_series,
            preserve_okey,
        ) {
            return Some(RequiredTilePlan::OpenSeries {
                plan,
                is_initial_open: true,
            });
        }

        // 2. Initial `OpenPairs` directly containing `req_id`.
        if let Some(plan) = find_best_pairs_plan(
            rack_tiles,
            &view.indicator,
            Some(req_id),
            req_pairs,
            preserve_okey,
        ) {
            return Some(RequiredTilePlan::OpenPairs {
                plan,
                is_initial_open: true,
            });
        }

        // 3. Initial opening WITHOUT `req_id`, followed on the next action by laying off `req_id`
        // onto an already-existing table meld (guaranteed to remain available after opening!).
        let req_playable_on_existing_table = view
            .table_melds
            .iter()
            .any(|meld| !meld.possible_lay_offs(req_tile, &view.indicator).is_empty());
        if req_playable_on_existing_table {
            let without_req: Vec<Tile> = rack_tiles
                .iter()
                .copied()
                .filter(|t| t.id() != req_id)
                .collect();
            if let Some(plan) =
                find_best_series_plan(&without_req, &view.indicator, None, req_series, false)
            {
                return Some(RequiredTilePlan::OpenSeries {
                    plan,
                    is_initial_open: true,
                });
            }
            if let Some(plan) =
                find_best_pairs_plan(&without_req, &view.indicator, None, req_pairs, false)
            {
                return Some(RequiredTilePlan::OpenPairs {
                    plan,
                    is_initial_open: true,
                });
            }
        }

        None
    }
}

fn find_wildcard_swap_target(view: &Okey101PlayerView, tile: Tile) -> Option<MeldId> {
    view.table_melds
        .iter()
        .find(|meld| meld.can_lay_off(tile, LayOffPlacement::SwapWildcard, &view.indicator))
        .map(|meld| meld.id)
}

fn find_non_swap_lay_off_target(
    view: &Okey101PlayerView,
    tile: Tile,
) -> Option<(MeldId, LayOffPlacement)> {
    for meld in &view.table_melds {
        for placement in meld.possible_lay_offs(tile, &view.indicator) {
            if placement != LayOffPlacement::SwapWildcard {
                return Some((meld.id, placement));
            }
        }
    }
    None
}

fn plan_into_decision(plan: RequiredTilePlan, confidence: u8) -> Okey101Decision {
    match plan {
        RequiredTilePlan::LayOff {
            tile_id,
            target_meld_id,
            placement,
        } => {
            let reason = if placement == LayOffPlacement::SwapWildcard {
                HintReason::SwapTableWildcard {
                    tile_id,
                    meld_id: target_meld_id,
                }
            } else {
                HintReason::LayOffPlayableTile {
                    tile_id,
                    meld_id: target_meld_id,
                    placement,
                }
            };
            Okey101Decision {
                action: Okey101Action::LayOff {
                    tile_id,
                    target_meld_id,
                    placement,
                },
                reason,
                confidence,
            }
        }
        RequiredTilePlan::OpenSeries {
            plan,
            is_initial_open,
        } => {
            let meld_count = plan.melds.len();
            Okey101Decision {
                action: Okey101Action::OpenSeries { melds: plan.melds },
                reason: HintReason::OpenSeriesThresholdMet {
                    points: plan.total_points,
                    meld_count,
                    is_initial_open,
                },
                confidence,
            }
        }
        RequiredTilePlan::OpenPairs {
            plan,
            is_initial_open,
        } => {
            let pair_count = plan.pairs.len();
            Okey101Decision {
                action: Okey101Action::OpenPairs { pairs: plan.pairs },
                reason: HintReason::OpenPairsThresholdMet {
                    pair_count,
                    is_initial_open,
                },
                confidence,
            }
        }
    }
}
