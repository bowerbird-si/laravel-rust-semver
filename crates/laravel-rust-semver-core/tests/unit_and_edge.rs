//! Unit, property, and adversarial edge-case tests for `laravel-rust-semver-core`.

use std::str::FromStr;

use laravel_rust_semver_core::{
    Bound, Comparator, CompilingMatcher, Constraint, Error, Interval, Intervals, MatchAllConstraint,
    MatchNoneConstraint, MultiConstraint, Operator, POSITIVE_INFINITY_VERSION, Semver, Stability,
    VersionConstraint, VersionParser, ZERO_VERSION,
};

#[test]
fn interval_constructors_and_helpers() {
    let any = Interval::any();
    assert_eq!(any.start().to_string(), format!(">= {ZERO_VERSION}"));
    assert_eq!(any.end().to_string(), format!("< {POSITIVE_INFINITY_VERSION}"));
    assert_eq!(Interval::from_zero(), *any.start());
    assert_eq!(Interval::until_positive_infinity(), *any.end());

    let any_dev = Interval::any_dev();
    assert!(any_dev.names().is_empty());
    assert!(any_dev.is_exclude());

    let no_dev = Interval::no_dev();
    assert!(no_dev.names().is_empty());
    assert!(!no_dev.is_exclude());
}

#[test]
fn match_all_and_match_none_constraints() {
    let mut all = MatchAllConstraint::new();
    let probe = VersionConstraint::Single(Constraint::new("==", "1.0.0.0").unwrap());
    assert!(all.matches(&probe));
    assert_eq!(all.to_string(), "*");
    assert_eq!(all.pretty_string(), "*");
    all.set_pretty_string(Some("any".to_owned()));
    assert_eq!(all.pretty_string(), "any");
    all.set_pretty_string(None);
    assert_eq!(all.pretty_string(), "*");
    assert!(all.lower_bound().is_zero());
    assert!(all.upper_bound().is_positive_infinity());

    let mut none = MatchNoneConstraint::new();
    assert!(!none.matches(&probe));
    assert_eq!(none.to_string(), "[]");
    assert_eq!(none.pretty_string(), "[]");
    none.set_pretty_string(Some("empty".to_owned()));
    assert_eq!(none.pretty_string(), "empty");
    none.set_pretty_string(None);
    assert_eq!(none.pretty_string(), "[]");
    assert_eq!(none.lower_bound(), Bound::new(ZERO_VERSION, false));
    assert_eq!(none.upper_bound(), Bound::new(ZERO_VERSION, false));
}

#[test]
fn operator_and_stability_from_str_and_constants() {
    assert_eq!(
        Constraint::supported_operators(),
        &["=", "==", "<", "<=", ">", ">=", "<>", "!="]
    );
    assert_eq!(Constraint::operator_constant("=").unwrap(), 0);
    assert_eq!(Constraint::operator_constant("==").unwrap(), 0);
    assert_eq!(Constraint::operator_constant("<").unwrap(), 1);
    assert_eq!(Constraint::operator_constant("<=").unwrap(), 2);
    assert_eq!(Constraint::operator_constant(">").unwrap(), 3);
    assert_eq!(Constraint::operator_constant(">=").unwrap(), 4);
    assert_eq!(Constraint::operator_constant("<>").unwrap(), 5);
    assert_eq!(Constraint::operator_constant("!=").unwrap(), 5);

    assert_eq!(Operator::from_str(">=").unwrap(), Operator::Ge);
    assert!(matches!(
        Operator::from_str("~="),
        Err(Error::InvalidOperator { .. })
    ));

    assert_eq!(Stability::from_str("rc").unwrap(), Stability::Rc);
    assert_eq!(Stability::Rc.to_string(), "RC");
    assert!(matches!(
        Stability::from_str("nightly"),
        Err(Error::InvalidStability { .. })
    ));
}

#[test]
fn intervals_and_compiling_matcher_clear_are_safe() {
    Intervals::clear();
    CompilingMatcher::clear();
    let c = VersionParser::parse_constraints("^1.2").unwrap();
    assert!(CompilingMatcher::match_constraint(&c, Operator::Eq, "1.5.0.0"));
    assert!(!CompilingMatcher::match_constraint(&c, Operator::Eq, "2.0.0.0"));
    Intervals::clear();
    CompilingMatcher::clear();
}

#[test]
fn compact_preserves_matched_set_including_dev() {
    let cases: &[(&[&str], bool)] = &[
        (&["> 1.0.0 != 2.0.0", "< 1.9.0"], false),
        (&["> 1.0.0 != 2.0.0 != 3.0.0", "< 1.5"], false),
        (&["> 1.0.0 != 2.0.0", "< 1.5", "dev-bar"], false),
        (&["> 1.0.0 != 2.0.0 != 3.0.0", "< 1.5", "dev-bar"], false),
        (&["> 1.0.0 != 2.0.0 < 3.0.0", "< 1.5", ">= 5.0"], false),
        (&["!= 2.0", "!= 3.0"], true),
        (&["!= 2.0", "!= dev-foo"], true),
        (&["!= 2.0", "dev-bar"], false),
    ];

    let dev = VersionConstraint::Single(Constraint::new("==", "dev-foo").unwrap());
    for &(parts, conjunctive) in cases {
        let parsed: Vec<VersionConstraint> = parts
            .iter()
            .map(|p| VersionParser::parse_constraints(p).unwrap())
            .collect();
        let multi = VersionConstraint::Multi(MultiConstraint::new(parsed, conjunctive).unwrap());
        let compacted = Intervals::compact_constraint(&multi);

        assert_eq!(
            multi.matches(&dev),
            compacted.matches(&dev),
            "dev match mismatch for {multi} -> {compacted}"
        );
        assert!(
            Intervals::is_subset_of(&compacted, &multi),
            "{compacted} should be subset of {multi}"
        );
        assert!(
            Intervals::is_subset_of(&multi, &compacted),
            "{multi} should be subset of {compacted}"
        );
    }
}

#[test]
fn adversarial_inputs_never_panic_or_backtrack() {
    let big_spaces = format!("1.0{}2.0", " ".repeat(8_000));
    let big_pipes = "|".repeat(8_000);
    let big_commas = ",".repeat(8_000);
    let big_digits = "9".repeat(8_000);
    let big_dots = "1.".repeat(4_000);
    let big_dashes = "1.0 - ".repeat(2_000);

    let inputs = [
        "",
        "\0",
        "\x001.0.0\x00",
        "🦀",
        "🦀.1.0",
        "1.0.0-🦀",
        "🦀-dev",
        "1.0@🦀",
        "^🦀",
        "~🦀",
        "🦀 as 🦀",
        "dev-🦀-branch",
        "1.0.0\n2.0.0",
        "1.0.0+build\nnext",
        "99999999999999999999999999999999.0.0",
        big_spaces.as_str(),
        big_pipes.as_str(),
        big_commas.as_str(),
        big_digits.as_str(),
        big_dots.as_str(),
        big_dashes.as_str(),
    ];

    for input in inputs {
        let _ = VersionParser::parse_stability(input);
        let _ = VersionParser::is_valid(input);
        let _ = VersionParser::normalize(input);
        let _ = VersionParser::normalize_branch(input);
        let _ = VersionParser::parse_numeric_alias_prefix(input);
        let _ = VersionParser::parse_constraints(input);
        let _ = Comparator::greater_than(input, "1.0.0");
        let _ = Semver::satisfies(input, "^1.0");
    }
}
