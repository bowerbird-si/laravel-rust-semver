//! Integration tests for the Laravel semver adapter (`SemverRule`, `SemverConstraintRule`,
//! and `SemverServiceProvider`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use laravel::{
    Application,
    config::Env,
    validation::{Rule, Rules, Validate, ValidationError},
};
use laravel_rust_semver::{
    DEFAULT_CONSTRAINT_MESSAGE, DEFAULT_VERSION_MESSAGE, Error, SemverConfig, SemverConstraintRule,
    SemverRule, SemverServiceProvider, Stability, VersionParser,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

fn application(provider: Option<SemverServiceProvider>) -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_providers(|providers| {
            if let Some(provider) = provider {
                providers.add(provider);
            }
        })
        .create()
}

fn input(field: &str, value: Value) -> Map<String, Value> {
    Map::from_iter([(field.to_owned(), value)])
}

fn field_errors(result: Result<(), ValidationError>, field: &str) -> Vec<String> {
    let Err(ValidationError::Invalid(errors)) = result else {
        panic!("expected Laravel validation errors, got {result:?}");
    };
    errors.errors()[field].clone()
}

#[tokio::test]
async fn semver_rule_accepts_valid_versions_and_optional_empty() {
    let rules = Rules::new().field("version", [Rule::from(SemverRule::new())]);

    for valid in [
        json!("1.2.3"),
        json!("v2.0.0-beta.1"),
        json!("dev-main"),
        json!("1.x-dev"),
        json!("20260115.0"),
        json!(""),
        json!(null),
    ] {
        assert!(
            rules.validate(&input("version", valid.clone())).await.is_ok(),
            "expected valid version: {valid}"
        );
    }

    assert!(rules.validate(&Map::new()).await.is_ok());

    for invalid in [json!("not-a-version"), json!("^1.0"), json!(123), json!(true)] {
        let errs = field_errors(
            rules.validate(&input("version", invalid.clone())).await,
            "version",
        );
        assert_eq!(
            errs,
            vec![DEFAULT_VERSION_MESSAGE.replace(":attribute", "version")],
            "unexpected errors for {invalid}"
        );
    }
}

#[tokio::test]
async fn semver_rule_enforces_constraint_and_minimum_stability() {
    let rule = SemverRule::new()
        .try_satisfies("^1.2 || ^2.0")
        .unwrap()
        .with_minimum_stability(Stability::Beta);
    let rules = Rules::new().field("version", [Rule::required(), rule.into()]);

    assert!(rules.validate(&input("version", json!("1.5.0"))).await.is_ok());
    assert!(
        rules
            .validate(&input("version", json!("2.0.0-beta1")))
            .await
            .is_ok()
    );
    assert!(
        rules
            .validate(&input("version", json!("2.0.0-RC1")))
            .await
            .is_ok()
    );

    // Fails minimum stability (alpha < beta).
    assert!(
        rules
            .validate(&input("version", json!("1.5.0-alpha1")))
            .await
            .is_err()
    );
    // Fails constraint (< 1.2).
    assert!(rules.validate(&input("version", json!("1.1.9"))).await.is_err());
    // Fails constraint (>= 3.0).
    assert!(rules.validate(&input("version", json!("3.0.0"))).await.is_err());
}

#[test]
fn semver_rule_try_satisfies_rejects_invalid_constraint() {
    let err = SemverRule::new().try_satisfies("~>1.2").unwrap_err();
    assert!(matches!(err, Error::InvalidConstraint { .. }));
}

#[tokio::test]
async fn semver_rule_with_preparsed_constraint_works() {
    let parsed = VersionParser::parse_constraints("~1.4").unwrap();
    let rules = Rules::new().field("version", [Rule::from(SemverRule::new().with_constraint(parsed))]);

    assert!(rules.validate(&input("version", json!("1.9.0"))).await.is_ok());
    assert!(rules.validate(&input("version", json!("2.0.0"))).await.is_err());
}

#[tokio::test]
async fn semver_constraint_rule_validates_constraints() {
    let rules = Rules::new().field("require", [Rule::from(SemverConstraintRule::new())]);

    for valid in [
        json!("^1.2 || ^2.0"),
        json!("~2.5.9|~2.6,>=2.6.2"),
        json!("1.0.0 - 2.0.0"),
        json!("*"),
        json!("dev-main"),
        json!(""),
        json!(null),
    ] {
        assert!(
            rules.validate(&input("require", valid.clone())).await.is_ok(),
            "expected valid constraint: {valid}"
        );
    }

    for invalid in [json!("~>1.2"), json!("^"), json!(">2.0,,<=3.0"), json!(42)] {
        let errs = field_errors(
            rules.validate(&input("require", invalid.clone())).await,
            "require",
        );
        assert_eq!(
            errs,
            vec![DEFAULT_CONSTRAINT_MESSAGE.replace(":attribute", "require")],
            "unexpected errors for {invalid}"
        );
    }
}

#[tokio::test]
async fn custom_messages_replace_attribute() {
    for rule in [
        SemverRule::new().with_message("Bad :attribute.").into(),
        SemverRule::new().with_message("Old.").message("Bad :attribute."),
    ] {
        let rules = Rules::new().field("release", [rule]);
        assert_eq!(
            field_errors(rules.validate(&input("release", json!("nope"))).await, "release"),
            vec!["Bad release."]
        );
    }

    for rule in [
        SemverConstraintRule::new()
            .with_message("Check :attribute.")
            .into(),
        SemverConstraintRule::new()
            .with_message("Old.")
            .message("Check :attribute."),
    ] {
        let rules = Rules::new().field("range", [rule]);
        assert_eq!(
            field_errors(rules.validate(&input("range", json!("~>1.0"))).await, "range"),
            vec!["Check range."]
        );
    }
}

#[derive(Deserialize, Validate)]
struct PackageReleaseForm {
    #[validate(required, SemverRule::new())]
    version: String,
    #[validate(required, SemverConstraintRule::new())]
    php: String,
}

#[tokio::test]
async fn service_provider_sets_default_minimum_stability_and_explicit_rule_overrides() {
    let app = application(Some(SemverServiceProvider::with_config(
        SemverConfig::new().minimum_stability(Stability::Stable),
    )));
    app.boot().await.unwrap();

    let resolved = app.resolve::<SemverConfig>().await;
    assert_eq!(resolved.get_minimum_stability(), Some(Stability::Stable));

    app.scope(async || {
        // Default rule inherits Stable from SemverServiceProvider.
        let stable_form = PackageReleaseForm {
            version: "1.2.3".to_owned(),
            php: "^8.4".to_owned(),
        };
        assert!(stable_form.validate().await.is_ok());

        let beta_form = PackageReleaseForm {
            version: "1.2.3-beta1".to_owned(),
            php: "^8.4".to_owned(),
        };
        assert!(beta_form.validate().await.is_err());

        // Explicit rule minimum_stability overrides container default.
        let override_rules = Rules::new().field(
            "version",
            [Rule::from(
                SemverRule::new().with_minimum_stability(Stability::Alpha),
            )],
        );
        assert!(
            override_rules
                .validate(&input("version", json!("1.2.3-beta1")))
                .await
                .is_ok()
        );
        assert!(
            override_rules
                .validate(&input("version", json!("dev-main")))
                .await
                .is_err()
        );
    })
    .await;
}
