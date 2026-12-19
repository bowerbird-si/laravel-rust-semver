//! High-level semantic version matching and sorting helpers.
//!
//! Provenance: ported from `composer/semver` 3.6.1 (`src/Semver.php`, MIT).

use std::cmp::Ordering;

use crate::comparator::Comparator;
use crate::constraint::{Constraint, Operator, VersionConstraint};
use crate::error::Error;
use crate::version_parser::VersionParser;

/// High-level helpers for checking and sorting semantic versions.
///
/// Mirrors `Composer\Semver\Semver` in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct Semver;

impl Semver {
    /// Ascending sort direction constant (`Semver::SORT_ASC` in PHP).
    pub const SORT_ASC: i8 = 1;

    /// Descending sort direction constant (`Semver::SORT_DESC` in PHP).
    pub const SORT_DESC: i8 = -1;

    /// Determines whether `version` satisfies `constraints` (`Semver::satisfies` in PHP).
    pub fn satisfies(version: &str, constraints: &str) -> Result<bool, Error> {
        let normalized = VersionParser::normalize(version)?;
        let provider = VersionConstraint::Single(Constraint::from_operator(Operator::Eq, normalized));
        let parsed = VersionParser::parse_constraints(constraints)?;
        Ok(parsed.matches(&provider))
    }

    /// Returns all versions from `versions` that satisfy `constraints`
    /// (`Semver::satisfiedBy` in PHP).
    ///
    /// PHP filters with `Semver::satisfies`, which normalizes a version before it parses the
    /// constraints: an invalid first version is reported before an invalid constraint.
    pub fn satisfied_by<S: AsRef<str>>(versions: &[S], constraints: &str) -> Result<Vec<String>, Error> {
        let mut remaining = versions.iter();
        let Some(mut current) = remaining.next() else {
            return Ok(Vec::new());
        };
        let mut normalized = VersionParser::normalize(current.as_ref())?;
        let parsed = VersionParser::parse_constraints(constraints)?;

        let mut out = Vec::new();
        loop {
            let provider = VersionConstraint::Single(Constraint::from_operator(Operator::Eq, normalized));
            if parsed.matches(&provider) {
                out.push(current.as_ref().to_owned());
            }
            match remaining.next() {
                Some(next) => {
                    current = next;
                    normalized = VersionParser::normalize(next.as_ref())?;
                }
                None => return Ok(out),
            }
        }
    }

    /// Sorts `versions` in ascending semantic version order (`Semver::sort` in PHP).
    pub fn sort<S: AsRef<str>>(versions: &[S]) -> Result<Vec<String>, Error> {
        Self::usort(versions, Self::SORT_ASC)
    }

    /// Sorts `versions` in descending semantic version order (`Semver::rsort` in PHP).
    pub fn rsort<S: AsRef<str>>(versions: &[S]) -> Result<Vec<String>, Error> {
        Self::usort(versions, Self::SORT_DESC)
    }

    fn usort<S: AsRef<str>>(versions: &[S], direction: i8) -> Result<Vec<String>, Error> {
        let mut normalized: Vec<(String, usize)> = Vec::with_capacity(versions.len());
        for (idx, v) in versions.iter().enumerate() {
            let norm = VersionParser::normalize(v.as_ref())?;
            let norm = VersionParser::normalize_default_branch(&norm);
            normalized.push((norm, idx));
        }

        // Versions that compare equal but are spelled differently (`1.0` and `01.0`) keep their
        // input order. PHP's `usort` orders them by its own sort algorithm, which the package
        // standards do not allow a port to copy.
        normalized.sort_by(|left, right| {
            let ord = if Comparator::less_than(&left.0, &right.0) {
                Ordering::Less
            } else if Comparator::less_than(&right.0, &left.0) {
                Ordering::Greater
            } else {
                Ordering::Equal
            };
            if direction < 0 { ord.reverse() } else { ord }
        });

        Ok(normalized
            .into_iter()
            .map(|(_, idx)| versions[idx].as_ref().to_owned())
            .collect())
    }
}
