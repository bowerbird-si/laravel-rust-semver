# Cookbook

End-to-end recipes for validating package releases, selecting matching tags, comparing constraint ranges, and handling parser errors.

## Validate a release submission in Laravel

**Goal:** validate both a semantic version and a dependency constraint on an incoming request, enforcing an application-wide default minimum stability with a per-field override.

**Setup:** depend on `laravel-rust-semver` and register `SemverServiceProvider` when booting your `Application`.

```rust
use laravel::{
    Application,
    validation::{Rule, Rules, Validate},
};
use laravel_rust_semver::{
    SemverConstraintRule, SemverRule, SemverServiceProvider, Stability,
};
use serde::Deserialize;
use serde_json::{Map, json};

#[derive(Deserialize, Validate)]
struct PublishRelease {
    #[validate(
        required,
        SemverRule::new().with_message("Enter a valid release version for :attribute.")
    )]
    version: String,
    #[validate(
        required,
        SemverConstraintRule::new().with_message("Enter a valid constraint for :attribute.")
    )]
    compatible_with: String,
}

async fn validate_release_submission() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SemverServiceProvider::new().minimum_stability(Stability::Stable));
        })
        .try_create()?;
    app.boot().await?;

    let canary_rule = SemverRule::new()
        .try_satisfies("^2.0")
        .map_err(|err| laravel::abort_with(500, err.to_string()))?
        .with_minimum_stability(Stability::Beta);

    app.scope(async || {
        let form = PublishRelease {
            version: "2.1.0".into(),
            compatible_with: "^1.4 || ^2.0".into(),
        };
        form.validate().await?;

        let prerelease_rules =
            Rules::new().field("canary", [Rule::required(), canary_rule.clone().into()]);
        let data = Map::from_iter([("canary".into(), json!("2.2.0-beta.1"))]);
        prerelease_rules.validate(&data).await?;
        Ok(())
    })
    .await
}
```

**How it works and pitfalls:** `SemverServiceProvider` binds a shared `SemverConfig` singleton. Any `SemverRule` without an explicit `.with_minimum_stability(...)` reads that default when executing inside `app.scope(...)`. Pair `SemverRule` and `SemverConstraintRule` with `Rule::required()` when the field is mandatory; otherwise `null`, missing, and empty values pass validation.

## Pick the newest tag that satisfies a constraint

**Goal:** filter a list of Git tags against a Composer version constraint and select the highest matching release.

**Setup:** works with either `laravel-rust-semver` or `laravel-rust-semver-core`.

```rust
use laravel_rust_semver::{Error, Semver};

fn latest_matching_tag(tags: &[&str], constraint: &str) -> Result<Option<String>, Error> {
    let matching = Semver::satisfied_by(tags, constraint)?;
    let ordered = Semver::rsort(&matching)?;
    Ok(ordered.into_iter().next())
}
```

**How it works and pitfalls:** `Semver::satisfied_by` keeps the original tag strings (for example `v1.10.0`), and `Semver::rsort` sorts them from highest to lowest using normalized version comparison. If any element of `tags` is not a valid Composer version, `satisfied_by` returns `Err(Error::InvalidVersion { .. })`; filter untrusted tags with `VersionParser::is_valid` first if non-version tags (such as `release-2026`) can appear in the repository.

## Verify a dependency upgrade stays within a support policy

**Goal:** check whether a requested constraint is a strict subset of an allowed policy range, and compact merged constraints into a clean summary.

**Setup:** works with either `laravel-rust-semver` or `laravel-rust-semver-core`.

```rust
use laravel_rust_semver::{Error, Intervals, MultiConstraint, VersionConstraint, VersionParser};

fn check_policy_and_compact(
    requested: &str,
    policy: &str,
    extra_exclusion: &str,
) -> Result<(bool, String), Error> {
    let req = VersionParser::parse_constraints(requested)?;
    let allowed = VersionParser::parse_constraints(policy)?;
    let excl = VersionParser::parse_constraints(extra_exclusion)?;

    let within_policy = Intervals::is_subset_of(&req, &allowed);
    let combined = VersionConstraint::Multi(MultiConstraint::new(vec![req, excl], true)?);
    let compacted = Intervals::compact_constraint(&combined);

    Ok((within_policy, compacted.to_string()))
}
```

**How it works and pitfalls:** `Intervals::is_subset_of` compares both numeric intervals and `dev-*` branch sets. A wildcard `*` is not a subset of `>=1.0 || <1.0` because `*` also matches `dev-*` branches while numeric inequalities do not.

## Report structured parse errors to callers

**Goal:** match on `Error` variants when parsing user-supplied versions or constraints so an API handler can return clear field-level diagnostics.

**Setup:** works with either `laravel-rust-semver` or `laravel-rust-semver-core`.

```rust
use laravel_rust_semver::{Error, VersionParser};

fn validate_user_constraint(input: &str) -> Result<String, &'static str> {
    match VersionParser::parse_constraints(input) {
        Ok(parsed) => Ok(parsed.to_string()),
        Err(Error::InvalidConstraint { .. }) => Err("invalid constraint syntax"),
        Err(Error::InvalidVersion { .. }) => Err("invalid version string"),
        Err(_) => Err("unexpected semver error"),
    }
}
```

**How it works and pitfalls:** `Error` is `#[non_exhaustive]`, so include a wildcard arm. Each error's `Display` output matches the exact message produced by `composer/semver` 3.6.1, including helpful hints such as the Ruby `~>` operator suggestion.
