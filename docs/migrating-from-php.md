# Migrating from PHP

Side-by-side equivalents for moving `composer/semver` 3.6.1 code from PHP to `laravel-rust-semver`, including every intentional difference.

## Side-by-side example

PHP (`composer/semver`):

```php
use Composer\Semver\Comparator;
use Composer\Semver\Intervals;
use Composer\Semver\Semver;
use Composer\Semver\VersionParser;

$parser = new VersionParser();
$normalized = $parser->normalize('v1.2.3-beta.1');
$ok = Semver::satisfies('1.4.0', '^1.2 || ^2.0');
$sorted = Semver::rsort(['1.0.0', '1.10.0', '1.2.0']);
$isSub = Intervals::isSubsetOf(
    $parser->parseConstraints('^1.4'),
    $parser->parseConstraints('^1.2 || ^2.0')
);
$gt = Comparator::greaterThan('1.10.0', '1.2.0');
```

Rust (`laravel-rust-semver`):

```rust
use laravel_rust_semver::{Comparator, Intervals, Semver, VersionParser};

fn migrate_example() -> Result<(), laravel_rust_semver::Error> {
    let normalized = VersionParser::normalize("v1.2.3-beta.1")?;
    let ok = Semver::satisfies("1.4.0", "^1.2 || ^2.0")?;
    let sorted = Semver::rsort(&["1.0.0", "1.10.0", "1.2.0"])?;
    let is_sub = Intervals::is_subset_of(
        &VersionParser::parse_constraints("^1.4")?,
        &VersionParser::parse_constraints("^1.2 || ^2.0")?,
    );
    let gt = Comparator::greater_than("1.10.0", "1.2.0");

    assert_eq!(normalized, "1.2.3.0-beta1");
    assert!(ok);
    assert_eq!(sorted, vec!["1.10.0", "1.2.0", "1.0.0"]);
    assert!(is_sub);
    assert!(gt);
    Ok(())
}
```

## API mapping

| PHP (`composer/semver` 3.6.1) | Rust (`laravel-rust-semver`) | Notes |
| --- | --- | --- |
| `VersionParser::parseStability($v)` | `VersionParser::parse_stability(v)` | Returns `Stability` enum (`as_str()` gives `"stable"`, `"RC"`, `"beta"`, `"alpha"`, `"dev"`) |
| `VersionParser::normalizeStability($s)` | `VersionParser::normalize_stability(s)` | Returns `Result<Stability, Error>` |
| `$parser->isValid($v)` | `VersionParser::is_valid(v)` | Associated function; no instance required |
| `$parser->normalize($v, $full)` | `VersionParser::normalize(v)` / `normalize_with_context(v, full)` | Returns `Result<String, Error>` |
| `$parser->normalizeBranch($name)` | `VersionParser::normalize_branch(name)` | Exact parity |
| `$parser->normalizeDefaultBranch($name)` | `VersionParser::normalize_default_branch(name)` | Maps `dev-master`, `dev-default`, `dev-trunk` to `9999999-dev` |
| `$parser->parseNumericAliasPrefix($b)` | `VersionParser::parse_numeric_alias_prefix(b)` | Returns `Option<String>` instead of `string\|false` |
| `$parser->parseConstraints($c)` | `VersionParser::parse_constraints(c)` | Returns `Result<VersionConstraint, Error>` |
| `Semver::satisfies($v, $c)` | `Semver::satisfies(v, c)` | Returns `Result<bool, Error>` |
| `Semver::satisfiedBy($vs, $c)` | `Semver::satisfied_by(&vs, c)` | Returns `Result<Vec<String>, Error>` |
| `Semver::sort($vs)` / `rsort($vs)` | `Semver::sort(&vs)` / `rsort(&vs)` | Returns `Result<Vec<String>, Error>` |
| `Comparator::greaterThan($a, $b)` (and siblings) | `Comparator::greater_than(a, b)` (and siblings) | Exact parity with `Comparator::compare` returning `Result<bool, Error>` |
| `Constraint`, `MultiConstraint`, `MatchAllConstraint`, `MatchNoneConstraint` | Same struct names, unified by `VersionConstraint` enum | `#[non_exhaustive]` enum replaces PHP's `ConstraintInterface` |
| `Bound` | `Bound` | `Bound::compare_to` returns `Result<bool, Error>` |
| `Interval`, `Intervals::get`, `compactConstraint`, `isSubsetOf`, `haveIntersections`, `clear` | `Interval`, `Intervals::get`, `compact_constraint`, `is_subset_of`, `have_intersections`, `clear` | `Intervals::get` returns a typed `IntervalSet` (`numeric()` and `branches()`) |
| `Constraint::compile($op)` (and siblings) | `VersionConstraint::compile(op)` (and `Constraint`, `MultiConstraint`, `MatchAllConstraint`, `MatchNoneConstraint`) | Emits the identical PHP expression string without evaluating it |
| `CompilingMatcher::match($c, $op, $v)`, `clear()` | `CompilingMatcher::match_constraint(&c, op, v)`, `clear()` | Native evaluation without `eval()` |

## Deliberate differences from PHP

One. `Semver::sort` and `Semver::rsort` keep versions that compare equal but are spelled differently, such as `1.0` and `01.0`, in input order. PHP ranks either of two such versions as the greater one, whichever side it is on, so its `usort` can order them the other way round. Versions that compare differently, and identical versions, sort as in PHP.

`compile(other_operator)` returns the same PHP expression text as upstream for string-level parity and is never evaluated; `CompilingMatcher::match_constraint` evaluates constraints natively in Rust.

Numeric version parts compare exactly, as in PHP 8.5.14. For example, `9223372036854775807` sorts before `9223372036854775808`. Older PHP versions can treat these parts as equal.

## Migration traps

- **Exceptions become `Result<T, Error>`:** `UnexpectedValueException` and `InvalidArgumentException` map to `Error` variants (`InvalidVersion`, `InvalidConstraint`, `InvalidStability`, `InvalidOperator`, `InvalidMultiConstraint`). Their `Display` strings match PHP's exception messages.
- **No mutable static cache pressure:** `Intervals::clear()` and `CompilingMatcher::clear()` are kept as safe no-ops; Rust evaluates directly without unbounded global static caches.
- **64-bit positive infinity:** `Bound::positive_infinity()` and `Interval::until_positive_infinity()` use `"9223372036854775807.0.0.0"`, matching 64-bit PHP's `PHP_INT_MAX . '.0.0.0'`.
