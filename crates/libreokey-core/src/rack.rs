//! Two-row slotted Okey rack (ıstaka) data structure.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::tile::{EffectiveTile, Indicator, Tile, TileColor, TileId, TileKind};

/// Errors returned by [`Rack`] operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RackError {
    /// Rack dimensions must have at least 1 row and 1 column.
    #[error("invalid rack dimensions: {rows}x{cols} (rows and cols must be >= 1)")]
    InvalidDimensions {
        /// Row count.
        rows: u8,
        /// Column count per row.
        cols: u8,
    },
    /// Slot coordinates fall outside the rack's bounds.
    #[error("rack slot ({}, {}) is out of bounds for {}x{} rack", slot.row, slot.col, dimensions.rows, dimensions.cols)]
    OutOfBounds {
        /// Requested slot.
        slot: RackSlot,
        /// Rack dimensions.
        dimensions: RackDimensions,
    },
    /// Target slot already holds a tile.
    #[error("rack slot ({}, {}) is already occupied", .0.row, .0.col)]
    SlotOccupied(RackSlot),
    /// Source slot is empty.
    #[error("rack slot ({}, {}) is empty", .0.row, .0.col)]
    SlotEmpty(RackSlot),
    /// Attempted to place a tile whose [`TileId`] is already present on the rack.
    #[error("tile {0} is already present on the rack")]
    DuplicateTileId(TileId),
    /// Requested tile is not present on the rack.
    #[error("tile {0} was not found on the rack")]
    TileNotFound(TileId),
    /// Rack has no empty slots left.
    #[error("rack is full (capacity {capacity})")]
    RackFull {
        /// Total slot capacity of the rack.
        capacity: usize,
    },
    /// Serialized slot vector length did not match `rows * cols`.
    #[error("invalid serialized rack slot count: expected {expected}, found {actual}")]
    SlotCountMismatch {
        /// Expected number of slots (`rows * cols`).
        expected: usize,
        /// Actual slot vector length.
        actual: usize,
    },
}

/// Zero-based coordinate of a slot on a [`Rack`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RackSlot {
    /// Row index (`0` = top row, `1` = bottom row).
    pub row: u8,
    /// Column index within the row.
    pub col: u8,
}

impl RackSlot {
    /// Creates a new [`RackSlot`].
    pub const fn new(row: u8, col: u8) -> Self {
        Self { row, col }
    }
}

/// Grid dimensions of a [`Rack`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RackDimensions {
    /// Number of rows (typically `2`).
    pub rows: u8,
    /// Number of columns per row (`14` in Klasik, `15` in 101).
    pub cols: u8,
}

impl RackDimensions {
    /// Standard Klasik Okey rack (`2 x 14 = 28` slots).
    pub const CLASSIC: Self = Self { rows: 2, cols: 14 };
    /// Standard 101 Okey rack (`2 x 15 = 30` slots).
    pub const OKEY_101: Self = Self { rows: 2, cols: 15 };

    /// Creates new [`RackDimensions`].
    pub const fn new(rows: u8, cols: u8) -> Result<Self, RackError> {
        if rows == 0 || cols == 0 {
            Err(RackError::InvalidDimensions { rows, cols })
        } else {
            Ok(Self { rows, cols })
        }
    }

    /// Total number of slots on the rack.
    pub const fn capacity(self) -> usize {
        (self.rows as usize) * (self.cols as usize)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawRack {
    dimensions: RackDimensions,
    slots: Vec<Option<Tile>>,
}

/// Player's physical tile rack (ıstaka) with fixed 2D slots and tile-uniqueness invariants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawRack", into = "RawRack")]
pub struct Rack {
    dimensions: RackDimensions,
    slots: Vec<Option<Tile>>,
}

impl Rack {
    /// Creates an empty rack with the given dimensions.
    pub fn new(dimensions: RackDimensions) -> Result<Self, RackError> {
        let dimensions = RackDimensions::new(dimensions.rows, dimensions.cols)?;
        Ok(Self {
            dimensions,
            slots: vec![None; dimensions.capacity()],
        })
    }

    /// Creates an empty Klasik Okey rack (`2 x 14`).
    pub fn classic() -> Self {
        Self::new(RackDimensions::CLASSIC).expect("classic dimensions are non-zero")
    }

    /// Creates an empty 101 Okey rack (`2 x 15`).
    pub fn okey_101() -> Self {
        Self::new(RackDimensions::OKEY_101).expect("101 dimensions are non-zero")
    }

    /// Creates a rack populated sequentially from `tiles`.
    pub fn from_tiles(
        dimensions: RackDimensions,
        tiles: impl IntoIterator<Item = Tile>,
    ) -> Result<Self, RackError> {
        let mut rack = Self::new(dimensions)?;
        for tile in tiles {
            rack.push_first_empty(tile)?;
        }
        Ok(rack)
    }

    /// Returns the rack's grid dimensions.
    pub const fn dimensions(&self) -> RackDimensions {
        self.dimensions
    }

    /// Returns total slot capacity (`rows * cols`).
    pub const fn capacity(&self) -> usize {
        self.dimensions.capacity()
    }

    /// Returns the number of tiles currently on the rack.
    pub fn tile_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// Returns `true` if the rack contains no tiles.
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    fn slot_index(&self, slot: RackSlot) -> Result<usize, RackError> {
        if slot.row >= self.dimensions.rows || slot.col >= self.dimensions.cols {
            return Err(RackError::OutOfBounds {
                slot,
                dimensions: self.dimensions,
            });
        }
        Ok((slot.row as usize) * (self.dimensions.cols as usize) + (slot.col as usize))
    }

    fn index_to_slot(&self, index: usize) -> RackSlot {
        let cols = self.dimensions.cols as usize;
        RackSlot {
            row: (index / cols) as u8,
            col: (index % cols) as u8,
        }
    }

    /// Returns the tile at `slot`, if any.
    pub fn get(&self, slot: RackSlot) -> Result<Option<Tile>, RackError> {
        let idx = self.slot_index(slot)?;
        Ok(self.slots[idx])
    }

    /// Returns a slice of all slots in a single row.
    pub fn row(&self, row: u8) -> Result<&[Option<Tile>], RackError> {
        if row >= self.dimensions.rows {
            return Err(RackError::OutOfBounds {
                slot: RackSlot::new(row, 0),
                dimensions: self.dimensions,
            });
        }
        let cols = self.dimensions.cols as usize;
        let start = (row as usize) * cols;
        Ok(&self.slots[start..start + cols])
    }

    /// Returns the slot holding `tile_id`, if present.
    pub fn slot_of(&self, tile_id: TileId) -> Option<RackSlot> {
        self.slots
            .iter()
            .position(|slot| matches!(slot, Some(t) if t.id() == tile_id))
            .map(|idx| self.index_to_slot(idx))
    }

    /// Returns `true` if `tile_id` is currently on the rack.
    pub fn contains(&self, tile_id: TileId) -> bool {
        self.slot_of(tile_id).is_some()
    }

    /// Places `tile` into an empty `slot`.
    pub fn place_at(&mut self, slot: RackSlot, tile: Tile) -> Result<(), RackError> {
        let idx = self.slot_index(slot)?;
        if self.contains(tile.id()) {
            return Err(RackError::DuplicateTileId(tile.id()));
        }
        if self.slots[idx].is_some() {
            return Err(RackError::SlotOccupied(slot));
        }
        self.slots[idx] = Some(tile);
        Ok(())
    }

    /// Places `tile` into the first empty slot in row-major order and returns that slot.
    pub fn push_first_empty(&mut self, tile: Tile) -> Result<RackSlot, RackError> {
        if self.contains(tile.id()) {
            return Err(RackError::DuplicateTileId(tile.id()));
        }
        let Some(idx) = self.slots.iter().position(Option::is_none) else {
            return Err(RackError::RackFull {
                capacity: self.capacity(),
            });
        };
        self.slots[idx] = Some(tile);
        Ok(self.index_to_slot(idx))
    }

    /// Removes and returns the tile at `slot`.
    pub fn remove_at(&mut self, slot: RackSlot) -> Result<Tile, RackError> {
        let idx = self.slot_index(slot)?;
        self.slots[idx].take().ok_or(RackError::SlotEmpty(slot))
    }

    /// Removes and returns the tile with `tile_id` along with the slot it occupied.
    pub fn remove_tile(&mut self, tile_id: TileId) -> Result<(RackSlot, Tile), RackError> {
        let Some(slot) = self.slot_of(tile_id) else {
            return Err(RackError::TileNotFound(tile_id));
        };
        let tile = self.remove_at(slot)?;
        Ok((slot, tile))
    }

    /// Moves a tile from `from` to `to`, swapping if `to` is already occupied.
    pub fn move_or_swap(&mut self, from: RackSlot, to: RackSlot) -> Result<(), RackError> {
        let from_idx = self.slot_index(from)?;
        let to_idx = self.slot_index(to)?;
        if self.slots[from_idx].is_none() {
            return Err(RackError::SlotEmpty(from));
        }
        self.slots.swap(from_idx, to_idx);
        Ok(())
    }

    /// Iterates over all tiles currently on the rack in row-major order.
    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        self.slots.iter().copied().flatten()
    }

    /// Splits each row on empty slots to return contiguous groups of tiles as arranged by the
    /// player (useful for hand validation and meld selection).
    pub fn contiguous_groups(&self) -> Vec<Vec<Tile>> {
        let mut groups = Vec::new();
        for r in 0..self.dimensions.rows {
            let row = self.row(r).expect("row within bounds");
            let mut current = Vec::new();
            for slot in row {
                match slot {
                    Some(tile) => current.push(*tile),
                    None => {
                        if !current.is_empty() {
                            groups.push(std::mem::take(&mut current));
                        }
                    }
                }
            }
            if !current.is_empty() {
                groups.push(current);
            }
        }
        groups
    }

    /// Rearranges all tiles on the rack sorted for runs (Seri Diz: color, then ascending number).
    ///
    /// When `indicator` is supplied, real Okey wildcards are placed last and false okeys are sorted
    /// at the real Okey's face position.
    pub fn sort_for_runs(&mut self, indicator: Option<&Indicator>) {
        let mut tiles: Vec<Tile> = self.tiles().collect();
        tiles.sort_by_key(|tile| run_sort_key(tile, indicator));
        self.refill_sorted(tiles);
    }

    /// Rearranges all tiles on the rack sorted for sets (Per Diz: ascending number, then color).
    ///
    /// When `indicator` is supplied, real Okey wildcards are placed last and false okeys are sorted
    /// at the real Okey's face position.
    pub fn sort_for_sets(&mut self, indicator: Option<&Indicator>) {
        let mut tiles: Vec<Tile> = self.tiles().collect();
        tiles.sort_by_key(|tile| set_sort_key(tile, indicator));
        self.refill_sorted(tiles);
    }

    fn refill_sorted(&mut self, tiles: Vec<Tile>) {
        self.slots.fill(None);
        for (slot, tile) in self.slots.iter_mut().zip(tiles) {
            *slot = Some(tile);
        }
    }
}

fn run_sort_key(tile: &Tile, indicator: Option<&Indicator>) -> (u8, Option<TileColor>, u8, TileId) {
    match indicator {
        Some(ind) => match ind.effective_tile(tile) {
            EffectiveTile::Fixed(face) => (0, Some(face.color), face.number.value(), tile.id()),
            EffectiveTile::Wildcard => (1, None, u8::MAX, tile.id()),
        },
        None => match tile.kind() {
            TileKind::Numbered(face) => (0, Some(face.color), face.number.value(), tile.id()),
            TileKind::FalseOkey => (1, None, u8::MAX, tile.id()),
        },
    }
}

fn set_sort_key(tile: &Tile, indicator: Option<&Indicator>) -> (u8, u8, Option<TileColor>, TileId) {
    match indicator {
        Some(ind) => match ind.effective_tile(tile) {
            EffectiveTile::Fixed(face) => (0, face.number.value(), Some(face.color), tile.id()),
            EffectiveTile::Wildcard => (1, u8::MAX, None, tile.id()),
        },
        None => match tile.kind() {
            TileKind::Numbered(face) => (0, face.number.value(), Some(face.color), tile.id()),
            TileKind::FalseOkey => (1, u8::MAX, None, tile.id()),
        },
    }
}

impl TryFrom<RawRack> for Rack {
    type Error = RackError;

    fn try_from(raw: RawRack) -> Result<Self, Self::Error> {
        let dimensions = RackDimensions::new(raw.dimensions.rows, raw.dimensions.cols)?;
        let expected = dimensions.capacity();
        if raw.slots.len() != expected {
            return Err(RackError::SlotCountMismatch {
                expected,
                actual: raw.slots.len(),
            });
        }
        let mut seen = HashSet::new();
        for tile in raw.slots.iter().flatten() {
            if !seen.insert(tile.id()) {
                return Err(RackError::DuplicateTileId(tile.id()));
            }
        }
        Ok(Self {
            dimensions,
            slots: raw.slots,
        })
    }
}

impl From<Rack> for RawRack {
    fn from(rack: Rack) -> Self {
        Self {
            dimensions: rack.dimensions,
            slots: rack.slots,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::TileNumber;

    fn tile(id: u8, color: TileColor, number: u8) -> Tile {
        Tile::numbered(TileId(id), color, TileNumber::new(number).unwrap())
    }

    #[test]
    fn rack_place_move_swap_remove_and_uniqueness() {
        let mut rack = Rack::classic();
        let t1 = tile(1, TileColor::Red, 5);
        let t2 = tile(2, TileColor::Blue, 5);

        rack.place_at(RackSlot::new(0, 0), t1).unwrap();
        assert_eq!(
            rack.place_at(RackSlot::new(0, 1), t1),
            Err(RackError::DuplicateTileId(TileId(1)))
        );
        assert_eq!(
            rack.place_at(RackSlot::new(0, 0), t2),
            Err(RackError::SlotOccupied(RackSlot::new(0, 0)))
        );

        rack.place_at(RackSlot::new(1, 3), t2).unwrap();
        assert_eq!(rack.tile_count(), 2);

        // Swap occupied slots
        rack.move_or_swap(RackSlot::new(0, 0), RackSlot::new(1, 3))
            .unwrap();
        assert_eq!(rack.get(RackSlot::new(0, 0)).unwrap(), Some(t2));
        assert_eq!(rack.get(RackSlot::new(1, 3)).unwrap(), Some(t1));

        // Move into empty slot
        rack.move_or_swap(RackSlot::new(1, 3), RackSlot::new(1, 4))
            .unwrap();
        assert_eq!(rack.get(RackSlot::new(1, 3)).unwrap(), None);
        assert_eq!(rack.get(RackSlot::new(1, 4)).unwrap(), Some(t1));

        // Remove by id
        let (slot, removed) = rack.remove_tile(TileId(1)).unwrap();
        assert_eq!(slot, RackSlot::new(1, 4));
        assert_eq!(removed, t1);
        assert_eq!(rack.tile_count(), 1);
    }

    #[test]
    fn contiguous_groups_splits_by_row_and_empty_slots() {
        let mut rack = Rack::classic();
        let r1 = tile(1, TileColor::Red, 1);
        let r2 = tile(2, TileColor::Red, 2);
        let r3 = tile(3, TileColor::Red, 3);
        let b7 = tile(4, TileColor::Blue, 7);
        let y7 = tile(5, TileColor::Yellow, 7);

        rack.place_at(RackSlot::new(0, 0), r1).unwrap();
        rack.place_at(RackSlot::new(0, 1), r2).unwrap();
        rack.place_at(RackSlot::new(0, 2), r3).unwrap();
        // Gap at (0, 3)
        rack.place_at(RackSlot::new(0, 13), b7).unwrap();
        // Next row starts a separate group even though (0, 13) and (1, 0) are adjacent in memory
        rack.place_at(RackSlot::new(1, 0), y7).unwrap();

        assert_eq!(
            rack.contiguous_groups(),
            vec![vec![r1, r2, r3], vec![b7], vec![y7]]
        );
    }

    #[test]
    fn sort_helpers_respect_indicator_okey_and_false_okey_roles() {
        let indicator = Indicator::new(tile(99, TileColor::Red, 4)).unwrap();
        // Real okey is Red 5. False okey takes effective face Red 5.
        let real_okey = tile(10, TileColor::Red, 5);
        let false_okey = Tile::false_okey(TileId(104));
        let red_4 = tile(11, TileColor::Red, 4);
        let red_6 = tile(12, TileColor::Red, 6);
        let blue_5 = tile(13, TileColor::Blue, 5);

        let mut rack = Rack::from_tiles(
            RackDimensions::CLASSIC,
            [blue_5, real_okey, red_6, false_okey, red_4],
        )
        .unwrap();

        rack.sort_for_runs(Some(&indicator));
        let run_order: Vec<Tile> = rack.tiles().collect();
        assert_eq!(run_order, vec![red_4, false_okey, red_6, blue_5, real_okey]);

        rack.sort_for_sets(Some(&indicator));
        let set_order: Vec<Tile> = rack.tiles().collect();
        assert_eq!(set_order, vec![red_4, false_okey, blue_5, red_6, real_okey]);
    }

    #[test]
    fn serde_rejects_corrupted_rack_invariants() {
        let dup_json = serde_json::json!({
            "dimensions": { "rows": 1, "cols": 2 },
            "slots": [
                { "id": 5, "kind": { "kind": "false_okey" } },
                { "id": 5, "kind": { "kind": "false_okey" } }
            ]
        });
        assert!(serde_json::from_value::<Rack>(dup_json).is_err());

        let wrong_len_json = serde_json::json!({
            "dimensions": { "rows": 2, "cols": 2 },
            "slots": [null, null]
        });
        assert!(serde_json::from_value::<Rack>(wrong_len_json).is_err());
    }
}
