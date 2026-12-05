//! Modular variant trait architecture and registry for Okey game variants
//! (Klasik, 101, Çanak, Renkli, and future community variants).

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Debug};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::deck::{DeckSpec, HandSpec};
use crate::rng::GameRng;
use crate::seat::{PlayMode, Seat};

/// Errors related to variant registration and identification.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VariantError {
    /// Variant identifier violated slug rules.
    #[error(
        "invalid variant id '{0}': must be non-empty lowercase ASCII starting with a letter (a-z, 0-9, '-', '_')"
    )]
    InvalidVariantId(String),
    /// A variant with the same [`VariantId`] is already registered.
    #[error("variant '{0}' is already registered")]
    DuplicateVariantId(VariantId),
    /// A variant must support at least one [`PlayMode`].
    #[error("variant '{0}' must declare at least one supported play mode")]
    NoSupportedPlayModes(VariantId),
}

/// Validated stable identifier for an Okey variant (e.g. `"classic"`, `"okey101"`, `"canak"`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VariantId(String);

impl VariantId {
    /// Well-known slug for Klasik (Düz) Okey.
    pub const CLASSIC: &'static str = "classic";
    /// Well-known slug for 101 Okey.
    pub const OKEY_101: &'static str = "okey101";
    /// Well-known slug for Çanak Okey.
    pub const CANAK: &'static str = "canak";
    /// Well-known slug for Renkli Okey.
    pub const RENKLI: &'static str = "renkli";

    /// Creates a validated [`VariantId`].
    ///
    /// Identifiers must be non-empty, start with an ASCII lowercase letter (`a..=z`), and contain
    /// only ASCII lowercase letters, digits (`0..=9`), `'-'`, or `'_'`.
    pub fn new(id: impl Into<String>) -> Result<Self, VariantError> {
        let id = id.into();
        let mut bytes = id.bytes();
        let Some(first) = bytes.next() else {
            return Err(VariantError::InvalidVariantId(id));
        };
        let valid_first = first.is_ascii_lowercase();
        let valid_rest =
            bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        if valid_first && valid_rest {
            Ok(Self(id))
        } else {
            Err(VariantError::InvalidVariantId(id))
        }
    }

    /// Returns the identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for VariantId {
    type Error = VariantError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<VariantId> for String {
    fn from(value: VariantId) -> Self {
        value.0
    }
}

impl fmt::Display for VariantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Static metadata describing an Okey variant for lobbies, UI, and rule discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantDescriptor {
    /// Unique stable variant identifier.
    pub id: VariantId,
    /// Localization key for the variant's display name (e.g. `"variant.classic.name"`).
    pub name_key: String,
    /// Localization key for the variant's short description.
    pub description_key: String,
    /// Play modes supported by this variant (e.g. Solo 4p, 2v2 Partnership).
    pub supported_modes: Vec<PlayMode>,
    /// Tile deck composition used by this variant.
    pub deck_spec: DeckSpec,
    /// Initial hand sizes and default rack dimensions.
    pub hand_spec: HandSpec,
}

impl VariantDescriptor {
    /// Returns `true` if this variant supports `mode`.
    pub fn supports_mode(&self, mode: PlayMode) -> bool {
        self.supported_modes.contains(&mode)
    }
}

/// Initial state and emitted startup events produced by [`OkeyVariant::start_round`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundStart<S, E> {
    /// Newly initialized authoritative round state.
    pub state: S,
    /// Domain events emitted while setting up and dealing the round.
    pub events: Vec<E>,
}

/// Modular trait implemented by each Okey rule variant (Klasik, 101, Çanak, Renkli, etc.).
///
/// Each variant owns its own configuration, authoritative round state, legal actions, emitted
/// domain events, rule errors, and round-end summary behind one uniform state-machine interface.
pub trait OkeyVariant: Send + Sync {
    /// Variant-specific rule configuration (e.g. starting score, katlamalı toggle, pot rules).
    type Config: Clone + Debug;
    /// Authoritative in-memory state of an active or finished round.
    type State: Clone + Debug;
    /// Actions a player at a seat may submit on their turn.
    type Action: Clone + Debug;
    /// Domain events produced by starting a round or applying an action.
    type Event: Clone + Debug;
    /// Rule violation or invalid-transition error.
    type Error: Error + Clone + Debug;
    /// Scoring and winner summary once a round finishes.
    type RoundSummary: Clone + Debug;

    /// Returns static metadata describing this variant.
    fn descriptor(&self) -> VariantDescriptor;

    /// Initializes and deals a new round using `rng` (deterministic seed or server CSPRNG).
    fn start_round<R: GameRng>(
        &self,
        config: &Self::Config,
        starting_seat: Seat,
        rng: &mut R,
    ) -> Result<RoundStart<Self::State, Self::Event>, Self::Error>;

    /// Validates whether `action` is currently legal for `seat` without mutating `state`.
    fn validate_action(
        &self,
        state: &Self::State,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<(), Self::Error>;

    /// Applies a player `action`, mutating `state` and returning emitted domain events.
    fn apply_action(
        &self,
        state: &mut Self::State,
        seat: Seat,
        action: Self::Action,
    ) -> Result<Vec<Self::Event>, Self::Error>;

    /// Returns the round summary if the round has concluded, or `None` while still in progress.
    fn round_summary(&self, state: &Self::State) -> Option<Self::RoundSummary>;
}

/// Registry of available [`VariantDescriptor`]s keyed by [`VariantId`].
///
/// Keeps descriptors in deterministic key order for consistent lobby menus and configuration UIs.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VariantRegistry {
    variants: BTreeMap<VariantId, VariantDescriptor>,
}

impl VariantRegistry {
    /// Creates an empty [`VariantRegistry`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a variant descriptor, rejecting duplicates or descriptors without play modes.
    pub fn register(&mut self, descriptor: VariantDescriptor) -> Result<(), VariantError> {
        if descriptor.supported_modes.is_empty() {
            return Err(VariantError::NoSupportedPlayModes(descriptor.id));
        }
        if self.variants.contains_key(&descriptor.id) {
            return Err(VariantError::DuplicateVariantId(descriptor.id));
        }
        self.variants.insert(descriptor.id.clone(), descriptor);
        Ok(())
    }

    /// Looks up a registered variant descriptor by string identifier.
    pub fn get(&self, id: &str) -> Option<&VariantDescriptor> {
        let key = VariantId::new(id).ok()?;
        self.variants.get(&key)
    }

    /// Returns `true` if a variant with `id` is registered.
    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// Iterates over all registered descriptors in deterministic [`VariantId`] order.
    pub fn list(&self) -> impl Iterator<Item = &VariantDescriptor> {
        self.variants.values()
    }

    /// Returns the number of registered variants.
    pub fn len(&self) -> usize {
        self.variants.len()
    }

    /// Returns `true` if no variants are registered.
    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::Deck;
    use crate::rack::{Rack, RackDimensions};
    use crate::rng::SeededRng;
    use crate::tile::TileId;

    #[derive(Debug, Clone, PartialEq, Eq, Error)]
    enum StubError {
        #[error("not your turn: expected {expected}, got {actual}")]
        NotYourTurn { expected: Seat, actual: Seat },
        #[error("round already finished")]
        RoundFinished,
        #[error("deck error: {0}")]
        Deck(#[from] crate::deck::DeckError),
        #[error("rack error: {0}")]
        Rack(#[from] crate::rack::RackError),
    }

    #[derive(Debug, Clone)]
    struct StubConfig {
        pot_bonus: i32,
    }

    #[derive(Debug, Clone)]
    struct StubState {
        turn: Seat,
        racks: [Rack; 4],
        winner: Option<Seat>,
        pot_bonus: i32,
    }

    #[derive(Debug, Clone)]
    enum StubAction {
        DiscardAndWin(TileId),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum StubEvent {
        RoundStarted { starting_seat: Seat },
        PlayerWon { seat: Seat, tile: TileId },
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct StubSummary {
        winner: Seat,
        awarded_pot: i32,
    }

    /// Minimal Çanak-style stub proving new variants plug into `OkeyVariant` cleanly.
    struct StubCanakVariant;

    impl OkeyVariant for StubCanakVariant {
        type Config = StubConfig;
        type State = StubState;
        type Action = StubAction;
        type Event = StubEvent;
        type Error = StubError;
        type RoundSummary = StubSummary;

        fn descriptor(&self) -> VariantDescriptor {
            VariantDescriptor {
                id: VariantId::new(VariantId::CANAK).unwrap(),
                name_key: "variant.canak.name".to_owned(),
                description_key: "variant.canak.description".to_owned(),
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
            let mut deck = Deck::from_spec(self.descriptor().deck_spec)?;
            deck.shuffle(rng);
            let deal = deck.deal_initial(self.descriptor().hand_spec, starting_seat, rng)?;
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
            let state = StubState {
                turn: starting_seat,
                racks,
                winner: None,
                pot_bonus: config.pot_bonus,
            };
            Ok(RoundStart {
                state,
                events: vec![StubEvent::RoundStarted { starting_seat }],
            })
        }

        fn validate_action(
            &self,
            state: &Self::State,
            seat: Seat,
            action: &Self::Action,
        ) -> Result<(), Self::Error> {
            if state.winner.is_some() {
                return Err(StubError::RoundFinished);
            }
            if state.turn != seat {
                return Err(StubError::NotYourTurn {
                    expected: state.turn,
                    actual: seat,
                });
            }
            let StubAction::DiscardAndWin(tile_id) = *action;
            if !state.racks[seat.index()].contains(tile_id) {
                return Err(StubError::Rack(crate::rack::RackError::TileNotFound(
                    tile_id,
                )));
            }
            Ok(())
        }

        fn apply_action(
            &self,
            state: &mut Self::State,
            seat: Seat,
            action: Self::Action,
        ) -> Result<Vec<Self::Event>, Self::Error> {
            self.validate_action(state, seat, &action)?;
            let StubAction::DiscardAndWin(tile_id) = action;
            state.racks[seat.index()].remove_tile(tile_id)?;
            state.winner = Some(seat);
            Ok(vec![StubEvent::PlayerWon {
                seat,
                tile: tile_id,
            }])
        }

        fn round_summary(&self, state: &Self::State) -> Option<Self::RoundSummary> {
            state.winner.map(|winner| StubSummary {
                winner,
                awarded_pot: state.pot_bonus,
            })
        }
    }

    #[test]
    fn variant_id_validates_slug_rules() {
        assert!(VariantId::new("classic").is_ok());
        assert!(VariantId::new("okey101").is_ok());
        assert!(VariantId::new("canak_v2-beta").is_ok());

        assert!(VariantId::new("").is_err());
        assert!(VariantId::new("Classic").is_err());
        assert!(VariantId::new("101okey").is_err());
        assert!(VariantId::new("has space").is_err());
    }

    #[test]
    fn registry_registers_and_rejects_invalid_or_duplicate_variants() {
        let mut registry = VariantRegistry::new();
        let canak = StubCanakVariant.descriptor();

        registry.register(canak.clone()).unwrap();
        assert_eq!(registry.len(), 1);
        assert!(registry.contains("canak"));
        assert_eq!(registry.get("canak"), Some(&canak));
        assert!(canak.supports_mode(PlayMode::Partnership));

        assert_eq!(
            registry.register(canak.clone()),
            Err(VariantError::DuplicateVariantId(
                VariantId::new("canak").unwrap()
            ))
        );

        let mut no_modes = canak;
        no_modes.id = VariantId::new(VariantId::RENKLI).unwrap();
        no_modes.supported_modes.clear();
        assert_eq!(
            registry.register(no_modes),
            Err(VariantError::NoSupportedPlayModes(
                VariantId::new("renkli").unwrap()
            ))
        );
    }

    #[test]
    fn stub_variant_exercises_full_okey_variant_lifecycle() {
        let variant = StubCanakVariant;
        let mut rng = SeededRng::from_u64(777);
        let RoundStart {
            mut state,
            events: start_events,
        } = variant
            .start_round(&StubConfig { pot_bonus: 50 }, Seat::South, &mut rng)
            .unwrap();

        assert_eq!(
            start_events,
            vec![StubEvent::RoundStarted {
                starting_seat: Seat::South
            }]
        );
        assert_eq!(variant.round_summary(&state), None);

        let first_tile = state.racks[Seat::South.index()].tiles().next().unwrap();

        // Wrong seat rejected before mutation
        assert!(matches!(
            variant.validate_action(
                &state,
                Seat::East,
                &StubAction::DiscardAndWin(first_tile.id())
            ),
            Err(StubError::NotYourTurn { .. })
        ));

        let events = variant
            .apply_action(
                &mut state,
                Seat::South,
                StubAction::DiscardAndWin(first_tile.id()),
            )
            .unwrap();
        assert_eq!(
            events,
            vec![StubEvent::PlayerWon {
                seat: Seat::South,
                tile: first_tile.id(),
            }]
        );
        assert_eq!(
            variant.round_summary(&state),
            Some(StubSummary {
                winner: Seat::South,
                awarded_pot: 50,
            })
        );
    }
}
