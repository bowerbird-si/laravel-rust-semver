//! PHP parity conformance test suite against `conformance/fixtures/*.json`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use laravel_rust_semver_core::{
    Bound, Comparator, CompilingMatcher, Constraint, Intervals, MatchAllConstraint, MatchNoneConstraint,
    MultiConstraint, Operator, Semver, VersionConstraint, VersionParser,
};
use serde_json::{Value, json};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/fixtures")
        .join(name)
}

fn load_cases(file: &str) -> Vec<Value> {
    let path = fixture_path(file);
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", path.display()));
    let doc: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("failed to parse fixture {}: {e}", path.display()));
    doc["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("fixture {} missing cases array", path.display()))
        .clone()
}

fn build_constraint(spec: &Value) -> VersionConstraint {
    let kind = spec["kind"].as_str().unwrap();
    match kind {
        "parsed" => VersionParser::parse_constraints(spec["expr"].as_str().unwrap()).unwrap(),
        "single" => {
            let mut c =
                Constraint::new(spec["op"].as_str().unwrap(), spec["version"].as_str().unwrap()).unwrap();
            if let Some(p) = spec.get("pretty") {
                c.set_pretty_string(p.as_str().map(ToOwned::to_owned));
            }
            VersionConstraint::Single(c)
        }
        "multi" => {
            let items: Vec<VersionConstraint> = spec["constraints"]
                .as_array()
                .unwrap()
                .iter()
                .map(build_constraint)
                .collect();
            let conj = spec.get("conjunctive").and_then(Value::as_bool).unwrap_or(true);
            let mut m = MultiConstraint::new(items, conj).unwrap();
            if let Some(p) = spec.get("pretty") {
                m.set_pretty_string(p.as_str().map(ToOwned::to_owned));
            }
            VersionConstraint::Multi(m)
        }
        "match_all" => {
            let mut a = MatchAllConstraint::new();
            if let Some(p) = spec.get("pretty") {
                a.set_pretty_string(p.as_str().map(ToOwned::to_owned));
            }
            VersionConstraint::MatchAll(a)
        }
        "match_none" => {
            let mut n = MatchNoneConstraint::new();
            if let Some(p) = spec.get("pretty") {
                n.set_pretty_string(p.as_str().map(ToOwned::to_owned));
            }
            VersionConstraint::MatchNone(n)
        }
        other => panic!("unknown constraint spec kind: {other}"),
    }
}

fn constraint_kind(c: &VersionConstraint) -> &'static str {
    match c {
        VersionConstraint::MatchAll(_) => "match_all",
        VersionConstraint::MatchNone(_) => "match_none",
        VersionConstraint::Multi(_) => "multi",
        VersionConstraint::Single(_) => "constraint",
        _ => "other",
    }
}

fn bound_json(b: &Bound) -> Value {
    json!({
        "version": b.version(),
        "inclusive": b.is_inclusive(),
    })
}

fn assert_result(case_id: &str, expected: &Value, actual: Result<Value, laravel_rust_semver_core::Error>) {
    if let Some(exp_ok) = expected.get("ok") {
        let got = actual.unwrap_or_else(|e| {
            panic!("case `{case_id}` expected ok {exp_ok}, got error: {e}");
        });
        assert_eq!(
            &got, exp_ok,
            "case `{case_id}` mismatch:\n  expected: {exp_ok}\n  actual:   {got}"
        );
    } else if let Some(exp_err) = expected.get("err") {
        let err = actual.expect_err(&format!("case `{case_id}` expected error {exp_err}, got ok"));
        let exp_msg = exp_err["message"].as_str().unwrap();
        assert_eq!(
            err.to_string(),
            exp_msg,
            "case `{case_id}` error message mismatch"
        );
    } else {
        panic!("case `{case_id}` fixture has neither ok nor err: {expected}");
    }
}

#[test]
fn version_parser_conformance() {
    for case in load_cases("version_parser.json") {
        let id = case["id"].as_str().unwrap();
        let func = case["fn"].as_str().unwrap();
        let args = &case["args"];
        let out = &case["out"];

        let actual: Result<Value, laravel_rust_semver_core::Error> = match func {
            "version_parser.parse_stability" => Ok(json!(
                VersionParser::parse_stability(args["version"].as_str().unwrap()).as_str()
            )),
            "version_parser.normalize_stability" => {
                VersionParser::normalize_stability(args["stability"].as_str().unwrap())
                    .map(|s| json!(s.as_str()))
            }
            "version_parser.is_valid" => {
                Ok(json!(VersionParser::is_valid(args["version"].as_str().unwrap())))
            }
            "version_parser.normalize" => {
                let ver = args["version"].as_str().unwrap();
                let res = if let Some(full) = args.get("full_version") {
                    VersionParser::normalize_with_context(ver, full.as_str())
                } else {
                    VersionParser::normalize(ver)
                };
                res.map(|s| json!(s))
            }
            "version_parser.normalize_branch" => Ok(json!(VersionParser::normalize_branch(
                args["name"].as_str().unwrap()
            ))),
            "version_parser.normalize_default_branch" => Ok(json!(VersionParser::normalize_default_branch(
                args["name"].as_str().unwrap()
            ))),
            "version_parser.parse_numeric_alias_prefix" => Ok(json!(
                VersionParser::parse_numeric_alias_prefix(args["branch"].as_str().unwrap())
            )),
            "version_parser.parse_constraints" => {
                VersionParser::parse_constraints(args["constraints"].as_str().unwrap()).map(|c| {
                    json!({
                        "kind": constraint_kind(&c),
                        "string": c.to_string(),
                        "pretty": c.pretty_string(),
                        "lower_bound": bound_json(&c.lower_bound()),
                        "upper_bound": bound_json(&c.upper_bound()),
                    })
                })
            }
            other => panic!("case `{id}` unknown fn `{other}`"),
        };

        assert_result(id, out, actual);
    }
}

#[test]
fn semver_conformance() {
    for case in load_cases("semver.json") {
        let id = case["id"].as_str().unwrap();
        let func = case["fn"].as_str().unwrap();
        let args = &case["args"];
        let out = &case["out"];

        let actual: Result<Value, laravel_rust_semver_core::Error> = match func {
            "semver.satisfies" => Semver::satisfies(
                args["version"].as_str().unwrap(),
                args["constraints"].as_str().unwrap(),
            )
            .map(|b| json!(b)),
            "semver.satisfied_by" => {
                let vers: Vec<&str> = args["versions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                Semver::satisfied_by(&vers, args["constraints"].as_str().unwrap()).map(|v| json!(v))
            }
            "semver.sort" => {
                let vers: Vec<&str> = args["versions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                Semver::sort(&vers).map(|v| json!(v))
            }
            "semver.rsort" => {
                let vers: Vec<&str> = args["versions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                Semver::rsort(&vers).map(|v| json!(v))
            }
            other => panic!("case `{id}` unknown fn `{other}`"),
        };

        assert_result(id, out, actual);
    }
}

#[test]
fn comparator_conformance() {
    for case in load_cases("comparator.json") {
        let id = case["id"].as_str().unwrap();
        let func = case["fn"].as_str().unwrap();
        let args = &case["args"];
        let out = &case["out"];

        let v1 = args["version1"].as_str().unwrap();
        let v2 = args["version2"].as_str().unwrap();

        let actual: Result<Value, laravel_rust_semver_core::Error> = match func {
            "comparator.greater_than" => Ok(json!(Comparator::greater_than(v1, v2))),
            "comparator.greater_than_or_equal_to" => Ok(json!(Comparator::greater_than_or_equal_to(v1, v2))),
            "comparator.less_than" => Ok(json!(Comparator::less_than(v1, v2))),
            "comparator.less_than_or_equal_to" => Ok(json!(Comparator::less_than_or_equal_to(v1, v2))),
            "comparator.equal_to" => Ok(json!(Comparator::equal_to(v1, v2))),
            "comparator.not_equal_to" => Ok(json!(Comparator::not_equal_to(v1, v2))),
            "comparator.compare" => {
                Comparator::compare(v1, args["operator"].as_str().unwrap(), v2).map(|b| json!(b))
            }
            other => panic!("case `{id}` unknown fn `{other}`"),
        };

        assert_result(id, out, actual);
    }
}

#[test]
fn constraints_conformance() {
    for case in load_cases("constraints.json") {
        let id = case["id"].as_str().unwrap();
        let func = case["fn"].as_str().unwrap();
        let args = &case["args"];
        let out = &case["out"];

        let actual: Result<Value, laravel_rust_semver_core::Error> = match func {
            "constraint.new" => Constraint::new(
                args["operator"].as_str().unwrap(),
                args["version"].as_str().unwrap(),
            )
            .map(|mut c| {
                if let Some(p) = args.get("pretty") {
                    c.set_pretty_string(p.as_str().map(ToOwned::to_owned));
                }
                json!({
                    "operator": c.operator_str(),
                    "version": c.version(),
                    "string": c.to_string(),
                    "pretty": c.pretty_string(),
                    "lower_bound": bound_json(&c.lower_bound()),
                    "upper_bound": bound_json(&c.upper_bound()),
                })
            }),
            "constraint.matches" => {
                let a = build_constraint(&args["a"]);
                let b = build_constraint(&args["b"]);
                Ok(json!(a.matches(&b)))
            }
            "constraint.match_specific" => {
                let a =
                    Constraint::new(args["a_op"].as_str().unwrap(), args["a_ver"].as_str().unwrap()).unwrap();
                let b =
                    Constraint::new(args["b_op"].as_str().unwrap(), args["b_ver"].as_str().unwrap()).unwrap();
                let cb = args
                    .get("compare_branches")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                Ok(json!(a.match_specific(&b, cb)))
            }
            "constraint.version_compare" => Constraint::version_compare(
                args["a"].as_str().unwrap(),
                args["b"].as_str().unwrap(),
                args["operator"].as_str().unwrap(),
                args.get("compare_branches")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            )
            .map(|b| json!(b)),
            "multi_constraint.new" => {
                let items: Vec<VersionConstraint> = args["constraints"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(build_constraint)
                    .collect();
                let conj = args.get("conjunctive").and_then(Value::as_bool).unwrap_or(true);
                MultiConstraint::new(items, conj).map(|mut m| {
                    if let Some(p) = args.get("pretty") {
                        m.set_pretty_string(p.as_str().map(ToOwned::to_owned));
                    }
                    json!({
                        "string": m.to_string(),
                        "pretty": m.pretty_string(),
                        "conjunctive": m.is_conjunctive(),
                        "disjunctive": m.is_disjunctive(),
                        "lower_bound": bound_json(&m.lower_bound()),
                        "upper_bound": bound_json(&m.upper_bound()),
                    })
                })
            }
            "multi_constraint.create" => {
                let items: Vec<VersionConstraint> = args["constraints"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(build_constraint)
                    .collect();
                let conj = args.get("conjunctive").and_then(Value::as_bool).unwrap_or(true);
                let c = MultiConstraint::create(items, conj);
                Ok(json!({
                    "kind": constraint_kind(&c),
                    "string": c.to_string(),
                    "lower_bound": bound_json(&c.lower_bound()),
                    "upper_bound": bound_json(&c.upper_bound()),
                }))
            }
            "bound.info" => {
                let b = Bound::new(
                    args["version"].as_str().unwrap(),
                    args["inclusive"].as_bool().unwrap(),
                );
                Ok(json!({
                    "string": b.to_string(),
                    "is_zero": b.is_zero(),
                    "is_positive_infinity": b.is_positive_infinity(),
                }))
            }
            "bound.compare_to" => {
                let a = Bound::new(
                    args["a"]["version"].as_str().unwrap(),
                    args["a"]["inclusive"].as_bool().unwrap(),
                );
                let b = Bound::new(
                    args["b"]["version"].as_str().unwrap(),
                    args["b"]["inclusive"].as_bool().unwrap(),
                );
                a.compare_to(&b, args["operator"].as_str().unwrap())
                    .map(|r| json!(r))
            }
            "compiling_matcher.match" => {
                CompilingMatcher::clear();
                let c = build_constraint(&args["constraint"]);
                let op = Operator::parse(args["operator"].as_str().unwrap()).unwrap();
                let res = CompilingMatcher::match_constraint(&c, op, args["version"].as_str().unwrap());
                CompilingMatcher::clear();
                Ok(json!(res))
            }
            "constraint.compile" => {
                let c = build_constraint(&args["constraint"]);
                let op = Operator::parse(args["operator"].as_str().unwrap()).unwrap();
                Ok(json!(c.compile(op)))
            }
            other => panic!("case `{id}` unknown fn `{other}`"),
        };

        assert_result(id, out, actual);
    }
}

#[test]
fn intervals_conformance() {
    for case in load_cases("intervals.json") {
        let id = case["id"].as_str().unwrap();
        let func = case["fn"].as_str().unwrap();
        let args = &case["args"];
        let out = &case["out"];

        let actual: Result<Value, laravel_rust_semver_core::Error> = match func {
            "intervals.get" => {
                Intervals::clear();
                let c = build_constraint(&args["constraint"]);
                let set = Intervals::get(&c);
                let numeric: Vec<Value> = set
                    .numeric()
                    .iter()
                    .map(|iv| {
                        json!({
                            "start": iv.start().to_string(),
                            "end": iv.end().to_string(),
                        })
                    })
                    .collect();
                let val = json!({
                    "numeric": numeric,
                    "branches": {
                        "names": set.branches().names(),
                        "exclude": set.branches().is_exclude(),
                    }
                });
                Intervals::clear();
                Ok(val)
            }
            "intervals.compact_constraint" => {
                Intervals::clear();
                let c = build_constraint(&args["constraint"]);
                let compacted = Intervals::compact_constraint(&c);
                Intervals::clear();
                Ok(json!({
                    "kind": constraint_kind(&compacted),
                    "string": compacted.to_string(),
                }))
            }
            "intervals.is_subset_of" => {
                Intervals::clear();
                let cand = build_constraint(&args["candidate"]);
                let cons = build_constraint(&args["constraint"]);
                let res = Intervals::is_subset_of(&cand, &cons);
                Intervals::clear();
                Ok(json!(res))
            }
            "intervals.have_intersections" => {
                Intervals::clear();
                let a = build_constraint(&args["a"]);
                let b = build_constraint(&args["b"]);
                let res = Intervals::have_intersections(&a, &b);
                Intervals::clear();
                Ok(json!(res))
            }
            other => panic!("case `{id}` unknown fn `{other}`"),
        };

        assert_result(id, out, actual);
    }
}
