//! Error types for semantic version and constraint operations.
//!
//! Provenance: error semantics follow `composer/semver` 3.6.1 (MIT).

use thiserror::Error;

/// Errors returned by semantic version parsing, normalization, and comparison.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Error {
    /// A version string could not be normalized (`UnexpectedValueException` in PHP).
    #[error("{message}")]
    InvalidVersion {
        /// The input version string that failed to parse.
        version: String,
        /// The formatted error message matching `composer/semver`.
        message: String,
    },

    /// A constraint expression could not be parsed (`UnexpectedValueException` in PHP).
    #[error("{message}")]
    InvalidConstraint {
        /// The input constraint string that failed to parse.
        constraint: String,
        /// The formatted error message matching `composer/semver`.
        message: String,
    },

    /// A stability string was not one of `stable`, `RC`, `beta`, `alpha`, or `dev`
    /// (`InvalidArgumentException` in PHP).
    #[error("{message}")]
    InvalidStability {
        /// The rejected stability string.
        stability: String,
        /// The formatted error message matching `composer/semver`.
        message: String,
    },

    /// An unsupported comparison operator was passed (`InvalidArgumentException` in PHP).
    #[error("{message}")]
    InvalidOperator {
        /// The rejected operator string.
        operator: String,
        /// The formatted error message matching `composer/semver`.
        message: String,
    },

    /// Fewer than two constraints were supplied to [`crate::MultiConstraint::new`]
    /// (`InvalidArgumentException` in PHP).
    #[error("{message}")]
    InvalidMultiConstraint {
        /// The formatted error message matching `composer/semver`.
        message: String,
    },
}
