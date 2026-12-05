//! 101 Okey penalty records, finish classifications, and round-end scoring (Solo & 2v2 Ortili).

use libreokey_core::{EffectiveTile, Indicator, PlayMode, Rack, Seat, Team, Tile, TileId};
use serde::{Deserialize, Serialize};

use crate::config::Okey101Config;
use crate::meld::MeldId;

/// How a seat initially opened its hand onto the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OpenKind {
    /// Opened with runs and/or sets totaling `initial_points` (`>= 101` or Katlamalı threshold).
    Series {
        /// Point sum of the initial series opening.
        initial_points: u16,
    },
    /// Opened with `initial_pairs` pairs (`>= 5` or Katlamalı threshold).
    Pairs {
        /// Number of pairs in the initial pairs opening.
        initial_pairs: usize,
    },
}

/// Record of when and how a seat first opened its hand during a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OpeningRecord {
    /// Whether the seat opened via series or pairs.
    pub kind: OpenKind,
    /// Turn number on which the seat initially opened (used to detect `elden bitme`).
    pub turn_number: u32,
}

/// Reason an in-round foul penalty (default `+101`) was assessed against a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum PenaltyReason {
    /// Discarded a tile (`işler taş`) that could have been laid off onto an opened table meld.
    DiscardedPlayableTile {
        /// Discarded tile identifier.
        tile_id: TileId,
        /// First table meld the discarded tile could have been laid off onto.
        target_meld_id: MeldId,
    },
    /// Discarded a real Okey wildcard without finishing the round.
    DiscardedRealOkey {
        /// Discarded real Okey tile identifier.
        tile_id: TileId,
    },
}

/// Record of an in-round penalty applied to a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PenaltyRecord {
    /// Penalized seat.
    pub seat: Seat,
    /// Penalty points assessed (default `+101`).
    pub points: i32,
    /// Structured reason for the penalty.
    pub reason: PenaltyReason,
    /// Turn number on which the penalty occurred.
    pub turn_number: u32,
}

/// Classification of how the winning seat concluded the round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishKind {
    /// Opened on an earlier turn and finished without discarding a real Okey (`1x`, winner `-101`).
    Normal,
    /// Opened and finished on the very same turn (`elden bitme`, `2x`, winner `-202`).
    Elden,
    /// Opened on an earlier turn and finished by discarding a real Okey (`2x`, winner `-202`).
    OkeyDiscard,
    /// Opened and finished on the same turn by discarding a real Okey (`4x`, winner `-404`).
    EldenOkeyDiscard,
}

impl FinishKind {
    /// Classifies a finish from `is_elden` and `is_okey_discard` flags.
    pub const fn from_flags(is_elden: bool, is_okey_discard: bool) -> Self {
        match (is_elden, is_okey_discard) {
            (false, false) => Self::Normal,
            (true, false) => Self::Elden,
            (false, true) => Self::OkeyDiscard,
            (true, true) => Self::EldenOkeyDiscard,
        }
    }

    /// Returns `true` if the winner opened and finished in the same turn (`elden bitme`).
    pub const fn is_elden(self) -> bool {
        matches!(self, Self::Elden | Self::EldenOkeyDiscard)
    }

    /// Returns `true` if the winner finished by discarding a real Okey wildcard.
    pub const fn is_okey_discard(self) -> bool {
        matches!(self, Self::OkeyDiscard | Self::EldenOkeyDiscard)
    }

    /// Returns the base score multiplier (`1`, `2`, or `4`) for this finish kind.
    pub const fn multiplier(self) -> i32 {
        match self {
            Self::Normal => 1,
            Self::Elden | Self::OkeyDiscard => 2,
            Self::EldenOkeyDiscard => 4,
        }
    }
}

/// Outcome of a completed 101 Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RoundOutcome {
    /// A player emptied their rack (by discarding their final tile or melding all tiles).
    Win {
        /// Seat that won the round.
        winner: Seat,
        /// Winning team in [`PlayMode::Partnership`], or `None` in [`PlayMode::Solo`].
        winning_team: Option<Team>,
        /// Normal, elden bitme, Okey discard, or combined finish classification.
        finish_kind: FinishKind,
        /// `true` if the winner originally opened with pairs (`çift`).
        winner_opened_with_pairs: bool,
        /// Final discarded tile that concluded the round, or `None` if all tiles were melded.
        winning_discard: Option<Tile>,
    },
    /// The stock pile was exhausted with no winner.
    Draw,
}

/// Detailed round-end score breakdown for a single seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatScoreBreakdown {
    /// Seat being scored.
    pub seat: Seat,
    /// How this seat opened during the round, or `None` if unopened.
    pub opened: Option<OpenKind>,
    /// Sum of face values (`1..=13`) of fixed tiles (including false okeys) remaining on rack.
    pub remaining_tiles_value: i32,
    /// Number of real Okey wildcards left unplayed on this seat's rack.
    pub leftover_okey_count: usize,
    /// Total penalty from leftover real Okeys (`leftover_okey_count * config.foul_penalty`).
    pub leftover_okey_penalty: i32,
    /// Multiplier applied to this seat's base hand score (`1`, `2`, `4`, ...).
    pub hand_multiplier: i32,
    /// Hand/win/unopened score delta before adding in-round foul penalties.
    pub hand_delta: i32,
    /// Sum of all in-round foul penalties (default `+101` each) incurred by this seat.
    pub in_round_penalties: i32,
    /// Final net score delta for this seat (`hand_delta + in_round_penalties`).
    pub total_delta: i32,
}

/// Net score deltas produced by a completed 101 Okey round.
///
/// In 101 Okey, lower scores are better: winning awards negative points (`-101` / `-202` / `-404`)
/// while remaining tiles and penalties add positive points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ScoreDeltas {
    /// Four independent player score deltas indexed by [`Seat::index`].
    Solo {
        /// Net score delta for each seat (`[South, East, North, West]`).
        seats: [i32; 4],
    },
    /// Two team score deltas for 2v2 Partnership (`Ortili`), along with individual contributions.
    Partnership {
        /// Aggregated delta for Team A (`South` + `North`).
        team_a: i32,
        /// Aggregated delta for Team B (`East` + `West`).
        team_b: i32,
        /// Individual seat contributions (`[South, East, North, West]`).
        seats: [i32; 4],
    },
}

impl ScoreDeltas {
    /// Returns the individual seat score delta for `seat`.
    pub const fn for_seat(&self, seat: Seat) -> i32 {
        match self {
            Self::Solo { seats } | Self::Partnership { seats, .. } => seats[seat.index()],
        }
    }

    /// Returns the aggregated team score delta in [`PlayMode::Partnership`], or `None` in Solo.
    pub const fn for_team(&self, team: Team) -> Option<i32> {
        match self {
            Self::Solo { .. } => None,
            Self::Partnership { team_a, team_b, .. } => Some(match team {
                Team::TeamA => *team_a,
                Team::TeamB => *team_b,
            }),
        }
    }
}

/// Complete scoring and outcome summary for a finished 101 Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Okey101RoundSummary {
    /// How the round ended (win details or stock-exhaustion draw).
    pub outcome: RoundOutcome,
    /// Per-seat score breakdowns indexed by [`Seat::index`].
    pub breakdowns: [SeatScoreBreakdown; 4],
    /// Final Solo or 2v2 Partnership score deltas.
    pub deltas: ScoreDeltas,
}

/// Computes the complete [`Okey101RoundSummary`] from end-of-round racks, openings, and penalties.
pub fn compute_round_summary(
    config: &Okey101Config,
    indicator: &Indicator,
    racks: &[Rack; 4],
    openings: &[Option<OpeningRecord>; 4],
    penalties: &[Vec<PenaltyRecord>; 4],
    outcome: RoundOutcome,
) -> Okey101RoundSummary {
    let mut seat_deltas = [0i32; 4];
    let breakdowns = Seat::ALL.map(|seat| {
        let idx = seat.index();
        let mut remaining_tiles_value = 0i32;
        let mut leftover_okey_count = 0usize;

        for tile in racks[idx].tiles() {
            match indicator.effective_tile(&tile) {
                EffectiveTile::Fixed(face) => {
                    remaining_tiles_value += i32::from(face.number.value());
                }
                EffectiveTile::Wildcard => {
                    leftover_okey_count += 1;
                }
            }
        }

        let leftover_okey_penalty = (leftover_okey_count as i32) * config.foul_penalty;
        let in_round_penalties: i32 = penalties[idx].iter().map(|record| record.points).sum();
        let opened = openings[idx].map(|record| record.kind);

        let (hand_multiplier, hand_delta) = match &outcome {
            RoundOutcome::Win {
                winner,
                finish_kind,
                winner_opened_with_pairs,
                ..
            } => {
                if seat == *winner {
                    let mult = finish_kind.multiplier();
                    (mult, config.win_bonus * mult)
                } else {
                    match opened {
                        None => {
                            let mult = finish_kind.multiplier();
                            (mult, config.unopened_penalty * mult)
                        }
                        Some(open_kind) => {
                            let mut mult = finish_kind.multiplier();
                            if matches!(open_kind, OpenKind::Pairs { .. }) {
                                mult *= 2;
                            }
                            if *winner_opened_with_pairs {
                                mult *= 2;
                            }
                            let raw_hand = remaining_tiles_value + leftover_okey_penalty;
                            (mult, raw_hand * mult)
                        }
                    }
                }
            }
            RoundOutcome::Draw => match opened {
                None => (1, config.unopened_penalty),
                Some(open_kind) => {
                    let mult = if matches!(open_kind, OpenKind::Pairs { .. }) {
                        2
                    } else {
                        1
                    };
                    let raw_hand = remaining_tiles_value + leftover_okey_penalty;
                    (mult, raw_hand * mult)
                }
            },
        };

        let total_delta = hand_delta + in_round_penalties;
        seat_deltas[idx] = total_delta;

        SeatScoreBreakdown {
            seat,
            opened,
            remaining_tiles_value,
            leftover_okey_count,
            leftover_okey_penalty,
            hand_multiplier,
            hand_delta,
            in_round_penalties,
            total_delta,
        }
    });

    let deltas = match config.play_mode {
        PlayMode::Solo => ScoreDeltas::Solo { seats: seat_deltas },
        PlayMode::Partnership => ScoreDeltas::Partnership {
            team_a: seat_deltas[Seat::South.index()] + seat_deltas[Seat::North.index()],
            team_b: seat_deltas[Seat::East.index()] + seat_deltas[Seat::West.index()],
            seats: seat_deltas,
        },
    };

    Okey101RoundSummary {
        outcome,
        breakdowns,
        deltas,
    }
}
