//! Tile, color, number, false okey, and indicator (gösterge) models.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned when constructing or validating tile-domain values.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TileError {
    /// Tile numbers must be in the inclusive range `1..=13`.
    #[error("invalid tile number {0}: expected value in 1..=13")]
    InvalidNumber(u8),
    /// A false okey (sahte okey) tile cannot be used as the round indicator (gösterge).
    #[error("false okey tile cannot be used as the round indicator")]
    FalseOkeyCannotBeIndicator,
}

/// The four standard tile colors in Turkish Okey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileColor {
    /// Kırmızı (Red).
    Red,
    /// Sarı (Yellow).
    Yellow,
    /// Mavi (Blue).
    Blue,
    /// Siyah (Black).
    Black,
}

impl TileColor {
    /// All four tile colors in canonical order.
    pub const ALL: [Self; 4] = [Self::Red, Self::Yellow, Self::Blue, Self::Black];
}

impl fmt::Display for TileColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Red => write!(f, "Red"),
            Self::Yellow => write!(f, "Yellow"),
            Self::Blue => write!(f, "Blue"),
            Self::Black => write!(f, "Black"),
        }
    }
}

/// Validated tile number in the inclusive range `1..=13`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct TileNumber(u8);

impl TileNumber {
    /// Minimum valid tile number (`1`).
    pub const MIN: u8 = 1;
    /// Maximum valid tile number (`13`).
    pub const MAX: u8 = 13;

    /// All thirteen tile numbers in ascending order.
    pub const ALL: [Self; 13] = [
        Self(1),
        Self(2),
        Self(3),
        Self(4),
        Self(5),
        Self(6),
        Self(7),
        Self(8),
        Self(9),
        Self(10),
        Self(11),
        Self(12),
        Self(13),
    ];

    /// Creates a new validated [`TileNumber`].
    pub const fn new(value: u8) -> Result<Self, TileError> {
        if value >= Self::MIN && value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(TileError::InvalidNumber(value))
        }
    }

    /// Returns the underlying numeric value (`1..=13`).
    pub const fn value(self) -> u8 {
        self.0
    }

    /// Returns the next tile number cyclically (`13 -> 1`).
    ///
    /// Used when deriving the real Okey tile from the round indicator (gösterge).
    pub const fn next_cyclic(self) -> Self {
        if self.0 == Self::MAX {
            Self(Self::MIN)
        } else {
            Self(self.0 + 1)
        }
    }

    /// Returns the previous tile number cyclically (`1 -> 13`).
    pub const fn prev_cyclic(self) -> Self {
        if self.0 == Self::MIN {
            Self(Self::MAX)
        } else {
            Self(self.0 - 1)
        }
    }

    /// Returns the next tile number linearly (`13 -> None`).
    pub const fn next_linear(self) -> Option<Self> {
        if self.0 == Self::MAX {
            None
        } else {
            Some(Self(self.0 + 1))
        }
    }

    /// Returns the previous tile number linearly (`1 -> None`).
    pub const fn prev_linear(self) -> Option<Self> {
        if self.0 == Self::MIN {
            None
        } else {
            Some(Self(self.0 - 1))
        }
    }
}

impl TryFrom<u8> for TileNumber {
    type Error = TileError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<TileNumber> for u8 {
    fn from(value: TileNumber) -> Self {
        value.0
    }
}

impl fmt::Display for TileNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Logical face of a numbered tile (color + number), ignoring physical copy identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TileFace {
    /// Tile color.
    pub color: TileColor,
    /// Tile number (`1..=13`).
    pub number: TileNumber,
}

impl TileFace {
    /// Creates a new [`TileFace`].
    pub const fn new(color: TileColor, number: TileNumber) -> Self {
        Self { color, number }
    }
}

impl fmt::Display for TileFace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.color, self.number)
    }
}

/// Kind of a physical Okey tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TileKind {
    /// A standard colored numbered tile (`1..=13`).
    Numbered(TileFace),
    /// A false okey (sahte okey) tile that assumes the face value of the real okey.
    FalseOkey,
}

impl fmt::Display for TileKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Numbered(face) => write!(f, "{face}"),
            Self::FalseOkey => write!(f, "FalseOkey"),
        }
    }
}

/// Unique physical identifier of a tile within a deck (`0..106` for a standard deck).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TileId(pub u8);

impl TileId {
    /// Returns the raw integer identifier.
    pub const fn value(self) -> u8 {
        self.0
    }
}

impl fmt::Display for TileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// A physical tile in a deck, rack, discard pile, or meld.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tile {
    /// Unique identifier distinguishing identical faces (e.g. two copies of Red 7).
    id: TileId,
    /// Whether the tile is numbered or a false okey.
    kind: TileKind,
}

impl Tile {
    /// Constructs a numbered physical tile.
    pub const fn numbered(id: TileId, color: TileColor, number: TileNumber) -> Self {
        Self {
            id,
            kind: TileKind::Numbered(TileFace::new(color, number)),
        }
    }

    /// Constructs a false okey (sahte okey) physical tile.
    pub const fn false_okey(id: TileId) -> Self {
        Self {
            id,
            kind: TileKind::FalseOkey,
        }
    }

    /// Returns the physical tile identifier.
    pub const fn id(&self) -> TileId {
        self.id
    }

    /// Returns the tile kind.
    pub const fn kind(&self) -> TileKind {
        self.kind
    }

    /// Returns the numbered face if this tile is numbered, or `None` if it is a false okey.
    pub const fn face(&self) -> Option<TileFace> {
        match self.kind {
            TileKind::Numbered(face) => Some(face),
            TileKind::FalseOkey => None,
        }
    }

    /// Returns `true` if this tile is a false okey (sahte okey).
    pub const fn is_false_okey(&self) -> bool {
        matches!(self.kind, TileKind::FalseOkey)
    }
}

impl fmt::Display for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.kind, self.id)
    }
}

/// Effective playing value of a tile given the round's [`Indicator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "effective", rename_all = "snake_case")]
pub enum EffectiveTile {
    /// Acts as a specific fixed `(color, number)` face.
    ///
    /// Both ordinary numbered tiles and false okeys (which take the real okey's face value)
    /// resolve to `Fixed`.
    Fixed(TileFace),
    /// A real Okey tile that can substitute for any [`TileFace`].
    Wildcard,
}

/// Round indicator tile (gösterge), guaranteed to be a numbered tile.
///
/// The real Okey (wildcard) for the round is the tile with the same color and the next cyclic
/// number (`13 -> 1`). False okey tiles assume that exact Okey face value instead of acting as
/// wildcards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "Tile", into = "Tile")]
pub struct Indicator {
    tile: Tile,
}

impl Indicator {
    /// Creates a new [`Indicator`] from a numbered tile.
    ///
    /// Returns [`TileError::FalseOkeyCannotBeIndicator`] if `tile` is a false okey.
    pub const fn new(tile: Tile) -> Result<Self, TileError> {
        match tile.kind {
            TileKind::Numbered(_) => Ok(Self { tile }),
            TileKind::FalseOkey => Err(TileError::FalseOkeyCannotBeIndicator),
        }
    }

    /// Returns the physical indicator tile.
    pub const fn tile(&self) -> Tile {
        self.tile
    }

    /// Returns the numbered face of the indicator tile.
    pub const fn face(&self) -> TileFace {
        match self.tile.kind {
            TileKind::Numbered(face) => face,
            TileKind::FalseOkey => unreachable!(),
        }
    }

    /// Returns the indicator's color.
    pub const fn color(&self) -> TileColor {
        self.face().color
    }

    /// Returns the indicator's number.
    pub const fn number(&self) -> TileNumber {
        self.face().number
    }

    /// Returns the face of the real Okey tile (same color, next cyclic number `13 -> 1`).
    pub const fn okey_face(&self) -> TileFace {
        let face = self.face();
        TileFace::new(face.color, face.number.next_cyclic())
    }

    /// Returns `true` if `tile` is one of the two real Okey (wildcard) tiles for this round.
    pub fn is_real_okey(&self, tile: &Tile) -> bool {
        tile.face() == Some(self.okey_face())
    }

    /// Returns `true` if `tile` is a false okey (sahte okey) tile.
    pub const fn is_false_okey(&self, tile: &Tile) -> bool {
        tile.is_false_okey()
    }

    /// Returns `true` if `tile` is the second physical copy matching the indicator face.
    ///
    /// Used by variants that award a bonus for declaring gösterge.
    pub fn is_matching_indicator(&self, tile: &Tile) -> bool {
        tile.id() != self.tile.id() && tile.face() == Some(self.face())
    }

    /// Resolves the effective playing role of `tile` under this round's indicator.
    pub fn effective_tile(&self, tile: &Tile) -> EffectiveTile {
        match tile.kind {
            TileKind::FalseOkey => EffectiveTile::Fixed(self.okey_face()),
            TileKind::Numbered(face) if face == self.okey_face() => EffectiveTile::Wildcard,
            TileKind::Numbered(face) => EffectiveTile::Fixed(face),
        }
    }
}

impl TryFrom<Tile> for Indicator {
    type Error = TileError;

    fn try_from(tile: Tile) -> Result<Self, Self::Error> {
        Self::new(tile)
    }
}

impl From<Indicator> for Tile {
    fn from(indicator: Indicator) -> Self {
        indicator.tile
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_number_validates_bounds() {
        assert_eq!(TileNumber::new(0), Err(TileError::InvalidNumber(0)));
        assert_eq!(TileNumber::new(14), Err(TileError::InvalidNumber(14)));
        for n in 1..=13 {
            let num = TileNumber::new(n).expect("valid number");
            assert_eq!(num.value(), n);
        }
    }

    #[test]
    fn tile_number_cyclic_and_linear_stepping() {
        let one = TileNumber::new(1).unwrap();
        let twelve = TileNumber::new(12).unwrap();
        let thirteen = TileNumber::new(13).unwrap();

        assert_eq!(thirteen.next_cyclic(), one);
        assert_eq!(one.prev_cyclic(), thirteen);
        assert_eq!(twelve.next_cyclic(), thirteen);

        assert_eq!(thirteen.next_linear(), None);
        assert_eq!(one.prev_linear(), None);
        assert_eq!(twelve.next_linear(), Some(thirteen));
        assert_eq!(thirteen.prev_linear(), Some(twelve));
    }

    #[test]
    fn indicator_rejects_false_okey() {
        let false_okey = Tile::false_okey(TileId(104));
        assert_eq!(
            Indicator::new(false_okey),
            Err(TileError::FalseOkeyCannotBeIndicator)
        );
    }

    #[test]
    fn indicator_resolves_okey_and_false_okey_including_wrap_from_13_to_1() {
        let ind_tile = Tile::numbered(TileId(12), TileColor::Red, TileNumber::new(13).unwrap());
        let indicator = Indicator::new(ind_tile).unwrap();

        let expected_okey_face = TileFace::new(TileColor::Red, TileNumber::new(1).unwrap());
        assert_eq!(indicator.okey_face(), expected_okey_face);

        let real_okey = Tile::numbered(TileId(0), TileColor::Red, TileNumber::new(1).unwrap());
        let false_okey = Tile::false_okey(TileId(104));
        let normal_tile =
            Tile::numbered(TileId(20), TileColor::Yellow, TileNumber::new(5).unwrap());
        let matching_ind = Tile::numbered(TileId(64), TileColor::Red, TileNumber::new(13).unwrap());

        assert!(indicator.is_real_okey(&real_okey));
        assert!(!indicator.is_real_okey(&false_okey));
        assert!(indicator.is_false_okey(&false_okey));

        assert_eq!(
            indicator.effective_tile(&real_okey),
            EffectiveTile::Wildcard
        );
        assert_eq!(
            indicator.effective_tile(&false_okey),
            EffectiveTile::Fixed(expected_okey_face)
        );
        assert_eq!(
            indicator.effective_tile(&normal_tile),
            EffectiveTile::Fixed(TileFace::new(
                TileColor::Yellow,
                TileNumber::new(5).unwrap()
            ))
        );

        assert!(indicator.is_matching_indicator(&matching_ind));
        assert!(!indicator.is_matching_indicator(&ind_tile));
    }

    #[test]
    fn serde_rejects_invalid_tile_number_and_false_okey_indicator() {
        assert!(serde_json::from_str::<TileNumber>("0").is_err());
        assert!(serde_json::from_str::<TileNumber>("14").is_err());
        assert_eq!(
            serde_json::from_str::<TileNumber>("7").unwrap(),
            TileNumber::new(7).unwrap()
        );

        let false_okey_json = serde_json::to_string(&Tile::false_okey(TileId(105))).unwrap();
        assert!(serde_json::from_str::<Indicator>(&false_okey_json).is_err());

        let valid_ind = Indicator::new(Tile::numbered(
            TileId(5),
            TileColor::Blue,
            TileNumber::new(6).unwrap(),
        ))
        .unwrap();
        let json = serde_json::to_string(&valid_ind).unwrap();
        let decoded: Indicator = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, valid_ind);
    }
}
