# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.1.0] - 2026-12-19

### Added

- Framework-free `laravel-rust-semver-core` crate porting `composer/semver` 3.6.1: `VersionParser`,
  `Semver` (`satisfies`, `satisfied_by`, `sort`, `rsort`), `Comparator`, `Constraint`,
  `MultiConstraint`, `MatchAllConstraint`, `MatchNoneConstraint`, `Bound`, `Interval`, `Intervals`
  (`get`, `compact_constraint`, `is_subset_of`, `have_intersections`, `clear`), and
  `CompilingMatcher`.
- Laravel for Rust 0.4 adapter crate `laravel-rust-semver` with `SemverRule`,
  `SemverConstraintRule`, `SemverConfig`, and `SemverServiceProvider`.
- 807 PHP 8.5 / `composer/semver` 3.6.1 conformance fixtures covering all 40 abilities (39
  covered, one with a documented difference in the order of equal versions).
- Documentation site pages (`docs/`), `docs/home.toml`, and compiled example tests.
