//! Publicly visible tile counting (`Taş Sayma`) and defensive discard evaluation.
//!
//! Strictly operates on [`ClassicPlayerView`] and [`Okey101PlayerView`], counting only tiles
//! visible to the acting seat (round indicator, face-up discard piles, opened 101 table melds and
//! pairs, and the viewer's own rack). Never accesses hidden opponent hands or the closed stock.

use std::collections::HashSet;

use libreokey_101::OpenKind;
use libreokey_core::{EffectiveTile, Indicator, PlayMode, Tile, TileColor, TileFace, TileId};
use libreokey_view::{ClassicPlayerView, Okey101PlayerView};

/// Converts a [`TileColor`] to a canonical index in `0..4`.
#[inline]
pub(crate) const fn color_index(color: TileColor) -> usize {
    match color {
        TileColor::Red => 0,
        TileColor::Yellow => 1,
        TileColor::Blue => 2,
        TileColor::Black => 3,
    }
}

/// Converts a [`TileFace`] to a canonical index in `0..52`.
#[inline]
pub(crate) const fn face_index(face: TileFace) -> usize {
    color_index(face.color) * 13 + (face.number.value() as usize - 1)
}

/// Tracks all publicly visible physical tiles (out of 2 copies per effective face and 2 real
/// Okeys in a standard 106-tile deck) strictly from a player view.
#[derive(Debug, Clone)]
pub(crate) struct VisibleTileTracker {
    indicator: Indicator,
    seen_ids: HashSet<TileId>,
    /// Total copies seen across all visible zones (including `my_rack`), capped at 2.
    fixed_seen: [u8; 52],
    /// Total real Okey wildcards seen across all visible zones (including `my_rack`), capped at 2.
    wildcards_seen: u8,
}

impl VisibleTileTracker {
    fn new(indicator: Indicator) -> Self {
        let mut tracker = Self {
            indicator,
            seen_ids: HashSet::with_capacity(64),
            fixed_seen: [0; 52],
            wildcards_seen: 0,
        };
        tracker.observe(indicator.tile());
        tracker
    }

    /// Builds a tracker from strictly viewer-visible Klasik Okey state.
    pub(crate) fn from_classic_view(view: &ClassicPlayerView) -> Self {
        let mut tracker = Self::new(view.indicator);
        for pile in &view.discard_piles {
            for &tile in pile {
                tracker.observe(tile);
            }
        }
        for tile in view.my_rack.tiles() {
            tracker.observe(tile);
        }
        tracker
    }

    /// Builds a tracker from strictly viewer-visible 101 Okey state.
    pub(crate) fn from_okey101_view(view: &Okey101PlayerView) -> Self {
        let mut tracker = Self::new(view.indicator);
        for pile in &view.discard_piles {
            for &tile in pile {
                tracker.observe(tile);
            }
        }
        for meld in &view.table_melds {
            for slot in &meld.slots {
                tracker.observe(slot.tile);
            }
        }
        for pair in &view.table_pairs {
            tracker.observe(pair.tiles[0]);
            tracker.observe(pair.tiles[1]);
        }
        for tile in view.my_rack.tiles() {
            tracker.observe(tile);
        }
        tracker
    }

    fn observe(&mut self, tile: Tile) {
        if !self.seen_ids.insert(tile.id()) {
            return;
        }
        match self.indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                let idx = face_index(face);
                self.fixed_seen[idx] = self.fixed_seen[idx].saturating_add(1).min(2);
            }
            EffectiveTile::Wildcard => {
                self.wildcards_seen = self.wildcards_seen.saturating_add(1).min(2);
            }
        }
    }

    /// Number of unseen copies (`0..=2`) of `face` remaining in the closed stock or opponent hands.
    #[inline]
    pub(crate) fn remaining_fixed(&self, face: TileFace) -> u8 {
        2u8.saturating_sub(self.fixed_seen[face_index(face)])
    }

    /// Number of unseen copies (`0..=2`) of a face index (`0..52`).
    #[inline]
    pub(crate) fn remaining_fixed_idx(&self, idx: usize) -> u8 {
        2u8.saturating_sub(self.fixed_seen[idx])
    }

    /// Number of unseen real Okey wildcards (`0..=2`).
    #[inline]
    pub(crate) fn remaining_wildcards(&self) -> u8 {
        2u8.saturating_sub(self.wildcards_seen)
    }

    /// Counts live unseen copies of faces that complete a 3-tile run with `(n1, n2)` of `color`
    /// where `n1 < n2` (or `n1 == 1` and `n2 == 12 | 13` when `allow_wrap` is true).
    pub(crate) fn live_outs_for_run_pair(
        &self,
        color: TileColor,
        n1: u8,
        n2: u8,
        allow_wrap: bool,
    ) -> u8 {
        let c_base = color_index(color) * 13;
        let mut outs = 0u8;

        // Adjacent linear pair: (n, n + 1)
        if n2 == n1 + 1 {
            if n1 > 1 {
                outs += self.remaining_fixed_idx(c_base + (n1 as usize - 2));
            }
            if n2 < 13 {
                outs += self.remaining_fixed_idx(c_base + (n2 as usize));
            } else if allow_wrap {
                // 12-13 can also be completed by 1 in Klasik Okey
                outs += self.remaining_fixed_idx(c_base);
            }
            return outs;
        }

        // Gapped linear pair: (n, n + 2) -> needs n + 1
        if n2 == n1 + 2 {
            outs += self.remaining_fixed_idx(c_base + (n1 as usize));
            return outs;
        }

        // Classic wrap pairs involving 1: (1, 13) -> needs 12; (1, 12) -> needs 13
        if allow_wrap && n1 == 1 {
            if n2 == 13 {
                outs += self.remaining_fixed_idx(c_base + 11); // number 12
            } else if n2 == 12 {
                outs += self.remaining_fixed_idx(c_base + 12); // number 13
            }
        }

        outs
    }

    /// Counts live unseen copies of the two missing colors for a 2-tile set pair `(c1, c2)` at
    /// `number_idx` (`0..13`).
    pub(crate) fn live_outs_for_set_pair(&self, c1: usize, c2: usize, number_idx: usize) -> u8 {
        let mut outs = 0u8;
        for c in 0..4 {
            if c != c1 && c != c2 {
                outs += self.remaining_fixed_idx(c * 13 + number_idx);
            }
        }
        outs
    }
}

/// Computes a defensive danger penalty (higher = riskier to feed to `next_seat`) for discarding
/// `tile` in Klasik Okey. Strictly uses viewer-visible state.
pub(crate) fn defensive_discard_danger_classic(
    view: &ClassicPlayerView,
    tracker: &VisibleTileTracker,
    tile: Tile,
) -> i32 {
    let EffectiveTile::Fixed(face) = view.indicator.effective_tile(&tile) else {
        return 10_000;
    };

    let next_seat = view.viewer.next();
    let next_discards = view.discard_pile(next_seat);
    let my_discards = view.discard_pile(view.viewer);

    let mut danger: i32 = 0;

    // 1. Live connectivity: how many unseen tiles could pair/meld with this discard.
    let c_base = color_index(face.color) * 13;
    let num = face.number.value();

    let mut live_run_neighbors = 0i32;
    if num > 1 {
        live_run_neighbors += i32::from(tracker.remaining_fixed_idx(c_base + (num as usize - 2)));
    } else {
        // Number 1 wraps after 13 in Klasik Okey
        live_run_neighbors += i32::from(tracker.remaining_fixed_idx(c_base + 12));
    }
    if num < 13 {
        live_run_neighbors += i32::from(tracker.remaining_fixed_idx(c_base + (num as usize)));
    } else {
        // Number 13 wraps into 1 in Klasik Okey
        live_run_neighbors += i32::from(tracker.remaining_fixed_idx(c_base));
    }

    let mut live_set_siblings = 0i32;
    for other_c in 0..4 {
        if other_c != color_index(face.color) {
            live_set_siblings +=
                i32::from(tracker.remaining_fixed_idx(other_c * 13 + (num as usize - 1)));
        }
    }

    let live_same = i32::from(tracker.remaining_fixed(face));

    danger += live_run_neighbors * 5;
    danger += live_set_siblings * 3;
    danger += live_same * 6;

    // Middle tiles connect more easily than 1 or 13, especially while wildcards are still unseen.
    if (4..=10).contains(&num) {
        danger += 4 + i32::from(tracker.remaining_wildcards());
    } else if num == 1 || num == 13 {
        danger -= 4;
    }

    // 2. Opponent reading from `next_seat`'s discard pile.
    if next_discards
        .iter()
        .any(|t| view.indicator.effective_tile(t) == EffectiveTile::Fixed(face))
    {
        // Next opponent already threw away this exact face -> very safe!
        danger -= 24;
    } else if next_discards.iter().rev().take(4).any(|t| {
        matches!(view.indicator.effective_tile(t), EffectiveTile::Fixed(f)
            if (f.color == face.color && f.number.value().abs_diff(num) == 1)
                || f.number == face.number)
    }) {
        // Next opponent recently discarded an immediate neighbor or same number -> safer.
        danger -= 10;
    }

    if next_discards.len() >= 3
        && !next_discards.iter().any(|t| {
            matches!(view.indicator.effective_tile(t), EffectiveTile::Fixed(f) if f.color == face.color)
        })
    {
        // Next opponent hasn't discarded this color at all -> possible color focus.
        danger += 6;
    }

    // 3. Previously declined tile sitting untouched on our own discard pile.
    if my_discards
        .iter()
        .any(|t| view.indicator.effective_tile(t) == EffectiveTile::Fixed(face))
    {
        danger -= 14;
    }

    // 4. Late-round & 2v2 Ortili defensive scaling.
    if view.stock_remaining <= 12 {
        danger = danger * 5 / 4;
    }
    if view.config.play_mode == PlayMode::Partnership {
        // In 2v2 Ortili, `next_seat` is always an opposing team member; tighten defense.
        danger = danger * 4 / 3;
    }

    danger
}

/// Computes a defensive danger penalty (higher = riskier to feed to `next_seat`) for discarding
/// `tile` in 101 Okey. Strictly uses viewer-visible state.
pub(crate) fn defensive_discard_danger_okey101(
    view: &Okey101PlayerView,
    tracker: &VisibleTileTracker,
    tile: Tile,
) -> i32 {
    let EffectiveTile::Fixed(face) = view.indicator.effective_tile(&tile) else {
        return 10_000;
    };

    let next_seat = view.viewer.next();
    let next_discards = view.discard_pile(next_seat);
    let my_discards = view.discard_pile(view.viewer);

    let mut danger: i32 = 0;

    let c_base = color_index(face.color) * 13;
    let num = face.number.value();

    // Linear 1..=13 neighbors (no 12-13-1 wrap in 101 Okey).
    let mut live_run_neighbors = 0i32;
    if num > 1 {
        live_run_neighbors += i32::from(tracker.remaining_fixed_idx(c_base + (num as usize - 2)));
    }
    if num < 13 {
        live_run_neighbors += i32::from(tracker.remaining_fixed_idx(c_base + (num as usize)));
    }

    let mut live_set_siblings = 0i32;
    for other_c in 0..4 {
        if other_c != color_index(face.color) {
            live_set_siblings +=
                i32::from(tracker.remaining_fixed_idx(other_c * 13 + (num as usize - 1)));
        }
    }

    let live_same = i32::from(tracker.remaining_fixed(face));

    danger += live_run_neighbors * 4;
    danger += live_set_siblings * 3;

    // 101-specific opponent state reading.
    match view.opening(next_seat).map(|r| r.kind) {
        None => {
            // Unopened next opponent needs high-value tiles to reach 101 (or Katlamalı threshold).
            if num >= 10 {
                danger += i32::from(num - 8) * 3 + i32::from(tracker.remaining_wildcards());
            } else if num <= 4 {
                danger -= 5;
            }
            danger += live_same * 4;
        }
        Some(OpenKind::Pairs { .. }) => {
            // Pairs-opened opponent specifically wants matching copies to complete pairs!
            if live_same > 0 {
                danger += 22;
            } else {
                danger -= 18;
            }
        }
        Some(OpenKind::Series { .. }) => {
            danger += live_same * 3;
            if view.tile_count(next_seat) <= 5 {
                danger = danger * 3 / 2;
            }
        }
    }

    // Opponent discard reading.
    if next_discards
        .iter()
        .any(|t| view.indicator.effective_tile(t) == EffectiveTile::Fixed(face))
    {
        danger -= 22;
    } else if next_discards.iter().rev().take(4).any(|t| {
        matches!(view.indicator.effective_tile(t), EffectiveTile::Fixed(f)
            if (f.color == face.color && f.number.value().abs_diff(num) == 1)
                || f.number == face.number)
    }) {
        danger -= 10;
    }

    if my_discards
        .iter()
        .any(|t| view.indicator.effective_tile(t) == EffectiveTile::Fixed(face))
    {
        danger -= 12;
    }

    // 2v2 Ortili defensive tightening: never feed the opposing team unnecessarily.
    if view.config.play_mode == PlayMode::Partnership {
        danger = danger * 4 / 3;
    }

    danger
}
