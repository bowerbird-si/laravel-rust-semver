# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-30

### Changed

- **Breaking:** Numeric version parts now compare exactly, following PHP 8.5.14. Wide parts can change the order of versions and constraint bounds.

### Migration from 0.3

Check comparisons that relied on values above the signed 64-bit maximum comparing equal.

Before:

    Comparator::equal_to("9223372036854775807", "9223372036854775808") // true

After:

    Comparator::equal_to("9223372036854775807", "9223372036854775808") // false

## [0.3.0] - 2026-12-27

Requires `laravel-rust` 0.7.

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.2
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-semver = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-semver = "0.3"
```

If you use only `laravel-rust-semver-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-23

Requires `laravel-rust` 0.5.

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The README's status line, which said the package was not released.
- The install lines in the README and the getting-started guide name the current versions.

### Migration from 0.1

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-semver = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-semver = "0.2"
```

If you use only `laravel-rust-semver-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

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
