//! Interval representation, compaction, subset checks, and intersection tests.
//!
//! Provenance: ported from `composer/semver` 3.6.1 (`src/Interval.php` and `src/Intervals.php`, MIT).

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::constraint::{
    Constraint, MatchAllConstraint, MatchNoneConstraint, MultiConstraint, Operator,
    POSITIVE_INFINITY_VERSION, VersionConstraint, ZERO_VERSION,
};
use crate::version_compare::{php_version_compare, php_version_compare_op};

/// A single numeric version interval defined by a start and end [`Constraint`].
///
/// Mirrors `Composer\Semver\Interval` in PHP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interval {
    start: Constraint,
    end: Constraint,
}

impl Interval {
    /// Creates an interval from its `start` and `end` constraints (`Interval::__construct` in PHP).
    #[must_use]
    pub const fn new(start: Constraint, end: Constraint) -> Self {
        Self { start, end }
    }

    /// Returns the lower-bound constraint (`Interval::getStart` in PHP).
    #[must_use]
    pub const fn start(&self) -> &Constraint {
        &self.start
    }

    /// Returns the upper-bound constraint (`Interval::getEnd` in PHP).
    #[must_use]
    pub const fn end(&self) -> &Constraint {
        &self.end
    }

    /// Returns the zero start constraint `>= 0.0.0.0-dev` (`Interval::fromZero` in PHP).
    #[must_use]
    pub fn from_zero() -> Constraint {
        Constraint::from_operator(Operator::Ge, ZERO_VERSION)
    }

    /// Returns the positive infinity end constraint `< 9223372036854775807.0.0.0`
    /// (`Interval::untilPositiveInfinity` in PHP).
    #[must_use]
    pub fn until_positive_infinity() -> Constraint {
        Constraint::from_operator(Operator::Lt, POSITIVE_INFINITY_VERSION)
    }

    /// Returns an interval covering all numeric versions (`Interval::any` in PHP).
    #[must_use]
    pub fn any() -> Self {
        Self::new(Self::from_zero(), Self::until_positive_infinity())
    }

    /// Returns a [`BranchSet`] matching all `dev-*` branches (`Interval::anyDev` in PHP).
    #[must_use]
    pub const fn any_dev() -> BranchSet {
        BranchSet {
            names: Vec::new(),
            exclude: true,
        }
    }

    /// Returns a [`BranchSet`] matching no `dev-*` branches (`Interval::noDev` in PHP).
    #[must_use]
    pub const fn no_dev() -> BranchSet {
        BranchSet {
            names: Vec::new(),
            exclude: false,
        }
    }
}

/// Set of `dev-*` branches matched or excluded by a constraint.
///
/// Mirrors PHP's `array{'names': string[], 'exclude': bool}` returned by `Intervals::get`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchSet {
    names: Vec<String>,
    exclude: bool,
}

impl BranchSet {
    /// Creates a new `BranchSet`.
    #[must_use]
    pub const fn new(names: Vec<String>, exclude: bool) -> Self {
        Self { names, exclude }
    }

    /// Returns the branch names included or excluded (`$branches['names']` in PHP).
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Returns `true` if `names` is an exclusion list (matching all other `dev-*` branches)
    /// (`$branches['exclude']` in PHP).
    #[must_use]
    pub const fn is_exclude(&self) -> bool {
        self.exclude
    }
}

/// Normalized numeric intervals and `dev-*` branch set for a constraint.
///
/// Mirrors the return array of `Intervals::get($constraint)` in PHP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalSet {
    numeric: Vec<Interval>,
    branches: BranchSet,
}

impl IntervalSet {
    /// Returns the sorted, non-overlapping numeric intervals (`$result['numeric']` in PHP).
    #[must_use]
    pub fn numeric(&self) -> &[Interval] {
        &self.numeric
    }

    /// Returns the matched/excluded `dev-*` branch set (`$result['branches']` in PHP).
    #[must_use]
    pub const fn branches(&self) -> &BranchSet {
        &self.branches
    }
}

/// Computes version intervals, constraint compaction, subset checks, and intersections.
///
/// Mirrors `Composer\Semver\Intervals` in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct Intervals;

impl Intervals {
    /// Clears any internal memoization cache (`Intervals::clear` in PHP).
    ///
    /// This Rust port evaluates intervals directly without unbounded global caches, so
    /// `clear` is a safe no-op kept for API parity.
    pub fn clear() {}

    /// Checks whether `candidate` is a subset of `constraint` (`Intervals::isSubsetOf` in PHP).
    #[must_use]
    pub fn is_subset_of(candidate: &VersionConstraint, constraint: &VersionConstraint) -> bool {
        if matches!(constraint, VersionConstraint::MatchAll(_)) {
            return true;
        }
        if matches!(candidate, VersionConstraint::MatchNone(_))
            || matches!(constraint, VersionConstraint::MatchNone(_))
        {
            return false;
        }

        let combined = VersionConstraint::Multi(
            match MultiConstraint::new(vec![candidate.clone(), constraint.clone()], true) {
                Ok(m) => m,
                Err(_) => return false,
            },
        );
        let intersection = Self::get(&combined);
        let candidate_iv = Self::get(candidate);

        if intersection.numeric.len() != candidate_iv.numeric.len() {
            return false;
        }

        for (inter, cand) in intersection.numeric.iter().zip(candidate_iv.numeric.iter()) {
            if cand.start().to_string() != inter.start().to_string() {
                return false;
            }
            if cand.end().to_string() != inter.end().to_string() {
                return false;
            }
        }

        if intersection.branches.exclude != candidate_iv.branches.exclude {
            return false;
        }
        if intersection.branches.names != candidate_iv.branches.names {
            return false;
        }

        true
    }

    /// Checks whether `a` and `b` have any intersection (`Intervals::haveIntersections` in PHP).
    #[must_use]
    pub fn have_intersections(a: &VersionConstraint, b: &VersionConstraint) -> bool {
        if matches!(a, VersionConstraint::MatchAll(_)) || matches!(b, VersionConstraint::MatchAll(_)) {
            return true;
        }
        if matches!(a, VersionConstraint::MatchNone(_)) || matches!(b, VersionConstraint::MatchNone(_)) {
            return false;
        }

        let combined =
            VersionConstraint::Multi(match MultiConstraint::new(vec![a.clone(), b.clone()], true) {
                Ok(m) => m,
                Err(_) => return false,
            });
        let inter = Self::generate_intervals(&combined, true);
        !inter.numeric.is_empty() || inter.branches.exclude || !inter.branches.names.is_empty()
    }

    /// Compacts a constraint into an equivalent smaller constraint
    /// (`Intervals::compactConstraint` in PHP).
    #[must_use]
    pub fn compact_constraint(constraint: &VersionConstraint) -> VersionConstraint {
        if !matches!(constraint, VersionConstraint::Multi(_)) {
            return constraint.clone();
        }
        Self::do_compact_constraint(constraint)
    }

    fn do_compact_constraint(constraint: &VersionConstraint) -> VersionConstraint {
        let intervals = Self::generate_intervals(constraint, false);
        let mut constraints: Vec<VersionConstraint> = Vec::new();
        let mut has_numeric_match_all = false;

        let from_zero_str = Interval::from_zero().to_string();
        let pos_inf_str = Interval::until_positive_infinity().to_string();

        if intervals.numeric.len() == 1
            && intervals.numeric[0].start().to_string() == from_zero_str
            && intervals.numeric[0].end().to_string() == pos_inf_str
        {
            constraints.push(VersionConstraint::Single(intervals.numeric[0].start().clone()));
            has_numeric_match_all = true;
        } else {
            let numeric = &intervals.numeric;
            let count = numeric.len();
            let mut skip_not_equal = false;
            if !intervals.branches.exclude
                && count > 1
                && numeric[0].start().to_string() == from_zero_str
                && numeric[count - 1].end().to_string() == pos_inf_str
            {
                skip_not_equal = true;
                for i in 0..count - 1 {
                    if numeric[i].end().operator() != Operator::Lt
                        || numeric[i + 1].start().operator() != Operator::Gt
                        || numeric[i].end().version() != numeric[i + 1].start().version()
                    {
                        skip_not_equal = false;
                        break;
                    }
                }
            }

            let mut unequal_constraints: Vec<VersionConstraint> = Vec::new();
            for i in 0..count {
                let interval = &numeric[i];

                if !skip_not_equal && interval.end().operator() == Operator::Lt && i + 1 < count {
                    let next_interval = &numeric[i + 1];
                    if interval.end().version() == next_interval.start().version()
                        && next_interval.start().operator() == Operator::Gt
                    {
                        if unequal_constraints.is_empty() && interval.start().to_string() != from_zero_str {
                            unequal_constraints.push(VersionConstraint::Single(interval.start().clone()));
                        }
                        unequal_constraints.push(VersionConstraint::Single(Constraint::from_operator(
                            Operator::Ne,
                            interval.end().version(),
                        )));
                        continue;
                    }
                }

                if !unequal_constraints.is_empty() {
                    if interval.end().to_string() != pos_inf_str {
                        unequal_constraints.push(VersionConstraint::Single(interval.end().clone()));
                    }

                    if unequal_constraints.len() > 1 {
                        if let Ok(m) = MultiConstraint::new(unequal_constraints, true) {
                            constraints.push(VersionConstraint::Multi(m));
                        }
                    } else if let Some(only) = unequal_constraints.into_iter().next() {
                        constraints.push(only);
                    }

                    unequal_constraints = Vec::new();
                    continue;
                }

                if interval.start().version() == interval.end().version()
                    && interval.start().operator() == Operator::Ge
                    && interval.end().operator() == Operator::Le
                {
                    constraints.push(VersionConstraint::Single(Constraint::from_operator(
                        Operator::Eq,
                        interval.start().version(),
                    )));
                    continue;
                }

                if interval.start().to_string() == from_zero_str {
                    constraints.push(VersionConstraint::Single(interval.end().clone()));
                } else if interval.end().to_string() == pos_inf_str {
                    constraints.push(VersionConstraint::Single(interval.start().clone()));
                } else if let Ok(m) = MultiConstraint::new(
                    vec![
                        VersionConstraint::Single(interval.start().clone()),
                        VersionConstraint::Single(interval.end().clone()),
                    ],
                    true,
                ) {
                    constraints.push(VersionConstraint::Multi(m));
                }
            }
        }

        let mut dev_constraints: Vec<VersionConstraint> = Vec::new();
        if intervals.branches.names.is_empty() {
            if intervals.branches.exclude && has_numeric_match_all {
                return VersionConstraint::MatchAll(MatchAllConstraint::new());
            }
        } else {
            for branch_name in &intervals.branches.names {
                let op = if intervals.branches.exclude {
                    Operator::Ne
                } else {
                    Operator::Eq
                };
                dev_constraints.push(VersionConstraint::Single(Constraint::from_operator(
                    op,
                    branch_name.clone(),
                )));
            }

            if intervals.branches.exclude {
                if constraints.len() > 1 {
                    let inner = MultiConstraint::from_checked(constraints, false);
                    let mut all = Vec::with_capacity(1 + dev_constraints.len());
                    all.push(VersionConstraint::Multi(inner));
                    all.extend(dev_constraints);
                    return VersionConstraint::Multi(MultiConstraint::from_checked(all, true));
                }

                if constraints.len() == 1 && constraints[0].to_string() == from_zero_str {
                    if dev_constraints.len() > 1 {
                        return VersionConstraint::Multi(MultiConstraint::from_checked(
                            dev_constraints,
                            true,
                        ));
                    }
                    return dev_constraints.remove(0);
                }

                let mut all = constraints;
                all.extend(dev_constraints);
                if all.len() > 1 {
                    return VersionConstraint::Multi(MultiConstraint::from_checked(all, true));
                }
                return all
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| VersionConstraint::MatchNone(MatchNoneConstraint::new()));
            }

            constraints.extend(dev_constraints);
        }

        if constraints.len() > 1 {
            return VersionConstraint::Multi(MultiConstraint::from_checked(constraints, false));
        }

        constraints
            .into_iter()
            .next()
            .unwrap_or_else(|| VersionConstraint::MatchNone(MatchNoneConstraint::new()))
    }

    /// Generates the numeric intervals and branch set representing `constraint`
    /// (`Intervals::get` in PHP).
    #[must_use]
    pub fn get(constraint: &VersionConstraint) -> IntervalSet {
        Self::generate_intervals(constraint, false)
    }

    fn generate_intervals(constraint: &VersionConstraint, stop_on_first_valid_interval: bool) -> IntervalSet {
        match constraint {
            VersionConstraint::MatchAll(_) => IntervalSet {
                numeric: vec![Interval::any()],
                branches: Interval::any_dev(),
            },
            VersionConstraint::MatchNone(_) => IntervalSet {
                numeric: Vec::new(),
                branches: Interval::no_dev(),
            },
            VersionConstraint::Single(c) => Self::generate_single_intervals(c),
            VersionConstraint::Multi(multi) => {
                Self::generate_multi_intervals(multi, stop_on_first_valid_interval)
            }
        }
    }

    fn generate_multi_intervals(multi: &MultiConstraint, stop_on_first_valid_interval: bool) -> IntervalSet {
        let constraints = multi.constraints();
        let mut numeric_groups: Vec<Vec<Interval>> = Vec::with_capacity(constraints.len());
        let mut constraint_branches: Vec<BranchSet> = Vec::with_capacity(constraints.len());

        for c in constraints {
            let res = Self::get(c);
            numeric_groups.push(res.numeric);
            constraint_branches.push(res.branches);
        }

        let mut branches = if multi.is_disjunctive() {
            let mut acc = Interval::no_dev();
            for b in &constraint_branches {
                if b.exclude {
                    if acc.exclude {
                        acc.names.retain(|n| b.names.contains(n));
                    } else {
                        let prev = std::mem::take(&mut acc.names);
                        acc.exclude = true;
                        acc.names = b.names.iter().filter(|n| !prev.contains(*n)).cloned().collect();
                    }
                } else if acc.exclude {
                    acc.names.retain(|n| !b.names.contains(n));
                } else {
                    acc.names.extend(b.names.iter().cloned());
                }
            }
            acc
        } else {
            let mut acc = Interval::any_dev();
            for b in &constraint_branches {
                if b.exclude {
                    if acc.exclude {
                        acc.names.extend(b.names.iter().cloned());
                    } else {
                        acc.names.retain(|n| !b.names.contains(n));
                    }
                } else if acc.exclude {
                    let prev = std::mem::take(&mut acc.names);
                    acc.exclude = false;
                    acc.names = b.names.iter().filter(|n| !prev.contains(*n)).cloned().collect();
                } else {
                    acc.names.retain(|n| b.names.contains(n));
                }
            }
            acc
        };

        // Preserve first-seen order while deduplicating (matches PHP's `array_values(array_unique(...))`).
        let mut seen = HashSet::with_capacity(branches.names.len());
        let first_seen: Vec<bool> = branches
            .names
            .iter()
            .map(|name| seen.insert(name.as_str()))
            .collect();
        let mut index = 0;
        branches.names.retain(|_| {
            let keep = first_seen[index];
            index += 1;
            keep
        });

        if numeric_groups.len() == 1 {
            return IntervalSet {
                numeric: numeric_groups.into_iter().next().unwrap_or_default(),
                branches,
            };
        }

        struct Border {
            version: String,
            operator: Operator,
            is_start: bool,
        }

        let mut borders: Vec<Border> = Vec::new();
        for group in &numeric_groups {
            for iv in group {
                borders.push(Border {
                    version: iv.start().version().to_owned(),
                    operator: iv.start().operator(),
                    is_start: true,
                });
                borders.push(Border {
                    version: iv.end().version().to_owned(),
                    operator: iv.end().operator(),
                    is_start: false,
                });
            }
        }

        borders.sort_by(|a, b| {
            let order = php_version_compare(&a.version, &b.version);
            if order == Ordering::Equal {
                op_sort_order(a.operator).cmp(&op_sort_order(b.operator))
            } else {
                order
            }
        });

        // The count goes below zero when an end sorts before its start; PHP does not clamp it.
        let mut active_intervals: i64 = 0;
        let mut intervals: Vec<Interval> = Vec::new();
        let activation_threshold = if multi.is_conjunctive() {
            numeric_groups.len() as i64
        } else {
            1
        };
        let mut start: Option<Constraint> = None;

        for border in borders {
            active_intervals += if border.is_start { 1 } else { -1 };

            if start.is_none() && active_intervals >= activation_threshold {
                start = Some(Constraint::from_operator(border.operator, border.version));
            } else if let Some(s) = start.take() {
                if active_intervals < activation_threshold {
                    let invalid_empty = php_version_compare_op(s.version(), &border.version, Operator::Eq)
                        && ((s.operator() == Operator::Gt && border.operator == Operator::Le)
                            || (s.operator() == Operator::Ge && border.operator == Operator::Lt));
                    if !invalid_empty {
                        intervals.push(Interval::new(
                            s,
                            Constraint::from_operator(border.operator, border.version),
                        ));
                        if stop_on_first_valid_interval {
                            break;
                        }
                    }
                } else {
                    start = Some(s);
                }
            }
        }

        IntervalSet {
            numeric: intervals,
            branches,
        }
    }

    fn generate_single_intervals(constraint: &Constraint) -> IntervalSet {
        let op = constraint.operator();

        if constraint.version().starts_with("dev-") {
            return match op {
                Operator::Ne => IntervalSet {
                    numeric: vec![Interval::any()],
                    branches: BranchSet::new(vec![constraint.version().to_owned()], true),
                },
                Operator::Eq => IntervalSet {
                    numeric: Vec::new(),
                    branches: BranchSet::new(vec![constraint.version().to_owned()], false),
                },
                _ => IntervalSet {
                    numeric: Vec::new(),
                    branches: Interval::no_dev(),
                },
            };
        }

        match op {
            Operator::Gt | Operator::Ge => IntervalSet {
                numeric: vec![Interval::new(
                    constraint.clone(),
                    Interval::until_positive_infinity(),
                )],
                branches: Interval::no_dev(),
            },
            Operator::Lt | Operator::Le => {
                if op == Operator::Lt && constraint.version() == ZERO_VERSION {
                    return IntervalSet {
                        numeric: Vec::new(),
                        branches: Interval::no_dev(),
                    };
                }
                IntervalSet {
                    numeric: vec![Interval::new(Interval::from_zero(), constraint.clone())],
                    branches: Interval::no_dev(),
                }
            }
            Operator::Ne => IntervalSet {
                numeric: vec![
                    Interval::new(
                        Interval::from_zero(),
                        Constraint::from_operator(Operator::Lt, constraint.version()),
                    ),
                    Interval::new(
                        Constraint::from_operator(Operator::Gt, constraint.version()),
                        Interval::until_positive_infinity(),
                    ),
                ],
                branches: Interval::any_dev(),
            },
            Operator::Eq => IntervalSet {
                numeric: vec![Interval::new(
                    Constraint::from_operator(Operator::Ge, constraint.version()),
                    Constraint::from_operator(Operator::Le, constraint.version()),
                )],
                branches: Interval::no_dev(),
            },
        }
    }
}

const fn op_sort_order(op: Operator) -> i8 {
    match op {
        Operator::Ge => -3,
        Operator::Lt => -2,
        Operator::Gt => 2,
        Operator::Le => 3,
        Operator::Eq | Operator::Ne => 0,
    }
}
