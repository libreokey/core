//! Configuration models for 101 Okey (Katlamasız/Katlamalı, Tekli/2v2 Ortili, penalties).

use libreokey_core::PlayMode;
use serde::{Deserialize, Serialize};

use crate::error::Okey101Error;

/// Default minimum total meld value required for the first series opening (`101`).
pub const DEFAULT_MIN_SERIES_OPEN: u16 = 101;
/// Default minimum pair count required for the first pairs opening (`5`).
pub const DEFAULT_MIN_PAIRS_OPEN: usize = 5;
/// Default penalty points for in-round fouls (işler taş discard, non-winning Okey discard)
/// and per leftover real Okey held in a loser's hand (`101`).
pub const DEFAULT_FOUL_PENALTY: i32 = 101;
/// Default base penalty assigned to an unopened loser on a normal win (`202`).
pub const DEFAULT_UNOPENED_PENALTY: i32 = 202;
/// Default score delta awarded to the round winner on a normal finish (`-101`).
pub const DEFAULT_WIN_BONUS: i32 = -101;

/// Whether subsequent openers face escalating thresholds (`Katlamalı`) or fixed thresholds
/// (`Katlamasız`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoldingMode {
    /// Katlamasız (default): every opener only needs to meet the fixed minimum threshold
    /// (e.g. `101` series points or `5` pairs).
    #[default]
    NonFolding,
    /// Katlamalı (optional): the first opener must meet the minimum threshold, and each
    /// subsequent opener must strictly exceed the highest previous opening total.
    Folding,
}

/// Configurable rule parameters for a 101 Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Okey101Config {
    /// 4-player Solo (`Tekli`) or 2v2 Partnership (`Ortili`).
    pub play_mode: PlayMode,
    /// Katlamasız (`NonFolding`, default) or Katlamalı (`Folding`).
    pub folding: FoldingMode,
    /// Minimum total face value required for the first series opening (default: `101`).
    pub min_series_open: u16,
    /// Minimum pair count required for the first pairs opening (default: `5`).
    pub min_pairs_open: usize,
    /// Penalty points added for işler taş discard, non-winning Okey discard, or each real Okey
    /// remaining in hand at round end (default: `101`).
    pub foul_penalty: i32,
    /// Base penalty applied to an unopened loser on a normal win (default: `202`).
    /// Doubled on elden bitme or Okey-discard wins.
    pub unopened_penalty: i32,
    /// Base score delta awarded to the round winner on a normal win (default: `-101`).
    /// Doubled on elden bitme or Okey-discard wins (4x if both).
    pub win_bonus: i32,
}

impl Default for Okey101Config {
    fn default() -> Self {
        Self {
            play_mode: PlayMode::Solo,
            folding: FoldingMode::NonFolding,
            min_series_open: DEFAULT_MIN_SERIES_OPEN,
            min_pairs_open: DEFAULT_MIN_PAIRS_OPEN,
            foul_penalty: DEFAULT_FOUL_PENALTY,
            unopened_penalty: DEFAULT_UNOPENED_PENALTY,
            win_bonus: DEFAULT_WIN_BONUS,
        }
    }
}

impl Okey101Config {
    /// Creates a standard 4-player Solo (`Tekli`) configuration with the chosen [`FoldingMode`].
    pub fn solo(folding: FoldingMode) -> Self {
        Self {
            play_mode: PlayMode::Solo,
            folding,
            ..Self::default()
        }
    }

    /// Creates a standard 2v2 Partnership (`Ortili`) configuration with the chosen
    /// [`FoldingMode`].
    pub fn partnership(folding: FoldingMode) -> Self {
        Self {
            play_mode: PlayMode::Partnership,
            folding,
            ..Self::default()
        }
    }

    /// Validates that numeric configuration parameters are sensible.
    pub fn validate(&self) -> Result<(), Okey101Error> {
        if self.min_series_open == 0 {
            return Err(Okey101Error::InvalidConfig(
                "min_series_open must be >= 1".to_owned(),
            ));
        }
        if self.min_pairs_open == 0 {
            return Err(Okey101Error::InvalidConfig(
                "min_pairs_open must be >= 1".to_owned(),
            ));
        }
        if self.foul_penalty < 0 {
            return Err(Okey101Error::InvalidConfig(
                "foul_penalty must be >= 0".to_owned(),
            ));
        }
        if self.unopened_penalty < 0 {
            return Err(Okey101Error::InvalidConfig(
                "unopened_penalty must be >= 0".to_owned(),
            ));
        }
        if self.win_bonus > 0 {
            return Err(Okey101Error::InvalidConfig(
                "win_bonus must be <= 0".to_owned(),
            ));
        }
        Ok(())
    }
}
