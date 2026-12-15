# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

### Added

- Framework-free `laravel-rust-semver-core` crate porting `composer/semver` 3.6.1: `VersionParser`,
  `Semver` (`satisfies`, `satisfied_by`, `sort`, `rsort`), `Comparator`, `Constraint`,
  `MultiConstraint`, `MatchAllConstraint`, `MatchNoneConstraint`, `Bound`, `Interval`, `Intervals`
  (`get`, `compact_constraint`, `is_subset_of`, `have_intersections`, `clear`), and
  `CompilingMatcher`.
- Laravel for Rust 0.3 adapter crate `laravel-rust-semver` with `SemverRule`,
  `SemverConstraintRule`, `SemverConfig`, and `SemverServiceProvider`.
- 542 PHP 8.5 / `composer/semver` 3.6.1 conformance fixtures covering 38 abilities (plus 1
  documented divergence for PHP `eval()` code generation).
- Documentation site pages (`docs/`), `docs/home.toml`, and compiled example tests.
