//! Framework-free Rust port of `composer/semver` 3.6.1.
//!
//! Provides semantic version normalization ([`VersionParser`]), constraint parsing and matching
//! ([`Constraint`], [`MultiConstraint`], [`MatchAllConstraint`], [`MatchNoneConstraint`],
//! [`VersionConstraint`]), direct comparisons ([`Comparator`]), high-level satisfaction and
//! sorting ([`Semver`]), interval algebra ([`Interval`], [`Intervals`]), and
//! [`CompilingMatcher`].
//!
//! Community package, not affiliated with Laravel.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod comparator;
pub mod compiling_matcher;
pub mod constraint;
pub mod error;
pub mod intervals;
pub mod semver;
pub mod version_compare;
pub mod version_parser;

pub use comparator::Comparator;
pub use compiling_matcher::CompilingMatcher;
pub use constraint::{
    Bound, Constraint, MatchAllConstraint, MatchNoneConstraint, MultiConstraint, Operator,
    POSITIVE_INFINITY_VERSION, VersionConstraint, ZERO_VERSION,
};
pub use error::Error;
pub use intervals::{BranchSet, Interval, IntervalSet, Intervals};
pub use semver::Semver;
pub use version_compare::{php_version_compare, php_version_compare_op};
pub use version_parser::{Stability, VersionParser};
