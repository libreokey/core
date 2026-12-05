//! 101 Okey turn state machine implementing [`libreokey_core::OkeyVariant`].

use std::collections::HashSet;

use libreokey_core::{
    Deck, DeckSpec, GameRng, HandSpec, Indicator, InitialDeal, OkeyVariant, PlayMode, Rack,
    RackDimensions, RackError, RoundStart, Seat, Team, Tile, TileId, VariantDescriptor, VariantId,
};
use serde::{Deserialize, Serialize};

use crate::config::{FoldingMode, Okey101Config};
use crate::error::Okey101Error;
use crate::meld::{
    LayOffPlacement, MeldId, PairMeld, TableMeld, ValidatedMeld, ValidatedPair, validate_meld,
    validate_pair,
};
use crate::scoring::{
    FinishKind, Okey101RoundSummary, OpenKind, OpeningRecord, PenaltyReason, PenaltyRecord,
    RoundOutcome, compute_round_summary,
};

/// Current phase of the active turn in a 101 Okey round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnPhase {
    /// Active seat must draw a tile from the stock or from the previous player's discard pile.
    MustDraw,
    /// Active seat may open melds/pairs, lay off tiles (`işleme`), and must discard to end the
    /// turn (unless emptying their rack wins the round immediately).
    MustDiscard,
    /// Round has concluded (win or stock-exhaustion draw); no further actions are legal.
    Finished,
}

/// Actions a player at a seat may submit during a 101 Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "payload", rename_all = "snake_case")]
pub enum Okey101Action {
    /// Draw the top tile from the remaining stock pile.
    DrawFromStock,
    /// Take the top discard tile from the previous player (`seat.prev()`).
    ///
    /// In 101 Okey, taking from the discard pile obligates the player to open (if not yet opened)
    /// and play the taken tile onto the table before ending the turn.
    DrawFromDiscard,
    /// Open one or more validated runs/sets onto the table.
    ///
    /// For a seat's initial opening, the sum of meld point values must meet the active Katlamasız
    /// or Katlamalı threshold. Once already opened, additional valid runs/sets may be added
    /// without a minimum sum threshold.
    OpenSeries {
        /// Groups of tile IDs, each forming a valid 101 run or set.
        melds: Vec<Vec<TileId>>,
    },
    /// Open one or more validated pairs (`çift`) onto the table.
    ///
    /// For a seat's initial opening, the pair count must meet the active Katlamasız (`>= 5`) or
    /// Katlamalı (`> highest_pairs_open`) threshold. Once already opened with pairs, additional
    /// pairs may be placed onto the table.
    OpenPairs {
        /// Pairs of tile IDs, each forming a valid 101 pair.
        pairs: Vec<[TileId; 2]>,
    },
    /// Lay off (`işleme`) a tile from the rack onto an opened [`TableMeld`].
    ///
    /// Supports extending runs low/high, completing 3-tile sets to 4 tiles, and swapping out a
    /// real Okey wildcard (which returns the retrieved Okey to the player's rack).
    LayOff {
        /// Physical tile on the player's rack to lay off.
        tile_id: TileId,
        /// Target table meld identifier.
        target_meld_id: MeldId,
        /// How the tile should be placed onto the target meld.
        placement: LayOffPlacement,
    },
    /// Discard a tile from the rack onto this seat's discard pile, concluding the turn or winning
    /// the round if the rack becomes empty.
    Discard(TileId),
}

/// Domain events emitted while starting a round or applying actions in 101 Okey.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Okey101Event {
    /// A new 101 Okey round was dealt and initialized.
    RoundStarted {
        /// Seat that received 22 tiles and acts first in [`TurnPhase::MustDiscard`].
        starting_seat: Seat,
        /// Round indicator tile (gösterge).
        indicator: Indicator,
        /// Active folding mode (`Katlamasız` or `Katlamalı`).
        folding: FoldingMode,
        /// Active play mode (`Solo` or `Partnership`).
        play_mode: PlayMode,
    },
    /// Active seat drew a tile from the stock pile.
    TileDrawnFromStock {
        /// Seat that drew.
        seat: Seat,
        /// Drawn tile identifier.
        tile_id: TileId,
        /// Tiles remaining in the stock after the draw.
        stock_remaining: usize,
    },
    /// Active seat took the top discard tile from the previous player.
    TileDrawnFromDiscard {
        /// Seat that took the discard.
        seat: Seat,
        /// Previous seat whose discard pile was drawn from.
        from_seat: Seat,
        /// Taken tile identifier.
        tile_id: TileId,
    },
    /// Active seat placed one or more validated runs/sets onto the table.
    SeriesOpened {
        /// Seat that placed the melds.
        seat: Seat,
        /// Assigned table meld IDs in submission order.
        meld_ids: Vec<MeldId>,
        /// Sum of point values of the melds opened in this action.
        total_points: u16,
        /// `true` if this action was the seat's initial opening.
        is_initial_open: bool,
    },
    /// Active seat placed one or more validated pairs onto the table.
    PairsOpened {
        /// Seat that placed the pairs.
        seat: Seat,
        /// Number of pairs placed in this action.
        pair_count: usize,
        /// `true` if this action was the seat's initial opening.
        is_initial_open: bool,
    },
    /// Active seat laid off a tile onto an opened table meld.
    TileLaidOff {
        /// Seat that performed the lay-off.
        seat: Seat,
        /// Tile placed onto the table meld.
        tile_id: TileId,
        /// Target table meld identifier.
        target_meld_id: MeldId,
        /// Placement mode used.
        placement: LayOffPlacement,
        /// Retrieved real Okey tile ID placed onto the seat's rack if `SwapWildcard` was used.
        retrieved_wildcard: Option<TileId>,
    },
    /// Active seat discarded a tile onto their discard pile.
    TileDiscarded {
        /// Seat that discarded.
        seat: Seat,
        /// Discarded tile identifier.
        tile_id: TileId,
    },
    /// An in-round foul penalty (default `+101`) was recorded against a seat.
    PenaltyApplied(PenaltyRecord),
    /// Turn advanced counter-clockwise to the next seat.
    TurnAdvanced {
        /// Next active seat.
        next_seat: Seat,
        /// New 1-based turn counter.
        turn_number: u32,
    },
    /// Round concluded with a winner or stock-exhaustion draw.
    RoundFinished(Box<Okey101RoundSummary>),
}

/// Authoritative in-memory state of an active or concluded 101 Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Okey101State {
    config: Okey101Config,
    indicator: Indicator,
    starting_seat: Seat,
    stock: Deck,
    racks: [Rack; 4],
    discard_piles: [Vec<Tile>; 4],
    table_melds: Vec<TableMeld>,
    table_pairs: Vec<PairMeld>,
    next_meld_id: u16,
    openings: [Option<OpeningRecord>; 4],
    penalties: [Vec<PenaltyRecord>; 4],
    highest_series_open: Option<u16>,
    highest_pairs_open: Option<usize>,
    current_turn: Seat,
    phase: TurnPhase,
    turn_number: u32,
    turn_drawn_from_discard: Option<TileId>,
    turn_used_discard_tile: bool,
    summary: Option<Okey101RoundSummary>,
}

impl Okey101State {
    /// Returns the active rule configuration for this round.
    pub const fn config(&self) -> &Okey101Config {
        &self.config
    }

    /// Returns the round indicator (`gösterge`) determining the real Okey wildcard.
    pub const fn indicator(&self) -> Indicator {
        self.indicator
    }

    /// Returns the seat that started this round with 22 tiles.
    pub const fn starting_seat(&self) -> Seat {
        self.starting_seat
    }

    /// Returns a read-only reference to the center stock deck.
    pub const fn stock(&self) -> &Deck {
        &self.stock
    }

    /// Returns the number of tiles remaining in the stock pile.
    pub fn stock_remaining(&self) -> usize {
        self.stock.remaining()
    }

    /// Returns a read-only view of `seat`'s rack.
    pub fn rack(&self, seat: Seat) -> &Rack {
        &self.racks[seat.index()]
    }

    /// Returns all tiles discarded by `seat` in chronological order (top is last).
    pub fn discard_pile(&self, seat: Seat) -> &[Tile] {
        &self.discard_piles[seat.index()]
    }

    /// Returns the top discard tile available for `seat` to draw from `seat.prev()`, if any.
    pub fn top_discard_for(&self, seat: Seat) -> Option<Tile> {
        self.discard_piles[seat.prev().index()].last().copied()
    }

    /// Returns all opened runs and sets currently on the table.
    pub fn table_melds(&self) -> &[TableMeld] {
        &self.table_melds
    }

    /// Looks up an opened table meld by its [`MeldId`].
    pub fn table_meld(&self, id: MeldId) -> Option<&TableMeld> {
        self.table_melds.iter().find(|meld| meld.id == id)
    }

    /// Returns all opened pairs (`çift`) currently on the table.
    pub fn table_pairs(&self) -> &[PairMeld] {
        &self.table_pairs
    }

    /// Returns `seat`'s opening record, or `None` if `seat` has not yet opened.
    pub const fn opening(&self, seat: Seat) -> Option<OpeningRecord> {
        self.openings[seat.index()]
    }

    /// Returns `true` if `seat` has opened its hand.
    pub const fn has_seat_opened(&self, seat: Seat) -> bool {
        self.openings[seat.index()].is_some()
    }

    /// Returns `true` if either seat belonging to `team` has opened its hand.
    pub const fn has_team_opened(&self, team: Team) -> bool {
        let [s1, s2] = team.seats();
        self.has_seat_opened(s1) || self.has_seat_opened(s2)
    }

    /// Returns `true` if `seat`'s partner across the table has opened their hand.
    pub const fn has_partner_opened(&self, seat: Seat) -> bool {
        self.has_seat_opened(seat.partner())
    }

    /// Returns all in-round penalties recorded against `seat`.
    pub fn penalties(&self, seat: Seat) -> &[PenaltyRecord] {
        &self.penalties[seat.index()]
    }

    /// Returns the total in-round penalty points accumulated by `seat`.
    pub fn total_penalty_points(&self, seat: Seat) -> i32 {
        self.penalties[seat.index()]
            .iter()
            .map(|record| record.points)
            .sum()
    }

    /// Returns the total in-round penalty points accumulated by both seats on `team`.
    pub fn team_penalty_points(&self, team: Team) -> i32 {
        let [s1, s2] = team.seats();
        self.total_penalty_points(s1) + self.total_penalty_points(s2)
    }

    /// Returns the highest initial series opening sum recorded so far this round, if any.
    pub const fn highest_series_open(&self) -> Option<u16> {
        self.highest_series_open
    }

    /// Returns the highest initial pairs opening count recorded so far this round, if any.
    pub const fn highest_pairs_open(&self) -> Option<usize> {
        self.highest_pairs_open
    }

    /// Returns the minimum total meld points required for the next unopened seat to open via
    /// series, accounting for Katlamasız vs Katlamalı mode.
    pub const fn required_series_open_points(&self) -> u16 {
        match self.config.folding {
            FoldingMode::NonFolding => self.config.min_series_open,
            FoldingMode::Folding => match self.highest_series_open {
                None => self.config.min_series_open,
                Some(prev) => prev.saturating_add(1),
            },
        }
    }

    /// Returns the minimum number of pairs required for the next unopened seat to open via pairs,
    /// accounting for Katlamasız vs Katlamalı mode.
    pub const fn required_pairs_open_count(&self) -> usize {
        match self.config.folding {
            FoldingMode::NonFolding => self.config.min_pairs_open,
            FoldingMode::Folding => match self.highest_pairs_open {
                None => self.config.min_pairs_open,
                Some(prev) => prev.saturating_add(1),
            },
        }
    }

    /// Returns the seat that currently holds the turn.
    pub const fn current_turn(&self) -> Seat {
        self.current_turn
    }

    /// Returns the current [`TurnPhase`].
    pub const fn phase(&self) -> TurnPhase {
        self.phase
    }

    /// Returns the 1-based turn number of this round.
    pub const fn turn_number(&self) -> u32 {
        self.turn_number
    }

    /// Returns the tile drawn from the discard pile on the current turn, if any.
    pub const fn turn_drawn_from_discard(&self) -> Option<TileId> {
        self.turn_drawn_from_discard
    }

    /// Returns `true` if a tile drawn from discard on the current turn has already been placed
    /// onto the table (opened or laid off).
    pub const fn turn_used_discard_tile(&self) -> bool {
        self.turn_used_discard_tile
    }

    /// Returns `true` if the round has concluded.
    pub const fn is_finished(&self) -> bool {
        self.summary.is_some()
    }

    /// Returns the round summary if concluded, or `None` while in progress.
    pub const fn summary(&self) -> Option<&Okey101RoundSummary> {
        self.summary.as_ref()
    }

    pub(crate) fn find_tile_on_rack(
        &self,
        seat: Seat,
        tile_id: TileId,
    ) -> Result<Tile, Okey101Error> {
        let rack = &self.racks[seat.index()];
        let slot = rack
            .slot_of(tile_id)
            .ok_or(Okey101Error::Rack(RackError::TileNotFound(tile_id)))?;
        let tile = rack.get(slot)?.expect("slot_of returned an occupied slot");
        Ok(tile)
    }

    fn finish_with_win(
        &mut self,
        winner: Seat,
        winning_discard: Option<Tile>,
        events: &mut Vec<Okey101Event>,
    ) {
        let opening = self.openings[winner.index()].expect("winner must have opened");
        let is_elden = opening.turn_number == self.turn_number;
        let is_okey_discard = winning_discard
            .as_ref()
            .is_some_and(|tile| self.indicator.is_real_okey(tile));
        let finish_kind = FinishKind::from_flags(is_elden, is_okey_discard);
        let winner_opened_with_pairs = matches!(opening.kind, OpenKind::Pairs { .. });
        let winning_team = match self.config.play_mode {
            PlayMode::Solo => None,
            PlayMode::Partnership => Some(winner.team()),
        };

        let outcome = RoundOutcome::Win {
            winner,
            winning_team,
            finish_kind,
            winner_opened_with_pairs,
            winning_discard,
        };
        let summary = compute_round_summary(
            &self.config,
            &self.indicator,
            &self.racks,
            &self.openings,
            &self.penalties,
            outcome,
        );
        self.phase = TurnPhase::Finished;
        self.turn_drawn_from_discard = None;
        self.turn_used_discard_tile = false;
        self.summary = Some(summary.clone());
        events.push(Okey101Event::RoundFinished(Box::new(summary)));
    }

    fn finish_with_draw(&mut self, events: &mut Vec<Okey101Event>) {
        let summary = compute_round_summary(
            &self.config,
            &self.indicator,
            &self.racks,
            &self.openings,
            &self.penalties,
            RoundOutcome::Draw,
        );
        self.phase = TurnPhase::Finished;
        self.turn_drawn_from_discard = None;
        self.turn_used_discard_tile = false;
        self.summary = Some(summary.clone());
        events.push(Okey101Event::RoundFinished(Box::new(summary)));
    }
}

/// 101 Okey rule engine (Katlamasız/Katlamalı, 4p Solo and 2v2 Ortili).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Okey101;

impl Okey101 {
    /// Creates a new [`Okey101`] engine instance.
    pub const fn new() -> Self {
        Self
    }

    /// Initializes a 101 Okey round from a pre-constructed [`InitialDeal`] and remaining `stock`.
    ///
    /// Useful for deterministic rule tests and scripted tutorial scenarios.
    pub fn start_round_from_deal(
        &self,
        config: &Okey101Config,
        deal: InitialDeal,
        stock: Deck,
    ) -> Result<RoundStart<Okey101State, Okey101Event>, Okey101Error> {
        config.validate()?;

        let racks = [
            Rack::from_tiles(
                RackDimensions::OKEY_101,
                deal.hand(Seat::South).iter().copied(),
            )?,
            Rack::from_tiles(
                RackDimensions::OKEY_101,
                deal.hand(Seat::East).iter().copied(),
            )?,
            Rack::from_tiles(
                RackDimensions::OKEY_101,
                deal.hand(Seat::North).iter().copied(),
            )?,
            Rack::from_tiles(
                RackDimensions::OKEY_101,
                deal.hand(Seat::West).iter().copied(),
            )?,
        ];

        let state = Okey101State {
            config: config.clone(),
            indicator: deal.indicator,
            starting_seat: deal.starting_seat,
            stock,
            racks,
            discard_piles: Default::default(),
            table_melds: Vec::new(),
            table_pairs: Vec::new(),
            next_meld_id: 1,
            openings: [None; 4],
            penalties: Default::default(),
            highest_series_open: None,
            highest_pairs_open: None,
            current_turn: deal.starting_seat,
            phase: TurnPhase::MustDiscard,
            turn_number: 1,
            turn_drawn_from_discard: None,
            turn_used_discard_tile: false,
            summary: None,
        };

        let events = vec![Okey101Event::RoundStarted {
            starting_seat: deal.starting_seat,
            indicator: deal.indicator,
            folding: config.folding,
            play_mode: config.play_mode,
        }];

        Ok(RoundStart { state, events })
    }

    fn validate_open_series(
        state: &Okey101State,
        seat: Seat,
        melds: &[Vec<TileId>],
    ) -> Result<(Vec<ValidatedMeld>, u16), Okey101Error> {
        if state.phase != TurnPhase::MustDiscard {
            return Err(Okey101Error::InvalidPhase(
                "can only open melds during MustDiscard phase",
            ));
        }
        if melds.is_empty() {
            return Err(Okey101Error::EmptyOpening);
        }

        let mut seen_ids = HashSet::new();
        let mut validated = Vec::with_capacity(melds.len());
        let mut total_points: u16 = 0;

        for group in melds {
            let mut tiles = Vec::with_capacity(group.len());
            for &tile_id in group {
                if !seen_ids.insert(tile_id) {
                    return Err(Okey101Error::DuplicateTileId(tile_id));
                }
                tiles.push(state.find_tile_on_rack(seat, tile_id)?);
            }
            let meld = validate_meld(&tiles, &state.indicator)?;
            total_points = total_points.saturating_add(meld.points);
            validated.push(meld);
        }

        if !state.has_seat_opened(seat) {
            let required = state.required_series_open_points();
            if total_points < required {
                return Err(Okey101Error::InsufficientOpeningPoints {
                    actual: total_points,
                    required,
                });
            }
        }

        Ok((validated, total_points))
    }

    fn validate_open_pairs(
        state: &Okey101State,
        seat: Seat,
        pairs: &[[TileId; 2]],
    ) -> Result<Vec<ValidatedPair>, Okey101Error> {
        if state.phase != TurnPhase::MustDiscard {
            return Err(Okey101Error::InvalidPhase(
                "can only open pairs during MustDiscard phase",
            ));
        }
        if pairs.is_empty() {
            return Err(Okey101Error::EmptyOpening);
        }
        if matches!(
            state.openings[seat.index()].map(|r| r.kind),
            Some(OpenKind::Series { .. })
        ) {
            return Err(Okey101Error::CannotOpenPairsAfterSeries);
        }

        let mut seen_ids = HashSet::new();
        let mut validated = Vec::with_capacity(pairs.len());

        for &[id0, id1] in pairs {
            if !seen_ids.insert(id0) {
                return Err(Okey101Error::DuplicateTileId(id0));
            }
            if !seen_ids.insert(id1) {
                return Err(Okey101Error::DuplicateTileId(id1));
            }
            let t0 = state.find_tile_on_rack(seat, id0)?;
            let t1 = state.find_tile_on_rack(seat, id1)?;
            validated.push(validate_pair([t0, t1], &state.indicator)?);
        }

        if !state.has_seat_opened(seat) {
            let required = state.required_pairs_open_count();
            if validated.len() < required {
                return Err(Okey101Error::InsufficientOpeningPairs {
                    actual: validated.len(),
                    required,
                });
            }
        }

        Ok(validated)
    }

    fn validate_lay_off(
        state: &Okey101State,
        seat: Seat,
        tile_id: TileId,
        target_meld_id: MeldId,
        placement: LayOffPlacement,
    ) -> Result<(Tile, usize), Okey101Error> {
        if state.phase != TurnPhase::MustDiscard {
            return Err(Okey101Error::InvalidPhase(
                "can only lay off tiles during MustDiscard phase",
            ));
        }
        if !state.has_seat_opened(seat) {
            return Err(Okey101Error::MustOpenBeforeLayOff(seat));
        }
        let tile = state.find_tile_on_rack(seat, tile_id)?;
        let meld_idx = state
            .table_melds
            .iter()
            .position(|m| m.id == target_meld_id)
            .ok_or(Okey101Error::MeldNotFound(target_meld_id))?;

        if !state.table_melds[meld_idx].can_lay_off(tile, placement, &state.indicator) {
            return Err(Okey101Error::InvalidLayOff {
                tile_id,
                meld_id: target_meld_id,
                placement,
            });
        }
        Ok((tile, meld_idx))
    }

    fn validate_discard(
        state: &Okey101State,
        seat: Seat,
        tile_id: TileId,
    ) -> Result<Tile, Okey101Error> {
        if state.phase != TurnPhase::MustDiscard {
            return Err(Okey101Error::InvalidPhase(
                "can only discard during MustDiscard phase",
            ));
        }
        if let Some(drawn_id) = state.turn_drawn_from_discard {
            if !state.has_seat_opened(seat) {
                return Err(Okey101Error::MustOpenAfterDrawingDiscard);
            }
            if !state.turn_used_discard_tile {
                return Err(Okey101Error::MustUseDrawnDiscardTile(drawn_id));
            }
        }
        state.find_tile_on_rack(seat, tile_id)
    }

    fn check_turn_and_active(state: &Okey101State, seat: Seat) -> Result<(), Okey101Error> {
        if state.is_finished() || state.phase == TurnPhase::Finished {
            return Err(Okey101Error::RoundFinished);
        }
        if state.current_turn != seat {
            return Err(Okey101Error::NotYourTurn {
                expected: state.current_turn,
                actual: seat,
            });
        }
        Ok(())
    }
}

impl OkeyVariant for Okey101 {
    type Config = Okey101Config;
    type State = Okey101State;
    type Action = Okey101Action;
    type Event = Okey101Event;
    type Error = Okey101Error;
    type RoundSummary = Okey101RoundSummary;

    fn descriptor(&self) -> VariantDescriptor {
        VariantDescriptor {
            id: VariantId::new(VariantId::OKEY_101).expect("okey101 is a valid variant id"),
            name_key: "variant.okey101.name".to_owned(),
            description_key: "variant.okey101.description".to_owned(),
            supported_modes: vec![PlayMode::Solo, PlayMode::Partnership],
            deck_spec: DeckSpec::standard_106(),
            hand_spec: HandSpec::okey_101(),
        }
    }

    fn start_round<R: GameRng>(
        &self,
        config: &Self::Config,
        starting_seat: Seat,
        rng: &mut R,
    ) -> Result<RoundStart<Self::State, Self::Event>, Self::Error> {
        config.validate()?;
        let mut deck = Deck::standard_106();
        deck.shuffle(rng);
        let deal = deck.deal_initial(HandSpec::okey_101(), starting_seat, rng)?;
        self.start_round_from_deal(config, deal, deck)
    }

    fn validate_action(
        &self,
        state: &Self::State,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<(), Self::Error> {
        Self::check_turn_and_active(state, seat)?;
        match action {
            Okey101Action::DrawFromStock => {
                if state.phase != TurnPhase::MustDraw {
                    return Err(Okey101Error::InvalidPhase(
                        "can only draw from stock during MustDraw phase",
                    ));
                }
                if state.stock.is_empty() {
                    return Err(Okey101Error::StockEmpty);
                }
                Ok(())
            }
            Okey101Action::DrawFromDiscard => {
                if state.phase != TurnPhase::MustDraw {
                    return Err(Okey101Error::InvalidPhase(
                        "can only draw from discard during MustDraw phase",
                    ));
                }
                if state.top_discard_for(seat).is_none() {
                    return Err(Okey101Error::NoDiscardAvailable(seat.prev()));
                }
                Ok(())
            }
            Okey101Action::OpenSeries { melds } => {
                Self::validate_open_series(state, seat, melds).map(|_| ())
            }
            Okey101Action::OpenPairs { pairs } => {
                Self::validate_open_pairs(state, seat, pairs).map(|_| ())
            }
            Okey101Action::LayOff {
                tile_id,
                target_meld_id,
                placement,
            } => Self::validate_lay_off(state, seat, *tile_id, *target_meld_id, *placement)
                .map(|_| ()),
            Okey101Action::Discard(tile_id) => {
                Self::validate_discard(state, seat, *tile_id).map(|_| ())
            }
        }
    }

    fn apply_action(
        &self,
        state: &mut Self::State,
        seat: Seat,
        action: Self::Action,
    ) -> Result<Vec<Self::Event>, Self::Error> {
        Self::check_turn_and_active(state, seat)?;
        let mut events = Vec::new();

        match action {
            Okey101Action::DrawFromStock => {
                if state.phase != TurnPhase::MustDraw {
                    return Err(Okey101Error::InvalidPhase(
                        "can only draw from stock during MustDraw phase",
                    ));
                }
                let Some(tile) = state.stock.draw() else {
                    return Err(Okey101Error::StockEmpty);
                };
                state.racks[seat.index()].push_first_empty(tile)?;
                state.phase = TurnPhase::MustDiscard;
                state.turn_drawn_from_discard = None;
                state.turn_used_discard_tile = false;
                events.push(Okey101Event::TileDrawnFromStock {
                    seat,
                    tile_id: tile.id(),
                    stock_remaining: state.stock.remaining(),
                });
            }
            Okey101Action::DrawFromDiscard => {
                if state.phase != TurnPhase::MustDraw {
                    return Err(Okey101Error::InvalidPhase(
                        "can only draw from discard during MustDraw phase",
                    ));
                }
                let prev = seat.prev();
                let Some(tile) = state.discard_piles[prev.index()].pop() else {
                    return Err(Okey101Error::NoDiscardAvailable(prev));
                };
                state.racks[seat.index()].push_first_empty(tile)?;
                state.phase = TurnPhase::MustDiscard;
                state.turn_drawn_from_discard = Some(tile.id());
                state.turn_used_discard_tile = false;
                events.push(Okey101Event::TileDrawnFromDiscard {
                    seat,
                    from_seat: prev,
                    tile_id: tile.id(),
                });
            }
            Okey101Action::OpenSeries { melds } => {
                let (validated, total_points) = Self::validate_open_series(state, seat, &melds)?;
                let is_initial_open = !state.has_seat_opened(seat);

                // Remove all tiles atomically (all validated to exist and be distinct).
                for group in &melds {
                    for &tile_id in group {
                        state.racks[seat.index()].remove_tile(tile_id)?;
                        if state.turn_drawn_from_discard == Some(tile_id) {
                            state.turn_used_discard_tile = true;
                        }
                    }
                }

                let mut meld_ids = Vec::with_capacity(validated.len());
                for meld in validated {
                    let id = MeldId(state.next_meld_id);
                    state.next_meld_id = state.next_meld_id.saturating_add(1);
                    meld_ids.push(id);
                    state.table_melds.push(meld.into_table_meld(id, seat));
                }

                if is_initial_open {
                    state.openings[seat.index()] = Some(OpeningRecord {
                        kind: OpenKind::Series {
                            initial_points: total_points,
                        },
                        turn_number: state.turn_number,
                    });
                    state.highest_series_open = Some(
                        state
                            .highest_series_open
                            .map_or(total_points, |prev| prev.max(total_points)),
                    );
                }

                events.push(Okey101Event::SeriesOpened {
                    seat,
                    meld_ids,
                    total_points,
                    is_initial_open,
                });

                if state.racks[seat.index()].is_empty() {
                    state.finish_with_win(seat, None, &mut events);
                }
            }
            Okey101Action::OpenPairs { pairs } => {
                let validated = Self::validate_open_pairs(state, seat, &pairs)?;
                let is_initial_open = !state.has_seat_opened(seat);
                let pair_count = validated.len();

                for &[id0, id1] in &pairs {
                    state.racks[seat.index()].remove_tile(id0)?;
                    state.racks[seat.index()].remove_tile(id1)?;
                    if state.turn_drawn_from_discard == Some(id0)
                        || state.turn_drawn_from_discard == Some(id1)
                    {
                        state.turn_used_discard_tile = true;
                    }
                }

                for pair in validated {
                    state.table_pairs.push(pair.into_pair_meld(seat));
                }

                if is_initial_open {
                    state.openings[seat.index()] = Some(OpeningRecord {
                        kind: OpenKind::Pairs {
                            initial_pairs: pair_count,
                        },
                        turn_number: state.turn_number,
                    });
                    state.highest_pairs_open = Some(
                        state
                            .highest_pairs_open
                            .map_or(pair_count, |prev| prev.max(pair_count)),
                    );
                }

                events.push(Okey101Event::PairsOpened {
                    seat,
                    pair_count,
                    is_initial_open,
                });

                if state.racks[seat.index()].is_empty() {
                    state.finish_with_win(seat, None, &mut events);
                }
            }
            Okey101Action::LayOff {
                tile_id,
                target_meld_id,
                placement,
            } => {
                let (_tile, meld_idx) =
                    Self::validate_lay_off(state, seat, tile_id, target_meld_id, placement)?;
                let (_, tile) = state.racks[seat.index()].remove_tile(tile_id)?;
                let retrieved =
                    state.table_melds[meld_idx].apply_lay_off(tile, placement, &state.indicator)?;

                if state.turn_drawn_from_discard == Some(tile_id) {
                    state.turn_used_discard_tile = true;
                }

                if let Some(retrieved_tile) = retrieved {
                    state.racks[seat.index()].push_first_empty(retrieved_tile)?;
                }

                events.push(Okey101Event::TileLaidOff {
                    seat,
                    tile_id,
                    target_meld_id,
                    placement,
                    retrieved_wildcard: retrieved.map(|t| t.id()),
                });

                if state.racks[seat.index()].is_empty() {
                    state.finish_with_win(seat, None, &mut events);
                }
            }
            Okey101Action::Discard(tile_id) => {
                Self::validate_discard(state, seat, tile_id)?;
                let (_, tile) = state.racks[seat.index()].remove_tile(tile_id)?;
                state.discard_piles[seat.index()].push(tile);
                events.push(Okey101Event::TileDiscarded { seat, tile_id });

                let is_win = state.has_seat_opened(seat) && state.racks[seat.index()].is_empty();
                if is_win {
                    state.finish_with_win(seat, Some(tile), &mut events);
                    return Ok(events);
                }

                // Non-winning discard: check for +101 penalties (real Okey discard or işler taş).
                let penalty_reason = if state.indicator.is_real_okey(&tile) {
                    Some(PenaltyReason::DiscardedRealOkey { tile_id })
                } else {
                    state
                        .table_melds
                        .iter()
                        .find(|meld| !meld.possible_lay_offs(tile, &state.indicator).is_empty())
                        .map(|meld| PenaltyReason::DiscardedPlayableTile {
                            tile_id,
                            target_meld_id: meld.id,
                        })
                };

                if let Some(reason) = penalty_reason {
                    let record = PenaltyRecord {
                        seat,
                        points: state.config.foul_penalty,
                        reason,
                        turn_number: state.turn_number,
                    };
                    state.penalties[seat.index()].push(record);
                    events.push(Okey101Event::PenaltyApplied(record));
                }

                if state.stock.is_empty() {
                    state.finish_with_draw(&mut events);
                } else {
                    state.current_turn = seat.next();
                    state.phase = TurnPhase::MustDraw;
                    state.turn_number = state.turn_number.saturating_add(1);
                    state.turn_drawn_from_discard = None;
                    state.turn_used_discard_tile = false;
                    events.push(Okey101Event::TurnAdvanced {
                        next_seat: state.current_turn,
                        turn_number: state.turn_number,
                    });
                }
            }
        }

        Ok(events)
    }

    fn round_summary(&self, state: &Self::State) -> Option<Self::RoundSummary> {
        state.summary.clone()
    }
}
