//! Observable PHP `version_compare` implementation.
//!
//! Implemented from the documented and observed behaviour of PHP 8.5's `version_compare`,
//! without porting any C source code.

use std::cmp::Ordering;

use crate::constraint::Operator;

/// Compares two version strings using PHP's `version_compare` ordering rules.
///
/// Matches PHP's `version_compare($a, $b)` two-argument return value (`-1`, `0`, `1`).
#[must_use]
pub fn php_version_compare(a: &str, b: &str) -> Ordering {
    if a.is_empty() && b.is_empty() {
        return Ordering::Equal;
    }
    if a.is_empty() {
        return Ordering::Less;
    }
    if b.is_empty() {
        return Ordering::Greater;
    }

    let ca = canonicalize(a);
    let cb = canonicalize(b);

    let ta: Vec<&str> = ca.split('.').collect();
    let tb: Vec<&str> = cb.split('.').collect();

    let max_len = ta.len().max(tb.len());
    for i in 0..max_len {
        let ord = match (ta.get(i).copied(), tb.get(i).copied()) {
            (Some(sa), Some(sb)) => compare_tokens(sa, sb),
            (None, Some(sb)) => compare_rank(RANK_HASH, token_rank(sb)),
            (Some(sa), None) => compare_rank(token_rank(sa), RANK_HASH),
            (None, None) => Ordering::Equal,
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }

    Ordering::Equal
}

/// Evaluates `php_version_compare(a, b)` against an [`Operator`].
///
/// Matches PHP's `version_compare($a, $b, $operator)`.
#[must_use]
pub fn php_version_compare_op(a: &str, b: &str, op: Operator) -> bool {
    let ord = php_version_compare(a, b);
    match op {
        Operator::Eq => ord == Ordering::Equal,
        Operator::Ne => ord != Ordering::Equal,
        Operator::Lt => ord == Ordering::Less,
        Operator::Le => ord != Ordering::Greater,
        Operator::Gt => ord == Ordering::Greater,
        Operator::Ge => ord != Ordering::Less,
    }
}

const RANK_UNKNOWN: u8 = 0;
const RANK_DEV: u8 = 1;
const RANK_ALPHA: u8 = 2;
const RANK_BETA: u8 = 3;
const RANK_RC: u8 = 4;
const RANK_HASH: u8 = 5;
const RANK_NUMERIC: u8 = 6;
const RANK_PL: u8 = 7;

fn canonicalize(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 4);
    let mut prev_kind: u8 = 0; // 0 = start/dot, 1 = digit, 2 = non-digit

    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if matches!(b, b'_' | b'-' | b'+' | b'.') {
            if prev_kind != 0 || out.is_empty() {
                out.push('.');
            }
            prev_kind = 0;
            i += 1;
            continue;
        }

        if b.is_ascii_digit() {
            if prev_kind == 2 {
                out.push('.');
            }
            out.push(b as char);
            prev_kind = 1;
            i += 1;
        } else {
            if prev_kind == 1 {
                out.push('.');
            }
            // Copy one full UTF-8 character safely.
            let rest = &input[i..];
            if let Some(ch) = rest.chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
            prev_kind = 2;
        }
    }

    // Trailing separators do not introduce extra tokens (e.g. `1.0.` == `1.0`).
    while out.len() > 1 && out.ends_with('.') {
        out.pop();
    }

    out
}

fn is_numeric_token(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

fn parse_php_int(s: &str) -> i64 {
    let mut acc: u64 = 0;
    let max = i64::MAX as u64;
    for &b in s.as_bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        let digit = u64::from(b - b'0');
        acc = acc.saturating_mul(10).saturating_add(digit);
        if acc >= max {
            return i64::MAX;
        }
    }
    acc as i64
}

fn token_rank(s: &str) -> u8 {
    if is_numeric_token(s) {
        return RANK_NUMERIC;
    }
    if s == "#" || s.starts_with('#') {
        return RANK_HASH;
    }
    if s.starts_with("dev") {
        return RANK_DEV;
    }
    if s.starts_with("alpha") || s.starts_with('a') {
        return RANK_ALPHA;
    }
    if s.starts_with("beta") || s.starts_with('b') {
        return RANK_BETA;
    }
    if s.starts_with("RC") || s.starts_with("rc") {
        return RANK_RC;
    }
    if s.starts_with("pl") || s.starts_with('p') {
        return RANK_PL;
    }
    RANK_UNKNOWN
}

fn compare_tokens(a: &str, b: &str) -> Ordering {
    if is_numeric_token(a) && is_numeric_token(b) {
        return parse_php_int(a).cmp(&parse_php_int(b));
    }
    compare_rank(token_rank(a), token_rank(b))
}

fn compare_rank(a: u8, b: u8) -> Ordering {
    a.cmp(&b)
}
