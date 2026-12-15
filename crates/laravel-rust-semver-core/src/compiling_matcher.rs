//! Native fast-path matcher matching PHP's `CompilingMatcher`.
//!
//! Provenance: semantics match `composer/semver` 3.6.1 (`src/CompilingMatcher.php`, MIT).

use crate::constraint::{Constraint, Operator, VersionConstraint};

/// Evaluates whether a constraint matches an operator + version pair.
///
/// Mirrors `Composer\Semver\CompilingMatcher` in PHP. Because Rust compiles constraints to
/// native machine code without PHP's `eval()`, evaluation runs directly without runtime code
/// generation or unbounded static caches.
#[derive(Debug, Clone, Copy, Default)]
pub struct CompilingMatcher;

impl CompilingMatcher {
    /// Clears any memoization state (`CompilingMatcher::clear` in PHP).
    ///
    /// Kept as a safe no-op for API parity with PHP.
    pub fn clear() {}

    /// Evaluates whether `constraint` intersects with `operator` + `version`
    /// (`CompilingMatcher::match` in PHP).
    #[must_use]
    pub fn match_constraint(constraint: &VersionConstraint, operator: Operator, version: &str) -> bool {
        let provider = VersionConstraint::Single(Constraint::from_operator(operator, version));
        constraint.matches(&provider)
    }
}
