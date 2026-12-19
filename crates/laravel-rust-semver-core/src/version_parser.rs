//! Semantic version and constraint parser.
//!
//! Provenance: ported from `composer/semver` 3.6.1 (`src/VersionParser.php`, MIT).

use std::fmt;
use std::str::FromStr;

use crate::constraint::{Constraint, MatchAllConstraint, MultiConstraint, VersionConstraint};
use crate::error::Error;

/// Stability levels recognised by Composer (`VersionParser::parseStability` / `normalizeStability`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Stability {
    /// Stable release (`"stable"`).
    Stable,
    /// Release candidate (`"RC"`).
    Rc,
    /// Beta pre-release (`"beta"`).
    Beta,
    /// Alpha pre-release (`"alpha"`).
    Alpha,
    /// Development snapshot or branch (`"dev"`).
    Dev,
}

impl Stability {
    /// Returns the canonical Composer stability string (`"stable"`, `"RC"`, `"beta"`, `"alpha"`, `"dev"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Rc => "RC",
            Self::Beta => "beta",
            Self::Alpha => "alpha",
            Self::Dev => "dev",
        }
    }
}

impl fmt::Display for Stability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Stability {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        VersionParser::normalize_stability(s)
    }
}

/// Parses and normalizes semantic versions, branches, and constraint expressions.
///
/// Mirrors `Composer\Semver\VersionParser` in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct VersionParser;

impl VersionParser {
    /// Creates a new `VersionParser` (`new VersionParser()` in PHP).
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Returns the stability of a version string (`VersionParser::parseStability` in PHP).
    #[must_use]
    pub fn parse_stability(version: &str) -> Stability {
        let replaced;
        let version = if version.contains('#') {
            replaced = strip_hash_refs(version);
            replaced.as_str()
        } else {
            version
        };

        if version.starts_with("dev-") || version.ends_with("-dev") {
            return Stability::Dev;
        }

        let version = version.to_ascii_lowercase();
        if let Some(m) = find_trailing_modifier_with_build(&version) {
            if m.dev.is_some() {
                return Stability::Dev;
            }
            if let Some(stab) = m.stability {
                return match stab {
                    "beta" | "b" => Stability::Beta,
                    "alpha" | "a" => Stability::Alpha,
                    "rc" => Stability::Rc,
                    _ => Stability::Stable,
                };
            }
        }

        Stability::Stable
    }

    /// Normalizes a stability string (`VersionParser::normalizeStability` in PHP).
    ///
    /// Returns [`Error::InvalidStability`] for values other than `stable`, `RC`, `beta`, `alpha`, or `dev`
    /// (case-insensitive).
    pub fn normalize_stability(stability: &str) -> Result<Stability, Error> {
        let lower = stability.to_ascii_lowercase();
        match lower.as_str() {
            "stable" => Ok(Stability::Stable),
            "rc" => Ok(Stability::Rc),
            "beta" => Ok(Stability::Beta),
            "alpha" => Ok(Stability::Alpha),
            "dev" => Ok(Stability::Dev),
            _ => Err(Error::InvalidStability {
                stability: stability.to_owned(),
                message: format!(
                    "Invalid stability string \"{lower}\", expected one of stable, RC, beta, alpha or dev"
                ),
            }),
        }
    }

    /// Checks whether a version string can be normalized (`VersionParser::isValid` in PHP).
    #[must_use]
    pub fn is_valid(version: &str) -> bool {
        Self::normalize(version).is_ok()
    }

    /// Normalizes a version string for comparison (`VersionParser::normalize($version)` in PHP).
    pub fn normalize(version: &str) -> Result<String, Error> {
        Self::normalize_with_context(version, None)
    }

    /// Normalizes a version string with an optional full constraint context for alias error messages
    /// (`VersionParser::normalize($version, $fullVersion)` in PHP).
    pub fn normalize_with_context(version: &str, full_version: Option<&str>) -> Result<String, Error> {
        let trimmed = php_trim(version);
        let orig_version = trimmed;
        let full_version = full_version.unwrap_or(trimmed);

        let mut work = trimmed;

        // Strip off aliasing: `^([^,\s]++) ++as ++([^,\s]++)$`
        if let Some((left, _right)) = split_alias(work) {
            work = left;
        }

        // Strip off trailing `@stability` flag.
        if let Some((prefix, _flag)) = strip_trailing_stability_flag(work) {
            work = prefix;
        }

        // BC with Composer 1.x: master/trunk/default -> dev-<name>.
        if matches!(work, "master" | "trunk" | "default") {
            return Ok(format!("dev-{work}"));
        }

        // Branch-like `dev-...` (case-insensitive prefix, preserves suffix case).
        if starts_with_ignore_ascii_case(work, "dev-") {
            return Ok(format!("dev-{}", &work[4..]));
        }

        // The patterns below end in `$`, which also holds in front of the one final newline that
        // only the stability strip can leave behind after the trim. PHP keeps that newline in
        // `$version` for its error messages, so it is only left out here.
        let anchored = work.strip_suffix('\n').unwrap_or(work);

        // Strip off build metadata: `^([^,\s+]++)\+[^\s]++$`
        if let Some(before_plus) = strip_build_metadata(anchored) {
            work = before_plus;
        }
        let head = work.strip_suffix('\n').unwrap_or(work);

        // Classical versioning: `^v?(\d{1,5}+)(\.\d++)?(\.\d++)?(\.\d++)?{modifier}$`
        if let Some((base, modifier)) = match_classical_version(head) {
            return Ok(format_normalized_with_modifier(base, modifier));
        }

        // Date/time-based versioning:
        // `^v?(\d{4}(?:[.:-]?\d{2}){1,6}(?:[.:-]?\d{1,3}){0,2}){modifier}$`
        if let Some((date_raw, modifier)) = match_datetime_version(head) {
            let base: String = date_raw
                .chars()
                .map(|c| if c.is_ascii_digit() { c } else { '.' })
                .collect();
            return Ok(format_normalized_with_modifier(base, modifier));
        }

        // Match dev branches: `{(.*?)[.-]?dev$}i`
        if let Some(branch_prefix) = match_trailing_dev_branch(head) {
            let normalized = Self::normalize_branch(branch_prefix);
            if !normalized.contains("dev-") {
                return Ok(normalized);
            }
        }

        let extra_message = if matches_bad_alias_target(full_version, work) {
            format!(" in \"{full_version}\", the alias must be an exact version")
        } else if matches_bad_alias_source(full_version, work) {
            format!(
                " in \"{full_version}\", the alias source must be an exact version, if it is a branch name you should prefix it with dev-"
            )
        } else {
            String::new()
        };

        let message = format!("Invalid version string \"{orig_version}\"{extra_message}");
        Err(Error::InvalidVersion {
            version: orig_version.to_owned(),
            message,
        })
    }

    /// Extracts a numeric alias prefix from a branch name (`VersionParser::parseNumericAliasPrefix` in PHP).
    ///
    /// Returns `Some("2.1.")` for `"2.1.x-dev"`, or `None` (`false` in PHP) for non-numeric branches.
    #[must_use]
    pub fn parse_numeric_alias_prefix(branch: &str) -> Option<String> {
        // `^(?P<version>(\d++\.)*\d++)(?:\.x)?-dev$` (case-insensitive); `$` also holds in
        // front of a final newline.
        let branch = branch.strip_suffix('\n').unwrap_or(branch);
        if branch.len() < 5 || !ends_with_ignore_ascii_case(branch, "-dev") {
            return None;
        }
        let mut head = &branch[..branch.len() - 4];
        if ends_with_ignore_ascii_case(head, ".x") {
            head = &head[..head.len() - 2];
        }
        if is_dotted_digits(head) {
            Some(format!("{head}."))
        } else {
            None
        }
    }

    /// Normalizes a branch name for comparison (`VersionParser::normalizeBranch` in PHP).
    #[must_use]
    pub fn normalize_branch(name: &str) -> String {
        let name = php_trim(name);

        if let Some((p1, p2, p3, p4)) = match_numeric_branch(name) {
            let mut version = String::new();
            version.push_str(p1);
            for part in [p2, p3, p4] {
                match part {
                    Some(seg) => {
                        version.push('.');
                        if matches!(seg, "*" | "X" | "x") {
                            version.push_str("9999999");
                        } else {
                            version.push_str(seg);
                        }
                    }
                    None => version.push_str(".9999999"),
                }
            }
            version.push_str("-dev");
            return version;
        }

        format!("dev-{name}")
    }

    /// Normalizes legacy default branch names (`dev-master`, `dev-default`, `dev-trunk`) to `9999999-dev`
    /// (`VersionParser::normalizeDefaultBranch` in PHP).
    #[must_use]
    pub fn normalize_default_branch(name: &str) -> String {
        if matches!(name, "dev-master" | "dev-default" | "dev-trunk") {
            "9999999-dev".to_owned()
        } else {
            name.to_owned()
        }
    }

    /// Parses a Composer constraint expression into a [`VersionConstraint`]
    /// (`VersionParser::parseConstraints` in PHP).
    pub fn parse_constraints(constraints: &str) -> Result<VersionConstraint, Error> {
        let pretty_constraint = constraints.to_owned();
        let trimmed = php_trim(constraints);

        let or_parts = split_or_constraints(trimmed);
        let mut or_groups = Vec::with_capacity(or_parts.len());

        for or_part in or_parts {
            let and_parts = split_and_constraints(or_part);
            let mut constraint_objects = Vec::new();
            if and_parts.len() > 1 {
                for and_part in and_parts {
                    constraint_objects.extend(Self::parse_constraint(and_part)?);
                }
            } else {
                constraint_objects = Self::parse_constraint(and_parts[0])?;
            }

            let group = if constraint_objects.len() == 1 {
                match constraint_objects.into_iter().next() {
                    Some(c) => c,
                    None => VersionConstraint::MatchAll(MatchAllConstraint::new()),
                }
            } else {
                VersionConstraint::Multi(MultiConstraint::new(constraint_objects, true)?)
            };
            or_groups.push(group);
        }

        let mut parsed = MultiConstraint::create(or_groups, false);
        parsed.set_pretty_string(Some(pretty_constraint));
        Ok(parsed)
    }

    /// Parses one AND group the way `VersionParser::parseConstraint` does in PHP.
    fn parse_constraint(raw: &str) -> Result<Vec<VersionConstraint>, Error> {
        // PCRE's `$` also matches in front of a final newline, and none of the anchored patterns
        // can consume one, so they are applied to the group without that newline. PHP keeps the
        // newline in `$constraint` for `normalize`, for the lower bound of `~` and `^`, and for
        // its messages, until one of the strips below replaces it.
        let carried_newline = raw.ends_with('\n');
        let mut constraint = raw.strip_suffix('\n').unwrap_or(raw);
        let mut shows_newline = carried_newline;

        // Strip off aliasing.
        if let Some((left, _right)) = split_alias(constraint) {
            constraint = left;
            shows_newline = false;
        }

        let mut stability_modifier: Option<&str> = None;

        // Strip `@stability` flag, keeping non-"stable" (case-sensitive!) modifier.
        if let Some((prefix, flag)) = strip_constraint_stability_flag(constraint) {
            constraint = if prefix.is_empty() { "*" } else { prefix };
            if flag != "stable" {
                stability_modifier = Some(flag);
            }
            shows_newline = false;
        }

        // Strip `#refs` on dev branches.
        let with_newline = php_constraint_text(constraint, shows_newline);
        if let Some(stripped) = strip_dev_constraint_ref(&with_newline) {
            constraint = stripped;
            shows_newline = false;
        }

        // Wildcard match-all: `^(v)?[xX*](\.[xX*])*$` (case-insensitive)
        if let Some((has_v, has_extra)) = match_star_all(constraint) {
            if has_v || has_extra {
                return Ok(vec![VersionConstraint::Single(Constraint::new(
                    ">=",
                    "0.0.0.0-dev",
                )?)]);
            }
            return Ok(vec![VersionConstraint::MatchAll(MatchAllConstraint::new())]);
        }

        // Tilde range: `^~>?{versionRegex}$` (case-insensitive)
        if let Some(rest) = constraint.strip_prefix('~') {
            let (is_ruby_op, body) = match rest.strip_prefix('>') {
                Some(after) => (true, after),
                None => (false, rest),
            };
            if let Some(v) = match_version_regex(body) {
                if is_ruby_op {
                    return Err(Error::InvalidConstraint {
                        constraint: php_constraint_text(constraint, shows_newline),
                        message: format!(
                            "Could not parse version constraint {}: Invalid operator \"~>\", you probably meant to use the \"~\" operator",
                            php_constraint_text(constraint, shows_newline)
                        ),
                    });
                }

                let mut position: usize = if v.p4.is_some() {
                    4
                } else if v.p3.is_some() {
                    3
                } else if v.p2.is_some() {
                    2
                } else {
                    1
                };

                if v.x_dev.is_some() {
                    position += 1;
                }

                let stability_suffix =
                    if v.modifier.stability.is_none() && v.modifier.dev.is_none() && v.x_dev.is_none() {
                        "-dev"
                    } else {
                        ""
                    };

                let low_input = format!(
                    "{}{stability_suffix}",
                    php_constraint_text(&constraint[1..], shows_newline)
                );
                let low_version = Self::normalize(&low_input)?;
                let lower_bound = VersionConstraint::Single(Constraint::new(">=", low_version)?);

                let high_position = position.saturating_sub(1).max(1);
                let high_version = format!("{}-dev", manipulate_version_parts(&v, high_position, 1));
                let upper_bound = VersionConstraint::Single(Constraint::new("<", high_version)?);

                return Ok(vec![lower_bound, upper_bound]);
            }
        }

        // Caret range: `^\^{versionRegex}$` (case-insensitive)
        if let Some(body) = constraint.strip_prefix('^')
            && let Some(v) = match_version_regex(body)
        {
            let position = if v.p1 != "0" || v.p2.is_none() {
                1
            } else if v.p2 != Some("0") || v.p3.is_none() {
                2
            } else {
                3
            };

            let stability_suffix =
                if v.modifier.stability.is_none() && v.modifier.dev.is_none() && v.x_dev.is_none() {
                    "-dev"
                } else {
                    ""
                };

            let low_input = format!(
                "{}{stability_suffix}",
                php_constraint_text(&constraint[1..], shows_newline)
            );
            let low_version = Self::normalize(&low_input)?;
            let lower_bound = VersionConstraint::Single(Constraint::new(">=", low_version)?);

            let high_version = format!("{}-dev", manipulate_version_parts(&v, position, 1));
            let upper_bound = VersionConstraint::Single(Constraint::new("<", high_version)?);

            return Ok(vec![lower_bound, upper_bound]);
        }

        // X-Range: `^v?(\d++)(?:\.(\d++))?(?:\.(\d++))?(?:\.[xX*])++$`
        if let Some((p1, p2, p3)) = match_x_range(constraint) {
            let position = if p3.is_some() {
                3
            } else if p2.is_some() {
                2
            } else {
                1
            };

            let parts = VersionRegexMatch {
                p1,
                p2,
                p3,
                p4: None,
                modifier: ModifierMatch::default(),
                x_dev: None,
            };
            let low_version = format!("{}-dev", manipulate_version_parts(&parts, position, 0));
            let high_version = format!("{}-dev", manipulate_version_parts(&parts, position, 1));

            if low_version == "0.0.0.0-dev" {
                return Ok(vec![VersionConstraint::Single(Constraint::new(
                    "<",
                    high_version,
                )?)]);
            }

            return Ok(vec![
                VersionConstraint::Single(Constraint::new(">=", low_version)?),
                VersionConstraint::Single(Constraint::new("<", high_version)?),
            ]);
        }

        // Hyphen range: `^(from) +- +(to)$`
        if let Some((from_str, from_v, to_str, to_v)) = match_hyphen_range(constraint) {
            let low_stability_suffix = if from_v.modifier.stability.is_none()
                && from_v.modifier.dev.is_none()
                && from_v.x_dev.is_none()
            {
                "-dev"
            } else {
                ""
            };

            let low_version = Self::normalize(from_str)?;
            let lower_bound = VersionConstraint::Single(Constraint::new(
                ">=",
                format!("{low_version}{low_stability_suffix}"),
            )?);

            let has_full_to = (to_v.p2.is_some() && to_v.p3.is_some())
                || to_v.modifier.stability.is_some()
                || to_v.modifier.dev.is_some()
                || to_v.x_dev.is_some();

            let upper_bound = if has_full_to {
                let high_version = Self::normalize(to_str)?;
                VersionConstraint::Single(Constraint::new("<=", high_version)?)
            } else {
                // Validate `to` version even when computing incremented upper bound.
                let _ = Self::normalize(to_str)?;
                let high_pos = if to_v.p2.is_none() { 1 } else { 2 };
                let high_version = format!("{}-dev", manipulate_version_parts(&to_v, high_pos, 1));
                VersionConstraint::Single(Constraint::new("<", high_version)?)
            };

            return Ok(vec![lower_bound, upper_bound]);
        }

        // Basic comparators: `^(<>|!=|>=?|<=?|==?)?\s*(.*)`. The pattern has no `$` and `.*`
        // stops at the first newline, so it always matches and the rest of a multi-line group is
        // ignored.
        let with_newline = shows_newline.then(|| format!("{constraint}\n"));
        let working = with_newline.as_deref().unwrap_or(constraint);
        let (op_raw, ver_raw) = match_basic_comparator(working);
        let normalized = match Self::normalize(ver_raw) {
            Ok(version) => Ok(version),
            // Recover from an invalid constraint like foobar-dev which should be dev-foobar.
            Err(err) => match ver_raw.strip_suffix("-dev") {
                Some(stem) if is_simple_branch_chars(ver_raw) => Self::normalize(&format!("dev-{stem}")),
                _ => Err(err),
            },
        };
        let mut version = match normalized {
            Ok(version) => version,
            Err(err) => {
                return Err(Error::InvalidConstraint {
                    constraint: php_constraint_text(constraint, shows_newline),
                    message: format!(
                        "Could not parse version constraint {}: {err}",
                        php_constraint_text(constraint, shows_newline)
                    ),
                });
            }
        };

        let op = if op_raw.is_empty() { "=" } else { op_raw };

        if op != "=="
            && op != "="
            && let Some(stab_mod) = stability_modifier
            && Self::parse_stability(&version) == Stability::Stable
        {
            version.push('-');
            version.push_str(stab_mod);
        } else if (op == "<" || op == ">=")
            && !has_dash_modifier_suffix(ver_raw)
            && !ver_raw.starts_with("dev-")
        {
            version.push_str("-dev");
        }

        Ok(vec![VersionConstraint::Single(Constraint::new(op, version)?)])
    }
}

// ---------------------------------------------------------------------------
// Deterministic ASCII parsing helpers (matching PCRE semantics in linear time)
// ---------------------------------------------------------------------------

fn is_php_trim_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\0')
}

fn php_trim(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut start = 0;
    while start < bytes.len() && is_php_trim_byte(bytes[start]) {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && is_php_trim_byte(bytes[end - 1]) {
        end -= 1;
    }
    &s[start..end]
}

fn is_pcre_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0C' | b'\x0B')
}

fn is_non_comma_space(b: u8) -> bool {
    b != b',' && !is_pcre_space(b)
}

/// Matches `^([^,\s]++) ++as ++([^,\s]++)$`.
fn split_alias(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && is_non_comma_space(bytes[i]) {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let left = &s[..i];
    let sp1_start = i;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    if i == sp1_start {
        return None;
    }
    if !s[i..].starts_with("as") {
        return None;
    }
    i += 2;
    let sp2_start = i;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    if i == sp2_start || i >= bytes.len() {
        return None;
    }
    let right_start = i;
    while i < bytes.len() && is_non_comma_space(bytes[i]) {
        i += 1;
    }
    if i != bytes.len() {
        return None;
    }
    Some((left, &s[right_start..]))
}

fn match_stability_word_ci(s: &str) -> bool {
    s.eq_ignore_ascii_case("stable")
        || s.eq_ignore_ascii_case("RC")
        || s.eq_ignore_ascii_case("beta")
        || s.eq_ignore_ascii_case("alpha")
        || s.eq_ignore_ascii_case("dev")
}

/// Replaces every `{#.+$}` match with nothing, as `parseStability` does first. `.` stops at a
/// newline and `$` also holds in front of a final newline, so a `#` is removed together with the
/// rest of its line when at least one byte follows it up to the end of the string or a final
/// newline.
fn strip_hash_refs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(hash) = rest.find('#') {
        out.push_str(&rest[..hash]);
        let tail = &rest[hash + 1..];
        match tail.find('\n') {
            None if !tail.is_empty() => return out,
            Some(newline) if newline > 0 && newline + 1 == tail.len() => {
                out.push('\n');
                return out;
            }
            _ => {}
        }
        out.push('#');
        rest = tail;
    }
    out.push_str(rest);
    out
}

const STABILITY_FLAG_WORDS: [&str; 5] = ["stable", "RC", "beta", "alpha", "dev"];

/// Matches `@(?:stable|RC|beta|alpha|dev)$` (case-insensitive).
fn strip_trailing_stability_flag(s: &str) -> Option<(&str, &str)> {
    let at = s.rfind('@')?;
    let flag = &s[at + 1..];
    if match_stability_word_ci(flag) {
        Some((&s[..at], flag))
    } else {
        None
    }
}

/// Matches `^([^,\s]*?)@(stable|RC|beta|alpha|dev)$` (case-insensitive).
fn strip_constraint_stability_flag(s: &str) -> Option<(&str, &str)> {
    let (prefix, flag) = strip_trailing_stability_flag(s)?;
    if prefix.bytes().all(is_non_comma_space) {
        Some((prefix, flag))
    } else {
        None
    }
}

/// Matches `^([^,\s+]++)\+[^\s]++$`.
fn strip_build_metadata(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && is_non_comma_space(bytes[i]) && bytes[i] != b'+' {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b'+' {
        return None;
    }
    let rest = &bytes[i + 1..];
    if rest.is_empty() || rest.iter().any(|&b| is_pcre_space(b)) {
        return None;
    }
    Some(&s[..i])
}

/// Matches `^(dev-[^,\s@]+?|[^,\s@]+?\.x-dev)#.+$` (case-insensitive): the lazy group grows to
/// the first `#` whose prefix is a branch name and whose rest is one line of text, as `.`
/// stops at a newline and `$` holds before one final newline only.
fn strip_dev_constraint_ref(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    // The prefix may not contain a comma, whitespace or `@`.
    let prefix_end = bytes
        .iter()
        .position(|&b| !is_non_comma_space(b) || b == b'@')
        .unwrap_or(bytes.len());

    // `.+` stops at the first newline, and `$` holds only when that newline is the last byte.
    let first_newline = s.find('\n').unwrap_or(0);

    for (hash, &b) in bytes.iter().enumerate() {
        if b != b'#' {
            continue;
        }
        let prefix = &s[..hash];
        if hash > prefix_end {
            break;
        }
        let interior_newline = hash < first_newline && first_newline + 1 != bytes.len();
        if hash + 1 == bytes.len() || interior_newline {
            continue;
        }
        let branch = (prefix.len() > 4 && starts_with_ignore_ascii_case(prefix, "dev-"))
            || (prefix.len() > 6 && ends_with_ignore_ascii_case(prefix, ".x-dev"));
        if branch {
            return Some(prefix);
        }
    }
    None
}

/// Matches `^(v)?[xX*](\.[xX*])*$` (case-insensitive).
fn match_star_all(s: &str) -> Option<(bool, bool)> {
    let (has_v, rest) = if s.starts_with(['v', 'V']) {
        (true, &s[1..])
    } else {
        (false, s)
    };
    let bytes = rest.as_bytes();
    if bytes.is_empty() || !matches!(bytes[0], b'x' | b'X' | b'*') {
        return None;
    }
    let mut i = 1;
    let mut has_extra = false;
    while i < bytes.len() {
        if bytes[i] != b'.' || i + 1 >= bytes.len() || !matches!(bytes[i + 1], b'x' | b'X' | b'*') {
            return None;
        }
        has_extra = true;
        i += 2;
    }
    Some((has_v, has_extra))
}

#[derive(Debug, Clone, Copy, Default)]
struct ModifierMatch<'a> {
    stability: Option<&'a str>,
    nums: Option<&'a str>,
    dev: Option<&'a str>,
}

const STABILITY_TOKENS: &[&str] = &["stable", "beta", "b", "RC", "alpha", "a", "patch", "pl", "p"];

/// Matches `[._-]?(?:(stable|beta|b|RC|alpha|a|patch|pl|p)((?:[.-]?\d+)*+)?)?([.-]?dev)?`
/// anchored at the start of `s`, requiring it to consume the entire `s`.
fn match_modifier_exact(s: &str) -> Option<ModifierMatch<'_>> {
    // Try with optional leading delimiter consumed first (greedy `[._-]?`), then without.
    let bytes = s.as_bytes();
    let has_lead = bytes.first().is_some_and(|&b| matches!(b, b'.' | b'_' | b'-'));

    let starts: &[usize] = if has_lead { &[1, 0] } else { &[0] };

    for &start in starts {
        let rest = &s[start..];
        // Branch 1: try matching stability word (greedy `(?:...)?`).
        for &tok in STABILITY_TOKENS {
            if starts_with_ignore_ascii_case(rest, tok) {
                let stab_slice = &rest[..tok.len()];
                let after_stab = &rest[tok.len()..];
                // Possessive `((?:[.-]?\d+)*+)`
                let num_len = consume_modifier_nums(after_stab);
                let nums_slice = if num_len > 0 {
                    Some(&after_stab[..num_len])
                } else {
                    None
                };
                let tail = &after_stab[num_len..];
                if let Some(dev) = match_optional_dev_exact(tail) {
                    return Some(ModifierMatch {
                        stability: Some(stab_slice),
                        nums: nums_slice,
                        dev,
                    });
                }
            }
        }
        // Branch 2: no stability word, only optional dev.
        if let Some(dev) = match_optional_dev_exact(rest) {
            return Some(ModifierMatch {
                stability: None,
                nums: None,
                dev,
            });
        }
    }

    None
}

fn consume_modifier_nums(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let mut j = i;
        if matches!(bytes[j], b'.' | b'-') {
            j += 1;
        }
        let d_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == d_start {
            break;
        }
        i = j;
    }
    i
}

/// Matches `^([.-]?dev)?$` (case-insensitive). Returns `Some(None)` on empty, `Some(Some(s))` on dev match.
fn match_optional_dev_exact(s: &str) -> Option<Option<&str>> {
    if s.is_empty() {
        return Some(None);
    }
    if s.eq_ignore_ascii_case("dev") {
        return Some(Some(s));
    }
    if s.len() == 4 && matches!(s.as_bytes()[0], b'.' | b'-') && s[1..].eq_ignore_ascii_case("dev") {
        return Some(Some(s));
    }
    None
}

/// Finds the leftmost match of `{modifierRegex}(?:\+.*)?$` in an already lowercased string.
///
/// The modifier never consumes `+` or a newline, so from a given start it can only end at the
/// first `+` or newline after it, or at the end of the string. `$` holds at the end and in
/// front of a final newline, and after a `+` only when the rest of the line is the end too.
fn find_trailing_modifier_with_build(s: &str) -> Option<ModifierMatch<'_>> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let is_stop = |b: u8| matches!(b, b'+' | b'\n');

    // Whether `$` can hold right after the `+` or newline at `p`.
    let finishes = |p: usize| {
        if bytes[p] == b'\n' {
            return p + 1 == len;
        }
        let mut q = p + 1;
        while q < len && bytes[q] != b'\n' {
            q += 1;
        }
        q == len || q + 1 == len
    };

    let mut stop = 0;
    while stop < len && !is_stop(bytes[stop]) {
        stop += 1;
    }
    let mut finishable = stop == len || finishes(stop);

    for i in 0..=len {
        if i > stop {
            stop += 1;
            while stop < len && !is_stop(bytes[stop]) {
                stop += 1;
            }
            finishable = stop == len || finishes(stop);
        }
        // A match that starts inside a multi-byte character could only be the empty modifier
        // in front of a `+` or at the end, and both are character boundaries.
        if finishable
            && s.is_char_boundary(i)
            && let Some(m) = match_modifier_exact(&s[i..stop])
        {
            return Some(m);
        }
    }
    // preg_match always succeeds: the empty modifier matches in front of the end.
    Some(ModifierMatch::default())
}

fn expand_stability(stability: &str) -> String {
    let lower = stability.to_ascii_lowercase();
    match lower.as_str() {
        "a" => "alpha".to_owned(),
        "b" => "beta".to_owned(),
        "p" | "pl" => "patch".to_owned(),
        "rc" => "RC".to_owned(),
        _ => lower,
    }
}

fn format_normalized_with_modifier(mut base: String, m: ModifierMatch<'_>) -> String {
    if let Some(stab) = m.stability {
        // Case-sensitive check matches PHP: `if ('stable' === $matches[$index]) return $version;`
        if stab == "stable" {
            return base;
        }
        base.push('-');
        base.push_str(&expand_stability(stab));
        if let Some(nums) = m.nums {
            base.push_str(nums.trim_start_matches(['.', '-']));
        }
    }
    if m.dev.is_some() {
        base.push_str("-dev");
    }
    base
}

/// Matches `^v?(\d{1,5}+)(\.\d++)?(\.\d++)?(\.\d++)?{modifierRegex}$` (case-insensitive).
fn match_classical_version(s: &str) -> Option<(String, ModifierMatch<'_>)> {
    let rest = if s.starts_with(['v', 'V']) { &s[1..] } else { s };
    let bytes = rest.as_bytes();
    // Possessive `\d{1,5}+`: count all consecutive leading digits; if 0 or > 5, fail!
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i > 5 {
        return None;
    }
    let p1 = &rest[..i];

    let mut segs: [Option<&str>; 3] = [None, None, None];
    for seg in &mut segs {
        if i < bytes.len() && bytes[i] == b'.' {
            let d_start = i + 1;
            let mut d_end = d_start;
            while d_end < bytes.len() && bytes[d_end].is_ascii_digit() {
                d_end += 1;
            }
            if d_end > d_start {
                *seg = Some(&rest[i..d_end]);
                i = d_end;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    let modifier = match_modifier_exact(&rest[i..])?;
    let mut base = String::with_capacity(p1.len() + 12);
    base.push_str(p1);
    for seg in segs {
        base.push_str(seg.unwrap_or(".0"));
    }
    Some((base, modifier))
}

/// Matches `^v?(\d{4}(?:[.:-]?\d{2}){1,6}(?:[.:-]?\d{1,3}){0,2}){modifierRegex}$` (case-insensitive).
fn match_datetime_version(s: &str) -> Option<(&str, ModifierMatch<'_>)> {
    let rest = if s.starts_with(['v', 'V']) { &s[1..] } else { s };
    let bytes = rest.as_bytes();
    if bytes.len() < 4 || !bytes[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }

    // Explore greedy-first matches for `{1,6}` of `[.:-]?\d{2}` then `{0,2}` of `[.:-]?\d{1,3}`.
    fn try_tail<'a>(rest: &'a str, pos: usize, tail_left: usize) -> Option<(&'a str, ModifierMatch<'a>)> {
        let bytes = rest.as_bytes();
        // Greedy: try consuming another `[.:-]?\d{1,3}` first (3 digits, then 2, then 1).
        if tail_left > 0 && pos < bytes.len() {
            let d_start = if matches!(bytes[pos], b'.' | b':' | b'-') {
                pos + 1
            } else {
                pos
            };
            let mut max_d = 0;
            while max_d < 3 && d_start + max_d < bytes.len() && bytes[d_start + max_d].is_ascii_digit() {
                max_d += 1;
            }
            for take in (1..=max_d).rev() {
                if let Some(found) = try_tail(rest, d_start + take, tail_left - 1) {
                    return Some(found);
                }
            }
        }
        // Then try finishing with modifierRegex.
        if let Some(m) = match_modifier_exact(&rest[pos..]) {
            return Some((&rest[..pos], m));
        }
        None
    }

    fn try_pairs<'a>(rest: &'a str, pos: usize, count: usize) -> Option<(&'a str, ModifierMatch<'a>)> {
        let bytes = rest.as_bytes();
        // Greedy: try taking another `[.:-]?\d{2}` up to 6 times first.
        if count < 6 && pos < bytes.len() {
            let d_start = if matches!(bytes[pos], b'.' | b':' | b'-') {
                pos + 1
            } else {
                pos
            };
            if d_start + 2 <= bytes.len()
                && bytes[d_start].is_ascii_digit()
                && bytes[d_start + 1].is_ascii_digit()
                && let Some(found) = try_pairs(rest, d_start + 2, count + 1)
            {
                return Some(found);
            }
        }
        if count >= 1 {
            return try_tail(rest, pos, 2);
        }
        None
    }

    try_pairs(rest, 4, 0)
}

/// Matches `{(.*?)[.-]?dev$}i`: `.` does not cross a newline, so the lazy group starts on the
/// last line, and the optional separator is taken when it is on that line too.
fn match_trailing_dev_branch(s: &str) -> Option<&str> {
    if !ends_with_ignore_ascii_case(s, "dev") {
        return None;
    }
    let line_start = s.rfind('\n').map_or(0, |pos| pos + 1);
    let end = s.len() - 3;
    let start = if end > line_start && matches!(s.as_bytes()[end - 1], b'.' | b'-') {
        end - 1
    } else {
        end
    };
    Some(&s[line_start..start])
}

fn matches_bad_alias_target(full_version: &str, version: &str) -> bool {
    // `{ +as +<version>(?:@(?:stable|RC|beta|alpha|dev))?$}`, case-sensitive, where `$` also
    // holds in front of a final newline.
    let ends_with_alias = |text: &str| {
        text.strip_suffix(version).is_some_and(preceded_by_as)
            || STABILITY_FLAG_WORDS.iter().any(|&word| {
                text.strip_suffix(word)
                    .and_then(|text| text.strip_suffix('@'))
                    .and_then(|text| text.strip_suffix(version))
                    .is_some_and(preceded_by_as)
            })
    };
    ends_with_alias(full_version) || full_version.strip_suffix('\n').is_some_and(ends_with_alias)
}

/// Whether `before` ends with ` +as +`: at least one space, `as`, at least one space.
fn preceded_by_as(before: &str) -> bool {
    let without_spaces = before.trim_end_matches(' ');
    if without_spaces.len() == before.len() {
        return false;
    }
    without_spaces
        .strip_suffix("as")
        .is_some_and(|rest| rest.ends_with(' '))
}

fn matches_bad_alias_source(full_version: &str, version: &str) -> bool {
    // `{^<version>(?:@(?:stable|RC|beta|alpha|dev))? +as +}`, case-sensitive.
    let Some(mut rest) = full_version.strip_prefix(version) else {
        return false;
    };
    if let Some(after_at) = rest.strip_prefix('@') {
        for &word in &STABILITY_FLAG_WORDS {
            if let Some(after_word) = after_at.strip_prefix(word) {
                rest = after_word;
                break;
            }
        }
    }
    let trimmed_left = rest.trim_start_matches(' ');
    if trimmed_left.len() == rest.len() {
        return false;
    }
    let Some(after_as) = trimmed_left.strip_prefix("as") else {
        return false;
    };
    after_as.starts_with(' ')
}

fn is_dotted_digits(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    for part in s.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    true
}

type NumericBranchParts<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<&'a str>);

/// Matches `^v?(\d++)(\.(?:\d++|[xX*]))?(\.(?:\d++|[xX*]))?(\.(?:\d++|[xX*]))?$` (case-insensitive).
fn match_numeric_branch(s: &str) -> Option<NumericBranchParts<'_>> {
    let rest = if s.starts_with(['v', 'V']) { &s[1..] } else { s };
    let mut parts = rest.split('.');
    let p1 = parts.next()?;
    if p1.is_empty() || !p1.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut extra: [Option<&str>; 3] = [None, None, None];
    for (idx, part) in parts.enumerate() {
        if idx >= 3 {
            return None;
        }
        let valid =
            matches!(part, "x" | "X" | "*") || (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
        if !valid {
            return None;
        }
        extra[idx] = Some(part);
    }
    Some((p1, extra[0], extra[1], extra[2]))
}

/// The text PHP puts in a constraint error message: `$constraint`, with the final newline
/// that its anchored patterns let stand, when no strip has replaced the variable yet.
fn php_constraint_text(text: &str, carries_newline: bool) -> String {
    if carries_newline {
        format!("{text}\n")
    } else {
        text.to_owned()
    }
}

/// Splits by `\s*\|\|?\s*` matching PHP `preg_split`.
fn split_or_constraints(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;

    while i < bytes.len() {
        let ws_start = i;
        while i < bytes.len() && is_pcre_space(bytes[i]) {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'|' {
            out.push(&s[start..ws_start]);
            i += 1;
            if i < bytes.len() && bytes[i] == b'|' {
                i += 1;
            }
            while i < bytes.len() && is_pcre_space(bytes[i]) {
                i += 1;
            }
            start = i;
        } else {
            if i == ws_start {
                i += 1;
            }
        }
    }
    out.push(&s[start..]);
    out
}

/// Splits by `(?<!^|as|[=>< ,]) *(?<!-)[, ](?!-) *(?!,|as|$)` matching PHP `preg_split`.
fn split_and_constraints(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut seg_start = 0;
    let mut i = 0;

    while i < bytes.len() {
        // Check `(?<!^|as|[=>< ,])` at position `i`.
        let lb_ok = i > 0
            && !matches!(bytes[i - 1], b'=' | b'>' | b'<' | b' ' | b',')
            && !(i >= 2 && bytes[i - 2] == b'a' && bytes[i - 1] == b's');

        if lb_ok {
            // Greedy ` *` before `[, ]`
            let mut sp_end = i;
            while sp_end < bytes.len() && bytes[sp_end] == b' ' {
                sp_end += 1;
            }

            // Try matching `[, ]` at `j` from `sp_end` down to `i` (greedy ` *` tries longest first).
            let mut matched_end: Option<usize> = None;
            let mut j = sp_end;
            loop {
                if j < bytes.len() && (bytes[j] == b',' || bytes[j] == b' ') {
                    let prev_is_dash = j > 0 && bytes[j - 1] == b'-';
                    let next_is_dash = j + 1 < bytes.len() && bytes[j + 1] == b'-';
                    if !prev_is_dash && !next_is_dash {
                        let mut m = j + 1;
                        while m < bytes.len() && bytes[m] == b' ' {
                            m += 1;
                        }
                        // `(?!,|as|$)`, where `$` also holds in front of a final newline.
                        let la_ok = m < bytes.len()
                            && bytes[m] != b','
                            && !(m + 1 == bytes.len() && bytes[m] == b'\n')
                            && !s[m..].starts_with("as");
                        // The second ` *` is greedy but backtracks: giving back one space leaves
                        // the lookahead on a space, which always passes.
                        if la_ok {
                            matched_end = Some(m);
                            break;
                        }
                        if m > j + 1 {
                            matched_end = Some(m - 1);
                            break;
                        }
                    }
                }
                if j == i {
                    break;
                }
                j -= 1;
            }

            if let Some(end) = matched_end {
                out.push(&s[seg_start..i]);
                seg_start = end;
                i = end;
                continue;
            }
        }
        i += 1;
    }

    out.push(&s[seg_start..]);
    out
}

#[derive(Debug, Clone, Copy)]
struct VersionRegexMatch<'a> {
    p1: &'a str,
    p2: Option<&'a str>,
    p3: Option<&'a str>,
    p4: Option<&'a str>,
    modifier: ModifierMatch<'a>,
    x_dev: Option<&'a str>,
}

/// Matches `^v?(\d++)(?:\.(\d++))?(?:\.(\d++))?(?:\.(\d++))?(?:{modifierRegex}|\.([xX*][.-]?dev))(?:\+[^\s]+)?$`
/// (case-insensitive).
fn match_version_regex(s: &str) -> Option<VersionRegexMatch<'_>> {
    let rest = if s.starts_with(['v', 'V']) { &s[1..] } else { s };
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let p1 = &rest[..i];

    let mut segs: [Option<&str>; 3] = [None, None, None];
    for seg in &mut segs {
        if i < bytes.len() && bytes[i] == b'.' {
            let d_start = i + 1;
            let mut d_end = d_start;
            while d_end < bytes.len() && bytes[d_end].is_ascii_digit() {
                d_end += 1;
            }
            if d_end > d_start {
                *seg = Some(&rest[d_start..d_end]);
                i = d_end;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    let tail = &rest[i..];
    // Optional build metadata `(?:\+[^\s]+)?$`
    let tail_no_build = match tail.find('+') {
        Some(plus) if plus + 1 < tail.len() && !tail[plus + 1..].bytes().any(is_pcre_space) => &tail[..plus],
        _ => tail,
    };

    // Try `{modifierRegex}` first, then `\.([xX*][.-]?dev)`.
    if let Some(m) = match_modifier_exact(tail_no_build) {
        return Some(VersionRegexMatch {
            p1,
            p2: segs[0],
            p3: segs[1],
            p4: segs[2],
            modifier: m,
            x_dev: None,
        });
    }

    if let Some(after_dot) = tail_no_build.strip_prefix('.')
        && let Some(first) = after_dot.as_bytes().first().copied()
        && matches!(first, b'x' | b'X' | b'*')
    {
        let after_x = &after_dot[1..];
        if let Some(Some(_)) = match_optional_dev_exact(after_x) {
            return Some(VersionRegexMatch {
                p1,
                p2: segs[0],
                p3: segs[1],
                p4: segs[2],
                modifier: ModifierMatch::default(),
                x_dev: Some(after_dot),
            });
        }
    }

    None
}

fn manipulate_version_parts(v: &VersionRegexMatch<'_>, position: usize, increment: u64) -> String {
    let mut parts: [&str; 4] = [v.p1, v.p2.unwrap_or(""), v.p3.unwrap_or(""), v.p4.unwrap_or("")];
    for (idx, part) in parts.iter_mut().enumerate() {
        if idx + 1 > position {
            *part = "0";
        }
    }
    let incremented = (increment > 0).then(|| php_increment(parts[position - 1], increment));
    parts[position - 1] = incremented.as_deref().unwrap_or(parts[position - 1]);

    format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3])
}

/// Adds `increment` to a group of digits the way PHP's `+=` does on a numeric string: the sum
/// is exact while it fits in a 64-bit integer, and beyond that it is a float, which PHP prints
/// with 14 significant digits.
fn php_increment(digits: &str, increment: u64) -> String {
    const PHP_INT_MAX: u64 = i64::MAX as u64;
    let significant = digits.trim_start_matches('0');
    let significant = if significant.is_empty() { "0" } else { significant };

    let exact = if significant.len() <= 19 {
        significant
            .parse::<u64>()
            .ok()
            .filter(|value| *value <= PHP_INT_MAX)
            .and_then(|value| value.checked_add(increment))
            .filter(|sum| *sum <= PHP_INT_MAX)
    } else {
        None
    };
    if let Some(sum) = exact {
        return sum.to_string();
    }

    let sum = digits.parse::<f64>().unwrap_or(0.0) + increment as f64;
    if sum.is_infinite() {
        return "INF".to_owned();
    }
    // Like `%.14G`: 14 significant digits with trailing zeros dropped and an exponent of at
    // least two digits. PHP then adds `.0` when the result has no decimal point.
    let scientific = format!("{sum:.13e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    let exponent = exponent.parse::<i32>().unwrap_or(0);
    if mantissa.contains('.') {
        format!("{mantissa}E{exponent:+03}")
    } else {
        format!("{mantissa}.0E{exponent:+03}")
    }
}

/// Matches `^v?(\d++)(?:\.(\d++))?(?:\.(\d++))?(?:\.[xX*])++$`.
fn match_x_range(s: &str) -> Option<(&str, Option<&str>, Option<&str>)> {
    let rest = s.strip_prefix('v').unwrap_or(s);
    let mut nums: Vec<&str> = Vec::with_capacity(3);
    let mut wild_count = 0usize;

    for part in rest.split('.') {
        if wild_count == 0 && !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
            if nums.len() >= 3 {
                return None;
            }
            nums.push(part);
        } else if matches!(part, "x" | "X" | "*") {
            wild_count += 1;
        } else {
            return None;
        }
    }

    if nums.is_empty() || wild_count == 0 {
        return None;
    }

    Some((nums[0], nums.get(1).copied(), nums.get(2).copied()))
}

/// Matches `^(from) +- +(to)$` where both `from` and `to` match `versionRegex`.
fn match_hyphen_range(s: &str) -> Option<(&str, VersionRegexMatch<'_>, &str, VersionRegexMatch<'_>)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'-' && i > 0 && bytes[i - 1] == b' ' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
            let mut left_end = i;
            while left_end > 0 && bytes[left_end - 1] == b' ' {
                left_end -= 1;
            }
            let mut right_start = i + 1;
            while right_start < bytes.len() && bytes[right_start] == b' ' {
                right_start += 1;
            }
            let from_str = &s[..left_end];
            let to_str = &s[right_start..];
            if let (Some(from_v), Some(to_v)) = (match_version_regex(from_str), match_version_regex(to_str)) {
                return Some((from_str, from_v, to_str, to_v));
            }
        }
        i += 1;
    }
    None
}

/// Matches `^(<>|!=|>=?|<=?|==?)?\s*(.*)`: `.*` does not cross a newline and the pattern has
/// no `$`, so it always matches and whatever follows the first newline is left out.
fn match_basic_comparator(s: &str) -> (&str, &str) {
    let (op, rest) = if let Some(r) = s.strip_prefix("<>") {
        ("<>", r)
    } else if let Some(r) = s.strip_prefix("!=") {
        ("!=", r)
    } else if let Some(r) = s.strip_prefix(">=") {
        (">=", r)
    } else if let Some(r) = s.strip_prefix("<=") {
        ("<=", r)
    } else if let Some(r) = s.strip_prefix("==") {
        ("==", r)
    } else if let Some(r) = s.strip_prefix('>') {
        (">", r)
    } else if let Some(r) = s.strip_prefix('<') {
        ("<", r)
    } else if let Some(r) = s.strip_prefix('=') {
        ("=", r)
    } else {
        ("", s)
    };

    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() && is_pcre_space(bytes[i]) {
        i += 1;
    }
    let ver = match rest[i..].find('\n') {
        Some(newline) => &rest[i..i + newline],
        None => &rest[i..],
    };
    (op, ver)
}

fn is_simple_branch_chars(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'/'))
}

/// Matches `/-{modifierRegex}$/i`.
fn has_dash_modifier_suffix(s: &str) -> bool {
    for (idx, b) in s.bytes().enumerate() {
        if b == b'-' && match_modifier_exact(&s[idx + 1..]).is_some() {
            return true;
        }
    }
    false
}

fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.as_bytes()
        .get(..prefix.len())
        .is_some_and(|b| b.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn ends_with_ignore_ascii_case(s: &str, suffix: &str) -> bool {
    s.len()
        .checked_sub(suffix.len())
        .and_then(|start| s.as_bytes().get(start..))
        .is_some_and(|b| b.eq_ignore_ascii_case(suffix.as_bytes()))
}
