//! Laravel validation rules for semantic versions and Composer version constraints.

use laravel::{
    context::Context,
    validation::{Field, Rule, RuleError, ValidationRule},
};
use laravel_rust_semver_core::{Constraint, Error, Operator, Stability, VersionConstraint, VersionParser};

use crate::config::{SemverConfig, stability_meets_minimum};

/// Default validation error template for [`SemverRule`].
///
/// Laravel replaces `:attribute` with the field label.
pub const DEFAULT_VERSION_MESSAGE: &str = "The :attribute must be a valid semantic version.";

/// Default validation error template for [`SemverConstraintRule`].
///
/// Laravel replaces `:attribute` with the field label.
pub const DEFAULT_CONSTRAINT_MESSAGE: &str = "The :attribute must be a valid version constraint.";

/// Validates that a field contains a valid Composer semantic version string
/// (`VersionParser::isValid` in PHP), optionally matching a version constraint and minimum
/// stability.
///
/// Pair it with `Rule::required()` for mandatory fields; absent, `null`, or empty string values
/// pass so optional fields work like Laravel's built-in rules.
///
/// ```
/// use laravel::validation::{Rule, Rules};
/// use laravel_rust_semver::{SemverRule, Stability};
///
/// let rule = SemverRule::new()
///     .try_satisfies("^1.0 || ^2.0")
///     .expect("valid constraint")
///     .with_minimum_stability(Stability::Stable);
/// let rules = Rules::new().field("version", [Rule::required(), rule.into()]);
/// # let _ = rules;
/// ```
#[derive(Debug, Clone, Default)]
pub struct SemverRule {
    constraint: Option<VersionConstraint>,
    minimum_stability: Option<Stability>,
    message: Option<String>,
}

impl SemverRule {
    /// Creates a rule accepting any version string that [`VersionParser::is_valid`] accepts.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            constraint: None,
            minimum_stability: None,
            message: None,
        }
    }

    /// Requires the validated version to satisfy a pre-parsed [`VersionConstraint`].
    #[must_use]
    pub fn with_constraint(mut self, constraint: VersionConstraint) -> Self {
        self.constraint = Some(constraint);
        self
    }

    /// Parses `constraints` with [`VersionParser::parse_constraints`] and requires validated
    /// versions to satisfy it (`Semver::satisfies` in PHP).
    pub fn try_satisfies(mut self, constraints: &str) -> Result<Self, Error> {
        self.constraint = Some(VersionParser::parse_constraints(constraints)?);
        Ok(self)
    }

    /// Requires validated versions to have at least `stability`
    /// (`Stable` > `Rc` > `Beta` > `Alpha` > `Dev`).
    ///
    /// Overrides any default configured on [`crate::SemverServiceProvider`].
    #[must_use]
    pub const fn with_minimum_stability(mut self, stability: Stability) -> Self {
        self.minimum_stability = Some(stability);
        self
    }

    /// Sets a custom validation error message template and keeps the builder.
    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Sets a custom validation error message template and converts into a Laravel [`Rule`].
    #[must_use]
    pub fn message(self, message: impl Into<String>) -> Rule {
        Rule::from(self).message(message)
    }

    async fn effective_minimum_stability(&self) -> Option<Stability> {
        if let Some(stability) = self.minimum_stability {
            return Some(stability);
        }
        if Context::current().is_some()
            && let Ok(config) = laravel::resolve::<SemverConfig>().await
        {
            return config.get_minimum_stability();
        }
        None
    }

    async fn accepts(&self, value: &str) -> bool {
        let Ok(normalized) = VersionParser::normalize(value) else {
            return false;
        };

        if let Some(minimum) = self.effective_minimum_stability().await {
            let stability = VersionParser::parse_stability(value);
            if !stability_meets_minimum(stability, minimum) {
                return false;
            }
        }

        if let Some(constraint) = &self.constraint {
            let provider = VersionConstraint::Single(Constraint::from_operator(Operator::Eq, normalized));
            if !constraint.matches(&provider) {
                return false;
            }
        }

        true
    }
}

impl ValidationRule for SemverRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.filter(|value| !value.is_null()) else {
            return Ok(());
        };

        if let Some(text) = value.as_str()
            && (text.is_empty() || self.accepts(text).await)
        {
            return Ok(());
        }

        Err(field.reject(self.message.as_deref().unwrap_or(DEFAULT_VERSION_MESSAGE)))
    }
}

impl From<SemverRule> for Rule {
    fn from(rule: SemverRule) -> Self {
        Self::custom(rule)
    }
}

/// Validates that a field contains a valid Composer version constraint expression
/// (`VersionParser::parseConstraints` in PHP).
///
/// Pair it with `Rule::required()` for mandatory fields; absent, `null`, or empty string values
/// pass so optional fields work like Laravel's built-in rules.
///
/// ```
/// use laravel::validation::{Rule, Rules};
/// use laravel_rust_semver::SemverConstraintRule;
///
/// let rules = Rules::new().field("require", [Rule::required(), SemverConstraintRule::new().into()]);
/// # let _ = rules;
/// ```
#[derive(Debug, Clone, Default)]
pub struct SemverConstraintRule {
    message: Option<String>,
}

impl SemverConstraintRule {
    /// Creates a rule accepting any constraint expression parsed by
    /// [`VersionParser::parse_constraints`].
    #[must_use]
    pub const fn new() -> Self {
        Self { message: None }
    }

    /// Sets a custom validation error message template and keeps the builder.
    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Sets a custom validation error message template and converts into a Laravel [`Rule`].
    #[must_use]
    pub fn message(self, message: impl Into<String>) -> Rule {
        Rule::from(self).message(message)
    }
}

impl ValidationRule for SemverConstraintRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.filter(|value| !value.is_null()) else {
            return Ok(());
        };

        if let Some(text) = value.as_str()
            && (text.is_empty() || VersionParser::parse_constraints(text).is_ok())
        {
            return Ok(());
        }

        Err(field.reject(self.message.as_deref().unwrap_or(DEFAULT_CONSTRAINT_MESSAGE)))
    }
}

impl From<SemverConstraintRule> for Rule {
    fn from(rule: SemverConstraintRule) -> Self {
        Self::custom(rule)
    }
}
