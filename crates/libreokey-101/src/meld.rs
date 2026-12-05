//! 101 Okey meld validation, point valuation, table melds, and lay-off (`işleme`) logic.

use std::collections::HashSet;
use std::fmt;

use libreokey_core::{EffectiveTile, Indicator, Seat, Tile, TileColor, TileFace, TileNumber};
use serde::{Deserialize, Serialize};

use crate::error::Okey101Error;

/// Unique identifier for a run or set opened onto the table during a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MeldId(pub u16);

impl MeldId {
    /// Returns the raw integer identifier.
    pub const fn value(self) -> u16 {
        self.0
    }
}

impl fmt::Display for MeldId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "M{}", self.0)
    }
}

/// Structural kind of a 101 Okey meld.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeldKind {
    /// Same-color consecutive numbers strictly within `1..=13` (no `12-13-1` wrap-around).
    Run,
    /// Three or four tiles of the same number with distinct colors.
    Set,
}

/// A single slot within a validated or table-placed meld.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MeldSlot {
    /// Physical tile occupying this slot.
    pub tile: Tile,
    /// Exact `(color, number)` face represented by this slot in the meld.
    ///
    /// - For ordinary numbered tiles, this matches the tile's own face.
    /// - For false okeys, this equals `indicator.okey_face()`.
    /// - For real Okey wildcards, this is the concrete face substituted into the meld.
    pub represented_face: TileFace,
    /// `true` if `tile` is a real Okey acting as a wildcard in this slot.
    pub is_wildcard: bool,
}

/// Result of validating a candidate 101 Okey run or set before placement on the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedMeld {
    /// Whether the meld validated as a [`MeldKind::Run`] or [`MeldKind::Set`].
    pub kind: MeldKind,
    /// Ordered slots with exact face assignments.
    pub slots: Vec<MeldSlot>,
    /// Exact face-value sum (`1..=13` per slot, with real Okeys valued at their substituted face).
    pub points: u16,
}

impl ValidatedMeld {
    /// Converts this validated meld into an owned [`TableMeld`].
    pub fn into_table_meld(self, id: MeldId, owner: Seat) -> TableMeld {
        TableMeld {
            id,
            owner,
            kind: self.kind,
            slots: self.slots,
        }
    }
}

/// Result of validating a candidate 101 Okey pair (`çift`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ValidatedPair {
    /// The two physical tiles forming the pair.
    pub tiles: [Tile; 2],
    /// Concrete face represented by the pair, or `None` if formed by two real Okey wildcards.
    pub represented_face: Option<TileFace>,
}

impl ValidatedPair {
    /// Converts this validated pair into an owned [`PairMeld`] placed on the table.
    pub const fn into_pair_meld(self, owner: Seat) -> PairMeld {
        PairMeld {
            owner,
            tiles: self.tiles,
            represented_face: self.represented_face,
        }
    }
}

/// A validated pair (`çift`) opened onto the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PairMeld {
    /// Seat that opened this pair.
    pub owner: Seat,
    /// The two physical tiles in the pair.
    pub tiles: [Tile; 2],
    /// Concrete face represented by the pair, or `None` if formed by two real Okeys.
    pub represented_face: Option<TileFace>,
}

/// Placement mode when laying off (`işleme`) a tile onto an opened [`TableMeld`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayOffPlacement {
    /// Prepend to the low end of a run (`min_number - 1`, must stay `>= 1`).
    ExtendRunLow,
    /// Append to the high end of a run (`max_number + 1`, must stay `<= 13`).
    ExtendRunHigh,
    /// Add the 4th tile to a 3-tile set (distinct color, same number, or real Okey wildcard).
    ExtendSet,
    /// Replace a real Okey wildcard in a run or 4-tile set with the exact concrete tile
    /// it represents, retrieving the real Okey onto the player's rack.
    SwapWildcard,
}

/// A validated run or set opened onto the table, supporting extensions and wildcard swaps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableMeld {
    /// Unique identifier on the table.
    pub id: MeldId,
    /// Seat that originally opened this meld.
    pub owner: Seat,
    /// Whether this meld is a [`MeldKind::Run`] or [`MeldKind::Set`].
    pub kind: MeldKind,
    /// Ordered slots of the meld (strictly ascending numbers for runs; distinct colors for sets).
    pub slots: Vec<MeldSlot>,
}

impl TableMeld {
    /// Returns the sum of represented face values (`1..=13`) across all slots in this meld.
    pub fn point_value(&self) -> u16 {
        self.slots
            .iter()
            .map(|slot| u16::from(slot.represented_face.number.value()))
            .sum()
    }

    /// Returns `true` if `tile` can be legally laid off onto this meld using `placement`.
    pub fn can_lay_off(
        &self,
        tile: Tile,
        placement: LayOffPlacement,
        indicator: &Indicator,
    ) -> bool {
        if self.slots.iter().any(|slot| slot.tile.id() == tile.id()) {
            return false;
        }
        match (self.kind, placement) {
            (MeldKind::Run, LayOffPlacement::ExtendRunLow) => {
                let Some(first) = self.slots.first() else {
                    return false;
                };
                let Some(prev_num) = first.represented_face.number.prev_linear() else {
                    return false;
                };
                let expected = TileFace::new(first.represented_face.color, prev_num);
                match indicator.effective_tile(&tile) {
                    EffectiveTile::Fixed(face) => face == expected,
                    EffectiveTile::Wildcard => true,
                }
            }
            (MeldKind::Run, LayOffPlacement::ExtendRunHigh) => {
                let Some(last) = self.slots.last() else {
                    return false;
                };
                let Some(next_num) = last.represented_face.number.next_linear() else {
                    return false;
                };
                let expected = TileFace::new(last.represented_face.color, next_num);
                match indicator.effective_tile(&tile) {
                    EffectiveTile::Fixed(face) => face == expected,
                    EffectiveTile::Wildcard => true,
                }
            }
            (MeldKind::Set, LayOffPlacement::ExtendSet) => {
                if self.slots.len() != 3 {
                    return false;
                }
                let set_number = self.slots[0].represented_face.number;
                match indicator.effective_tile(&tile) {
                    EffectiveTile::Fixed(face) => {
                        face.number == set_number
                            && !self.slots.iter().any(|slot| {
                                !slot.is_wildcard && slot.represented_face.color == face.color
                            })
                    }
                    EffectiveTile::Wildcard => true,
                }
            }
            (MeldKind::Run, LayOffPlacement::SwapWildcard) => match indicator.effective_tile(&tile)
            {
                EffectiveTile::Fixed(face) => self
                    .slots
                    .iter()
                    .any(|slot| slot.is_wildcard && slot.represented_face == face),
                EffectiveTile::Wildcard => false,
            },
            (MeldKind::Set, LayOffPlacement::SwapWildcard) => {
                // In 101 Okey, a wildcard can only be swapped out from a complete 4-tile set
                // (for a 3-tile set, a single missing color extends the set to 4 tiles first).
                if self.slots.len() != 4 {
                    return false;
                }
                let set_number = self.slots[0].represented_face.number;
                match indicator.effective_tile(&tile) {
                    EffectiveTile::Fixed(face) => {
                        face.number == set_number
                            && self.slots.iter().any(|slot| slot.is_wildcard)
                            && !self.slots.iter().any(|slot| {
                                !slot.is_wildcard && slot.represented_face.color == face.color
                            })
                    }
                    EffectiveTile::Wildcard => false,
                }
            }
            _ => false,
        }
    }

    /// Returns all legal [`LayOffPlacement`]s for `tile` onto this meld.
    pub fn possible_lay_offs(&self, tile: Tile, indicator: &Indicator) -> Vec<LayOffPlacement> {
        let candidates = match self.kind {
            MeldKind::Run => [
                LayOffPlacement::ExtendRunLow,
                LayOffPlacement::ExtendRunHigh,
                LayOffPlacement::SwapWildcard,
            ]
            .as_slice(),
            MeldKind::Set => [LayOffPlacement::ExtendSet, LayOffPlacement::SwapWildcard].as_slice(),
        };
        candidates
            .iter()
            .copied()
            .filter(|&placement| self.can_lay_off(tile, placement, indicator))
            .collect()
    }

    /// Applies a validated lay-off (`işleme`) onto this table meld.
    ///
    /// Returns `Ok(Some(retrieved_okey))` when `placement` is [`LayOffPlacement::SwapWildcard`],
    /// or `Ok(None)` for run/set extensions.
    pub fn apply_lay_off(
        &mut self,
        tile: Tile,
        placement: LayOffPlacement,
        indicator: &Indicator,
    ) -> Result<Option<Tile>, Okey101Error> {
        if self.slots.iter().any(|slot| slot.tile.id() == tile.id()) {
            return Err(Okey101Error::DuplicateTileId(tile.id()));
        }
        if !self.can_lay_off(tile, placement, indicator) {
            return Err(Okey101Error::InvalidLayOff {
                tile_id: tile.id(),
                meld_id: self.id,
                placement,
            });
        }

        match (self.kind, placement) {
            (MeldKind::Run, LayOffPlacement::ExtendRunLow) => {
                let first = self.slots[0].represented_face;
                let prev_num = first
                    .number
                    .prev_linear()
                    .expect("validated by can_lay_off");
                let face = TileFace::new(first.color, prev_num);
                let is_wildcard =
                    matches!(indicator.effective_tile(&tile), EffectiveTile::Wildcard);
                self.slots.insert(
                    0,
                    MeldSlot {
                        tile,
                        represented_face: face,
                        is_wildcard,
                    },
                );
                Ok(None)
            }
            (MeldKind::Run, LayOffPlacement::ExtendRunHigh) => {
                let last = self
                    .slots
                    .last()
                    .expect("run has at least 3 slots")
                    .represented_face;
                let next_num = last.number.next_linear().expect("validated by can_lay_off");
                let face = TileFace::new(last.color, next_num);
                let is_wildcard =
                    matches!(indicator.effective_tile(&tile), EffectiveTile::Wildcard);
                self.slots.push(MeldSlot {
                    tile,
                    represented_face: face,
                    is_wildcard,
                });
                Ok(None)
            }
            (MeldKind::Set, LayOffPlacement::ExtendSet) => {
                let set_number = self.slots[0].represented_face.number;
                match indicator.effective_tile(&tile) {
                    EffectiveTile::Fixed(face) => {
                        // If a wildcard tentatively held this color, reassign it to the unused
                        // 4th color so all four colors remain distinct.
                        let unused_color = TileColor::ALL
                            .into_iter()
                            .find(|&color| {
                                !self.slots.iter().any(|s| s.represented_face.color == color)
                            })
                            .expect("3-tile set always has an unused 4th color");
                        if let Some(wc_slot) = self
                            .slots
                            .iter_mut()
                            .find(|s| s.is_wildcard && s.represented_face.color == face.color)
                        {
                            wc_slot.represented_face = TileFace::new(unused_color, set_number);
                        }
                        self.slots.push(MeldSlot {
                            tile,
                            represented_face: face,
                            is_wildcard: false,
                        });
                    }
                    EffectiveTile::Wildcard => {
                        let unused_color = TileColor::ALL
                            .into_iter()
                            .find(|&color| {
                                !self.slots.iter().any(|s| s.represented_face.color == color)
                            })
                            .expect("3-tile set always has an unused 4th color");
                        self.slots.push(MeldSlot {
                            tile,
                            represented_face: TileFace::new(unused_color, set_number),
                            is_wildcard: true,
                        });
                    }
                }
                Ok(None)
            }
            (MeldKind::Run, LayOffPlacement::SwapWildcard) => {
                let EffectiveTile::Fixed(face) = indicator.effective_tile(&tile) else {
                    unreachable!("validated by can_lay_off");
                };
                let slot = self
                    .slots
                    .iter_mut()
                    .find(|s| s.is_wildcard && s.represented_face == face)
                    .expect("validated by can_lay_off");
                let retrieved = slot.tile;
                slot.tile = tile;
                slot.is_wildcard = false;
                Ok(Some(retrieved))
            }
            (MeldKind::Set, LayOffPlacement::SwapWildcard) => {
                let EffectiveTile::Fixed(face) = indicator.effective_tile(&tile) else {
                    unreachable!("validated by can_lay_off");
                };
                let slot = self
                    .slots
                    .iter_mut()
                    .find(|s| s.is_wildcard && s.represented_face.color == face.color)
                    .expect("4-tile set covers all four colors");
                let retrieved = slot.tile;
                slot.tile = tile;
                slot.represented_face = face;
                slot.is_wildcard = false;
                Ok(Some(retrieved))
            }
            _ => unreachable!("validated by can_lay_off"),
        }
    }
}

/// Validates a 101 Okey linear run (`seri`): 3..=13 consecutive tiles of the same color within
/// `1..=13` (no `12-13-1` wrap-around).
///
/// When wildcards could legally sit at either end of the run, this selects the highest legal
/// starting number so the meld's opening point value is unambiguous and maximized for the player.
pub fn validate_run(tiles: &[Tile], indicator: &Indicator) -> Result<ValidatedMeld, Okey101Error> {
    let (color, fixed_by_num, wildcards, min_start, max_start) =
        analyze_run_bounds(tiles, indicator)?;
    let _ = min_start;
    build_run_slots(color, &fixed_by_num, &wildcards, tiles.len(), max_start)
}

/// Validates a 101 Okey linear run (`seri`) anchored at an explicit starting [`TileNumber`].
///
/// Useful when a caller wishes to place a wildcard on the low end rather than the canonical
/// maximum-value high end.
pub fn validate_run_with_start(
    tiles: &[Tile],
    indicator: &Indicator,
    start: TileNumber,
) -> Result<ValidatedMeld, Okey101Error> {
    let (color, fixed_by_num, wildcards, min_start, max_start) =
        analyze_run_bounds(tiles, indicator)?;
    let start_val = start.value();
    if start_val < min_start || start_val > max_start {
        return Err(Okey101Error::InvalidMeld(
            "requested starting number does not legally cover all fixed tiles within 1..=13",
        ));
    }
    build_run_slots(color, &fixed_by_num, &wildcards, tiles.len(), start_val)
}

type RunBounds = (TileColor, Vec<(u8, Tile)>, Vec<Tile>, u8, u8);

fn analyze_run_bounds(tiles: &[Tile], indicator: &Indicator) -> Result<RunBounds, Okey101Error> {
    if tiles.len() < 3 {
        return Err(Okey101Error::InvalidMeld(
            "run must contain at least 3 tiles",
        ));
    }
    if tiles.len() > 13 {
        return Err(Okey101Error::InvalidMeld("run cannot exceed 13 tiles"));
    }
    ensure_unique_tile_ids(tiles)?;

    let mut color: Option<TileColor> = None;
    let mut fixed_by_num: Vec<(u8, Tile)> = Vec::new();
    let mut wildcards: Vec<Tile> = Vec::new();

    for &tile in tiles {
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                match color {
                    Some(c) if c != face.color => {
                        return Err(Okey101Error::InvalidMeld(
                            "all fixed tiles in a run must share the same color",
                        ));
                    }
                    None => color = Some(face.color),
                    Some(_) => {}
                }
                if fixed_by_num
                    .iter()
                    .any(|(num, _)| *num == face.number.value())
                {
                    return Err(Okey101Error::InvalidMeld(
                        "run cannot contain duplicate tile numbers",
                    ));
                }
                fixed_by_num.push((face.number.value(), tile));
            }
            EffectiveTile::Wildcard => wildcards.push(tile),
        }
    }

    let Some(run_color) = color else {
        return Err(Okey101Error::InvalidMeld(
            "run must contain at least one fixed tile to establish its color",
        ));
    };

    fixed_by_num.sort_by_key(|(num, _)| *num);
    let min_fixed = i16::from(fixed_by_num.first().expect("non-empty").0);
    let max_fixed = i16::from(fixed_by_num.last().expect("non-empty").0);
    let len = tiles.len() as i16;

    // Linear 1..=13 bounds (strictly no 12-13-1 wrap-around).
    let min_start = 1i16.max(max_fixed + 1 - len);
    let max_start = min_fixed.min(14 - len);

    if min_start > max_start {
        return Err(Okey101Error::InvalidMeld(
            "tiles cannot form a linear consecutive run within 1..=13",
        ));
    }

    Ok((
        run_color,
        fixed_by_num,
        wildcards,
        min_start as u8,
        max_start as u8,
    ))
}

fn build_run_slots(
    color: TileColor,
    fixed_by_num: &[(u8, Tile)],
    wildcards: &[Tile],
    len: usize,
    start: u8,
) -> Result<ValidatedMeld, Okey101Error> {
    let mut slots = Vec::with_capacity(len);
    let mut wc_iter = wildcards.iter().copied();
    let mut points: u16 = 0;

    for offset in 0..(len as u8) {
        let num = start + offset;
        let tile_num = TileNumber::new(num).expect("run bounds guarantee 1..=13");
        let face = TileFace::new(color, tile_num);
        if let Some((_, fixed_tile)) = fixed_by_num.iter().find(|(n, _)| *n == num) {
            slots.push(MeldSlot {
                tile: *fixed_tile,
                represented_face: face,
                is_wildcard: false,
            });
        } else {
            let wc = wc_iter
                .next()
                .expect("bounds guarantee exact wildcard count");
            slots.push(MeldSlot {
                tile: wc,
                represented_face: face,
                is_wildcard: true,
            });
        }
        points += u16::from(num);
    }

    debug_assert!(wc_iter.next().is_none());

    Ok(ValidatedMeld {
        kind: MeldKind::Run,
        slots,
        points,
    })
}

/// Validates a 101 Okey set (`per`): 3 or 4 tiles of the same number with distinct colors.
pub fn validate_set(tiles: &[Tile], indicator: &Indicator) -> Result<ValidatedMeld, Okey101Error> {
    if tiles.len() < 3 || tiles.len() > 4 {
        return Err(Okey101Error::InvalidMeld(
            "set must contain either 3 or 4 tiles",
        ));
    }
    ensure_unique_tile_ids(tiles)?;

    let mut set_number: Option<TileNumber> = None;
    let mut fixed_slots: Vec<MeldSlot> = Vec::new();
    let mut used_colors: Vec<TileColor> = Vec::new();
    let mut wildcards: Vec<Tile> = Vec::new();

    for &tile in tiles {
        match indicator.effective_tile(&tile) {
            EffectiveTile::Fixed(face) => {
                match set_number {
                    Some(n) if n != face.number => {
                        return Err(Okey101Error::InvalidMeld(
                            "all fixed tiles in a set must share the same number",
                        ));
                    }
                    None => set_number = Some(face.number),
                    Some(_) => {}
                }
                if used_colors.contains(&face.color) {
                    return Err(Okey101Error::InvalidMeld(
                        "set cannot contain duplicate colors",
                    ));
                }
                used_colors.push(face.color);
                fixed_slots.push(MeldSlot {
                    tile,
                    represented_face: face,
                    is_wildcard: false,
                });
            }
            EffectiveTile::Wildcard => wildcards.push(tile),
        }
    }

    let Some(number) = set_number else {
        return Err(Okey101Error::InvalidMeld(
            "set must contain at least one fixed tile to establish its number",
        ));
    };

    let missing_colors: Vec<TileColor> = TileColor::ALL
        .into_iter()
        .filter(|color| !used_colors.contains(color))
        .collect();

    let mut slots = fixed_slots;
    for (wc, color) in wildcards.into_iter().zip(missing_colors) {
        slots.push(MeldSlot {
            tile: wc,
            represented_face: TileFace::new(color, number),
            is_wildcard: true,
        });
    }

    let points = u16::from(number.value()) * (slots.len() as u16);

    Ok(ValidatedMeld {
        kind: MeldKind::Set,
        slots,
        points,
    })
}

/// Validates a 101 Okey meld as either a [`MeldKind::Run`] or [`MeldKind::Set`].
///
/// If a 3-tile group with 1 fixed tile and 2 wildcards is valid as both a run and a set, the
/// interpretation yielding the higher opening point value is chosen.
pub fn validate_meld(tiles: &[Tile], indicator: &Indicator) -> Result<ValidatedMeld, Okey101Error> {
    let run = validate_run(tiles, indicator);
    let set = validate_set(tiles, indicator);

    match (run, set) {
        (Ok(r), Ok(s)) => {
            if s.points > r.points {
                Ok(s)
            } else {
                Ok(r)
            }
        }
        (Ok(r), Err(_)) => Ok(r),
        (Err(_), Ok(s)) => Ok(s),
        (Err(run_err), Err(_)) => Err(run_err),
    }
}

/// Validates a 101 Okey pair (`çift`): two identical effective faces, a fixed tile plus a real
/// Okey wildcard, or two real Okey wildcards.
pub fn validate_pair(
    tiles: [Tile; 2],
    indicator: &Indicator,
) -> Result<ValidatedPair, Okey101Error> {
    if tiles[0].id() == tiles[1].id() {
        return Err(Okey101Error::DuplicateTileId(tiles[0].id()));
    }
    match (
        indicator.effective_tile(&tiles[0]),
        indicator.effective_tile(&tiles[1]),
    ) {
        (EffectiveTile::Fixed(f0), EffectiveTile::Fixed(f1)) => {
            if f0 == f1 {
                Ok(ValidatedPair {
                    tiles,
                    represented_face: Some(f0),
                })
            } else {
                Err(Okey101Error::InvalidPair(
                    "pair tiles must have identical color and number",
                ))
            }
        }
        (EffectiveTile::Fixed(face), EffectiveTile::Wildcard)
        | (EffectiveTile::Wildcard, EffectiveTile::Fixed(face)) => Ok(ValidatedPair {
            tiles,
            represented_face: Some(face),
        }),
        (EffectiveTile::Wildcard, EffectiveTile::Wildcard) => Ok(ValidatedPair {
            tiles,
            represented_face: None,
        }),
    }
}

fn ensure_unique_tile_ids(tiles: &[Tile]) -> Result<(), Okey101Error> {
    let mut seen = HashSet::with_capacity(tiles.len());
    for tile in tiles {
        if !seen.insert(tile.id()) {
            return Err(Okey101Error::DuplicateTileId(tile.id()));
        }
    }
    Ok(())
}
