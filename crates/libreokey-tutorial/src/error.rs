//! Error types returned by the LibreOkey deterministic tutorial engine.

use libreokey_101::Okey101Error;
use libreokey_classic::ClassicError;
use thiserror::Error;

use crate::model::TutorialId;

/// Errors returned when loading, parsing, or advancing a tutorial session.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TutorialError {
    /// Failed to parse a string slug into a known [`TutorialId`].
    #[error("unknown tutorial id '{0}'")]
    UnknownTutorialId(String),
    /// Caller attempted to submit a move after the tutorial session had already completed.
    #[error("tutorial '{0}' is already completed; call reset() to replay")]
    AlreadyCompleted(TutorialId),
    /// Submitted action variant does not match the active tutorial's rule variant.
    #[error("action variant mismatch: tutorial expects '{expected}', got '{actual}'")]
    VariantMismatch {
        /// Variant slug expected by this tutorial (`"classic"` or `"okey101"`).
        expected: &'static str,
        /// Variant slug of the submitted action.
        actual: &'static str,
    },
    /// Underlying Klasik (Düz) Okey rule engine rejected a setup or transition.
    #[error("classic engine error: {0}")]
    ClassicEngine(#[from] ClassicError),
    /// Underlying 101 Okey rule engine rejected a setup or transition.
    #[error("101 okey engine error: {0}")]
    Okey101Engine(#[from] Okey101Error),
    /// Internal tutorial scenario definition violated a rule-engine invariant.
    #[error("invalid tutorial scenario setup: {reason}")]
    InvalidScenario {
        /// Human-readable diagnostic describing the violated scenario invariant.
        reason: String,
    },
}
