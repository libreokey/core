//! Core domain models, 106-tile deck, two-row rack, deterministic RNG, and modular variant
//! architecture shared by all LibreOkey engines, clients, and servers.

pub mod deck;
pub mod rack;
pub mod rng;
pub mod seat;
pub mod tile;
pub mod variant;

pub use deck::{Deck, DeckError, DeckSpec, HandSpec, InitialDeal, STANDARD_DECK_SIZE};
pub use rack::{Rack, RackDimensions, RackError, RackSlot};
pub use rng::{GameRng, OsCsprng, RngError, SeededRng};
pub use seat::{PlayMode, Seat, Team};
pub use tile::{
    EffectiveTile, Indicator, Tile, TileColor, TileError, TileFace, TileId, TileKind, TileNumber,
};
pub use variant::{
    OkeyVariant, RoundStart, VariantDescriptor, VariantError, VariantId, VariantRegistry,
};
