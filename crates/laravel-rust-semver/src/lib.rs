//! Rust port of `composer/semver` 3.6.1 for Laravel for Rust.
//!
//! Re-exports the framework-free [`laravel_rust_semver_core`] API alongside Laravel validation
//! rules ([`SemverRule`], [`SemverConstraintRule`]) and [`SemverServiceProvider`].
//!
//! Upstream: <https://github.com/composer/semver>
//!
//! Community package, not affiliated with Laravel.
//!
//! ```
//! use laravel_rust_semver::{Semver, VersionParser};
//!
//! assert_eq!(VersionParser::normalize("v1.2.3").unwrap(), "1.2.3.0");
//! assert!(Semver::satisfies("1.4.2", "^1.2").unwrap());
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod config;
mod provider;
mod rule;

pub use config::SemverConfig;
pub use laravel_rust_semver_core::{
    Bound, BranchSet, Comparator, CompilingMatcher, Constraint, Error, Interval, IntervalSet, Intervals,
    MatchAllConstraint, MatchNoneConstraint, MultiConstraint, Operator, POSITIVE_INFINITY_VERSION, Semver,
    Stability, VersionConstraint, VersionParser, ZERO_VERSION, php_version_compare, php_version_compare_op,
};
pub use provider::SemverServiceProvider;
pub use rule::{DEFAULT_CONSTRAINT_MESSAGE, DEFAULT_VERSION_MESSAGE, SemverConstraintRule, SemverRule};

/// Returns the version of this crate.
///
/// ```
/// assert!(!laravel_rust_semver::version().is_empty());
/// ```
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
