# Troubleshooting

Diagnose common version parsing errors, constraint rejections, branch comparison surprises, and Laravel validation issues.

## `InvalidConstraint` for `~>1.2`

- **Symptom:** `VersionParser::parse_constraints("~>1.2")` returns `Error::InvalidConstraint` mentioning `Invalid operator "~>"`.
- **Cause:** `~>` is RubyGems pessimistic operator syntax, which Composer rejects explicitly.
- **Fix:** use Composer's tilde (`~1.2`) or caret (`^1.2`) operator instead.

## `InvalidConstraint` for `^2.0.*` or `~2.0.x`

- **Symptom:** combining `^` or `~` with a wildcard (`*` or `x`) without `-dev` fails with `Error::InvalidConstraint`.
- **Cause:** Composer only allows wildcards inside caret or tilde constraints when followed by `-dev` (for example `^2.0.x-dev`).
- **Fix:** write `2.0.*`, `^2.0`, or `~2.0` for numeric ranges, or `^2.0.x-dev` for a numeric dev branch.

## `InvalidVersion` for branch names without `dev-`

- **Symptom:** `VersionParser::normalize("feature-a")` or `VersionParser::normalize("main")` returns `Error::InvalidVersion`.
- **Cause:** only `master`, `trunk`, and `default` are auto-prefixed for Composer 1.x compatibility; other branch names require an explicit `dev-` prefix.
- **Fix:** pass `"dev-main"` or call `VersionParser::normalize_branch("main")` when the input is known to be a branch name.

## Comparing `dev-*` branches returns `false`

- **Symptom:** `Constraint::new(">=", "1.0.0.0")?.matches(&Constraint::new("==", "dev-main")?.into())` returns `false`, or `Comparator::less_than("dev-a", "dev-b")` returns `false`.
- **Cause:** non-numeric `dev-*` branches are unordered relative to numeric versions and to other `dev-*` branches; only `==` (same name) and `!=` (different name) match them.
- **Fix:** match named branches explicitly (`dev-main`) or check `Intervals::get` to inspect the `branches()` set separately from `numeric()`.

## `SemverRule` passes empty strings or `null`

- **Symptom:** validating `{ "version": "" }` or `{ "version": null }` succeeds with `[SemverRule::new().into()]`.
- **Cause:** Laravel validation rules treat absent, `null`, and empty values as optional unless `Rule::required()` is present.
- **Fix:** pair the rule with `Rule::required()`: `[Rule::required(), SemverRule::new().into()]`.

## `InvalidMultiConstraint` when building a `MultiConstraint`

- **Symptom:** `MultiConstraint::new(vec![single], true)` returns `Error::InvalidMultiConstraint`.
- **Cause:** `MultiConstraint::new` requires at least two sub-constraints, matching PHP's `MultiConstraint::__construct`.
- **Fix:** use `MultiConstraint::create(constraints, conjunctive)`, which returns `MatchAllConstraint` for zero items, the sole item for one, and an optimized `MultiConstraint` for two or more.

## `Semver::sort` orders equal versions differently from PHP

- **Symptom:** `Semver::sort(["1.0", "01.0"])` returns `["1.0", "01.0"]`, where PHP's `Semver::sort` returns `["01.0", "1.0"]`.
- **Cause:** PHP ranks either of two versions that compare equal but are spelled differently as the greater one, so their order depends on PHP's `usort`. The port keeps them in input order, which is its one documented difference from PHP.
- **Fix:** sort the input by your own key before calling `Semver::sort` when the order of such versions matters; the port keeps it. Versions that compare differently always sort as in PHP.

## Frequently asked questions

### Does `laravel-rust-semver-core` pull in `laravel-rust` or Tokio?

No. `laravel-rust-semver-core` only depends on `thiserror` and has no async runtime or framework dependency.

### Where do I report a security issue?

Follow the private vulnerability reporting process in [SECURITY.md](../SECURITY.md).
