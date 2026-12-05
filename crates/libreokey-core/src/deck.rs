//! 106-tile Okey deck, dealing specifications, and initial round dealing.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::rng::GameRng;
use crate::seat::Seat;
use crate::tile::{Indicator, Tile, TileColor, TileId, TileNumber};

/// Canonical tile count of a standard Turkish Okey set:
/// `4 colors * 13 numbers * 2 copies + 2 false okeys = 106`.
pub const STANDARD_DECK_SIZE: usize = 106;

/// Errors returned by deck construction and dealing operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DeckError {
    /// Two tiles in a custom deck share the same [`TileId`].
    #[error("duplicate tile id {0} in deck")]
    DuplicateTileId(TileId),
    /// A draw or deal requested more tiles than remain in the deck.
    #[error("insufficient tiles in deck: requested {requested}, available {available}")]
    InsufficientTiles {
        /// Number of tiles requested.
        requested: usize,
        /// Number of tiles currently available.
        available: usize,
    },
    /// Attempted to draw an indicator from a deck containing no numbered tiles.
    #[error("cannot draw indicator: deck contains no numbered tiles")]
    NoNumberedTileForIndicator,
    /// Deck specification exceeds the `u8` [`TileId`] capacity (`256`).
    #[error("deck specification requires {total} tiles, exceeding TileId capacity of 256")]
    SpecExceedsTileIdCapacity {
        /// Total tile count computed from the specification.
        total: usize,
    },
}

/// Parametric specification of an Okey deck's tile composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeckSpec {
    /// Copies of each `(color, number)` face (standard: `2`).
    pub copies_per_face: u8,
    /// Number of false okey (sahte okey) tiles (standard: `2`).
    pub false_okey_count: u8,
}

impl DeckSpec {
    /// Standard 106-tile Turkish Okey deck specification.
    pub const fn standard_106() -> Self {
        Self {
            copies_per_face: 2,
            false_okey_count: 2,
        }
    }

    /// Total number of physical tiles described by this specification.
    pub const fn total_tiles(self) -> usize {
        (TileColor::ALL.len() * TileNumber::ALL.len() * (self.copies_per_face as usize))
            + (self.false_okey_count as usize)
    }
}

impl Default for DeckSpec {
    fn default() -> Self {
        Self::standard_106()
    }
}

/// Initial hand sizes and default rack geometry for a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HandSpec {
    /// Number of tiles dealt to the starting player (e.g. `15` in Klasik, `22` in 101).
    pub starting_seat_tiles: u8,
    /// Number of tiles dealt to each of the other three players (e.g. `14` in Klasik, `21` in 101).
    pub other_seat_tiles: u8,
    /// Recommended rack row count (typically `2`).
    pub rack_rows: u8,
    /// Recommended rack column count per row (`14` in Klasik, `15` in 101).
    pub rack_cols: u8,
}

impl HandSpec {
    /// Hand and rack specification for Klasik (Düz) Okey (`15 + 14*3 = 57` dealt tiles).
    pub const fn classic() -> Self {
        Self {
            starting_seat_tiles: 15,
            other_seat_tiles: 14,
            rack_rows: 2,
            rack_cols: 14,
        }
    }

    /// Hand and rack specification for 101 Okey (`22 + 21*3 = 85` dealt tiles).
    pub const fn okey_101() -> Self {
        Self {
            starting_seat_tiles: 22,
            other_seat_tiles: 21,
            rack_rows: 2,
            rack_cols: 15,
        }
    }

    /// Returns the number of initial tiles dealt to `seat`.
    pub const fn tiles_for_seat(self, seat: Seat, starting_seat: Seat) -> usize {
        if seat as u8 == starting_seat as u8 {
            self.starting_seat_tiles as usize
        } else {
            self.other_seat_tiles as usize
        }
    }

    /// Returns the total number of hand tiles dealt across all four seats (excluding indicator).
    pub const fn total_dealt_tiles(self) -> usize {
        (self.starting_seat_tiles as usize) + 3 * (self.other_seat_tiles as usize)
    }
}

/// Output of an initial round deal: indicator tile plus four player hands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitialDeal {
    /// Round indicator (gösterge) determining the real Okey wildcard.
    pub indicator: Indicator,
    /// Seat that receives the extra starting tile and acts first.
    pub starting_seat: Seat,
    /// Initial hands indexed by [`Seat::index`].
    pub hands: [Vec<Tile>; 4],
}

impl InitialDeal {
    /// Returns the dealt hand slice for `seat`.
    pub fn hand(&self, seat: Seat) -> &[Tile] {
        &self.hands[seat.index()]
    }
}

/// Draw pile / deck of physical Okey tiles.
///
/// The top of the draw pile is the last element of the internal vector for O(1) draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deck {
    tiles: Vec<Tile>,
}

impl Deck {
    /// Constructs a canonical, unshuffled 106-tile Okey deck.
    pub fn standard_106() -> Self {
        Self::from_spec(DeckSpec::standard_106())
            .expect("standard 106-tile deck fits within TileId capacity")
    }

    /// Constructs a canonical deck matching `spec`.
    pub fn from_spec(spec: DeckSpec) -> Result<Self, DeckError> {
        let total = spec.total_tiles();
        if total > 256 {
            return Err(DeckError::SpecExceedsTileIdCapacity { total });
        }

        let mut tiles = Vec::with_capacity(total);
        let mut next_id: u8 = 0;

        for _copy in 0..spec.copies_per_face {
            for color in TileColor::ALL {
                for number in TileNumber::ALL {
                    tiles.push(Tile::numbered(TileId(next_id), color, number));
                    next_id = next_id.wrapping_add(1);
                }
            }
        }

        for _ in 0..spec.false_okey_count {
            tiles.push(Tile::false_okey(TileId(next_id)));
            next_id = next_id.wrapping_add(1);
        }

        Ok(Self { tiles })
    }

    /// Constructs a deck from an explicit tile sequence (useful for deterministic tutorials/tests).
    ///
    /// Rejects duplicate [`TileId`]s.
    pub fn from_tiles(tiles: Vec<Tile>) -> Result<Self, DeckError> {
        let mut seen = HashSet::with_capacity(tiles.len());
        for tile in &tiles {
            if !seen.insert(tile.id()) {
                return Err(DeckError::DuplicateTileId(tile.id()));
            }
        }
        Ok(Self { tiles })
    }

    /// Shuffles all remaining tiles in place using `rng`.
    pub fn shuffle<R: GameRng>(&mut self, rng: &mut R) {
        rng.shuffle(&mut self.tiles);
    }

    /// Draws the top tile from the deck, or returns `None` if empty.
    pub fn draw(&mut self) -> Option<Tile> {
        self.tiles.pop()
    }

    /// Atomically draws `count` tiles from the top of the deck.
    ///
    /// If fewer than `count` tiles remain, the deck is left unchanged and
    /// [`DeckError::InsufficientTiles`] is returned.
    pub fn draw_n(&mut self, count: usize) -> Result<Vec<Tile>, DeckError> {
        if self.tiles.len() < count {
            return Err(DeckError::InsufficientTiles {
                requested: count,
                available: self.tiles.len(),
            });
        }
        let mut drawn = Vec::with_capacity(count);
        for _ in 0..count {
            drawn.push(self.tiles.pop().expect("length checked above"));
        }
        Ok(drawn)
    }

    /// Draws a numbered tile to serve as the round [`Indicator`] (gösterge).
    ///
    /// If false okey tile(s) sit on top of the deck, they are skipped and reinserted at uniform
    /// positions chosen via `rng` so the remaining deck stays unbiased.
    pub fn draw_indicator<R: GameRng>(&mut self, rng: &mut R) -> Result<Indicator, DeckError> {
        let mut skipped_false_okeys = Vec::new();
        let mut indicator = None;

        while let Some(tile) = self.tiles.pop() {
            match Indicator::new(tile) {
                Ok(valid) => {
                    indicator = Some(valid);
                    break;
                }
                Err(_) => skipped_false_okeys.push(tile),
            }
        }

        if let Some(valid_indicator) = indicator {
            for false_okey in skipped_false_okeys {
                let insert_pos = rng.gen_range_u32((self.tiles.len() + 1) as u32) as usize;
                self.tiles.insert(insert_pos, false_okey);
            }
            Ok(valid_indicator)
        } else {
            // Restore deck state on error so callers observe atomic failure.
            while let Some(tile) = skipped_false_okeys.pop() {
                self.tiles.push(tile);
            }
            Err(DeckError::NoNumberedTileForIndicator)
        }
    }

    /// Draws the round indicator and deals initial hands to all four seats according to `hand_spec`.
    ///
    /// Validates tile availability before mutating the deck.
    pub fn deal_initial<R: GameRng>(
        &mut self,
        hand_spec: HandSpec,
        starting_seat: Seat,
        rng: &mut R,
    ) -> Result<InitialDeal, DeckError> {
        let required = 1 + hand_spec.total_dealt_tiles();
        if self.tiles.len() < required {
            return Err(DeckError::InsufficientTiles {
                requested: required,
                available: self.tiles.len(),
            });
        }

        let indicator = self.draw_indicator(rng)?;
        let mut hands: [Vec<Tile>; 4] = Default::default();
        let mut current = starting_seat;
        for _ in 0..4 {
            let count = hand_spec.tiles_for_seat(current, starting_seat);
            hands[current.index()] = self.draw_n(count)?;
            current = current.next();
        }

        Ok(InitialDeal {
            indicator,
            starting_seat,
            hands,
        })
    }

    /// Returns the number of tiles remaining in the deck.
    pub fn remaining(&self) -> usize {
        self.tiles.len()
    }

    /// Returns `true` if no tiles remain in the deck.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Returns a read-only view of the remaining tiles (bottom to top).
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::rng::SeededRng;
    use crate::tile::TileKind;

    #[test]
    fn standard_deck_has_exact_106_tile_composition() {
        let deck = Deck::standard_106();
        assert_eq!(deck.remaining(), STANDARD_DECK_SIZE);

        let mut ids = HashSet::new();
        let mut face_counts = HashMap::new();
        let mut false_okey_count = 0usize;

        for tile in deck.tiles() {
            assert!(ids.insert(tile.id()), "tile ids must be unique");
            match tile.kind() {
                TileKind::Numbered(face) => {
                    *face_counts.entry(face).or_insert(0usize) += 1;
                }
                TileKind::FalseOkey => false_okey_count += 1,
            }
        }

        assert_eq!(ids.len(), 106);
        assert_eq!(false_okey_count, 2);
        assert_eq!(face_counts.len(), 52);
        assert!(face_counts.values().all(|&count| count == 2));
    }

    #[test]
    fn from_tiles_rejects_duplicate_ids() {
        let t1 = Tile::numbered(TileId(7), TileColor::Red, TileNumber::new(3).unwrap());
        let t2 = Tile::numbered(TileId(7), TileColor::Blue, TileNumber::new(9).unwrap());
        assert_eq!(
            Deck::from_tiles(vec![t1, t2]),
            Err(DeckError::DuplicateTileId(TileId(7)))
        );
    }

    #[test]
    fn draw_indicator_skips_false_okeys_and_reinserts_them() {
        let numbered = Tile::numbered(TileId(0), TileColor::Black, TileNumber::new(10).unwrap());
        let fo1 = Tile::false_okey(TileId(104));
        let fo2 = Tile::false_okey(TileId(105));
        // Top of deck has both false okeys.
        let mut deck = Deck::from_tiles(vec![numbered, fo1, fo2]).unwrap();
        let mut rng = SeededRng::from_u64(99);

        let indicator = deck.draw_indicator(&mut rng).unwrap();
        assert_eq!(indicator.tile(), numbered);
        assert_eq!(deck.remaining(), 2);
        assert!(deck.tiles().iter().all(Tile::is_false_okey));
    }

    #[test]
    fn draw_indicator_restores_deck_when_no_numbered_tiles_exist() {
        let tiles = vec![Tile::false_okey(TileId(104)), Tile::false_okey(TileId(105))];
        let mut deck = Deck::from_tiles(tiles.clone()).unwrap();
        let mut rng = SeededRng::from_u64(1);

        assert_eq!(
            deck.draw_indicator(&mut rng),
            Err(DeckError::NoNumberedTileForIndicator)
        );
        assert_eq!(deck.tiles(), tiles.as_slice());
    }

    #[test]
    fn deal_initial_classic_and_101_leave_exact_remaining_stock_and_are_deterministic() {
        let mut d1 = Deck::standard_106();
        let mut d2 = Deck::standard_106();
        let mut rng1 = SeededRng::from_u64(2026);
        let mut rng2 = SeededRng::from_u64(2026);

        d1.shuffle(&mut rng1);
        d2.shuffle(&mut rng2);

        let deal1 = d1
            .deal_initial(HandSpec::classic(), Seat::East, &mut rng1)
            .unwrap();
        let deal2 = d2
            .deal_initial(HandSpec::classic(), Seat::East, &mut rng2)
            .unwrap();
        assert_eq!(deal1, deal2);
        assert_eq!(d1, d2);

        assert_eq!(deal1.hand(Seat::East).len(), 15);
        assert_eq!(deal1.hand(Seat::North).len(), 14);
        assert_eq!(deal1.hand(Seat::West).len(), 14);
        assert_eq!(deal1.hand(Seat::South).len(), 14);
        assert_eq!(d1.remaining(), 48);

        // Verify all 106 tiles are accounted for with no duplicates.
        let mut seen = HashSet::new();
        assert!(seen.insert(deal1.indicator.tile().id()));
        for seat in Seat::ALL {
            for tile in deal1.hand(seat) {
                assert!(seen.insert(tile.id()));
            }
        }
        for tile in d1.tiles() {
            assert!(seen.insert(tile.id()));
        }
        assert_eq!(seen.len(), 106);

        // 101 Okey deal check
        let mut d101 = Deck::standard_106();
        let mut rng101 = SeededRng::from_u64(101);
        d101.shuffle(&mut rng101);
        let deal101 = d101
            .deal_initial(HandSpec::okey_101(), Seat::South, &mut rng101)
            .unwrap();
        assert_eq!(deal101.hand(Seat::South).len(), 22);
        assert_eq!(deal101.hand(Seat::East).len(), 21);
        assert_eq!(deal101.hand(Seat::North).len(), 21);
        assert_eq!(deal101.hand(Seat::West).len(), 21);
        assert_eq!(d101.remaining(), 20);
    }

    #[test]
    fn draw_n_is_atomic_on_insufficient_tiles() {
        let mut deck = Deck::from_tiles(vec![
            Tile::numbered(TileId(0), TileColor::Red, TileNumber::new(1).unwrap()),
            Tile::numbered(TileId(1), TileColor::Red, TileNumber::new(2).unwrap()),
        ])
        .unwrap();

        assert_eq!(
            deck.draw_n(3),
            Err(DeckError::InsufficientTiles {
                requested: 3,
                available: 2,
            })
        );
        assert_eq!(deck.remaining(), 2);
    }
}
