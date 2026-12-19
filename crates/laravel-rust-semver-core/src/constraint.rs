//! Constraint types and version bounds.
//!
//! Provenance: ported from `composer/semver` 3.6.1 (`src/Constraint/*.php`, MIT).

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use crate::error::Error;
use crate::version_compare::{php_loose_string_eq, php_version_compare, php_version_compare_op};

/// The positive infinity version string (`PHP_INT_MAX . '.0.0.0'` on 64-bit PHP).
pub const POSITIVE_INFINITY_VERSION: &str = "9223372036854775807.0.0.0";

/// The lowest possible numeric version bound (`0.0.0.0-dev`).
pub const ZERO_VERSION: &str = "0.0.0.0-dev";

/// Comparison operator used by [`Constraint`] and [`crate::Comparator`].
///
/// Mirrors `Constraint::OP_*` and `Constraint::STR_OP_*` in PHP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Operator {
    /// Equality (`=` or `==`, `Constraint::OP_EQ`).
    Eq,
    /// Strictly less than (`<`, `Constraint::OP_LT`).
    Lt,
    /// Less than or equal (`<=`, `Constraint::OP_LE`).
    Le,
    /// Strictly greater than (`>`, `Constraint::OP_GT`).
    Gt,
    /// Greater than or equal (`>=`, `Constraint::OP_GE`).
    Ge,
    /// Inequality (`!=` or `<>`, `Constraint::OP_NE`).
    Ne,
}

impl Operator {
    /// All operator strings accepted by [`Constraint::new`].
    ///
    /// Mirrors `Constraint::getSupportedOperators()` in PHP.
    #[must_use]
    pub const fn supported_operators() -> &'static [&'static str] {
        &["=", "==", "<", "<=", ">", ">=", "<>", "!="]
    }

    /// Parses an operator string (`=`, `==`, `<`, `<=`, `>`, `>=`, `<>`, `!=`).
    ///
    /// Mirrors `Constraint::__construct` operator validation in PHP.
    pub fn parse(operator: &str) -> Result<Self, Error> {
        match operator {
            "=" | "==" => Ok(Self::Eq),
            "<" => Ok(Self::Lt),
            "<=" => Ok(Self::Le),
            ">" => Ok(Self::Gt),
            ">=" => Ok(Self::Ge),
            "<>" | "!=" => Ok(Self::Ne),
            _ => Err(Error::InvalidOperator {
                operator: operator.to_owned(),
                message: format!(
                    "Invalid operator \"{operator}\" given, expected one of: {}",
                    Self::supported_operators().join(", ")
                ),
            }),
        }
    }

    /// Returns the canonical operator string (`==`, `<`, `<=`, `>`, `>=`, `!=`).
    ///
    /// Mirrors `Constraint::getOperator()` in PHP.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "==",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Ne => "!=",
        }
    }

    /// Returns the integer constant matching PHP's `Constraint::OP_*`.
    ///
    /// Mirrors `Constraint::getOperatorConstant($operator)` in PHP.
    #[must_use]
    pub const fn as_constant(self) -> u8 {
        match self {
            Self::Eq => 0,
            Self::Lt => 1,
            Self::Le => 2,
            Self::Gt => 3,
            Self::Ge => 4,
            Self::Ne => 5,
        }
    }

    pub(crate) const fn strip_equals(self) -> &'static str {
        match self {
            Self::Eq => "",
            Self::Lt | Self::Le => "<",
            Self::Gt | Self::Ge => ">",
            Self::Ne => "!",
        }
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Operator {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Lower or upper bound of a version constraint.
///
/// Mirrors `Composer\Semver\Constraint\Bound` in PHP.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bound {
    version: String,
    inclusive: bool,
}

impl Bound {
    /// Creates a new version bound (`Bound::__construct` in PHP).
    #[must_use]
    pub fn new(version: impl Into<String>, inclusive: bool) -> Self {
        Self {
            version: version.into(),
            inclusive,
        }
    }

    /// Returns the bound's version string (`Bound::getVersion` in PHP).
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Returns whether this bound is inclusive (`Bound::isInclusive` in PHP).
    #[must_use]
    pub const fn is_inclusive(&self) -> bool {
        self.inclusive
    }

    /// Returns `true` if this bound is the zero bound `0.0.0.0-dev [inclusive]`
    /// (`Bound::isZero` in PHP).
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.version == ZERO_VERSION && self.inclusive
    }

    /// Returns `true` if this bound is positive infinity (`Bound::isPositiveInfinity` in PHP).
    #[must_use]
    pub fn is_positive_infinity(&self) -> bool {
        self.version == POSITIVE_INFINITY_VERSION && !self.inclusive
    }

    /// Returns the zero bound `0.0.0.0-dev [inclusive]` (`Bound::zero` in PHP).
    #[must_use]
    pub fn zero() -> Self {
        Self::new(ZERO_VERSION, true)
    }

    /// Returns the positive infinity bound (`Bound::positiveInfinity` in PHP).
    #[must_use]
    pub fn positive_infinity() -> Self {
        Self::new(POSITIVE_INFINITY_VERSION, false)
    }

    /// Compares this bound to another using `<` or `>` (`Bound::compareTo` in PHP).
    ///
    /// Returns [`Error::InvalidOperator`] if `operator` is not `<` or `>`.
    pub fn compare_to(&self, other: &Self, operator: &str) -> Result<bool, Error> {
        if operator != "<" && operator != ">" {
            return Err(Error::InvalidOperator {
                operator: operator.to_owned(),
                message: "Does not support any other operator other than > or <.".to_owned(),
            });
        }

        // PHP's `$this == $other`: the same inclusivity and loosely equal versions, so `"1"` and
        // `"1.0"` are the same bound.
        if self.inclusive == other.inclusive && php_loose_string_eq(&self.version, &other.version) {
            return Ok(false);
        }

        let cmp = php_version_compare(&self.version, &other.version);
        if cmp != Ordering::Equal {
            let expected = if operator == ">" {
                Ordering::Greater
            } else {
                Ordering::Less
            };
            return Ok(cmp == expected);
        }

        Ok(if operator == ">" {
            other.inclusive
        } else {
            !other.inclusive
        })
    }
}

impl fmt::Display for Bound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}]",
            self.version,
            if self.inclusive { "inclusive" } else { "exclusive" }
        )
    }
}

/// A single operator + version constraint (`Composer\Semver\Constraint\Constraint` in PHP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constraint {
    operator: Operator,
    version: String,
    pretty_string: Option<String>,
}

impl Constraint {
    /// Creates a new constraint from an operator string and version string
    /// (`Constraint::__construct` in PHP).
    pub fn new(operator: &str, version: impl Into<String>) -> Result<Self, Error> {
        let op = Operator::parse(operator)?;
        Ok(Self::from_operator(op, version))
    }

    /// Creates a new constraint from a typed [`Operator`] and version string.
    #[must_use]
    pub fn from_operator(operator: Operator, version: impl Into<String>) -> Self {
        Self {
            operator,
            version: version.into(),
            pretty_string: None,
        }
    }

    /// Returns all supported operator strings (`Constraint::getSupportedOperators` in PHP).
    #[must_use]
    pub const fn supported_operators() -> &'static [&'static str] {
        Operator::supported_operators()
    }

    /// Returns the numeric operator constant for an operator string
    /// (`Constraint::getOperatorConstant` in PHP).
    pub fn operator_constant(operator: &str) -> Result<u8, Error> {
        Ok(Operator::parse(operator)?.as_constant())
    }

    /// Returns the canonical operator (`Constraint::getOperator` in PHP).
    #[must_use]
    pub const fn operator(&self) -> Operator {
        self.operator
    }

    /// Returns the canonical operator string (`==`, `<`, `<=`, `>`, `>=`, `!=`).
    #[must_use]
    pub const fn operator_str(&self) -> &'static str {
        self.operator.as_str()
    }

    /// Returns the version string (`Constraint::getVersion` in PHP).
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Sets the pretty display string (`Constraint::setPrettyString` in PHP).
    pub fn set_pretty_string(&mut self, pretty: Option<String>) {
        self.pretty_string = pretty;
    }

    /// Returns the pretty string if non-empty, otherwise the canonical string
    /// (`Constraint::getPrettyString` in PHP).
    #[must_use]
    pub fn pretty_string(&self) -> String {
        match &self.pretty_string {
            Some(s) if !s.is_empty() && s != "0" => s.clone(),
            _ => self.to_string(),
        }
    }

    /// Compares two version strings with Composer branch handling
    /// (`Constraint::versionCompare` in PHP).
    pub fn version_compare(a: &str, b: &str, operator: &str, compare_branches: bool) -> Result<bool, Error> {
        let op = Operator::parse(operator)?;
        let a_is_branch = a.starts_with("dev-");
        let b_is_branch = b.starts_with("dev-");

        // PHP tests the operator as it is written: `<>` is not `!=`, and `=` is not `==`.
        if operator == "!=" && (a_is_branch || b_is_branch) {
            return Ok(a != b);
        }
        if a_is_branch && b_is_branch {
            return Ok(operator == "==" && a == b);
        }
        if !compare_branches && (a_is_branch || b_is_branch) {
            return Ok(false);
        }

        Ok(php_version_compare_op(a, b, op))
    }

    /// Compares two version strings using a typed [`Operator`], as PHP's constraint matching
    /// passes it: `Operator::Eq` is `==` and [`Operator::Ne`] is `!=`.
    #[must_use]
    pub fn version_compare_op(a: &str, b: &str, op: Operator, compare_branches: bool) -> bool {
        let a_is_branch = a.starts_with("dev-");
        let b_is_branch = b.starts_with("dev-");

        if op == Operator::Ne && (a_is_branch || b_is_branch) {
            return a != b;
        }

        if a_is_branch && b_is_branch {
            return op == Operator::Eq && a == b;
        }

        if !compare_branches && (a_is_branch || b_is_branch) {
            return false;
        }

        php_version_compare_op(a, b, op)
    }

    /// Checks whether this constraint intersects with another [`Constraint`]
    /// (`Constraint::matchSpecific` in PHP).
    #[must_use]
    pub fn match_specific(&self, provider: &Self, compare_branches: bool) -> bool {
        let no_equal_op = self.operator.strip_equals();
        let provider_no_equal_op = provider.operator.strip_equals();

        let is_equal_op = self.operator == Operator::Eq;
        let is_non_equal_op = self.operator == Operator::Ne;
        let is_provider_equal_op = provider.operator == Operator::Eq;
        let is_provider_non_equal_op = provider.operator == Operator::Ne;

        if is_non_equal_op || is_provider_non_equal_op {
            if is_non_equal_op
                && !is_provider_non_equal_op
                && !is_provider_equal_op
                && provider.version.starts_with("dev-")
            {
                return false;
            }
            if is_provider_non_equal_op
                && !is_non_equal_op
                && !is_equal_op
                && self.version.starts_with("dev-")
            {
                return false;
            }
            if !is_equal_op && !is_provider_equal_op {
                return true;
            }
            return Self::version_compare_op(
                &provider.version,
                &self.version,
                Operator::Ne,
                compare_branches,
            );
        }

        if self.operator != Operator::Eq && no_equal_op == provider_no_equal_op {
            return !(self.version.starts_with("dev-") || provider.version.starts_with("dev-"));
        }

        let (version1, version2, op) = if is_equal_op {
            (&self.version, &provider.version, provider.operator)
        } else {
            (&provider.version, &self.version, self.operator)
        };

        if Self::version_compare_op(version1, version2, op, compare_branches) {
            return !(provider.operator.as_str() == provider_no_equal_op
                && self.operator.as_str() != no_equal_op
                && php_version_compare_op(&provider.version, &self.version, Operator::Eq));
        }

        false
    }

    /// Checks whether this constraint intersects with any [`VersionConstraint`]
    /// (`Constraint::matches` in PHP).
    #[must_use]
    pub fn matches(&self, provider: &VersionConstraint) -> bool {
        match provider {
            VersionConstraint::Single(other) => self.match_specific(other, false),
            other => other.matches(&VersionConstraint::Single(self.clone())),
        }
    }

    /// Emits the PHP expression string produced by `Constraint::compile($otherOperator)`.
    ///
    /// Returns the expression string only; this crate never evaluates generated PHP code.
    #[must_use]
    pub fn compile(&self, other_operator: Operator) -> String {
        let exported = php_var_export_str(&self.version);

        if self.version.starts_with("dev-") {
            return match self.operator {
                Operator::Eq => match other_operator {
                    Operator::Eq => format!("$b && $v === {exported}"),
                    Operator::Ne => format!("!$b || $v !== {exported}"),
                    _ => "false".to_owned(),
                },
                Operator::Ne => match other_operator {
                    Operator::Eq => format!("!$b || $v !== {exported}"),
                    Operator::Ne => "true".to_owned(),
                    _ => "!$b".to_owned(),
                },
                _ => "false".to_owned(),
            };
        }

        if self.operator == Operator::Eq {
            return match other_operator {
                Operator::Eq => format!(r"\version_compare($v, {exported}, '==')"),
                Operator::Ne => format!(r"$b || \version_compare($v, {exported}, '!=')"),
                other => format!(r"!$b && \version_compare({exported}, $v, '{}')", other.as_str()),
            };
        }

        if self.operator == Operator::Ne {
            return match other_operator {
                Operator::Eq => {
                    format!(r"$b || (!$b && \version_compare($v, {exported}, '!='))")
                }
                Operator::Ne => "true".to_owned(),
                _ => "!$b".to_owned(),
            };
        }

        if matches!(self.operator, Operator::Lt | Operator::Le) {
            if matches!(other_operator, Operator::Lt | Operator::Le) {
                return "!$b".to_owned();
            }
        } else if matches!(other_operator, Operator::Gt | Operator::Ge) {
            return "!$b".to_owned();
        }

        if other_operator == Operator::Ne {
            return "true".to_owned();
        }

        let code_comparison = format!(r"\version_compare($v, {exported}, '{}')", self.operator.as_str());
        if (self.operator == Operator::Le && other_operator == Operator::Gt)
            || (self.operator == Operator::Ge && other_operator == Operator::Lt)
        {
            return format!(r"!$b && \version_compare($v, {exported}, '!=') && {code_comparison}");
        }

        format!("!$b && {code_comparison}")
    }

    /// Returns the lower bound of this constraint (`Constraint::getLowerBound` in PHP).
    #[must_use]
    pub fn lower_bound(&self) -> Bound {
        self.extract_bounds().0
    }

    /// Returns the upper bound of this constraint (`Constraint::getUpperBound` in PHP).
    #[must_use]
    pub fn upper_bound(&self) -> Bound {
        self.extract_bounds().1
    }

    fn extract_bounds(&self) -> (Bound, Bound) {
        if self.version.starts_with("dev-") {
            return (Bound::zero(), Bound::positive_infinity());
        }

        match self.operator {
            Operator::Eq => (
                Bound::new(self.version.clone(), true),
                Bound::new(self.version.clone(), true),
            ),
            Operator::Lt => (Bound::zero(), Bound::new(self.version.clone(), false)),
            Operator::Le => (Bound::zero(), Bound::new(self.version.clone(), true)),
            Operator::Gt => (
                Bound::new(self.version.clone(), false),
                Bound::positive_infinity(),
            ),
            Operator::Ge => (Bound::new(self.version.clone(), true), Bound::positive_infinity()),
            Operator::Ne => (Bound::zero(), Bound::positive_infinity()),
        }
    }
}

impl fmt::Display for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.operator.as_str(), self.version)
    }
}

/// A conjunctive (AND) or disjunctive (OR) set of constraints
/// (`Composer\Semver\Constraint\MultiConstraint` in PHP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiConstraint {
    constraints: Vec<VersionConstraint>,
    conjunctive: bool,
    pretty_string: Option<String>,
}

impl MultiConstraint {
    /// Creates a new `MultiConstraint` (`MultiConstraint::__construct` in PHP).
    ///
    /// Returns [`Error::InvalidMultiConstraint`] if fewer than 2 constraints are provided.
    pub fn new(constraints: Vec<VersionConstraint>, conjunctive: bool) -> Result<Self, Error> {
        if constraints.len() < 2 {
            return Err(Error::InvalidMultiConstraint {
                message: "Must provide at least two constraints for a MultiConstraint. Use the regular Constraint class for one constraint only or MatchAllConstraint for none. You may use MultiConstraint::create() which optimizes and handles those cases automatically.".to_owned(),
            });
        }
        Ok(Self {
            constraints,
            conjunctive,
            pretty_string: None,
        })
    }

    /// Creates an optimized constraint from zero or more sub-constraints
    /// (`MultiConstraint::create` in PHP).
    ///
    /// Returns [`MatchAllConstraint`] for an empty slice, the sole constraint for a
    /// single element, and collapses contiguous disjunctive `[>= A < B] || [>= B < C]`
    /// ranges into `[>= A < C]`.
    #[must_use]
    pub fn create(mut constraints: Vec<VersionConstraint>, conjunctive: bool) -> VersionConstraint {
        if constraints.is_empty() {
            return VersionConstraint::MatchAll(MatchAllConstraint::new());
        }
        if constraints.len() == 1 {
            return constraints.remove(0);
        }

        let (mut constraints, conjunctive) = match Self::optimize_constraints(&constraints, conjunctive) {
            Some((mut optimized, opt_conj)) => {
                if optimized.len() == 1 {
                    return optimized.remove(0);
                }
                (optimized, opt_conj)
            }
            None => (constraints, conjunctive),
        };

        if constraints.len() == 1 {
            return constraints.remove(0);
        }

        VersionConstraint::Multi(Self {
            constraints,
            conjunctive,
            pretty_string: None,
        })
    }

    pub(crate) fn from_checked(constraints: Vec<VersionConstraint>, conjunctive: bool) -> Self {
        Self {
            constraints,
            conjunctive,
            pretty_string: None,
        }
    }

    fn optimize_constraints(
        constraints: &[VersionConstraint],
        conjunctive: bool,
    ) -> Option<(Vec<VersionConstraint>, bool)> {
        if conjunctive {
            return None;
        }

        let mut left = constraints.first()?.clone();
        let mut merged = Vec::new();
        let mut optimized = false;

        for right in &constraints[1..] {
            if let (VersionConstraint::Multi(l), VersionConstraint::Multi(r)) = (&left, right)
                && l.conjunctive
                && r.conjunctive
                && l.constraints.len() == 2
                && r.constraints.len() == 2
            {
                let l0 = l.constraints[0].to_string();
                let l1 = l.constraints[1].to_string();
                let r0 = r.constraints[0].to_string();
                let r1 = r.constraints[1].to_string();

                if l0.starts_with(">=")
                    && l1.starts_with('<')
                    && r0.starts_with(">=")
                    && r1.starts_with('<')
                    && l1.get(2..) == r0.get(3..)
                {
                    optimized = true;
                    left = VersionConstraint::Multi(Self {
                        constraints: vec![l.constraints[0].clone(), r.constraints[1].clone()],
                        conjunctive: true,
                        pretty_string: None,
                    });
                    continue;
                }
            }

            merged.push(left);
            left = right.clone();
        }

        if optimized {
            merged.push(left);
            Some((merged, false))
        } else {
            None
        }
    }

    /// Returns the child constraints (`MultiConstraint::getConstraints` in PHP).
    #[must_use]
    pub fn constraints(&self) -> &[VersionConstraint] {
        &self.constraints
    }

    /// Returns `true` if this group is conjunctive (AND) (`MultiConstraint::isConjunctive` in PHP).
    #[must_use]
    pub const fn is_conjunctive(&self) -> bool {
        self.conjunctive
    }

    /// Returns `true` if this group is disjunctive (OR) (`MultiConstraint::isDisjunctive` in PHP).
    #[must_use]
    pub const fn is_disjunctive(&self) -> bool {
        !self.conjunctive
    }

    /// Sets the pretty string (`MultiConstraint::setPrettyString` in PHP).
    pub fn set_pretty_string(&mut self, pretty: Option<String>) {
        self.pretty_string = pretty;
    }

    /// Returns the pretty string if non-empty, otherwise the canonical string
    /// (`MultiConstraint::getPrettyString` in PHP).
    #[must_use]
    pub fn pretty_string(&self) -> String {
        match &self.pretty_string {
            Some(s) if !s.is_empty() && s != "0" => s.clone(),
            _ => self.to_string(),
        }
    }

    /// Checks whether this constraint intersects with `provider`
    /// (`MultiConstraint::matches` in PHP).
    #[must_use]
    pub fn matches(&self, provider: &VersionConstraint) -> bool {
        if !self.conjunctive {
            return self.constraints.iter().any(|c| provider.matches(c));
        }

        if let VersionConstraint::Multi(other) = provider
            && other.is_disjunctive()
        {
            return other.matches(&VersionConstraint::Multi(self.clone()));
        }

        self.constraints.iter().all(|c| provider.matches(c))
    }

    /// Emits the PHP expression string produced by `MultiConstraint::compile($otherOperator)`.
    ///
    /// Returns the expression string only; this crate never evaluates generated PHP code.
    #[must_use]
    pub fn compile(&self, other_operator: Operator) -> String {
        let mut parts = Vec::with_capacity(self.constraints.len());
        for constraint in &self.constraints {
            let code = constraint.compile(other_operator);
            if code == "true" {
                if !self.conjunctive {
                    return "true".to_owned();
                }
            } else if code == "false" {
                if self.conjunctive {
                    return "false".to_owned();
                }
            } else {
                parts.push(format!("({code})"));
            }
        }

        if parts.is_empty() {
            return if self.conjunctive {
                "true".to_owned()
            } else {
                "false".to_owned()
            };
        }

        parts.join(if self.conjunctive { "&&" } else { "||" })
    }

    /// Returns the lower bound of this multi-constraint (`MultiConstraint::getLowerBound` in PHP).
    #[must_use]
    pub fn lower_bound(&self) -> Bound {
        self.extract_bounds().0
    }

    /// Returns the upper bound of this multi-constraint (`MultiConstraint::getUpperBound` in PHP).
    #[must_use]
    pub fn upper_bound(&self) -> Bound {
        self.extract_bounds().1
    }

    fn extract_bounds(&self) -> (Bound, Bound) {
        let mut lower: Option<Bound> = None;
        let mut upper: Option<Bound> = None;

        for constraint in &self.constraints {
            let c_lower = constraint.lower_bound();
            let c_upper = constraint.upper_bound();

            match (&mut lower, &mut upper) {
                (None, _) | (_, None) => {
                    lower = Some(c_lower);
                    upper = Some(c_upper);
                }
                (Some(cur_lower), Some(cur_upper)) => {
                    let op = if self.is_conjunctive() { ">" } else { "<" };
                    if c_lower.compare_to(cur_lower, op).unwrap_or(false) {
                        *cur_lower = c_lower;
                    }

                    let cmp = php_version_compare(c_upper.version(), cur_upper.version());
                    if cmp == Ordering::Equal {
                        if c_upper.is_inclusive() == self.is_disjunctive() {
                            *cur_upper = c_upper;
                        }
                    } else if cmp
                        == (if self.is_conjunctive() {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        })
                    {
                        *cur_upper = c_upper;
                    }
                }
            }
        }

        (
            lower.unwrap_or_else(Bound::zero),
            upper.unwrap_or_else(Bound::positive_infinity),
        )
    }
}

impl fmt::Display for MultiConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        let sep = if self.conjunctive { " " } else { " || " };
        for (i, c) in self.constraints.iter().enumerate() {
            if i > 0 {
                f.write_str(sep)?;
            }
            write!(f, "{c}")?;
        }
        f.write_str("]")
    }
}

/// Constraint that matches every version (`Composer\Semver\Constraint\MatchAllConstraint` in PHP).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchAllConstraint {
    pretty_string: Option<String>,
}

impl MatchAllConstraint {
    /// Creates a new `MatchAllConstraint`.
    #[must_use]
    pub const fn new() -> Self {
        Self { pretty_string: None }
    }

    /// Always returns `true` (`MatchAllConstraint::matches` in PHP).
    #[must_use]
    pub const fn matches(&self, _provider: &VersionConstraint) -> bool {
        true
    }

    /// Emits `"true"` (`MatchAllConstraint::compile` in PHP).
    #[must_use]
    pub fn compile(&self, _other_operator: Operator) -> String {
        "true".to_owned()
    }

    /// Sets the pretty display string (`MatchAllConstraint::setPrettyString` in PHP).
    pub fn set_pretty_string(&mut self, pretty: Option<String>) {
        self.pretty_string = pretty;
    }

    /// Returns the pretty string if non-empty, otherwise `*`
    /// (`MatchAllConstraint::getPrettyString` in PHP).
    #[must_use]
    pub fn pretty_string(&self) -> String {
        match &self.pretty_string {
            Some(s) if !s.is_empty() && s != "0" => s.clone(),
            _ => self.to_string(),
        }
    }

    /// Returns [`Bound::zero`] (`MatchAllConstraint::getLowerBound` in PHP).
    #[must_use]
    pub fn lower_bound(&self) -> Bound {
        Bound::zero()
    }

    /// Returns [`Bound::positive_infinity`] (`MatchAllConstraint::getUpperBound` in PHP).
    #[must_use]
    pub fn upper_bound(&self) -> Bound {
        Bound::positive_infinity()
    }
}

impl fmt::Display for MatchAllConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("*")
    }
}

/// Constraint that matches no version (`Composer\Semver\Constraint\MatchNoneConstraint` in PHP).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchNoneConstraint {
    pretty_string: Option<String>,
}

impl MatchNoneConstraint {
    /// Creates a new `MatchNoneConstraint`.
    #[must_use]
    pub const fn new() -> Self {
        Self { pretty_string: None }
    }

    /// Always returns `false` (`MatchNoneConstraint::matches` in PHP).
    #[must_use]
    pub const fn matches(&self, _provider: &VersionConstraint) -> bool {
        false
    }

    /// Emits `"false"` (`MatchNoneConstraint::compile` in PHP).
    #[must_use]
    pub fn compile(&self, _other_operator: Operator) -> String {
        "false".to_owned()
    }

    /// Sets the pretty display string (`MatchNoneConstraint::setPrettyString` in PHP).
    pub fn set_pretty_string(&mut self, pretty: Option<String>) {
        self.pretty_string = pretty;
    }

    /// Returns the pretty string if non-empty, otherwise `[]`
    /// (`MatchNoneConstraint::getPrettyString` in PHP).
    #[must_use]
    pub fn pretty_string(&self) -> String {
        match &self.pretty_string {
            Some(s) if !s.is_empty() && s != "0" => s.clone(),
            _ => self.to_string(),
        }
    }

    /// Returns `0.0.0.0-dev [exclusive]` (`MatchNoneConstraint::getLowerBound` in PHP).
    #[must_use]
    pub fn lower_bound(&self) -> Bound {
        Bound::new(ZERO_VERSION, false)
    }

    /// Returns `0.0.0.0-dev [exclusive]` (`MatchNoneConstraint::getUpperBound` in PHP).
    #[must_use]
    pub fn upper_bound(&self) -> Bound {
        Bound::new(ZERO_VERSION, false)
    }
}

impl fmt::Display for MatchNoneConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[]")
    }
}

/// Sum type over all Composer version constraints (`ConstraintInterface` in PHP).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum VersionConstraint {
    /// A single operator + version constraint ([`Constraint`]).
    Single(Constraint),
    /// A conjunctive or disjunctive group ([`MultiConstraint`]).
    Multi(MultiConstraint),
    /// Matches every version ([`MatchAllConstraint`]).
    MatchAll(MatchAllConstraint),
    /// Matches no version ([`MatchNoneConstraint`]).
    MatchNone(MatchNoneConstraint),
}

impl VersionConstraint {
    /// Checks whether this constraint intersects with `provider`
    /// (`ConstraintInterface::matches` in PHP).
    #[must_use]
    pub fn matches(&self, provider: &Self) -> bool {
        match self {
            Self::Single(c) => c.matches(provider),
            Self::Multi(m) => m.matches(provider),
            Self::MatchAll(a) => a.matches(provider),
            Self::MatchNone(n) => n.matches(provider),
        }
    }

    /// Emits the PHP expression string produced by `ConstraintInterface::compile($otherOperator)`.
    ///
    /// Returns the expression string only; this crate never evaluates generated PHP code.
    #[must_use]
    pub fn compile(&self, other_operator: Operator) -> String {
        match self {
            Self::Single(c) => c.compile(other_operator),
            Self::Multi(m) => m.compile(other_operator),
            Self::MatchAll(a) => a.compile(other_operator),
            Self::MatchNone(n) => n.compile(other_operator),
        }
    }

    /// Returns the lower bound (`ConstraintInterface::getLowerBound` in PHP).
    #[must_use]
    pub fn lower_bound(&self) -> Bound {
        match self {
            Self::Single(c) => c.lower_bound(),
            Self::Multi(m) => m.lower_bound(),
            Self::MatchAll(a) => a.lower_bound(),
            Self::MatchNone(n) => n.lower_bound(),
        }
    }

    /// Returns the upper bound (`ConstraintInterface::getUpperBound` in PHP).
    #[must_use]
    pub fn upper_bound(&self) -> Bound {
        match self {
            Self::Single(c) => c.upper_bound(),
            Self::Multi(m) => m.upper_bound(),
            Self::MatchAll(a) => a.upper_bound(),
            Self::MatchNone(n) => n.upper_bound(),
        }
    }

    /// Sets the pretty display string (`ConstraintInterface::setPrettyString` in PHP).
    pub fn set_pretty_string(&mut self, pretty: Option<String>) {
        match self {
            Self::Single(c) => c.set_pretty_string(pretty),
            Self::Multi(m) => m.set_pretty_string(pretty),
            Self::MatchAll(a) => a.set_pretty_string(pretty),
            Self::MatchNone(n) => n.set_pretty_string(pretty),
        }
    }

    /// Returns the pretty display string (`ConstraintInterface::getPrettyString` in PHP).
    #[must_use]
    pub fn pretty_string(&self) -> String {
        match self {
            Self::Single(c) => c.pretty_string(),
            Self::Multi(m) => m.pretty_string(),
            Self::MatchAll(a) => a.pretty_string(),
            Self::MatchNone(n) => n.pretty_string(),
        }
    }
}

impl fmt::Display for VersionConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Single(c) => fmt::Display::fmt(c, f),
            Self::Multi(m) => fmt::Display::fmt(m, f),
            Self::MatchAll(a) => fmt::Display::fmt(a, f),
            Self::MatchNone(n) => fmt::Display::fmt(n, f),
        }
    }
}

impl From<Constraint> for VersionConstraint {
    fn from(value: Constraint) -> Self {
        Self::Single(value)
    }
}

impl From<MultiConstraint> for VersionConstraint {
    fn from(value: MultiConstraint) -> Self {
        Self::Multi(value)
    }
}

impl From<MatchAllConstraint> for VersionConstraint {
    fn from(value: MatchAllConstraint) -> Self {
        Self::MatchAll(value)
    }
}

impl From<MatchNoneConstraint> for VersionConstraint {
    fn from(value: MatchNoneConstraint) -> Self {
        Self::MatchNone(value)
    }
}

fn php_var_export_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '\'' => out.push_str(r"\'"),
            '\0' => out.push_str(r#"' . "\0" . '"#),
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}
