//! Deterministic interactive tutorial engine and Basic (**Temel**) + Advanced
//! (**İleri Seviye**) scenarios for LibreOkey.
//!
//! # Design Principles
//! - **100% deterministic**: Every scenario uses a hand-crafted 106-tile deal and scripted
//!   opponent turns, ensuring every learner sees the exact same puzzle with zero runtime
//!   randomness.
//! - **Real rule engines, zero mocks**: Every learner move and scripted opponent move is validated
//!   and applied directly through [`libreokey_classic::ClassicOkey`] or
//!   [`libreokey_101::Okey101`].
//! - **Zero information leakage**: [`TutorialSession::player_view`] always projects a strictly
//!   viewer-scoped [`libreokey_view::PlayerView`] for `Seat::South`, and all emitted events are
//!   redacted [`libreokey_view::PlayerEvent`]s.
//! - **UI-ready spotlights & hints**: Each [`TutorialStepSpec`] carries a typed
//!   [`SpotlightTarget`], bilingual TR/EN text + i18n keys, CTA labels, and live
//!   [`libreokey_ai::suggest_hint`] integration via [`TutorialSession::request_hint`].

pub mod engine;
pub mod error;
pub mod model;
pub mod scenarios;

pub use engine::TutorialSession;
pub use error::TutorialError;
pub use model::{
    ExpectedMove, LEARNER_SEAT, ScriptedOpponentMove, SpotlightTarget, StepOutcome, TutorialAction,
    TutorialDescriptor, TutorialHint, TutorialId, TutorialProgress, TutorialStepSpec, TutorialTier,
};
pub use scenarios::TutorialCatalog;
