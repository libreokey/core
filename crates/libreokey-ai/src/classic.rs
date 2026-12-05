//! Klasik (Düz) Okey AI decision engine (`Easy`, `Medium`, `Hard`) supporting Solo and 2v2 Ortili.
//!
//! Operates strictly on [`ClassicPlayerView`] with zero access to hidden opponent hands or the
//! closed stock pile.

use libreokey_classic::{
    ClassicAction, FinishKind, TurnPhase, WINNING_HAND_SIZE, validate_winning_hand, win_penalty,
};
use libreokey_core::{GameRng, Tile, TileId};
use libreokey_view::ClassicPlayerView;

use crate::hand_eval::{evaluate_classic_hand, simple_local_tile_synergy};
use crate::hint::HintReason;
use crate::tile_counting::{VisibleTileTracker, defensive_discard_danger_classic};
use crate::{AiDifficulty, AiError};

/// Internal decision with structured rationale used by both the AI and Hint engines.
#[derive(Debug, Clone)]
pub(crate) struct ClassicDecision {
    pub action: ClassicAction,
    pub reason: HintReason,
    pub confidence: u8,
}

/// Chooses a legal Klasik (Düz) Okey action strictly from a viewer-scoped [`ClassicPlayerView`].
pub fn choose_classic_action(
    view: &ClassicPlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<ClassicAction, AiError> {
    Ok(decide_classic(view, difficulty, rng)?.action)
}

pub(crate) fn decide_classic(
    view: &ClassicPlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<ClassicDecision, AiError> {
    if view.is_finished() {
        return Err(AiError::RoundFinished);
    }
    if !view.is_my_turn() {
        return Err(AiError::NotYourTurn {
            expected: view.current_turn,
            viewer: view.viewer,
        });
    }

    // 1. Gösterge declaration (`DeclareIndicator`) when legal before first discard.
    if view.can_declare_indicator() {
        let should_declare = match difficulty {
            AiDifficulty::Easy => rng.gen_range_u32(2) == 0,
            AiDifficulty::Medium | AiDifficulty::Hard => true,
        };
        if should_declare {
            return Ok(ClassicDecision {
                action: ClassicAction::DeclareIndicator,
                reason: HintReason::DeclareIndicator,
                confidence: 98,
            });
        }
    }

    match view.turn_phase {
        TurnPhase::MustDraw => decide_classic_draw(view, difficulty, rng),
        TurnPhase::MustDiscard => decide_classic_discard(view, difficulty, rng),
        TurnPhase::Finished => Err(AiError::RoundFinished),
    }
}

fn decide_classic_draw(
    view: &ClassicPlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<ClassicDecision, AiError> {
    let top_discard = view.drawable_discard();
    let can_draw_stock = view.stock_remaining > 0;

    let Some(discard_tile) = top_discard else {
        if can_draw_stock {
            return Ok(ClassicDecision {
                action: ClassicAction::DrawFromStock,
                reason: HintReason::DrawStockSafe,
                confidence: 95,
            });
        }
        return Err(AiError::NoLegalAction {
            reason: "both center stock and previous discard pile are empty",
        });
    };

    if !can_draw_stock {
        return Ok(ClassicDecision {
            action: ClassicAction::DrawFromDiscard,
            reason: HintReason::DrawDiscardImprovesHand { tile: discard_tile },
            confidence: 90,
        });
    }

    let rack_tiles: Vec<Tile> = view.my_rack.tiles().collect();

    // Immediate winning check: does drawing `discard_tile` let us win on this very turn?
    if rack_tiles.len() == WINNING_HAND_SIZE {
        let mut with_discard = Vec::with_capacity(WINNING_HAND_SIZE + 1);
        with_discard.extend_from_slice(&rack_tiles);
        with_discard.push(discard_tile);
        if find_best_classic_finish(&with_discard, view, AiDifficulty::Hard, rng).is_some() {
            return Ok(ClassicDecision {
                action: ClassicAction::DrawFromDiscard,
                reason: HintReason::DrawDiscardToWin { tile: discard_tile },
                confidence: 100,
            });
        }
    }

    // Easy: local connectivity check with controlled noise.
    if difficulty == AiDifficulty::Easy {
        let synergy = simple_local_tile_synergy(discard_tile, &rack_tiles, &view.indicator, true);
        let take_discard = view.indicator.is_real_okey(&discard_tile)
            || (synergy >= 16 && rng.gen_range_u32(100) < 55);
        return if take_discard {
            Ok(ClassicDecision {
                action: ClassicAction::DrawFromDiscard,
                reason: HintReason::DrawDiscardImprovesHand { tile: discard_tile },
                confidence: 70,
            })
        } else {
            Ok(ClassicDecision {
                action: ClassicAction::DrawFromStock,
                reason: HintReason::DrawStockSafe,
                confidence: 70,
            })
        };
    }

    // Medium & Hard: evaluate hand-structure improvement if we take `discard_tile` and discard
    // our worst OTHER tile.
    let tracker =
        (difficulty == AiDifficulty::Hard).then(|| VisibleTileTracker::from_classic_view(view));

    let current_eval = evaluate_classic_hand(&rack_tiles, &view.indicator, tracker.as_ref());

    // Real Okey wildcard on discard pile is always worth drawing!
    if view.indicator.is_real_okey(&discard_tile) {
        return Ok(ClassicDecision {
            action: ClassicAction::DrawFromDiscard,
            reason: HintReason::DrawDiscardImprovesHand { tile: discard_tile },
            confidence: 96,
        });
    }

    // Simulate keeping `discard_tile` and dropping the best non-drawn tile.
    let mut best_after_score = i32::MIN;
    let mut best_after_melded = 0usize;
    let mut best_after_pairs = 0usize;
    let mut candidate_hand = Vec::with_capacity(rack_tiles.len());

    for skip_idx in 0..rack_tiles.len() {
        candidate_hand.clear();
        for (i, &t) in rack_tiles.iter().enumerate() {
            if i != skip_idx {
                candidate_hand.push(t);
            }
        }
        candidate_hand.push(discard_tile);
        let eval = evaluate_classic_hand(&candidate_hand, &view.indicator, tracker.as_ref());
        if eval.total_score > best_after_score {
            best_after_score = eval.total_score;
            best_after_melded = eval.melded_tiles;
            best_after_pairs = eval.pair_count;
        }
    }

    let improvement = best_after_score.saturating_sub(current_eval.total_score);
    let completes_meld = best_after_melded > current_eval.melded_tiles;
    let strengthens_pairs = best_after_pairs > current_eval.pair_count && best_after_pairs >= 5;

    let should_take = match difficulty {
        AiDifficulty::Medium => improvement >= 55 || (completes_meld && improvement >= 35),
        AiDifficulty::Hard => {
            improvement >= 60 || ((completes_meld || strengthens_pairs) && improvement >= 35)
        }
        AiDifficulty::Easy => unreachable!(),
    };

    if should_take {
        let confidence = (74 + (improvement / 10).clamp(0, 21)) as u8;
        Ok(ClassicDecision {
            action: ClassicAction::DrawFromDiscard,
            reason: HintReason::DrawDiscardImprovesHand { tile: discard_tile },
            confidence,
        })
    } else {
        let confidence = (75 + ((-improvement) / 10).clamp(0, 15)) as u8;
        Ok(ClassicDecision {
            action: ClassicAction::DrawFromStock,
            reason: HintReason::DrawStockSafe,
            confidence,
        })
    }
}

fn decide_classic_discard(
    view: &ClassicPlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Result<ClassicDecision, AiError> {
    let rack_tiles: Vec<Tile> = view.my_rack.tiles().collect();
    if rack_tiles.is_empty() {
        return Err(AiError::NoLegalAction {
            reason: "rack has no tiles to discard",
        });
    }

    // 1. Check immediate winning finishes (`FinishRound`).
    if rack_tiles.len() == WINNING_HAND_SIZE + 1
        && let Some((finish_kind, discarded_okey, discard_tile)) =
            find_best_classic_finish(&rack_tiles, view, difficulty, rng)
    {
        return Ok(ClassicDecision {
            action: ClassicAction::FinishRound { discard_tile },
            reason: HintReason::FinishRound {
                finish_kind,
                discarded_okey,
                discard_tile,
            },
            confidence: 100,
        });
    }

    // 2. Easy: simple local connectivity + controlled RNG noise.
    if difficulty == AiDifficulty::Easy {
        let mut best_tile = rack_tiles[0].id();
        let mut lowest_score = i32::MAX;
        for &tile in &rack_tiles {
            let base = simple_local_tile_synergy(tile, &rack_tiles, &view.indicator, true);
            let noise = rng.gen_range_u32(28) as i32;
            let score = base + noise;
            if score < lowest_score {
                lowest_score = score;
                best_tile = tile.id();
            }
        }
        return Ok(ClassicDecision {
            action: ClassicAction::Discard(best_tile),
            reason: HintReason::DiscardHighDeadwood { tile_id: best_tile },
            confidence: 65,
        });
    }

    // 3. Medium & Hard: evaluate all 15 post-discard 14-tile hands.
    let tracker =
        (difficulty == AiDifficulty::Hard).then(|| VisibleTileTracker::from_classic_view(view));

    let mut remaining = Vec::with_capacity(rack_tiles.len().saturating_sub(1));
    let mut evaluated: Vec<(Tile, i32, i32, i32)> = Vec::with_capacity(rack_tiles.len());
    // Tuple: (tile, combined_score, hand_score, danger)

    for (skip_idx, &candidate) in rack_tiles.iter().enumerate() {
        remaining.clear();
        for (i, &t) in rack_tiles.iter().enumerate() {
            if i != skip_idx {
                remaining.push(t);
            }
        }
        let hand_score =
            evaluate_classic_hand(&remaining, &view.indicator, tracker.as_ref()).total_score;
        let danger = match tracker.as_ref() {
            Some(t) => defensive_discard_danger_classic(view, t, candidate),
            None => {
                // On Medium, still never throw away a real Okey unnecessarily.
                if view.indicator.is_real_okey(&candidate) {
                    10_000
                } else {
                    0
                }
            }
        };
        let combined = hand_score - danger;
        evaluated.push((candidate, combined, hand_score, danger));
    }

    let best_combined = evaluated
        .iter()
        .map(|entry| entry.1)
        .max()
        .expect("rack is non-empty");
    let best_hand_only = evaluated
        .iter()
        .map(|entry| entry.2)
        .max()
        .expect("rack is non-empty");

    let tied_best: Vec<(Tile, i32, i32, i32)> = evaluated
        .iter()
        .copied()
        .filter(|entry| entry.1 == best_combined)
        .collect();
    let pick_idx = if tied_best.len() == 1 {
        0
    } else {
        rng.gen_range_u32(tied_best.len() as u32) as usize
    };
    let (chosen_tile, chosen_combined, chosen_hand, chosen_danger) = tied_best[pick_idx];

    // Second-best score gap for confidence calibration.
    let second_best = evaluated
        .iter()
        .filter(|e| e.0.id() != chosen_tile.id())
        .map(|e| e.1)
        .max()
        .unwrap_or(chosen_combined);
    let margin = (chosen_combined - second_best).max(0);
    let confidence = (70 + (margin / 6).clamp(0, 25)) as u8;

    let max_peer_danger = evaluated
        .iter()
        .filter(|e| e.0.id() != chosen_tile.id() && e.2 >= chosen_hand)
        .map(|e| e.3)
        .max()
        .unwrap_or(chosen_danger);

    let defensive_decided = difficulty == AiDifficulty::Hard
        && (chosen_hand < best_hand_only
            || chosen_danger <= -12
            || max_peer_danger >= chosen_danger + 15);
    let reason = if defensive_decided {
        HintReason::DiscardSafeDefensive {
            tile_id: chosen_tile.id(),
        }
    } else {
        HintReason::DiscardHighDeadwood {
            tile_id: chosen_tile.id(),
        }
    };

    Ok(ClassicDecision {
        action: ClassicAction::Discard(chosen_tile.id()),
        reason,
        confidence,
    })
}

fn find_best_classic_finish(
    rack_tiles: &[Tile],
    view: &ClassicPlayerView,
    difficulty: AiDifficulty,
    rng: &mut impl GameRng,
) -> Option<(FinishKind, bool, TileId)> {
    if rack_tiles.len() != WINNING_HAND_SIZE + 1 {
        return None;
    }

    let mut remaining = Vec::with_capacity(WINNING_HAND_SIZE);
    let mut finishes: Vec<(i32, FinishKind, bool, TileId)> = Vec::new();

    for (skip_idx, &candidate) in rack_tiles.iter().enumerate() {
        remaining.clear();
        for (i, &t) in rack_tiles.iter().enumerate() {
            if i != skip_idx {
                remaining.push(t);
            }
        }
        if let Some(winning_hand) = validate_winning_hand(&remaining, &view.indicator) {
            let finish_kind = winning_hand.finish_kind();
            let discarded_okey = view.indicator.is_real_okey(&candidate);
            let penalty = win_penalty(finish_kind, discarded_okey);
            finishes.push((penalty, finish_kind, discarded_okey, candidate.id()));
        }
    }

    if finishes.is_empty() {
        return None;
    }

    if difficulty == AiDifficulty::Easy {
        let idx = rng.gen_range_u32(finishes.len() as u32) as usize;
        let (_, kind, okey, id) = finishes[idx];
        return Some((kind, okey, id));
    }

    // Medium & Hard: strictly maximize win penalty (`8` Pairs+Okey > `4` Pairs/Okey > `2` Normal),
    // tie-breaking by preferring real-Okey discard.
    let best_key = finishes
        .iter()
        .map(|&(pen, _, okey, _)| (pen, okey))
        .max()
        .expect("finishes is non-empty");
    let best_candidates: Vec<_> = finishes
        .into_iter()
        .filter(|&(pen, _, okey, _)| (pen, okey) == best_key)
        .collect();
    let idx = if best_candidates.len() == 1 {
        0
    } else {
        rng.gen_range_u32(best_candidates.len() as u32) as usize
    };
    let (_, kind, okey, id) = best_candidates[idx];
    Some((kind, okey, id))
}
