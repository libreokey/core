//! Authoritative turn state machine and [`OkeyVariant`] implementation for Klasik (Düz) Okey.

use std::collections::HashSet;

use libreokey_core::{
    Deck, DeckSpec, GameRng, HandSpec, Indicator, InitialDeal, OkeyVariant, PlayMode, Rack,
    RackDimensions, RoundStart, Seat, Tile, TileId, VariantDescriptor, VariantId,
};
use serde::{Deserialize, Serialize};

use crate::error::ClassicError;
use crate::hand::{WINNING_HAND_SIZE, WinningHand, validate_winning_hand};
use crate::scoring::{ClassicRoundSummary, DEFAULT_STARTING_SCORE, RoundOutcome, win_penalty};

/// Rule configuration for a Klasik (Düz) Okey table or match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicConfig {
    /// Whether the 4 seats play individually (`Solo`) or as 2v2 partners (`Partnership`).
    pub play_mode: PlayMode,
    /// Starting match countdown score (default `20`, configurable for custom tables).
    pub starting_score: i32,
    /// Whether players may declare gösterge (holding the matching indicator copy) for `-1` to opponents.
    pub allow_indicator_declaration: bool,
}

impl ClassicConfig {
    /// Creates a standard 4-player Solo Klasik Okey configuration (`starting_score = 20`).
    pub const fn solo() -> Self {
        Self {
            play_mode: PlayMode::Solo,
            starting_score: DEFAULT_STARTING_SCORE,
            allow_indicator_declaration: true,
        }
    }

    /// Creates a standard 2v2 Partnership (Ortili) Klasik Okey configuration (`starting_score = 20`).
    pub const fn partnership() -> Self {
        Self {
            play_mode: PlayMode::Partnership,
            starting_score: DEFAULT_STARTING_SCORE,
            allow_indicator_declaration: true,
        }
    }

    /// Validates configuration invariants.
    pub const fn validate(&self) -> Result<(), ClassicError> {
        if self.starting_score <= 0 {
            return Err(ClassicError::InvalidConfig {
                reason: "starting_score must be greater than 0",
            });
        }
        Ok(())
    }
}

impl Default for ClassicConfig {
    fn default() -> Self {
        Self::solo()
    }
}

/// Phase of the active turn in a Klasik Okey round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnPhase {
    /// Active seat holds 14 tiles and must draw from the stock or previous seat's discard pile
    /// (and may declare gösterge beforehand on their first turn).
    MustDraw,
    /// Active seat holds 15 tiles and must either discard a tile or finish the round
    /// (and may declare gösterge beforehand on their first turn).
    MustDiscard,
    /// Round has concluded either by a winning finish or by stock exhaustion draw.
    Finished,
}

/// Player actions accepted by [`ClassicOkey`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "action", content = "payload", rename_all = "snake_case")]
pub enum ClassicAction {
    /// Declares gösterge (holding the matching copy of the round indicator before first discard).
    DeclareIndicator,
    /// Draws the top tile from the center stock.
    DrawFromStock,
    /// Draws the top tile from the previous seat's discard pile (`seat.prev()`).
    DrawFromDiscard,
    /// Discards the specified tile from the active seat's rack, passing the turn counter-clockwise.
    Discard(TileId),
    /// Finishes the round by discarding `discard_tile` and revealing a valid 14-tile winning hand.
    FinishRound {
        /// The 15th tile discarded to close the round (a real Okey doubles the penalty).
        discard_tile: TileId,
    },
}

/// Domain events emitted by [`ClassicOkey`] when starting a round or applying actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ClassicEvent {
    /// A new round was dealt and started.
    RoundStarted {
        /// Play mode (`Solo` or `Partnership`).
        play_mode: PlayMode,
        /// Starting seat holding 15 tiles.
        starting_seat: Seat,
        /// Round indicator tile (gösterge).
        indicator: Indicator,
        /// Number of tiles left in the center stock after the initial deal.
        stock_remaining: usize,
    },
    /// A seat declared gösterge by revealing the matching indicator tile before its first discard.
    IndicatorDeclared {
        /// Seat that declared gösterge.
        seat: Seat,
        /// Physical copy of the indicator tile held by `seat`.
        tile: Tile,
    },
    /// A seat drew a tile from the center stock.
    TileDrawnFromStock {
        /// Seat that drew the tile.
        seat: Seat,
        /// Drawn tile.
        tile: Tile,
        /// Number of tiles remaining in the center stock after this draw.
        stock_remaining: usize,
    },
    /// A seat drew the top tile from the previous seat's discard pile.
    TileDrawnFromDiscard {
        /// Seat that drew the tile.
        seat: Seat,
        /// Seat whose discard pile provided the tile (`seat.prev()`).
        from_seat: Seat,
        /// Drawn tile.
        tile: Tile,
    },
    /// A seat discarded a tile onto its discard pile.
    TileDiscarded {
        /// Seat that discarded the tile.
        seat: Seat,
        /// Discarded tile.
        tile: Tile,
    },
    /// The round ended (either by a winning finish or by stock exhaustion draw).
    RoundEnded {
        /// Complete round summary including outcome and computed score deltas.
        summary: ClassicRoundSummary,
    },
}

/// Authoritative in-memory state of an active or finished Klasik (Düz) Okey round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicState {
    config: ClassicConfig,
    indicator: Indicator,
    starting_seat: Seat,
    current_turn: Seat,
    phase: TurnPhase,
    turn_number: u32,
    stock: Deck,
    racks: [Rack; 4],
    discard_piles: [Vec<Tile>; 4],
    has_discarded: [bool; 4],
    indicator_declared_by: Option<Seat>,
    summary: Option<ClassicRoundSummary>,
}

impl ClassicState {
    /// Constructs a [`ClassicState`] from an explicit [`InitialDeal`] and remaining `stock` deck.
    ///
    /// Useful for deterministic tutorials, replays, and targeted rule tests. Validates config,
    /// hand sizes (`15` for `starting_seat`, `14` for the other three seats), and global [`TileId`]
    /// uniqueness across indicator, hands, and stock.
    pub fn from_deal(
        config: ClassicConfig,
        deal: InitialDeal,
        stock: Deck,
    ) -> Result<Self, ClassicError> {
        config.validate()?;

        let hand_spec = HandSpec::classic();
        let mut seen_ids = HashSet::new();
        seen_ids.insert(deal.indicator.tile().id());

        for seat in Seat::ALL {
            let expected = hand_spec.tiles_for_seat(seat, deal.starting_seat);
            let hand = deal.hand(seat);
            if hand.len() != expected {
                return Err(ClassicError::InvalidDeal {
                    reason: "starting seat must have 15 tiles and other seats 14 tiles",
                });
            }
            for tile in hand {
                if !seen_ids.insert(tile.id()) {
                    return Err(ClassicError::InvalidDeal {
                        reason: "duplicate tile id across indicator, hands, and stock",
                    });
                }
            }
        }
        for tile in stock.tiles() {
            if !seen_ids.insert(tile.id()) {
                return Err(ClassicError::InvalidDeal {
                    reason: "duplicate tile id across indicator, hands, and stock",
                });
            }
        }

        let racks = [
            Rack::from_tiles(
                RackDimensions::CLASSIC,
                deal.hand(Seat::South).iter().copied(),
            )?,
            Rack::from_tiles(
                RackDimensions::CLASSIC,
                deal.hand(Seat::East).iter().copied(),
            )?,
            Rack::from_tiles(
                RackDimensions::CLASSIC,
                deal.hand(Seat::North).iter().copied(),
            )?,
            Rack::from_tiles(
                RackDimensions::CLASSIC,
                deal.hand(Seat::West).iter().copied(),
            )?,
        ];

        Ok(Self {
            config,
            indicator: deal.indicator,
            starting_seat: deal.starting_seat,
            current_turn: deal.starting_seat,
            phase: TurnPhase::MustDiscard,
            turn_number: 1,
            stock,
            racks,
            discard_piles: Default::default(),
            has_discarded: [false; 4],
            indicator_declared_by: None,
            summary: None,
        })
    }

    /// Returns the table configuration for this round.
    pub const fn config(&self) -> &ClassicConfig {
        &self.config
    }

    /// Returns the round indicator tile (gösterge).
    pub const fn indicator(&self) -> Indicator {
        self.indicator
    }

    /// Returns the seat that started this round with 15 tiles.
    pub const fn starting_seat(&self) -> Seat {
        self.starting_seat
    }

    /// Returns the seat whose turn is currently active.
    pub const fn current_turn(&self) -> Seat {
        self.current_turn
    }

    /// Returns the current [`TurnPhase`].
    pub const fn phase(&self) -> TurnPhase {
        self.phase
    }

    /// Returns the 1-based turn counter.
    pub const fn turn_number(&self) -> u32 {
        self.turn_number
    }

    /// Returns a read-only reference to the center stock deck.
    pub const fn stock(&self) -> &Deck {
        &self.stock
    }

    /// Returns the number of tiles remaining in the center stock.
    pub fn stock_remaining(&self) -> usize {
        self.stock.remaining()
    }

    /// Returns the rack belonging to `seat`.
    pub fn rack(&self, seat: Seat) -> &Rack {
        &self.racks[seat.index()]
    }

    /// Returns a mutable reference to `seat`'s rack for visual slot rearrangement (e.g. sorting or
    /// moving tiles between slots). Callers should not add or remove tiles outside the engine.
    pub fn rack_mut(&mut self, seat: Seat) -> &mut Rack {
        &mut self.racks[seat.index()]
    }

    /// Returns all four racks indexed by [`Seat::index`].
    pub const fn racks(&self) -> &[Rack; 4] {
        &self.racks
    }

    /// Returns all tiles discarded by `seat` from oldest (bottom) to newest (top).
    pub fn discard_pile(&self, seat: Seat) -> &[Tile] {
        &self.discard_piles[seat.index()]
    }

    /// Returns the top (most recently discarded) tile on `seat`'s discard pile, if any.
    pub fn top_discard(&self, seat: Seat) -> Option<Tile> {
        self.discard_piles[seat.index()].last().copied()
    }

    /// Returns whether `seat` has already discarded at least once in this round.
    pub const fn has_discarded(&self, seat: Seat) -> bool {
        self.has_discarded[seat.index()]
    }

    /// Returns the seat that declared gösterge during this round, if any.
    pub const fn indicator_declared_by(&self) -> Option<Seat> {
        self.indicator_declared_by
    }

    /// Returns the round summary once finished, or `None` while the round is still active.
    pub const fn summary(&self) -> Option<&ClassicRoundSummary> {
        self.summary.as_ref()
    }

    /// Returns `true` if `seat` can legally submit [`ClassicAction::DeclareIndicator`] right now.
    pub fn can_declare_indicator(&self, seat: Seat) -> bool {
        ClassicOkey
            .validate_action(self, seat, &ClassicAction::DeclareIndicator)
            .is_ok()
    }

    /// Returns all [`TileId`]s on `seat`'s rack that can legally be discarded to win immediately
    /// via [`ClassicAction::FinishRound`].
    pub fn legal_finish_tiles(&self, seat: Seat) -> Vec<TileId> {
        if self.phase != TurnPhase::MustDiscard || self.current_turn != seat {
            return Vec::new();
        }
        let rack_tiles: Vec<Tile> = self.racks[seat.index()].tiles().collect();
        if rack_tiles.len() != WINNING_HAND_SIZE + 1 {
            return Vec::new();
        }

        let mut finish_ids = Vec::new();
        let mut remaining = Vec::with_capacity(WINNING_HAND_SIZE);
        for (skip_idx, candidate) in rack_tiles.iter().enumerate() {
            remaining.clear();
            for (idx, &tile) in rack_tiles.iter().enumerate() {
                if idx != skip_idx {
                    remaining.push(tile);
                }
            }
            if validate_winning_hand(&remaining, &self.indicator).is_some() {
                finish_ids.push(candidate.id());
            }
        }
        finish_ids
    }
}

/// Klasik (Düz) Okey rule engine implementing [`OkeyVariant`].
#[derive(Debug, Default, Clone, Copy)]
pub struct ClassicOkey;

impl ClassicOkey {
    fn find_matching_indicator_tile(state: &ClassicState, seat: Seat) -> Option<Tile> {
        state.racks[seat.index()]
            .tiles()
            .find(|tile| state.indicator.is_matching_indicator(tile))
    }

    fn validate_finish(
        state: &ClassicState,
        seat: Seat,
        discard_tile: TileId,
    ) -> Result<(Tile, WinningHand), ClassicError> {
        let rack = &state.racks[seat.index()];
        if !rack.contains(discard_tile) {
            return Err(ClassicError::TileNotInRack {
                seat,
                tile_id: discard_tile,
            });
        }

        let mut discarded = None;
        let mut remaining = Vec::with_capacity(WINNING_HAND_SIZE);
        for tile in rack.tiles() {
            if tile.id() == discard_tile {
                discarded = Some(tile);
            } else {
                remaining.push(tile);
            }
        }

        let discarded = discarded.ok_or(ClassicError::TileNotInRack {
            seat,
            tile_id: discard_tile,
        })?;

        let winning_hand = validate_winning_hand(&remaining, &state.indicator)
            .ok_or(ClassicError::InvalidWinningHand { seat })?;

        Ok((discarded, winning_hand))
    }
}

impl OkeyVariant for ClassicOkey {
    type Config = ClassicConfig;
    type State = ClassicState;
    type Action = ClassicAction;
    type Event = ClassicEvent;
    type Error = ClassicError;
    type RoundSummary = ClassicRoundSummary;

    fn descriptor(&self) -> VariantDescriptor {
        VariantDescriptor {
            id: VariantId::new(VariantId::CLASSIC).expect("VariantId::CLASSIC is a valid slug"),
            name_key: "variant.classic.name".to_owned(),
            description_key: "variant.classic.description".to_owned(),
            supported_modes: vec![PlayMode::Solo, PlayMode::Partnership],
            deck_spec: DeckSpec::standard_106(),
            hand_spec: HandSpec::classic(),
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
        let deal = deck.deal_initial(HandSpec::classic(), starting_seat, rng)?;
        let indicator = deal.indicator;
        let state = ClassicState::from_deal(config.clone(), deal, deck)?;
        let events = vec![ClassicEvent::RoundStarted {
            play_mode: config.play_mode,
            starting_seat,
            indicator,
            stock_remaining: state.stock_remaining(),
        }];
        Ok(RoundStart { state, events })
    }

    fn validate_action(
        &self,
        state: &Self::State,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<(), Self::Error> {
        if state.phase == TurnPhase::Finished {
            return Err(ClassicError::RoundAlreadyFinished);
        }
        if state.current_turn != seat {
            return Err(ClassicError::NotYourTurn {
                expected: state.current_turn,
                actual: seat,
            });
        }

        match *action {
            ClassicAction::DeclareIndicator => {
                if !state.config.allow_indicator_declaration {
                    return Err(ClassicError::IndicatorDeclarationDisabled);
                }
                if let Some(declared_by) = state.indicator_declared_by {
                    return Err(ClassicError::IndicatorAlreadyDeclared { declared_by });
                }
                if state.has_discarded[seat.index()] {
                    return Err(ClassicError::IndicatorWindowClosed { seat });
                }
                if Self::find_matching_indicator_tile(state, seat).is_none() {
                    return Err(ClassicError::MissingMatchingIndicator { seat });
                }
                Ok(())
            }
            ClassicAction::DrawFromStock => {
                if state.phase != TurnPhase::MustDraw {
                    return Err(ClassicError::InvalidPhase { phase: state.phase });
                }
                if state.stock.is_empty() {
                    return Err(ClassicError::StockEmpty);
                }
                Ok(())
            }
            ClassicAction::DrawFromDiscard => {
                if state.phase != TurnPhase::MustDraw {
                    return Err(ClassicError::InvalidPhase { phase: state.phase });
                }
                let from_seat = seat.prev();
                if state.discard_piles[from_seat.index()].is_empty() {
                    return Err(ClassicError::DiscardPileEmpty { from_seat });
                }
                Ok(())
            }
            ClassicAction::Discard(tile_id) => {
                if state.phase != TurnPhase::MustDiscard {
                    return Err(ClassicError::InvalidPhase { phase: state.phase });
                }
                if !state.racks[seat.index()].contains(tile_id) {
                    return Err(ClassicError::TileNotInRack { seat, tile_id });
                }
                Ok(())
            }
            ClassicAction::FinishRound { discard_tile } => {
                if state.phase != TurnPhase::MustDiscard {
                    return Err(ClassicError::InvalidPhase { phase: state.phase });
                }
                Self::validate_finish(state, seat, discard_tile).map(|_| ())
            }
        }
    }

    fn apply_action(
        &self,
        state: &mut Self::State,
        seat: Seat,
        action: Self::Action,
    ) -> Result<Vec<Self::Event>, Self::Error> {
        if state.phase == TurnPhase::Finished {
            return Err(ClassicError::RoundAlreadyFinished);
        }
        if state.current_turn != seat {
            return Err(ClassicError::NotYourTurn {
                expected: state.current_turn,
                actual: seat,
            });
        }

        match action {
            ClassicAction::DeclareIndicator => {
                self.validate_action(state, seat, &action)?;
                let tile = Self::find_matching_indicator_tile(state, seat)
                    .ok_or(ClassicError::MissingMatchingIndicator { seat })?;
                state.indicator_declared_by = Some(seat);
                Ok(vec![ClassicEvent::IndicatorDeclared { seat, tile }])
            }
            ClassicAction::DrawFromStock => {
                self.validate_action(state, seat, &action)?;
                let tile = state.stock.draw().ok_or(ClassicError::StockEmpty)?;
                state.racks[seat.index()].push_first_empty(tile)?;
                state.phase = TurnPhase::MustDiscard;
                Ok(vec![ClassicEvent::TileDrawnFromStock {
                    seat,
                    tile,
                    stock_remaining: state.stock_remaining(),
                }])
            }
            ClassicAction::DrawFromDiscard => {
                self.validate_action(state, seat, &action)?;
                let from_seat = seat.prev();
                let tile = state.discard_piles[from_seat.index()]
                    .pop()
                    .ok_or(ClassicError::DiscardPileEmpty { from_seat })?;
                state.racks[seat.index()].push_first_empty(tile)?;
                state.phase = TurnPhase::MustDiscard;
                Ok(vec![ClassicEvent::TileDrawnFromDiscard {
                    seat,
                    from_seat,
                    tile,
                }])
            }
            ClassicAction::Discard(tile_id) => {
                self.validate_action(state, seat, &action)?;
                let (_, tile) = state.racks[seat.index()].remove_tile(tile_id)?;
                state.discard_piles[seat.index()].push(tile);
                state.has_discarded[seat.index()] = true;

                let mut events = vec![ClassicEvent::TileDiscarded { seat, tile }];
                if state.stock.is_empty() {
                    let summary = ClassicRoundSummary::new(
                        state.config.play_mode,
                        RoundOutcome::DrawStockExhausted,
                        state.indicator_declared_by,
                    );
                    state.phase = TurnPhase::Finished;
                    state.summary = Some(summary.clone());
                    events.push(ClassicEvent::RoundEnded { summary });
                } else {
                    state.current_turn = seat.next();
                    state.phase = TurnPhase::MustDraw;
                    state.turn_number += 1;
                }
                Ok(events)
            }
            ClassicAction::FinishRound { discard_tile } => {
                if state.phase != TurnPhase::MustDiscard {
                    return Err(ClassicError::InvalidPhase { phase: state.phase });
                }
                let (discarded, winning_hand) = Self::validate_finish(state, seat, discard_tile)?;
                let _ = state.racks[seat.index()].remove_tile(discard_tile)?;
                state.has_discarded[seat.index()] = true;

                let finish_kind = winning_hand.finish_kind();
                let discarded_okey = state.indicator.is_real_okey(&discarded);
                let penalty = win_penalty(finish_kind, discarded_okey);
                let outcome = RoundOutcome::Won {
                    winner: seat,
                    winning_team: seat.team(),
                    finish_kind,
                    discarded_okey,
                    discarded_tile: discarded,
                    winning_hand,
                    win_penalty: penalty,
                };
                let summary = ClassicRoundSummary::new(
                    state.config.play_mode,
                    outcome,
                    state.indicator_declared_by,
                );
                state.phase = TurnPhase::Finished;
                state.summary = Some(summary.clone());

                Ok(vec![ClassicEvent::RoundEnded { summary }])
            }
        }
    }

    fn round_summary(&self, state: &Self::State) -> Option<Self::RoundSummary> {
        state.summary.clone()
    }
}
