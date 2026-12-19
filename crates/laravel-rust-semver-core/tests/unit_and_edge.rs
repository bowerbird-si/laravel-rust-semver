//! Unit, property, and adversarial edge-case tests for `laravel-rust-semver-core`.

use std::cmp::Ordering;
use std::str::FromStr;

use laravel_rust_semver_core::{
    Bound, Comparator, CompilingMatcher, Constraint, Error, Interval, Intervals, MatchAllConstraint,
    MatchNoneConstraint, MultiConstraint, Operator, POSITIVE_INFINITY_VERSION, Semver, Stability,
    VersionConstraint, VersionParser, ZERO_VERSION, php_version_compare,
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
    // PHP treats a pretty string of "0" as not set.
    all.set_pretty_string(Some("0".to_owned()));
    assert_eq!(all.pretty_string(), "*");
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
    none.set_pretty_string(Some("0".to_owned()));
    assert_eq!(none.pretty_string(), "[]");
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
    let big_hashes = "#".repeat(8_000);
    let big_branches = "!=dev-".repeat(2_000);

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
        big_hashes.as_str(),
        big_branches.as_str(),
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

#[test]
fn every_parser_path_handles_large_input() {
    // Each input is shaped to hit one parser path at a size a quadratic walk could not finish
    // inside the test timeout.
    let size = 200_000;
    let digits_then_pluses = format!("{}{}", "1".repeat(size / 2), "+".repeat(size / 2));
    let spaces_before_as = format!("1.0{}as", " ".repeat(size));
    let spaces_before_comma = format!("1.0{},2.0", " ".repeat(size));
    let digits_then_hash = format!("{}#x", "9".repeat(size));
    let dash_then_dev = format!("{}-dev", "-".repeat(size));
    let plus_then_newline = format!("1.0+{}\n", "x".repeat(size));
    let pipes = "|".repeat(size);

    assert_eq!(
        VersionParser::parse_stability(&digits_then_pluses),
        Stability::Stable
    );
    assert_eq!(
        VersionParser::parse_stability(&digits_then_hash),
        Stability::Stable
    );
    assert_eq!(VersionParser::parse_stability(&dash_then_dev), Stability::Dev);
    assert!(VersionParser::parse_constraints(&spaces_before_as).is_err());
    assert!(VersionParser::parse_constraints(&spaces_before_comma).is_ok());
    assert!(VersionParser::parse_constraints(&pipes).is_err());
    assert_eq!(
        VersionParser::normalize(&plus_then_newline).as_deref(),
        Ok("1.0.0.0")
    );
    assert_eq!(
        php_version_compare(&digits_then_pluses, "1.0.0"),
        Ordering::Greater
    );
}

#[test]
fn version_compare_reads_parts_like_php() {
    // A leading separator starts a part; a word is ranked by its first letters only.
    assert_eq!(php_version_compare("+", "W"), Ordering::Equal);
    assert_eq!(php_version_compare("-x", "x"), Ordering::Equal);
    assert_eq!(php_version_compare(".x", "x.x"), Ordering::Equal);
    assert_eq!(php_version_compare("1.0-x", "1.0-dev"), Ordering::Less);
    assert_eq!(php_version_compare("1.0-pl", "1.0"), Ordering::Greater);
    // Beyond 64 bits both sides saturate, as strtol does in PHP.
    assert_eq!(
        php_version_compare("9223372036854775807", "9223372036854775808"),
        Ordering::Equal
    );
    assert_eq!(
        php_version_compare("1.000000000000000000009", "1.000000000000000000010"),
        Ordering::Less
    );
    // NUL ends the string; a string reduced to nothing is below everything but an empty one.
    assert_eq!(php_version_compare("1.0\0.9", "1.0"), Ordering::Equal);
    assert_eq!(php_version_compare("\x001.0", "x"), Ordering::Less);
    assert_eq!(php_version_compare(".", ""), Ordering::Greater);
    assert_eq!(php_version_compare("..", "."), Ordering::Less);
}

#[test]
fn version_compare_follows_php_on_every_byte() {
    // A separator becomes an empty word; a byte that follows a digit starts a word that ranks
    // below `dev`, unless it is `#`; a letter after any other byte joins its word.
    assert_eq!(php_version_compare("1.0#1", "1.0-1"), Ordering::Greater);
    assert_eq!(php_version_compare("1.0#1", "1.0-1-2-1"), Ordering::Less);
    assert_eq!(php_version_compare("1.0#", "1.0"), Ordering::Equal);
    assert_eq!(php_version_compare("1.0-", "1.0"), Ordering::Equal);
    assert_eq!(php_version_compare("1.0\r\n", "1.0"), Ordering::Less);
    assert_eq!(php_version_compare("1.0a", "1.0"), Ordering::Less);
    assert_eq!(php_version_compare("1.0pl", "1.0"), Ordering::Greater);
    assert_eq!(php_version_compare("-@a", "x.a"), Ordering::Equal);
    assert_eq!(php_version_compare("- x1", "xx"), Ordering::Less);
    assert_eq!(php_version_compare("  patch ", " alpha "), Ordering::Greater);
    assert_eq!(php_version_compare("  trunk", "master"), Ordering::Less);
    assert_eq!(php_version_compare("-1", "1"), Ordering::Less);
    assert_eq!(php_version_compare(".5", "x"), Ordering::Greater);
    // A string that starts with `#` keeps its bytes, and ranks as `#` against a number.
    assert_eq!(php_version_compare("#$x", "x"), Ordering::Greater);
    assert_eq!(php_version_compare("x", "#$x"), Ordering::Less);
    assert_eq!(php_version_compare("#N#", "1"), Ordering::Equal);
    // A string that leaves no word is below every other string, including itself.
    assert_eq!(php_version_compare("-", "."), Ordering::Less);
    assert_eq!(php_version_compare(".", "-"), Ordering::Less);
    assert_eq!(php_version_compare(".-", ".-"), Ordering::Less);
    assert_eq!(php_version_compare(".", ""), Ordering::Greater);
}

#[test]
fn constraint_version_compare_checks_the_operator_as_written() {
    let compare =
        |a: &str, operator: &str, b: &str| Constraint::version_compare(a, b, operator, false).unwrap();

    // `<>` is not `!=` for a branch, and `=` is not `==` for two branches.
    assert!(!compare("2", "<>", "dev-main"));
    assert!(Constraint::version_compare("2", "dev-main", "<>", true).unwrap());
    assert!(compare("dev-a", "!=", "dev-b"));
    assert!(!Constraint::version_compare("dev-a", "dev-a", "=", true).unwrap());
    assert!(Constraint::version_compare("dev-a", "dev-a", "==", true).unwrap());
}

#[test]
fn bound_compare_to_reads_versions_like_php() {
    let bound = |version: &str| Bound::new(version, true);

    // PHP's loose `==` makes `"1"` and `"1.0"` the same bound, but never an integer that
    // overflowed.
    assert!(!bound("1").compare_to(&bound("1.0"), ">").unwrap());
    assert!(!bound(" 1").compare_to(&bound("1"), "<").unwrap());
    assert!(
        bound("9223372036854775807")
            .compare_to(&bound("9223372036854775808"), ">")
            .unwrap()
    );
    assert!(
        !bound("9223372036854775807")
            .compare_to(&bound("9223372036854775807.0"), ">")
            .unwrap()
    );
    // With equal versions only the other bound's inclusivity decides.
    assert!(
        Bound::new("1.0.0", false)
            .compare_to(&bound("1.0.0"), ">")
            .unwrap()
    );
}

#[test]
fn intervals_count_an_end_that_sorts_before_its_start() {
    // `0.0.0.0-dev` sorts after `0.0.0.0-dev-dev`, so the end of that interval comes first and
    // takes the count of open intervals below zero, as in PHP.
    let below = VersionParser::parse_constraints("<\nV0-dev@beta").unwrap();
    let above = VersionParser::parse_constraints(">\n\r\nV2026-dev@beta ").unwrap();

    assert!(!Intervals::have_intersections(&above, &below));
    assert!(!Intervals::is_subset_of(&above, &below));
}

#[test]
fn sort_keeps_equal_spelled_versions_in_input_order() {
    // PHP's `usort` may order versions that compare equal but are spelled differently the
    // other way round; `parity.toml` records the difference.
    assert_eq!(
        Semver::sort(&["2.0", "01.0", "1.0", "1.0.0"]).unwrap(),
        ["01.0", "1.0", "1.0.0", "2.0"]
    );
    assert_eq!(
        Semver::rsort(&["2.0", "01.0", "1.0", "1.0.0"]).unwrap(),
        ["2.0", "01.0", "1.0", "1.0.0"]
    );
}
