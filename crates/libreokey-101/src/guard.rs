//! Client move-guard pre-check API (`işler taş` / penalty discard risk analysis).
//!
//! Designed for PC and Android UIs to warn or guard players before they accidentally discard a
//! playable tile (`işler taş`) or a non-winning real Okey wildcard (each incurring a `+101`
//! penalty in 101 Okey).

use libreokey_core::{Indicator, Rack, RackError, Seat, TileId};
use serde::{Deserialize, Serialize};

use crate::engine::Okey101State;
use crate::error::Okey101Error;
use crate::meld::{LayOffPlacement, MeldId, TableMeld};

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

/// Viewer-scoped inputs required to evaluate discard foul risk without accessing hidden state.
///
/// Used by both [`check_discard_risk`] (authoritative state) and viewer-scoped projections such
/// as `Okey101PlayerView` so clients and AI can run move-guard checks with zero hidden-information
/// leakage.
#[derive(Debug, Clone, Copy)]
pub struct DiscardRiskContext<'a> {
    /// Viewer's own rack.
    pub rack: &'a Rack,
    /// Round indicator (`gösterge`).
    pub indicator: Indicator,
    /// Publicly opened table melds.
    pub table_melds: &'a [TableMeld],
    /// Whether the viewer has already opened their hand this round.
    pub has_opened: bool,
    /// Whether the round has already concluded.
    pub round_finished: bool,
    /// Whether any current-turn discard-draw obligation has already been satisfied.
    pub discard_obligation_satisfied: bool,
    /// Configured foul penalty points (typically `101`).
    pub foul_penalty: i32,
}

/// Evaluates discard foul risk from viewer-scoped inputs in [`DiscardRiskContext`].
///
/// Returns [`Okey101Error::Rack`] with [`RackError::TileNotFound`] if `tile_id` is not on
/// `ctx.rack`.
pub fn evaluate_discard_risk(
    ctx: &DiscardRiskContext<'_>,
    tile_id: TileId,
) -> Result<DiscardRiskReport, Okey101Error> {
    let slot = ctx
        .rack
        .slot_of(tile_id)
        .ok_or(Okey101Error::Rack(RackError::TileNotFound(tile_id)))?;
    let tile = ctx
        .rack
        .get(slot)?
        .expect("slot_of returned an occupied slot");

    let is_real_okey_discard = ctx.indicator.is_real_okey(&tile);
    let mut playable_targets = Vec::new();
    for meld in ctx.table_melds {
        for placement in meld.possible_lay_offs(tile, &ctx.indicator) {
            playable_targets.push(LayOffTarget {
                meld_id: meld.id,
                placement,
            });
        }
    }
    let is_playable_on_table = !playable_targets.is_empty();

    let would_finish_round = !ctx.round_finished
        && ctx.has_opened
        && ctx.rack.tile_count() == 1
        && ctx.discard_obligation_satisfied;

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
    let expected_penalty = if is_safe { 0 } else { ctx.foul_penalty };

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
    let discard_obligation_satisfied =
        if state.current_turn() == seat && state.turn_drawn_from_discard().is_some() {
            state.turn_used_discard_tile()
        } else {
            true
        };

    let ctx = DiscardRiskContext {
        rack: state.rack(seat),
        indicator: state.indicator(),
        table_melds: state.table_melds(),
        has_opened: state.has_seat_opened(seat),
        round_finished: state.is_finished(),
        discard_obligation_satisfied,
        foul_penalty: state.config().foul_penalty,
    };

    evaluate_discard_risk(&ctx, tile_id)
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
