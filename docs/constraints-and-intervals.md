# Constraints and intervals

Understand Composer version normalization, constraint operators, branch handling, version comparisons, and interval algebra in `laravel-rust-semver`.

## Version normalization

`VersionParser::normalize` converts user-facing versions into a canonical four-part string (or calendar version, or `dev-<branch>` name) so every comparison uses one representation:

- Classical versions pad to four numeric segments: `1.2` becomes `1.2.0.0` and `v1.0.0-rc.2` becomes `1.0.0.0-RC2`.
- Stability aliases expand to canonical forms: `a` -> `alpha`, `b` -> `beta`, `p` / `pl` -> `patch`, `rc` -> `RC`.
- Build metadata (`+build.123`), inline aliases (`dev-main as 1.0.0`), and trailing stability flags (`1.0.0@dev`) are stripped during normalization.
- Calendar versions (`20260115.0`, `2026-01-15`) keep their date structure with dot separators.
- Numeric branches (`1.x-dev`, `2.0.x-dev`) normalize wildcards to `9999999` (`1.9999999.9999999.9999999-dev`). Named branches normalize with a `dev-` prefix (`dev-feature-a`).

Use `VersionParser::parse_stability` to inspect the stability (`Stable`, `Rc`, `Beta`, `Alpha`, or `Dev`) and `VersionParser::normalize_stability` to parse a stability label.

## Constraint expressions

`VersionParser::parse_constraints` parses Composer constraint syntax into a `VersionConstraint` enum (`Single`, `Multi`, `MatchAll`, or `MatchNone`):

| Syntax | Example | Meaning |
| --- | --- | --- |
| Exact and comparison | `1.2.3`, `>=1.2`, `<2.0`, `!=1.5.0` | Single `Constraint` (adds `-dev` to `<` and `>=` unless a stability modifier is given) |
| Caret | `^1.2.3`, `^0.2.3`, `^0.0.3` | Allows updates that do not change the leftmost non-zero digit |
| Tilde | `~1.2`, `~1.2.3` | Allows the last specified digit to increase |
| Wildcard / X-range | `*`, `2.*`, `1.2.x` | Range over the unspecified digits |
| Hyphen range | `1.0 - 2.0`, `1.2.3 - 2.3.4` | Inclusive lower bound; partial upper bound expands to the next release |
| Conjunction (AND) | `>=1.0, <2.0` or `>=1.0 <2.0` | Every constraint in the group must match |
| Disjunction (OR) | `^1.0 \|\| ^2.0` or `^1.0 \| ^2.0` | Any group may match; contiguous `[>= A < B] \|\| [>= B < C]` ranges collapse |
| Stability flag | `>=1.0@beta` | Applies stability suffix to non-equality constraints on stable versions |

## Direct comparisons and sorting

- `Comparator` (`greater_than`, `greater_than_or_equal_to`, `less_than`, `less_than_or_equal_to`, `equal_to`, `not_equal_to`, `compare`) compares two normalized version strings using PHP's `version_compare` rules with Composer's branch semantics (`dev-*` branches are only equal to themselves).
- `Semver::satisfies` normalizes a version, parses the constraint expression, and checks whether they intersect.
- `Semver::satisfied_by` filters a slice of version strings while preserving their original strings and order.
- `Semver::sort` and `Semver::rsort` sort version strings in ascending or descending semantic order, applying legacy default-branch normalization (`dev-master`, `dev-default`, `dev-trunk`) during sorting just like PHP.

## Interval algebra

`Intervals` converts any `VersionConstraint` into sorted, non-overlapping numeric intervals (`Interval`) plus a `BranchSet` describing included or excluded `dev-*` branches:

- `Intervals::get(&constraint)` computes the canonical `IntervalSet`.
- `Intervals::compact_constraint(&constraint)` rebuilds a smaller equivalent `VersionConstraint`, preserving both numeric ranges and `dev-*` branch matching.
- `Intervals::is_subset_of(&candidate, &constraint)` checks whether every version matched by `candidate` is also matched by `constraint`.
- `Intervals::have_intersections(&a, &b)` checks whether two constraints share at least one version.

```rust
use laravel_rust_semver::{Intervals, MultiConstraint, VersionConstraint, VersionParser};

fn compact_and_check() -> Result<(), laravel_rust_semver::Error> {
    let a = VersionParser::parse_constraints("1.0 - 1.2 || ^1.5")?;
    let b = VersionParser::parse_constraints("1.8 - 1.9 || ^1.12")?;
    let both = VersionConstraint::Multi(MultiConstraint::new(vec![a, b], true)?);

    let compacted = Intervals::compact_constraint(&both);
    let target = VersionParser::parse_constraints("^1.0")?;

    assert!(Intervals::is_subset_of(&compacted, &target));
    assert!(Intervals::have_intersections(&compacted, &target));
    Ok(())
}
```

## Errors

All fallible functions return `laravel_rust_semver::Error` (`#[non_exhaustive]`):

| Variant | Trigger |
| --- | --- |
| `Error::InvalidVersion` | `VersionParser::normalize` rejects an unrecognized version or invalid alias |
| `Error::InvalidConstraint` | `VersionParser::parse_constraints` rejects malformed syntax (such as `~>1.2` or `^2.0.*`) |
| `Error::InvalidStability` | `VersionParser::normalize_stability` rejects unknown stability labels |
| `Error::InvalidOperator` | `Constraint::new`, `Comparator::compare`, or `Bound::compare_to` rejects an unknown operator |
| `Error::InvalidMultiConstraint` | `MultiConstraint::new` receives fewer than two constraints |
