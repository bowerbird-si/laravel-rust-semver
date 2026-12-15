//! Direct version comparison helpers.
//!
//! Provenance: ported from `composer/semver` 3.6.1 (`src/Comparator.php`, MIT).

use crate::constraint::{Constraint, Operator};
use crate::error::Error;

/// Compares two version strings using Composer's comparison rules.
///
/// Mirrors `Composer\Semver\Comparator` in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct Comparator;

impl Comparator {
    /// Evaluates `version1 > version2` (`Comparator::greaterThan` in PHP).
    #[must_use]
    pub fn greater_than(version1: &str, version2: &str) -> bool {
        Self::compare_op(version1, Operator::Gt, version2)
    }

    /// Evaluates `version1 >= version2` (`Comparator::greaterThanOrEqualTo` in PHP).
    #[must_use]
    pub fn greater_than_or_equal_to(version1: &str, version2: &str) -> bool {
        Self::compare_op(version1, Operator::Ge, version2)
    }

    /// Evaluates `version1 < version2` (`Comparator::lessThan` in PHP).
    #[must_use]
    pub fn less_than(version1: &str, version2: &str) -> bool {
        Self::compare_op(version1, Operator::Lt, version2)
    }

    /// Evaluates `version1 <= version2` (`Comparator::lessThanOrEqualTo` in PHP).
    #[must_use]
    pub fn less_than_or_equal_to(version1: &str, version2: &str) -> bool {
        Self::compare_op(version1, Operator::Le, version2)
    }

    /// Evaluates `version1 == version2` (`Comparator::equalTo` in PHP).
    #[must_use]
    pub fn equal_to(version1: &str, version2: &str) -> bool {
        Self::compare_op(version1, Operator::Eq, version2)
    }

    /// Evaluates `version1 != version2` (`Comparator::notEqualTo` in PHP).
    #[must_use]
    pub fn not_equal_to(version1: &str, version2: &str) -> bool {
        Self::compare_op(version1, Operator::Ne, version2)
    }

    /// Evaluates `version1 <operator> version2` (`Comparator::compare` in PHP).
    ///
    /// Returns [`Error::InvalidOperator`] if `operator` is not one of
    /// `=`, `==`, `<`, `<=`, `>`, `>=`, `<>`, `!=`.
    pub fn compare(version1: &str, operator: &str, version2: &str) -> Result<bool, Error> {
        let op = Operator::parse(operator)?;
        Ok(Self::compare_op(version1, op, version2))
    }

    /// Evaluates `version1 <op> version2` with a typed [`Operator`].
    #[must_use]
    pub fn compare_op(version1: &str, operator: Operator, version2: &str) -> bool {
        let constraint = Constraint::from_operator(operator, version2);
        let provider = Constraint::from_operator(Operator::Eq, version1);
        constraint.match_specific(&provider, true)
    }
}
