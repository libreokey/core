//! Scoring rules, round summaries, and multi-round countdown match tracking for Klasik (Düz) Okey.

use libreokey_core::{PlayMode, Seat, Team, Tile};
use serde::{Deserialize, Serialize};

use crate::engine::{ClassicConfig, ClassicEvent, ClassicOkey, ClassicState};
use crate::error::ClassicError;
use crate::hand::{FinishKind, WinningHand};

/// Default starting countdown score for a standard Klasik Okey match.
pub const DEFAULT_STARTING_SCORE: i32 = 20;

/// Base penalty deducted from opponents on a normal standard win.
pub const BASE_WIN_PENALTY: i32 = 2;

/// Penalty deducted from opponents when a player declares gösterge (matching indicator copy).
pub const INDICATOR_DECLARATION_PENALTY: i32 = 1;

/// Computes the positive point penalty deducted from opponents for a winning finish:
/// - Standard win + normal discard: `2`
/// - Çifte (7 pairs) OR discarding a real Okey: `4` (`2x`)
/// - Both Çifte AND discarding a real Okey: `8` (`4x`)
pub const fn win_penalty(finish_kind: FinishKind, discarded_okey: bool) -> i32 {
    let mut penalty = BASE_WIN_PENALTY;
    if matches!(finish_kind, FinishKind::Pairs) {
        penalty *= 2;
    }
    if discarded_okey {
        penalty *= 2;
    }
    penalty
}

/// Point deltas (zero or negative) produced by a single Klasik Okey round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ScoreDeltas {
    /// Per-seat deltas indexed by [`Seat::index`] (`[South, East, North, West]`).
    Solo {
        /// Point deltas for `[South, East, North, West]`.
        deltas: [i32; 4],
    },
    /// Per-team deltas in 2v2 Ortili (partnership) mode.
    Partnership {
        /// Point delta applied to [`Team::TeamA`] (South & North).
        team_a: i32,
        /// Point delta applied to [`Team::TeamB`] (East & West).
        team_b: i32,
    },
}

impl ScoreDeltas {
    /// Creates zeroed deltas for `play_mode`.
    pub const fn zero(play_mode: PlayMode) -> Self {
        match play_mode {
            PlayMode::Solo => Self::Solo { deltas: [0; 4] },
            PlayMode::Partnership => Self::Partnership {
                team_a: 0,
                team_b: 0,
            },
        }
    }

    /// Deducts `penalty` (positive integer) from all opponents of `actor`.
    pub fn deduct_opponents(&mut self, actor: Seat, penalty: i32) {
        match self {
            Self::Solo { deltas } => {
                for seat in Seat::ALL {
                    if seat != actor {
                        deltas[seat.index()] -= penalty;
                    }
                }
            }
            Self::Partnership { team_a, team_b } => match actor.team() {
                Team::TeamA => *team_b -= penalty,
                Team::TeamB => *team_a -= penalty,
            },
        }
    }

    /// Returns the point delta affecting `seat` (or `seat.team()` in partnership mode).
    pub const fn for_seat(&self, seat: Seat) -> i32 {
        match self {
            Self::Solo { deltas } => deltas[seat.index()],
            Self::Partnership { team_a, team_b } => match seat.team() {
                Team::TeamA => *team_a,
                Team::TeamB => *team_b,
            },
        }
    }

    /// Returns the point delta for `team` in partnership mode, or `None` in solo mode.
    pub const fn for_team(&self, team: Team) -> Option<i32> {
        match self {
            Self::Solo { .. } => None,
            Self::Partnership { team_a, team_b } => Some(match team {
                Team::TeamA => *team_a,
                Team::TeamB => *team_b,
            }),
        }
    }
}

/// Outcome of a completed Klasik Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RoundOutcome {
    /// A player completed a valid 14-tile winning hand by discarding their 15th tile.
    Won {
        /// Winning seat.
        winner: Seat,
        /// Winning team (meaningful in 2v2 Ortili mode, always `winner.team()`).
        winning_team: Team,
        /// Whether the winning hand was standard (sets/runs) or Çifte (7 pairs).
        finish_kind: FinishKind,
        /// Whether `discarded_tile` was a real Okey wildcard (2x multiplier).
        discarded_okey: bool,
        /// The 15th tile discarded to finish the round.
        discarded_tile: Tile,
        /// Validated partition of the winner's 14 tiles.
        winning_hand: WinningHand,
        /// Point penalty deducted from opponents for the win (`2`, `4`, or `8`).
        win_penalty: i32,
    },
    /// The center stock ran out after the last discard with no winner (0 win deductions).
    DrawStockExhausted,
}

/// Complete summary of a finished Klasik Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicRoundSummary {
    /// Play mode used for the round (`Solo` or `Partnership`).
    pub play_mode: PlayMode,
    /// Round outcome (winner details or stock-exhaustion draw).
    pub outcome: RoundOutcome,
    /// Seat that declared gösterge during the round, if any (`-1` to opponents).
    pub indicator_declared_by: Option<Seat>,
    /// Total point deltas applied by this round (combining win penalty and gösterge penalty).
    pub score_deltas: ScoreDeltas,
}

impl ClassicRoundSummary {
    /// Builds a round summary and computes [`ScoreDeltas`] for `play_mode`.
    pub fn new(
        play_mode: PlayMode,
        outcome: RoundOutcome,
        indicator_declared_by: Option<Seat>,
    ) -> Self {
        let mut score_deltas = ScoreDeltas::zero(play_mode);
        if let Some(declarer) = indicator_declared_by {
            score_deltas.deduct_opponents(declarer, INDICATOR_DECLARATION_PENALTY);
        }
        if let RoundOutcome::Won {
            winner,
            win_penalty,
            ..
        } = &outcome
        {
            score_deltas.deduct_opponents(*winner, *win_penalty);
        }
        Self {
            play_mode,
            outcome,
            indicator_declared_by,
            score_deltas,
        }
    }
}

/// Cumulative countdown scores tracked by [`ClassicMatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MatchScores {
    /// Per-seat countdown scores (`[South, East, North, West]`).
    Solo {
        /// Remaining points for `[South, East, North, West]`.
        scores: [i32; 4],
    },
    /// Per-team countdown scores in 2v2 Ortili mode.
    Partnership {
        /// Remaining points for [`Team::TeamA`] (South & North).
        team_a: i32,
        /// Remaining points for [`Team::TeamB`] (East & West).
        team_b: i32,
    },
}

impl MatchScores {
    /// Initializes countdown scores from `starting_score`.
    pub const fn new(play_mode: PlayMode, starting_score: i32) -> Self {
        match play_mode {
            PlayMode::Solo => Self::Solo {
                scores: [starting_score; 4],
            },
            PlayMode::Partnership => Self::Partnership {
                team_a: starting_score,
                team_b: starting_score,
            },
        }
    }

    /// Returns the remaining score for `seat` (or `seat.team()` in partnership mode).
    pub const fn for_seat(&self, seat: Seat) -> i32 {
        match self {
            Self::Solo { scores } => scores[seat.index()],
            Self::Partnership { team_a, team_b } => match seat.team() {
                Team::TeamA => *team_a,
                Team::TeamB => *team_b,
            },
        }
    }

    /// Returns the remaining score for `team` in partnership mode, or `None` in solo mode.
    pub const fn for_team(&self, team: Team) -> Option<i32> {
        match self {
            Self::Solo { .. } => None,
            Self::Partnership { team_a, team_b } => Some(match team {
                Team::TeamA => *team_a,
                Team::TeamB => *team_b,
            }),
        }
    }

    /// Returns `true` if any seat (in Solo) or team (in Partnership) has reached `<= 0`.
    pub fn has_eliminated_side(&self) -> bool {
        match self {
            Self::Solo { scores } => scores.iter().any(|&s| s <= 0),
            Self::Partnership { team_a, team_b } => *team_a <= 0 || *team_b <= 0,
        }
    }
}

/// Final result of a completed [`ClassicMatch`] once a seat or team reaches `<= 0`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MatchResult {
    /// Final result in 4-player Solo mode.
    Solo {
        /// Final scores for `[South, East, North, West]`.
        scores: [i32; 4],
        /// Seat(s) tied for the highest remaining score.
        leaders: Vec<Seat>,
        /// Seat(s) whose score fell to `<= 0`.
        eliminated: Vec<Seat>,
    },
    /// Final result in 2v2 Partnership (Ortili) mode.
    Partnership {
        /// Final score of [`Team::TeamA`].
        team_a: i32,
        /// Final score of [`Team::TeamB`].
        team_b: i32,
        /// Winning team (higher score), or `None` if both teams dropped to the same `<= 0` score.
        winner: Option<Team>,
    },
}

/// Multi-round Klasik Okey match score tracker counting down from `config.starting_score` until a
/// seat or team reaches `<= 0`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicMatch {
    config: ClassicConfig,
    scores: MatchScores,
    next_starting_seat: Seat,
    history: Vec<ClassicRoundSummary>,
}

impl ClassicMatch {
    /// Creates a new [`ClassicMatch`] starting all seats or teams at `config.starting_score`.
    pub fn new(config: ClassicConfig, first_starting_seat: Seat) -> Result<Self, ClassicError> {
        config.validate()?;
        let scores = MatchScores::new(config.play_mode, config.starting_score);
        Ok(Self {
            config,
            scores,
            next_starting_seat: first_starting_seat,
            history: Vec::new(),
        })
    }

    /// Returns the match configuration.
    pub const fn config(&self) -> &ClassicConfig {
        &self.config
    }

    /// Returns the current cumulative countdown scores.
    pub const fn scores(&self) -> MatchScores {
        self.scores
    }

    /// Returns the remaining score for `seat` (or `seat.team()` in partnership mode).
    pub const fn score_for_seat(&self, seat: Seat) -> i32 {
        self.scores.for_seat(seat)
    }

    /// Returns the remaining score for `team` in partnership mode, or `None` in solo mode.
    pub const fn score_for_team(&self, team: Team) -> Option<i32> {
        self.scores.for_team(team)
    }

    /// Returns the number of completed rounds recorded so far.
    pub fn rounds_played(&self) -> usize {
        self.history.len()
    }

    /// Returns the seat scheduled to start the next round (rotates counter-clockwise each round).
    pub const fn next_starting_seat(&self) -> Seat {
        self.next_starting_seat
    }

    /// Returns the chronological history of completed rounds.
    pub fn history(&self) -> &[ClassicRoundSummary] {
        &self.history
    }

    /// Returns `true` if the match has concluded (at least one seat or team has score `<= 0`).
    pub fn is_finished(&self) -> bool {
        self.scores.has_eliminated_side()
    }

    /// Returns the final [`MatchResult`] if the match has finished, or `None` while in progress.
    pub fn result(&self) -> Option<MatchResult> {
        if !self.is_finished() {
            return None;
        }
        Some(match self.scores {
            MatchScores::Solo { scores } => {
                let max_score = scores.iter().copied().max().unwrap_or(0);
                let leaders = Seat::ALL
                    .into_iter()
                    .filter(|&s| scores[s.index()] == max_score)
                    .collect();
                let eliminated = Seat::ALL
                    .into_iter()
                    .filter(|&s| scores[s.index()] <= 0)
                    .collect();
                MatchResult::Solo {
                    scores,
                    leaders,
                    eliminated,
                }
            }
            MatchScores::Partnership { team_a, team_b } => {
                let winner = match team_a.cmp(&team_b) {
                    std::cmp::Ordering::Greater => Some(Team::TeamA),
                    std::cmp::Ordering::Less => Some(Team::TeamB),
                    std::cmp::Ordering::Equal => None,
                };
                MatchResult::Partnership {
                    team_a,
                    team_b,
                    winner,
                }
            }
        })
    }

    /// Starts the next round using [`ClassicOkey`] with `self.config` and `self.next_starting_seat`.
    pub fn start_next_round<R: libreokey_core::GameRng>(
        &self,
        rng: &mut R,
    ) -> Result<libreokey_core::RoundStart<ClassicState, ClassicEvent>, ClassicError> {
        if self.is_finished() {
            return Err(ClassicError::MatchAlreadyFinished);
        }
        use libreokey_core::OkeyVariant;
        ClassicOkey.start_round(&self.config, self.next_starting_seat, rng)
    }

    /// Applies a finished round's [`ClassicRoundSummary`] to the match scoreboard and advances
    /// `next_starting_seat` counter-clockwise.
    ///
    /// Returns `Ok(Some(result))` if this round ended the match, or `Ok(None)` if play continues.
    pub fn record_round(
        &mut self,
        summary: ClassicRoundSummary,
    ) -> Result<Option<MatchResult>, ClassicError> {
        if self.is_finished() {
            return Err(ClassicError::MatchAlreadyFinished);
        }
        if summary.play_mode != self.config.play_mode {
            return Err(ClassicError::PlayModeMismatch {
                expected: self.config.play_mode,
                actual: summary.play_mode,
            });
        }

        match (&mut self.scores, summary.score_deltas) {
            (MatchScores::Solo { scores }, ScoreDeltas::Solo { deltas }) => {
                for seat in Seat::ALL {
                    scores[seat.index()] += deltas[seat.index()];
                }
            }
            (
                MatchScores::Partnership { team_a, team_b },
                ScoreDeltas::Partnership {
                    team_a: da,
                    team_b: db,
                },
            ) => {
                *team_a += da;
                *team_b += db;
            }
            _ => {
                return Err(ClassicError::PlayModeMismatch {
                    expected: self.config.play_mode,
                    actual: summary.play_mode,
                });
            }
        }

        self.next_starting_seat = self.next_starting_seat.next();
        self.history.push(summary);
        Ok(self.result())
    }
}
