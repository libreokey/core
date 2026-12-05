//! Client move-guard pre-check API (`işler taş` / penalty discard risk analysis).
//!
//! Designed for PC and Android UIs to warn or guard players before they accidentally discard a
//! playable tile (`işler taş`) or a non-winning real Okey wildcard (each incurring a `+101`
//! penalty in 101 Okey).

use libreokey_core::{Seat, TileId};
use serde::{Deserialize, Serialize};

use crate::engine::Okey101State;
use crate::error::Okey101Error;
use crate::meld::{LayOffPlacement, MeldId};

/// A specific table meld and placement onto which a tile could be laid off (`işleme`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LayOffTarget {
    /// Table meld identifier that accepts the tile.
    pub meld_id: MeldId,
    /// Placement mode on that meld.
    pub placement: LayOffPlacement,
}

/// Structured, localization-friendly reason a discard would incur a penalty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum DiscardRiskReason {
    /// Tile can be laid off (`işler taş`) onto an opened table meld.
    PlayableOnTableMeld {
        /// Table meld onto which the tile fits.
        meld_id: MeldId,
    },
    /// Tile is a real Okey wildcard and discarding it will not finish the round.
    DiscardingRealOkey,
}

/// Pre-check report assessing the penalty risk of discarding a specific tile from a seat's rack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscardRiskReport {
    /// Physical tile evaluated.
    pub tile_id: TileId,
    /// `true` if discarding this tile will incur zero foul penalty.
    pub is_safe: bool,
    /// Expected foul penalty points if discarded (`0` when safe, typically `101` when risky).
    pub expected_penalty: i32,
    /// `true` if this tile fits onto at least one opened table meld.
    pub is_playable_on_table: bool,
    /// Every `(MeldId, LayOffPlacement)` onto which this tile can legally be laid off.
    pub playable_targets: Vec<LayOffTarget>,
    /// `true` if this tile is a real Okey wildcard for the current round.
    pub is_real_okey_discard: bool,
    /// `true` if discarding this tile immediately wins the round (in which case discarding even
    /// a real Okey or playable tile is safe and incurs no penalty).
    pub would_finish_round: bool,
    /// Structured list of reasons why discarding this tile would incur a penalty (empty if safe).
    pub reasons: Vec<DiscardRiskReason>,
}

/// Evaluates whether discarding `tile_id` from `seat`'s rack is safe or would trigger a `+101`
/// foul penalty (either as an `işler taş` playable on an opened table meld, or as a non-winning
/// real Okey discard).
///
/// Returns [`Okey101Error::Rack`] with `TileNotFound` if `tile_id` is not on `seat`'s rack.
pub fn check_discard_risk(
    state: &Okey101State,
    seat: Seat,
    tile_id: TileId,
) -> Result<DiscardRiskReport, Okey101Error> {
    let tile = state.find_tile_on_rack(seat, tile_id)?;
    let indicator = state.indicator();

    let is_real_okey_discard = indicator.is_real_okey(&tile);
    let mut playable_targets = Vec::new();
    for meld in state.table_melds() {
        for placement in meld.possible_lay_offs(tile, &indicator) {
            playable_targets.push(LayOffTarget {
                meld_id: meld.id,
                placement,
            });
        }
    }
    let is_playable_on_table = !playable_targets.is_empty();

    let discard_obligation_satisfied =
        if state.current_turn() == seat && state.turn_drawn_from_discard().is_some() {
            state.turn_used_discard_tile()
        } else {
            true
        };

    let would_finish_round = !state.is_finished()
        && state.has_seat_opened(seat)
        && state.rack(seat).tile_count() == 1
        && discard_obligation_satisfied;

    let mut reasons = Vec::new();
    if !would_finish_round {
        if is_real_okey_discard {
            reasons.push(DiscardRiskReason::DiscardingRealOkey);
        } else if is_playable_on_table {
            let mut seen_melds = Vec::new();
            for target in &playable_targets {
                if !seen_melds.contains(&target.meld_id) {
                    seen_melds.push(target.meld_id);
                    reasons.push(DiscardRiskReason::PlayableOnTableMeld {
                        meld_id: target.meld_id,
                    });
                }
            }
        }
    }

    let is_safe = reasons.is_empty();
    let expected_penalty = if is_safe {
        0
    } else {
        state.config().foul_penalty
    };

    Ok(DiscardRiskReport {
        tile_id,
        is_safe,
        expected_penalty,
        is_playable_on_table,
        playable_targets,
        is_real_okey_discard,
        would_finish_round,
        reasons,
    })
}

/// Returns [`DiscardRiskReport`]s for every tile currently on `seat`'s rack that would incur a
/// foul penalty if discarded (i.e. `!report.is_safe`).
///
/// Useful for highlighting risky tiles (`işler taş` and non-winning real Okeys) on a player's
/// rack in desktop and mobile clients.
pub fn list_risky_discards(state: &Okey101State, seat: Seat) -> Vec<DiscardRiskReport> {
    state
        .rack(seat)
        .tiles()
        .filter_map(|tile| check_discard_risk(state, seat, tile.id()).ok())
        .filter(|report| !report.is_safe)
        .collect()
}
