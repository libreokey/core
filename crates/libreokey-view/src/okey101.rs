//! Zero-information-leakage [`Okey101PlayerView`] projection and [`Okey101PlayerEvent`] filtering
//! for 101 Okey.

use libreokey_101::{
    DiscardRiskContext, DiscardRiskReport, FoldingMode, LayOffPlacement, MeldId, Okey101Config,
    Okey101Error, Okey101Event, Okey101RoundSummary, Okey101State, OpeningRecord, PairMeld,
    PenaltyRecord, RoundOutcome, TableMeld, TurnPhase, evaluate_discard_risk,
};
use libreokey_core::{Indicator, PlayMode, Rack, Seat, Team, Tile, TileId};
use serde::{Deserialize, Serialize};

use crate::{FilterPlayerEvent, ProjectPlayerView};

/// Viewer-scoped, zero-information-leakage snapshot of a 101 Okey round.
///
/// Contains all publicly observable table state (melds, pairs, opening records, penalties,
/// face-up discards, tile counts, and turn state) plus **only** `viewer`'s own [`Rack`]. Neither
/// opponent racks nor the closed stock tile order/identities are ever represented in this type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Okey101PlayerView {
    /// Seat for which this view was projected.
    pub viewer: Seat,
    /// Rule configuration for the active round.
    pub config: Okey101Config,
    /// Round indicator tile (`gösterge`) determining the real Okey wildcard.
    pub indicator: Indicator,
    /// Seat that started the round with 22 tiles.
    pub starting_seat: Seat,
    /// Seat whose turn is currently active.
    pub current_turn: Seat,
    /// Current turn phase (`MustDraw`, `MustDiscard`, or `Finished`).
    pub turn_phase: TurnPhase,
    /// 1-based turn counter.
    pub turn_number: u32,
    /// Number of face-down tiles remaining in the center stock (never the tile identities/order).
    pub stock_remaining: usize,
    /// Publicly visible face-up discard piles indexed by [`Seat::index`] (oldest to newest).
    pub discard_piles: [Vec<Tile>; 4],
    /// Number of tiles currently held on each seat's rack, indexed by [`Seat::index`].
    pub seat_tile_counts: [usize; 4],
    /// All runs and sets publicly opened onto the table.
    pub table_melds: Vec<TableMeld>,
    /// All pairs (`çift`) publicly opened onto the table.
    pub table_pairs: Vec<PairMeld>,
    /// Public opening status/record per seat indexed by [`Seat::index`].
    pub openings: [Option<OpeningRecord>; 4],
    /// Highest initial series opening sum recorded so far this round, if any.
    pub highest_series_open: Option<u16>,
    /// Highest initial pairs opening count recorded so far this round, if any.
    pub highest_pairs_open: Option<usize>,
    /// All public in-round foul penalty records per seat indexed by [`Seat::index`].
    pub penalties: [Vec<PenaltyRecord>; 4],
    /// Publicly drawn discard tile that `current_turn` is still obligated to play onto the table
    /// before discarding, or `None` if no discard-draw obligation is pending.
    ///
    /// This field never leaks hidden tiles because it can only hold a [`TileId`] that was drawn
    /// face-up from a public discard pile and clears as soon as that tile is publicly played onto
    /// the table or the turn ends.
    pub must_use_discard_tile: Option<TileId>,
    /// Private rack belonging exclusively to [`Self::viewer`].
    pub my_rack: Rack,
    /// Completed round summary once the round has finished, or `None` while still in progress.
    pub summary: Option<Okey101RoundSummary>,
}

impl Okey101PlayerView {
    /// Projects `state` into an [`Okey101PlayerView`] scoped strictly to `viewer`.
    pub fn from_state(state: &Okey101State, viewer: Seat) -> Self {
        let discard_piles = Seat::ALL.map(|seat| state.discard_pile(seat).to_vec());
        let seat_tile_counts = Seat::ALL.map(|seat| state.rack(seat).tile_count());
        let openings = Seat::ALL.map(|seat| state.opening(seat));
        let penalties = Seat::ALL.map(|seat| state.penalties(seat).to_vec());
        let must_use_discard_tile = if state.turn_used_discard_tile() {
            None
        } else {
            state.turn_drawn_from_discard()
        };

        Self {
            viewer,
            config: state.config().clone(),
            indicator: state.indicator(),
            starting_seat: state.starting_seat(),
            current_turn: state.current_turn(),
            turn_phase: state.phase(),
            turn_number: state.turn_number(),
            stock_remaining: state.stock_remaining(),
            discard_piles,
            seat_tile_counts,
            table_melds: state.table_melds().to_vec(),
            table_pairs: state.table_pairs().to_vec(),
            openings,
            highest_series_open: state.highest_series_open(),
            highest_pairs_open: state.highest_pairs_open(),
            penalties,
            must_use_discard_tile,
            my_rack: state.rack(viewer).clone(),
            summary: state.summary().cloned(),
        }
    }

    /// Returns all face-up tiles discarded by `seat` from oldest (bottom) to newest (top).
    pub fn discard_pile(&self, seat: Seat) -> &[Tile] {
        &self.discard_piles[seat.index()]
    }

    /// Returns the most recently discarded tile on `seat`'s discard pile, if any.
    pub fn top_discard(&self, seat: Seat) -> Option<Tile> {
        self.discard_piles[seat.index()].last().copied()
    }

    /// Returns the top discard tile from `self.viewer.prev()` available to draw on `viewer`'s
    /// turn, if any.
    pub fn drawable_discard(&self) -> Option<Tile> {
        self.top_discard(self.viewer.prev())
    }

    /// Returns the number of tiles currently on `seat`'s rack.
    pub const fn tile_count(&self, seat: Seat) -> usize {
        self.seat_tile_counts[seat.index()]
    }

    /// Looks up a publicly opened table meld by its [`MeldId`].
    pub fn table_meld(&self, id: MeldId) -> Option<&TableMeld> {
        self.table_melds.iter().find(|meld| meld.id == id)
    }

    /// Returns `seat`'s public opening record, or `None` if `seat` has not yet opened.
    pub const fn opening(&self, seat: Seat) -> Option<OpeningRecord> {
        self.openings[seat.index()]
    }

    /// Returns `true` if `seat` has opened its hand.
    pub const fn has_seat_opened(&self, seat: Seat) -> bool {
        self.openings[seat.index()].is_some()
    }

    /// Returns `true` if either seat on `team` has opened its hand.
    pub const fn has_team_opened(&self, team: Team) -> bool {
        let [s1, s2] = team.seats();
        self.has_seat_opened(s1) || self.has_seat_opened(s2)
    }

    /// Returns `true` if `seat`'s partner across the table has opened their hand.
    pub const fn has_partner_opened(&self, seat: Seat) -> bool {
        self.has_seat_opened(seat.partner())
    }

    /// Returns all public in-round penalty records incurred by `seat`.
    pub fn penalties(&self, seat: Seat) -> &[PenaltyRecord] {
        &self.penalties[seat.index()]
    }

    /// Returns the total in-round penalty points accumulated by `seat`.
    pub fn total_penalty_points(&self, seat: Seat) -> i32 {
        self.penalties[seat.index()]
            .iter()
            .map(|record| record.points)
            .sum()
    }

    /// Returns the total in-round penalty points for all four seats indexed by [`Seat::index`].
    pub fn in_round_penalties(&self) -> [i32; 4] {
        Seat::ALL.map(|seat| self.total_penalty_points(seat))
    }

    /// Returns the combined in-round penalty points accumulated by both seats on `team`.
    pub fn team_penalty_points(&self, team: Team) -> i32 {
        let [s1, s2] = team.seats();
        self.total_penalty_points(s1) + self.total_penalty_points(s2)
    }

    /// Returns the minimum total meld points required for the next unopened seat to open via
    /// series, accounting for Katlamasız vs Katlamalı mode.
    pub const fn required_series_open_points(&self) -> u16 {
        match self.config.folding {
            FoldingMode::NonFolding => self.config.min_series_open,
            FoldingMode::Folding => match self.highest_series_open {
                None => self.config.min_series_open,
                Some(prev) => prev.saturating_add(1),
            },
        }
    }

    /// Returns the minimum number of pairs required for the next unopened seat to open via pairs,
    /// accounting for Katlamasız vs Katlamalı mode.
    pub const fn required_pairs_open_count(&self) -> usize {
        match self.config.folding {
            FoldingMode::NonFolding => self.config.min_pairs_open,
            FoldingMode::Folding => match self.highest_pairs_open {
                None => self.config.min_pairs_open,
                Some(prev) => prev.saturating_add(1),
            },
        }
    }

    /// Returns `true` if the round is active and it is currently `viewer`'s turn.
    pub const fn is_my_turn(&self) -> bool {
        self.current_turn as u8 == self.viewer as u8
            && !matches!(self.turn_phase, TurnPhase::Finished)
    }

    /// Returns `true` if the round has concluded.
    pub const fn is_finished(&self) -> bool {
        self.summary.is_some() || matches!(self.turn_phase, TurnPhase::Finished)
    }

    /// Returns the round outcome once the round has finished, or `None` while in progress.
    pub fn outcome(&self) -> Option<&RoundOutcome> {
        self.summary.as_ref().map(|summary| &summary.outcome)
    }

    /// Evaluates discard foul risk for a specific `tile_id` on `viewer`'s rack using strictly
    /// viewer-visible state (viewer's rack, public table melds, and indicator).
    ///
    /// Delegates to [`libreokey_101::evaluate_discard_risk`] for exact parity with the
    /// authoritative move-guard engine without accessing any hidden state.
    pub fn check_discard_risk(&self, tile_id: TileId) -> Result<DiscardRiskReport, Okey101Error> {
        let discard_obligation_satisfied =
            !(self.current_turn == self.viewer && self.must_use_discard_tile.is_some());

        let ctx = DiscardRiskContext {
            rack: &self.my_rack,
            indicator: self.indicator,
            table_melds: &self.table_melds,
            has_opened: self.has_seat_opened(self.viewer),
            round_finished: self.is_finished(),
            discard_obligation_satisfied,
            foul_penalty: self.config.foul_penalty,
        };

        evaluate_discard_risk(&ctx, tile_id)
    }

    /// Returns [`DiscardRiskReport`]s for every tile currently on `viewer`'s rack that would incur
    /// a foul penalty if discarded (`!report.is_safe`), using strictly viewer-visible state.
    pub fn discard_risks(&self) -> Vec<DiscardRiskReport> {
        self.my_rack
            .tiles()
            .filter_map(|tile| self.check_discard_risk(tile.id()).ok())
            .filter(|report| !report.is_safe)
            .collect()
    }
}

/// Viewer-scoped domain event for 101 Okey with private stock draws redacted for non-drawing
/// seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Okey101PlayerEvent {
    /// A new 101 Okey round was dealt and initialized.
    RoundStarted {
        /// Seat that received 22 tiles and acts first in [`TurnPhase::MustDiscard`].
        starting_seat: Seat,
        /// Round indicator tile (`gösterge`).
        indicator: Indicator,
        /// Active folding mode (`Katlamasız` or `Katlamalı`).
        folding: FoldingMode,
        /// Active play mode (`Solo` or `Partnership`).
        play_mode: PlayMode,
    },
    /// Active seat drew a tile from the face-down stock pile.
    ///
    /// `tile_id` is `Some(id)` **only** when `seat == viewer`; for all other seats it is `None`
    /// so opponent stock draws never leak.
    TileDrawnFromStock {
        /// Seat that drew.
        seat: Seat,
        /// Drawn tile identifier if `seat == viewer`, or `None` when redacted for other viewers.
        tile_id: Option<TileId>,
        /// Tiles remaining in the stock after the draw.
        stock_remaining: usize,
    },
    /// Active seat took the face-up top discard tile from the previous player.
    TileDrawnFromDiscard {
        /// Seat that took the discard.
        seat: Seat,
        /// Previous seat whose discard pile was drawn from.
        from_seat: Seat,
        /// Publicly visible taken tile identifier.
        tile_id: TileId,
    },
    /// Active seat placed one or more validated runs/sets onto the table.
    SeriesOpened {
        /// Seat that placed the melds.
        seat: Seat,
        /// Assigned table meld IDs in submission order.
        meld_ids: Vec<MeldId>,
        /// Sum of point values of the melds opened in this action.
        total_points: u16,
        /// `true` if this action was the seat's initial opening.
        is_initial_open: bool,
    },
    /// Active seat placed one or more validated pairs onto the table.
    PairsOpened {
        /// Seat that placed the pairs.
        seat: Seat,
        /// Number of pairs placed in this action.
        pair_count: usize,
        /// `true` if this action was the seat's initial opening.
        is_initial_open: bool,
    },
    /// Active seat laid off a tile onto a publicly opened table meld.
    TileLaidOff {
        /// Seat that performed the lay-off.
        seat: Seat,
        /// Tile placed onto the table meld.
        tile_id: TileId,
        /// Target table meld identifier.
        target_meld_id: MeldId,
        /// Placement mode used.
        placement: LayOffPlacement,
        /// Previously public real Okey tile ID retrieved from the table meld on `SwapWildcard`.
        retrieved_wildcard: Option<TileId>,
    },
    /// Active seat discarded a tile face-up onto their discard pile.
    TileDiscarded {
        /// Seat that discarded.
        seat: Seat,
        /// Discarded tile identifier.
        tile_id: TileId,
    },
    /// An in-round foul penalty (default `+101`) was recorded against a seat.
    PenaltyApplied(PenaltyRecord),
    /// Turn advanced counter-clockwise to the next seat.
    TurnAdvanced {
        /// Next active seat.
        next_seat: Seat,
        /// New 1-based turn counter.
        turn_number: u32,
    },
    /// Round concluded with a winner or stock-exhaustion draw.
    RoundFinished(Box<Okey101RoundSummary>),
}

/// Projects an authoritative [`Okey101State`] into an [`Okey101PlayerView`] for `viewer`.
pub fn project_okey101_view(state: &Okey101State, viewer: Seat) -> Okey101PlayerView {
    Okey101PlayerView::from_state(state, viewer)
}

/// Filters a single authoritative [`Okey101Event`] into an [`Okey101PlayerEvent`] for `viewer`.
///
/// Redacts the drawn tile ID to `None` when another seat draws from the face-down stock.
pub fn filter_okey101_event(event: &Okey101Event, viewer: Seat) -> Okey101PlayerEvent {
    match event {
        Okey101Event::RoundStarted {
            starting_seat,
            indicator,
            folding,
            play_mode,
        } => Okey101PlayerEvent::RoundStarted {
            starting_seat: *starting_seat,
            indicator: *indicator,
            folding: *folding,
            play_mode: *play_mode,
        },
        Okey101Event::TileDrawnFromStock {
            seat,
            tile_id,
            stock_remaining,
        } => Okey101PlayerEvent::TileDrawnFromStock {
            seat: *seat,
            tile_id: (*seat == viewer).then_some(*tile_id),
            stock_remaining: *stock_remaining,
        },
        Okey101Event::TileDrawnFromDiscard {
            seat,
            from_seat,
            tile_id,
        } => Okey101PlayerEvent::TileDrawnFromDiscard {
            seat: *seat,
            from_seat: *from_seat,
            tile_id: *tile_id,
        },
        Okey101Event::SeriesOpened {
            seat,
            meld_ids,
            total_points,
            is_initial_open,
        } => Okey101PlayerEvent::SeriesOpened {
            seat: *seat,
            meld_ids: meld_ids.clone(),
            total_points: *total_points,
            is_initial_open: *is_initial_open,
        },
        Okey101Event::PairsOpened {
            seat,
            pair_count,
            is_initial_open,
        } => Okey101PlayerEvent::PairsOpened {
            seat: *seat,
            pair_count: *pair_count,
            is_initial_open: *is_initial_open,
        },
        Okey101Event::TileLaidOff {
            seat,
            tile_id,
            target_meld_id,
            placement,
            retrieved_wildcard,
        } => Okey101PlayerEvent::TileLaidOff {
            seat: *seat,
            tile_id: *tile_id,
            target_meld_id: *target_meld_id,
            placement: *placement,
            retrieved_wildcard: *retrieved_wildcard,
        },
        Okey101Event::TileDiscarded { seat, tile_id } => Okey101PlayerEvent::TileDiscarded {
            seat: *seat,
            tile_id: *tile_id,
        },
        Okey101Event::PenaltyApplied(record) => Okey101PlayerEvent::PenaltyApplied(*record),
        Okey101Event::TurnAdvanced {
            next_seat,
            turn_number,
        } => Okey101PlayerEvent::TurnAdvanced {
            next_seat: *next_seat,
            turn_number: *turn_number,
        },
        Okey101Event::RoundFinished(summary) => Okey101PlayerEvent::RoundFinished(summary.clone()),
    }
}

/// Filters a slice of authoritative [`Okey101Event`]s for `viewer`, preserving order.
pub fn filter_okey101_events(events: &[Okey101Event], viewer: Seat) -> Vec<Okey101PlayerEvent> {
    events
        .iter()
        .map(|event| filter_okey101_event(event, viewer))
        .collect()
}

impl ProjectPlayerView for Okey101State {
    type View = Okey101PlayerView;

    fn project_view(&self, viewer: Seat) -> Self::View {
        project_okey101_view(self, viewer)
    }
}

impl FilterPlayerEvent for Okey101Event {
    type PlayerEvent = Okey101PlayerEvent;

    fn filter_for_seat(&self, viewer: Seat) -> Self::PlayerEvent {
        filter_okey101_event(self, viewer)
    }
}
