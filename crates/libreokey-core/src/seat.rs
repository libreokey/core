//! Table seating, teams (2v2 Ortili), and play mode models.

use std::fmt;

use serde::{Deserialize, Serialize};

/// One of the four seats around an Okey table.
///
/// Standard Turkish Okey play proceeds counter-clockwise:
/// `South -> East -> North -> West -> South`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Seat {
    /// Seat 0 (Team A).
    South = 0,
    /// Seat 1 (Team B), to South's right.
    East = 1,
    /// Seat 2 (Team A), across from South.
    North = 2,
    /// Seat 3 (Team B), to South's left.
    West = 3,
}

impl Seat {
    /// All four seats in counter-clockwise turn order.
    pub const ALL: [Self; 4] = [Self::South, Self::East, Self::North, Self::West];

    /// Converts a zero-based index (`0..4`) into a [`Seat`].
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::South),
            1 => Some(Self::East),
            2 => Some(Self::North),
            3 => Some(Self::West),
            _ => None,
        }
    }

    /// Returns the zero-based seat index (`0..4`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Returns the next seat in counter-clockwise turn order.
    pub const fn next(self) -> Self {
        match self {
            Self::South => Self::East,
            Self::East => Self::North,
            Self::North => Self::West,
            Self::West => Self::South,
        }
    }

    /// Returns the previous seat in counter-clockwise turn order.
    pub const fn prev(self) -> Self {
        match self {
            Self::South => Self::West,
            Self::East => Self::South,
            Self::North => Self::East,
            Self::West => Self::North,
        }
    }

    /// Returns the seat directly across the table (partner in 2v2 Ortili).
    pub const fn partner(self) -> Self {
        match self {
            Self::South => Self::North,
            Self::East => Self::West,
            Self::North => Self::South,
            Self::West => Self::East,
        }
    }

    /// Returns the partnership team this seat belongs to in 2v2 Ortili mode.
    pub const fn team(self) -> Team {
        match self {
            Self::South | Self::North => Team::TeamA,
            Self::East | Self::West => Team::TeamB,
        }
    }
}

impl fmt::Display for Seat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::South => write!(f, "South"),
            Self::East => write!(f, "East"),
            Self::North => write!(f, "North"),
            Self::West => write!(f, "West"),
        }
    }
}

/// Team identifier for 2v2 partnership (Ortili) modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Team {
    /// South & North partnership.
    TeamA,
    /// East & West partnership.
    TeamB,
}

impl Team {
    /// Returns the opposing team.
    pub const fn opponent(self) -> Self {
        match self {
            Self::TeamA => Self::TeamB,
            Self::TeamB => Self::TeamA,
        }
    }

    /// Returns the two seats belonging to this team.
    pub const fn seats(self) -> [Seat; 2] {
        match self {
            Self::TeamA => [Seat::South, Seat::North],
            Self::TeamB => [Seat::East, Seat::West],
        }
    }
}

/// Whether the four table seats compete individually or as 2v2 partners (Ortili).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayMode {
    /// 4 independent players (Tekli).
    Solo,
    /// 2v2 partnership across the table (Ortili).
    Partnership,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seat_turn_order_and_partnerships() {
        assert_eq!(Seat::South.next(), Seat::East);
        assert_eq!(Seat::East.next(), Seat::North);
        assert_eq!(Seat::North.next(), Seat::West);
        assert_eq!(Seat::West.next(), Seat::South);

        for seat in Seat::ALL {
            assert_eq!(seat.next().prev(), seat);
            assert_eq!(seat.prev().next(), seat);
            assert_eq!(seat.partner().partner(), seat);
            assert_eq!(seat.partner().team(), seat.team());
            assert_eq!(Seat::from_index(seat.index()), Some(seat));
        }

        assert_eq!(Seat::from_index(4), None);
        assert_eq!(Team::TeamA.seats(), [Seat::South, Seat::North]);
        assert_eq!(Team::TeamB.seats(), [Seat::East, Seat::West]);
        assert_eq!(Team::TeamA.opponent(), Team::TeamB);
    }
}
