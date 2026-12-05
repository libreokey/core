//! Zero-information-leakage [`ClassicPlayerView`] projection and [`ClassicPlayerEvent`] filtering
//! for Klasik (Düz) Okey.

use libreokey_classic::{
    ClassicConfig, ClassicEvent, ClassicRoundSummary, ClassicState, RoundOutcome, TurnPhase,
};
use libreokey_core::{Indicator, PlayMode, Rack, Seat, Tile};
use serde::{Deserialize, Serialize};

use crate::{FilterPlayerEvent, ProjectPlayerView};

/// Viewer-scoped, zero-information-leakage snapshot of a Klasik (Düz) Okey round.
///
/// Contains all publicly observable table state plus **only** `viewer`'s own [`Rack`]. Neither
/// opponent racks nor the closed stock tile order/identities are ever represented in this type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicPlayerView {
    /// Seat for which this view was projected.
    pub viewer: Seat,
    /// Table configuration for the active round.
    pub config: ClassicConfig,
    /// Round indicator tile (`gösterge`) determining the real Okey wildcard.
    pub indicator: Indicator,
    /// Seat that started the round with 15 tiles.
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
    /// Whether each seat has already discarded at least once this round, indexed by [`Seat::index`].
    pub has_discarded: [bool; 4],
    /// Seat that publicly declared gösterge during this round, if any.
    pub indicator_declared_by: Option<Seat>,
    /// Private rack belonging exclusively to [`Self::viewer`].
    pub my_rack: Rack,
    /// Completed round summary once the round has finished, or `None` while still in progress.
    pub summary: Option<ClassicRoundSummary>,
}

impl ClassicPlayerView {
    /// Projects `state` into a [`ClassicPlayerView`] scoped strictly to `viewer`.
    pub fn from_state(state: &ClassicState, viewer: Seat) -> Self {
        let discard_piles = Seat::ALL.map(|seat| state.discard_pile(seat).to_vec());
        let seat_tile_counts = Seat::ALL.map(|seat| state.rack(seat).tile_count());
        let has_discarded = Seat::ALL.map(|seat| state.has_discarded(seat));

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
            has_discarded,
            indicator_declared_by: state.indicator_declared_by(),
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

    /// Returns the top discard tile from `self.viewer.prev()` that `viewer` could draw on their
    /// turn, if any.
    pub fn drawable_discard(&self) -> Option<Tile> {
        self.top_discard(self.viewer.prev())
    }

    /// Returns the number of tiles currently on `seat`'s rack.
    pub const fn tile_count(&self, seat: Seat) -> usize {
        self.seat_tile_counts[seat.index()]
    }

    /// Returns `true` if the round is active and it is currently `viewer`'s turn.
    pub const fn is_my_turn(&self) -> bool {
        self.current_turn as u8 == self.viewer as u8
            && !matches!(self.turn_phase, TurnPhase::Finished)
    }

    /// Returns `true` if the round has concluded.
    pub const fn is_finished(&self) -> bool {
        matches!(self.turn_phase, TurnPhase::Finished)
    }

    /// Returns the round outcome once the round has finished, or `None` while in progress.
    pub fn outcome(&self) -> Option<&RoundOutcome> {
        self.summary.as_ref().map(|summary| &summary.outcome)
    }

    /// Returns `true` if `viewer` can legally submit `ClassicAction::DeclareIndicator` right now,
    /// computed strictly from viewer-visible information.
    pub fn can_declare_indicator(&self) -> bool {
        self.is_my_turn()
            && self.config.allow_indicator_declaration
            && self.indicator_declared_by.is_none()
            && !self.has_discarded[self.viewer.index()]
            && self
                .my_rack
                .tiles()
                .any(|tile| self.indicator.is_matching_indicator(&tile))
    }
}

/// Viewer-scoped domain event for Klasik (Düz) Okey with private stock draws redacted for
/// non-drawing seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ClassicPlayerEvent {
    /// A new round was dealt and started.
    RoundStarted {
        /// Play mode (`Solo` or `Partnership`).
        play_mode: PlayMode,
        /// Starting seat holding 15 tiles.
        starting_seat: Seat,
        /// Round indicator tile (`gösterge`).
        indicator: Indicator,
        /// Number of tiles left in the center stock after the initial deal.
        stock_remaining: usize,
    },
    /// A seat publicly declared gösterge by revealing the matching indicator tile before its first
    /// discard.
    IndicatorDeclared {
        /// Seat that declared gösterge.
        seat: Seat,
        /// Physical copy of the indicator tile held and revealed by `seat`.
        tile: Tile,
    },
    /// A seat drew a tile from the face-down center stock.
    ///
    /// `tile` is `Some(drawn)` **only** when `seat == viewer`; for all other seats it is `None`
    /// so opponent stock draws never leak.
    TileDrawnFromStock {
        /// Seat that drew the tile.
        seat: Seat,
        /// Drawn tile if `seat == viewer`, or `None` when redacted for other viewers.
        tile: Option<Tile>,
        /// Number of tiles remaining in the center stock after this draw.
        stock_remaining: usize,
    },
    /// A seat drew the face-up top tile from the previous seat's discard pile.
    TileDrawnFromDiscard {
        /// Seat that drew the tile.
        seat: Seat,
        /// Seat whose discard pile provided the tile (`seat.prev()`).
        from_seat: Seat,
        /// Publicly visible drawn tile.
        tile: Tile,
    },
    /// A seat discarded a tile face-up onto its discard pile.
    TileDiscarded {
        /// Seat that discarded the tile.
        seat: Seat,
        /// Discarded tile.
        tile: Tile,
    },
    /// The round ended (either by a winning finish or by stock-exhaustion draw).
    RoundEnded {
        /// Complete round summary including outcome and computed score deltas.
        summary: ClassicRoundSummary,
    },
}

/// Projects an authoritative [`ClassicState`] into a [`ClassicPlayerView`] for `viewer`.
pub fn project_classic_view(state: &ClassicState, viewer: Seat) -> ClassicPlayerView {
    ClassicPlayerView::from_state(state, viewer)
}

/// Filters a single authoritative [`ClassicEvent`] into a [`ClassicPlayerEvent`] for `viewer`.
///
/// Redacts the drawn tile to `None` when another seat draws from the face-down stock.
pub fn filter_classic_event(event: &ClassicEvent, viewer: Seat) -> ClassicPlayerEvent {
    match event {
        ClassicEvent::RoundStarted {
            play_mode,
            starting_seat,
            indicator,
            stock_remaining,
        } => ClassicPlayerEvent::RoundStarted {
            play_mode: *play_mode,
            starting_seat: *starting_seat,
            indicator: *indicator,
            stock_remaining: *stock_remaining,
        },
        ClassicEvent::IndicatorDeclared { seat, tile } => ClassicPlayerEvent::IndicatorDeclared {
            seat: *seat,
            tile: *tile,
        },
        ClassicEvent::TileDrawnFromStock {
            seat,
            tile,
            stock_remaining,
        } => ClassicPlayerEvent::TileDrawnFromStock {
            seat: *seat,
            tile: (*seat == viewer).then_some(*tile),
            stock_remaining: *stock_remaining,
        },
        ClassicEvent::TileDrawnFromDiscard {
            seat,
            from_seat,
            tile,
        } => ClassicPlayerEvent::TileDrawnFromDiscard {
            seat: *seat,
            from_seat: *from_seat,
            tile: *tile,
        },
        ClassicEvent::TileDiscarded { seat, tile } => ClassicPlayerEvent::TileDiscarded {
            seat: *seat,
            tile: *tile,
        },
        ClassicEvent::RoundEnded { summary } => ClassicPlayerEvent::RoundEnded {
            summary: summary.clone(),
        },
    }
}

/// Filters a slice of authoritative [`ClassicEvent`]s for `viewer`, preserving order.
pub fn filter_classic_events(events: &[ClassicEvent], viewer: Seat) -> Vec<ClassicPlayerEvent> {
    events
        .iter()
        .map(|event| filter_classic_event(event, viewer))
        .collect()
}

impl ProjectPlayerView for ClassicState {
    type View = ClassicPlayerView;

    fn project_view(&self, viewer: Seat) -> Self::View {
        project_classic_view(self, viewer)
    }
}

impl FilterPlayerEvent for ClassicEvent {
    type PlayerEvent = ClassicPlayerEvent;

    fn filter_for_seat(&self, viewer: Seat) -> Self::PlayerEvent {
        filter_classic_event(self, viewer)
    }
}
