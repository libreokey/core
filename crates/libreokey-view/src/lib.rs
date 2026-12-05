//! Zero-information-leakage [`PlayerView`] projection and [`PlayerEvent`] filtering layer for
//! LibreOkey.
//!
//! This crate enforces the anti-cheat information boundary between the authoritative game engines
//! ([`libreokey_classic::ClassicState`], [`libreokey_101::Okey101State`], and future variants) and
//! every untrusted consumer (network clients, desktop/mobile UIs, and AI/hint engines):
//! - **State projection ([`ProjectPlayerView`])**: projects an authoritative state into a
//!   viewer-scoped snapshot ([`ClassicPlayerView`], [`Okey101PlayerView`], or unified
//!   [`PlayerView`]) containing only public table state and `viewer`'s own [`Rack`]. Opponent
//!   racks and the closed stock deck's tile identities/ordering are never exposed.
//! - **Event filtering ([`FilterPlayerEvent`])**: redacts private stock draws so only the drawing
//!   seat observes the drawn tile while all other seats receive `None`.

pub mod classic;
pub mod okey101;

use libreokey_core::{Indicator, Rack, Seat, Tile, VariantId};
use serde::{Deserialize, Serialize};

pub use classic::{
    ClassicPlayerEvent, ClassicPlayerView, filter_classic_event, filter_classic_events,
    project_classic_view,
};
pub use okey101::{
    Okey101PlayerEvent, Okey101PlayerView, filter_okey101_event, filter_okey101_events,
    project_okey101_view,
};

/// Projects an authoritative round state into a zero-information-leakage view scoped to a single
/// [`Seat`].
///
/// Implementations must guarantee **non-interference**: mutating hidden opponent rack contents or
/// permuting/replacing tiles in the closed stock pile (while preserving public counts) must not
/// alter the projected view for `viewer`.
pub trait ProjectPlayerView {
    /// Viewer-scoped state snapshot type produced for a seat.
    type View;

    /// Projects the authoritative state into a viewer-scoped snapshot for `viewer`.
    fn project_view(&self, viewer: Seat) -> Self::View;

    /// Projects the authoritative state into snapshots for all four seats in [`Seat::ALL`] order
    /// (`[South, East, North, West]`).
    fn project_all_views(&self) -> [Self::View; 4] {
        Seat::ALL.map(|seat| self.project_view(seat))
    }
}

/// Filters an authoritative domain event into a viewer-scoped event that redacts private
/// information belonging to other seats.
pub trait FilterPlayerEvent {
    /// Viewer-scoped event type produced after redaction.
    type PlayerEvent;

    /// Produces the redacted event visible to `viewer`.
    fn filter_for_seat(&self, viewer: Seat) -> Self::PlayerEvent;
}

/// Filters a slice of authoritative domain events for `viewer`, preserving event order.
pub fn filter_events<E: FilterPlayerEvent>(events: &[E], viewer: Seat) -> Vec<E::PlayerEvent> {
    events
        .iter()
        .map(|event| event.filter_for_seat(viewer))
        .collect()
}

/// Polymorphic viewer-scoped state snapshot across supported Okey variants.
///
/// Enables AI engines and the client-server network protocol to transport and inspect views
/// uniformly while preserving variant-specific rules and zero-leakage guarantees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "variant", content = "view", rename_all = "snake_case")]
pub enum PlayerView {
    /// Viewer-scoped snapshot of a Klasik (Düz) Okey round.
    Classic(Box<ClassicPlayerView>),
    /// Viewer-scoped snapshot of a 101 Okey round.
    Okey101(Box<Okey101PlayerView>),
}

impl PlayerView {
    /// Returns the canonical variant slug ([`VariantId::CLASSIC`] or [`VariantId::OKEY_101`]).
    pub const fn variant_id(&self) -> &'static str {
        match self {
            Self::Classic(_) => VariantId::CLASSIC,
            Self::Okey101(_) => VariantId::OKEY_101,
        }
    }

    /// Returns the seat for which this view was projected.
    pub fn viewer(&self) -> Seat {
        match self {
            Self::Classic(v) => v.viewer,
            Self::Okey101(v) => v.viewer,
        }
    }

    /// Returns the round indicator tile (`gösterge`).
    pub fn indicator(&self) -> Indicator {
        match self {
            Self::Classic(v) => v.indicator,
            Self::Okey101(v) => v.indicator,
        }
    }

    /// Returns the seat that started the round.
    pub fn starting_seat(&self) -> Seat {
        match self {
            Self::Classic(v) => v.starting_seat,
            Self::Okey101(v) => v.starting_seat,
        }
    }

    /// Returns the seat whose turn is currently active.
    pub fn current_turn(&self) -> Seat {
        match self {
            Self::Classic(v) => v.current_turn,
            Self::Okey101(v) => v.current_turn,
        }
    }

    /// Returns the 1-based turn counter.
    pub fn turn_number(&self) -> u32 {
        match self {
            Self::Classic(v) => v.turn_number,
            Self::Okey101(v) => v.turn_number,
        }
    }

    /// Returns the number of face-down tiles remaining in the center stock.
    pub fn stock_remaining(&self) -> usize {
        match self {
            Self::Classic(v) => v.stock_remaining,
            Self::Okey101(v) => v.stock_remaining,
        }
    }

    /// Returns a read-only reference to `viewer`'s private rack.
    pub fn my_rack(&self) -> &Rack {
        match self {
            Self::Classic(v) => &v.my_rack,
            Self::Okey101(v) => &v.my_rack,
        }
    }

    /// Returns all face-up tiles discarded by `seat` from oldest to newest.
    pub fn discard_pile(&self, seat: Seat) -> &[Tile] {
        match self {
            Self::Classic(v) => v.discard_pile(seat),
            Self::Okey101(v) => v.discard_pile(seat),
        }
    }

    /// Returns the top (most recently discarded) tile on `seat`'s discard pile, if any.
    pub fn top_discard(&self, seat: Seat) -> Option<Tile> {
        match self {
            Self::Classic(v) => v.top_discard(seat),
            Self::Okey101(v) => v.top_discard(seat),
        }
    }

    /// Returns the tile counts for all four seats indexed by [`Seat::index`].
    pub fn seat_tile_counts(&self) -> [usize; 4] {
        match self {
            Self::Classic(v) => v.seat_tile_counts,
            Self::Okey101(v) => v.seat_tile_counts,
        }
    }

    /// Returns `true` if the round is active and it is currently `viewer`'s turn.
    pub fn is_my_turn(&self) -> bool {
        match self {
            Self::Classic(v) => v.is_my_turn(),
            Self::Okey101(v) => v.is_my_turn(),
        }
    }

    /// Returns `true` if the round has concluded.
    pub fn is_finished(&self) -> bool {
        match self {
            Self::Classic(v) => v.is_finished(),
            Self::Okey101(v) => v.is_finished(),
        }
    }

    /// Returns the inner [`ClassicPlayerView`] if this is a Klasik Okey view.
    pub fn as_classic(&self) -> Option<&ClassicPlayerView> {
        match self {
            Self::Classic(v) => Some(v),
            Self::Okey101(_) => None,
        }
    }

    /// Returns the inner [`Okey101PlayerView`] if this is a 101 Okey view.
    pub fn as_okey101(&self) -> Option<&Okey101PlayerView> {
        match self {
            Self::Classic(_) => None,
            Self::Okey101(v) => Some(v),
        }
    }
}

impl From<ClassicPlayerView> for PlayerView {
    fn from(view: ClassicPlayerView) -> Self {
        Self::Classic(Box::new(view))
    }
}

impl From<Okey101PlayerView> for PlayerView {
    fn from(view: Okey101PlayerView) -> Self {
        Self::Okey101(Box::new(view))
    }
}

/// Polymorphic viewer-scoped domain event across supported Okey variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "variant", content = "payload", rename_all = "snake_case")]
pub enum PlayerEvent {
    /// Redacted event from a Klasik (Düz) Okey round.
    Classic(ClassicPlayerEvent),
    /// Redacted event from a 101 Okey round.
    Okey101(Okey101PlayerEvent),
}

impl PlayerEvent {
    /// Returns the canonical variant slug ([`VariantId::CLASSIC`] or [`VariantId::OKEY_101`]).
    pub const fn variant_id(&self) -> &'static str {
        match self {
            Self::Classic(_) => VariantId::CLASSIC,
            Self::Okey101(_) => VariantId::OKEY_101,
        }
    }

    /// Returns the inner [`ClassicPlayerEvent`] if this is a Klasik Okey event.
    pub const fn as_classic(&self) -> Option<&ClassicPlayerEvent> {
        match self {
            Self::Classic(event) => Some(event),
            Self::Okey101(_) => None,
        }
    }

    /// Returns the inner [`Okey101PlayerEvent`] if this is a 101 Okey event.
    pub const fn as_okey101(&self) -> Option<&Okey101PlayerEvent> {
        match self {
            Self::Classic(_) => None,
            Self::Okey101(event) => Some(event),
        }
    }
}

impl From<ClassicPlayerEvent> for PlayerEvent {
    fn from(event: ClassicPlayerEvent) -> Self {
        Self::Classic(event)
    }
}

impl From<Okey101PlayerEvent> for PlayerEvent {
    fn from(event: Okey101PlayerEvent) -> Self {
        Self::Okey101(event)
    }
}
