//! Error types for achievement catalog validation and identifier parsing.

use thiserror::Error;

use crate::catalog::AchievementId;

/// Errors returned while parsing achievement identifiers or constructing custom catalogs.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AchievementError {
    /// An achievement slug did not match any known [`AchievementId`].
    #[error("unknown achievement id '{0}'")]
    UnknownAchievementId(String),
    /// Two definitions in a catalog shared the same [`AchievementId`].
    #[error("duplicate achievement id '{0}' in catalog")]
    DuplicateAchievementId(AchievementId),
    /// A definition had an empty required metadata field (localization key or badge icon).
    #[error("achievement '{id}' has empty required field '{field}'")]
    EmptyMetadataField {
        /// Achievement carrying the invalid metadata.
        id: AchievementId,
        /// Name of the empty field.
        field: &'static str,
    },
    /// A definition declared `target_progress == 0`, which is invalid.
    #[error("achievement '{0}' must have target_progress >= 1")]
    InvalidTargetProgress(AchievementId),
}
