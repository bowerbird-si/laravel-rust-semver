//! Compile-and-assert backing tests for every snippet in `docs/*.md` and `docs/home.toml`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use laravel::{
    Application,
    config::Env,
    validation::{Rule, Rules, Validate},
};
use laravel_rust_semver::{
    Comparator, Error, Intervals, MultiConstraint, Semver, SemverConstraintRule, SemverRule,
    SemverServiceProvider, Stability, VersionConstraint, VersionParser,
};
use serde::Deserialize;
use serde_json::{Map, json};

#[test]
fn docs_getting_started_and_home_parse_match_sort() -> Result<(), Error> {
    let normalized = VersionParser::normalize("v1.4.2-beta.1")?;
    let matches = Semver::satisfies("1.4.2", "^1.2 || ^2.0")?;
    let sorted = Semver::sort(&["2.0.0", "1.2.0-alpha1", "1.2.0", "1.10.0"])?;

    let narrow = VersionParser::parse_constraints("^1.4")?;
    let wide = VersionParser::parse_constraints("^1.2 || ^2.0")?;
    let subset = Intervals::is_subset_of(&narrow, &wide);

    assert_eq!(normalized, "1.4.2.0-beta1");
    assert!(matches);
    assert_eq!(sorted, vec!["1.2.0-alpha1", "1.2.0", "1.10.0", "2.0.0"]);
    assert!(subset);
    Ok(())
}

#[derive(Deserialize, Validate)]
struct ReleasePayload {
    #[validate(required, SemverRule::new())]
    version: String,
    #[validate(required, SemverConstraintRule::new())]
    php: String,
}

#[tokio::test]
async fn docs_getting_started_and_home_validate_release() -> laravel::Result<()> {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            providers.add(SemverServiceProvider::new().minimum_stability(Stability::Stable));
        })
        .try_create()?;
    app.boot().await?;

    app.scope(async || {
        let payload = ReleasePayload {
            version: "1.4.2".into(),
            php: "^8.4".into(),
        };
        payload.validate().await?;
        Ok(())
    })
    .await
}

#[test]
fn docs_constraints_and_home_compact_and_check() -> Result<(), Error> {
    let a = VersionParser::parse_constraints("1.0 - 1.2 || ^1.5")?;
    let b = VersionParser::parse_constraints("1.8 - 1.9 || ^1.12")?;
    let both = VersionConstraint::Multi(MultiConstraint::new(vec![a, b], true)?);

    let compacted = Intervals::compact_constraint(&both);
    let target = VersionParser::parse_constraints("^1.0")?;

    assert!(Intervals::is_subset_of(&compacted, &target));
    assert!(Intervals::have_intersections(&compacted, &target));
    Ok(())
}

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

#[tokio::test]
async fn docs_cookbook_validate_release_submission() -> laravel::Result<()> {
    let app = Application::configure()
        .replace_env(Env::default())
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

        let prerelease_rules = Rules::new().field("canary", [Rule::required(), canary_rule.clone().into()]);
        let data = Map::from_iter([("canary".into(), json!("2.2.0-beta.1"))]);
        prerelease_rules.validate(&data).await?;
        Ok(())
    })
    .await
}

#[test]
fn docs_cookbook_latest_matching_tag() -> Result<(), Error> {
    fn latest_matching_tag(tags: &[&str], constraint: &str) -> Result<Option<String>, Error> {
        let matching = Semver::satisfied_by(tags, constraint)?;
        let ordered = Semver::rsort(&matching)?;
        Ok(ordered.into_iter().next())
    }

    let picked = latest_matching_tag(&["v1.2.0", "v1.10.0", "v2.0.0", "v1.9.4"], "^1.2")?;
    assert_eq!(picked.as_deref(), Some("v1.10.0"));
    Ok(())
}

#[test]
fn docs_cookbook_policy_and_compact() -> Result<(), Error> {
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

    let (ok, summary) = check_policy_and_compact("^1.2", "^1.0", "!=1.5.0")?;
    assert!(ok);
    assert_eq!(summary, "[>= 1.2.0.0-dev != 1.5.0.0 < 2.0.0.0-dev]");
    Ok(())
}

#[test]
fn docs_cookbook_structured_errors() {
    fn validate_user_constraint(input: &str) -> Result<String, &'static str> {
        match VersionParser::parse_constraints(input) {
            Ok(parsed) => Ok(parsed.to_string()),
            Err(Error::InvalidConstraint { .. }) => Err("invalid constraint syntax"),
            Err(Error::InvalidVersion { .. }) => Err("invalid version string"),
            Err(_) => Err("unexpected semver error"),
        }
    }

    assert_eq!(
        validate_user_constraint("^1.0"),
        Ok("[>= 1.0.0.0-dev < 2.0.0.0-dev]".into())
    );
    assert_eq!(
        validate_user_constraint("~>1.2"),
        Err("invalid constraint syntax")
    );
}

#[test]
fn docs_migrating_from_php_example() -> Result<(), Error> {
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
