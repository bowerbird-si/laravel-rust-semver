//! Observable PHP `version_compare` implementation.
//!
//! Implemented from the documented and observed behaviour of PHP 8.5's `version_compare`,
//! without porting any C source code.

use std::cmp::Ordering;

use crate::constraint::Operator;

/// The order PHP gives to a word that is not a number: an unknown word sorts below `dev`, then
/// come `dev`, `alpha`/`a`, `beta`/`b`, `RC`/`rc`, `#` and `pl`/`p`. Only the first letters of a
/// word decide, and they are case-sensitive.
const UNKNOWN: i8 = -1;
const HASH: i8 = 4;

fn word_order(word: &[u8]) -> i8 {
    match word {
        [b'd', b'e', b'v', ..] => 0,
        [b'a', ..] => 1,
        [b'b', ..] => 2,
        [b'R', b'C', ..] | [b'r', b'c', ..] => 3,
        [b'#', ..] => HASH,
        [b'p', ..] => 5,
        _ => UNKNOWN,
    }
}

/// The leading digits of a word as 64-bit PHP reads them: a value that does not fit in 64 bits
/// saturates at `PHP_INT_MAX`.
fn leading_number(word: &[u8]) -> i64 {
    let mut value: u64 = 0;
    for &b in word {
        if !b.is_ascii_digit() {
            break;
        }
        value = value.saturating_mul(10).saturating_add(u64::from(b - b'0'));
        if value >= i64::MAX as u64 {
            return i64::MAX;
        }
    }
    value as i64
}

fn compare_words(a: &[u8], b: &[u8]) -> Ordering {
    match (
        a.first().is_some_and(u8::is_ascii_digit),
        b.first().is_some_and(u8::is_ascii_digit),
    ) {
        (true, true) => leading_number(a).cmp(&leading_number(b)),
        (false, false) => word_order(a).cmp(&word_order(b)),
        // A number ranks as `#` against a word.
        (true, false) => HASH.cmp(&word_order(b)),
        (false, true) => word_order(a).cmp(&HASH),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nothing was read yet.
    Before,
    /// A word is open from `start`.
    Word,
    /// A dot was written and the next word has not started.
    Gap,
    Done,
}

/// One string cut into the words `version_compare` compares. PHP turns separators and every
/// byte that is neither a letter nor a digit into a dot, puts a dot between a digit and the byte
/// after it when the two differ in kind, never writes two dots in a row, and compares
/// dot-separated words. A string that starts with `#` is only cut at dots, and every string ends
/// at its first NUL byte.
#[derive(Clone, Copy)]
struct Tokens<'a> {
    bytes: &'a [u8],
    /// The next byte to read, the byte before it, the last byte written and where the open word
    /// starts.
    pos: usize,
    prev: u8,
    last: u8,
    start: usize,
    state: State,
    canonical: bool,
    /// `next_token` returned `None`, so nothing of the string is left.
    spent: bool,
}

impl<'a> Tokens<'a> {
    /// `bytes` must hold at least one byte before any NUL byte.
    const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            prev: 0,
            last: 0,
            start: 0,
            state: State::Before,
            canonical: bytes[0] != b'#',
            spent: false,
        }
    }

    /// PHP's strings end at a NUL byte.
    fn byte(&self, pos: usize) -> Option<u8> {
        self.bytes.get(pos).copied().filter(|&b| b != 0)
    }

    /// The next word, or `None` once nothing but an empty word after a final dot is left.
    fn next_token(&mut self) -> Option<&'a [u8]> {
        let word = self.scan_token();
        if word.is_none() {
            self.spent = true;
        }
        word
    }

    /// What is left of the string from the word `next_token` returned last on, rewritten the way
    /// PHP rewrites what it compares: `None` once `next_token` returned `None`.
    fn rest(&self) -> Option<Vec<u8>> {
        if self.spent {
            return None;
        }
        let end = (self.start..)
            .find(|&i| self.byte(i).is_none())
            .unwrap_or(self.bytes.len());
        let suffix = &self.bytes[self.start..end];
        // PHP only leaves a string that starts with `#` as it is.
        Some(if !self.canonical && suffix[0] == b'#' {
            suffix.to_vec()
        } else {
            rewritten(suffix)
        })
    }

    fn scan_token(&mut self) -> Option<&'a [u8]> {
        if self.state == State::Done {
            return None;
        }
        if !self.canonical {
            let end = (self.pos..)
                .find(|&i| matches!(self.byte(i), None | Some(b'.')))
                .unwrap_or(self.bytes.len());
            let word = &self.bytes[self.pos..end];
            self.start = self.pos;
            if self.byte(end) == Some(b'.') {
                self.state = State::Gap;
                self.pos = end + 1;
                return Some(word);
            }
            self.state = State::Done;
            return (!word.is_empty()).then_some(word);
        }

        if self.state == State::Before {
            let first = self.bytes[0];
            self.state = State::Word;
            self.prev = first;
            self.last = first;
            self.pos = 1;
            self.start = 0;
            if first == b'.' {
                // PHP drops a final dot, so the empty first word exists only when another word
                // follows it.
                let mut probe = *self;
                probe.state = State::Gap;
                if probe.scan_word().is_none() {
                    self.state = State::Done;
                    return None;
                }
                self.state = State::Gap;
                return Some(&self.bytes[..0]);
            }
        }

        self.scan_word()
    }

    /// Scans input bytes until the open word ends.
    fn scan_word(&mut self) -> Option<&'a [u8]> {
        loop {
            let Some(c) = self.byte(self.pos) else {
                let open = self.state == State::Word;
                self.state = State::Done;
                return open.then(|| &self.bytes[self.start..]);
            };
            let alnum = c.is_ascii_alphanumeric();
            let changes =
                (self.prev.is_ascii_digit() != c.is_ascii_digit()) && self.prev != b'.' && c != b'.';
            // A dot goes in front of `c`, unless the last byte written is one already.
            if (changes || !alnum) && self.last != b'.' {
                self.last = b'.';
                self.state = State::Gap;
                return Some(&self.bytes[self.start..self.pos]);
            }
            // Letters and digits are kept, and so is a byte that changes between digit and the
            // rest; separators and any other byte are dropped.
            let written = alnum || (changes && !matches!(c, b'-' | b'_' | b'+'));
            self.prev = c;
            self.pos += 1;
            if written {
                self.last = c;
                if self.state != State::Word {
                    self.state = State::Word;
                    self.start = self.pos - 1;
                }
            }
        }
    }

    /// Whether a dot follows the word `next_token` returned last and another word comes after
    /// it. PHP drops a final dot, so for a rewritten string that is not the same as the dot.
    fn has_next(&self) -> bool {
        if self.state != State::Gap {
            return false;
        }
        if !self.canonical {
            return true;
        }
        let mut probe = *self;
        probe.scan_word().is_some()
    }
}

/// Rewrites `bytes` the way PHP rewrites a string it compares: the first byte as it is, then
/// separators and every byte that is neither a letter nor a digit as a dot, a dot between a
/// digit and the byte after it when the two differ in kind, never two dots in a row, and no
/// final dot. The string ends at a NUL byte.
fn rewritten(bytes: &[u8]) -> Vec<u8> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut out = Vec::with_capacity(2 * end);
    if end == 0 {
        return out;
    }
    out.push(bytes[0]);
    let mut prev = bytes[0];
    for &c in &bytes[1..end] {
        let alnum = c.is_ascii_alphanumeric();
        let changes = (prev.is_ascii_digit() != c.is_ascii_digit()) && prev != b'.' && c != b'.';
        let separator = matches!(c, b'-' | b'_' | b'+');
        if (separator || changes || !alnum) && out.last() != Some(&b'.') {
            out.push(b'.');
        }
        if alnum || (changes && !separator) {
            out.push(c);
        }
        prev = c;
    }
    if out.last() == Some(&b'.') {
        out.pop();
    }
    out
}

/// PHP's `version_compare("#N#", rest)` for what is left (`None` for nothing) of one string once
/// the other ran out of words. PHP rewrites `rest` again, so a rest that leaves no word ranks
/// as `#N#` and no rest at all is below it. Only `#` ranks as `#N#`; what follows it is judged
/// the same way.
fn compare_hash_to(mut rest: Option<Vec<u8>>) -> Ordering {
    loop {
        let next = match rest.as_deref() {
            None => return Ordering::Greater,
            Some([]) => return Ordering::Equal,
            Some(bytes) if bytes[0].is_ascii_digit() => return Ordering::Less,
            Some(bytes) => match after_word(bytes, true) {
                Ok(next) => next,
                Err(ord) => return ord,
            },
        };
        rest = next;
    }
}

/// PHP's `version_compare(rest, "#N#")` for what is left (`None` for nothing) of one string once
/// the other ran out of words. A rest that leaves no word, and no rest at all, rank below
/// `#N#`.
fn compare_to_hash(mut rest: Option<Vec<u8>>) -> Ordering {
    loop {
        let next = match rest.as_deref() {
            None | Some([]) => return Ordering::Less,
            Some(bytes) if bytes[0].is_ascii_digit() => return Ordering::Greater,
            Some(bytes) => match after_word(bytes, false) {
                Ok(next) => next,
                Err(ord) => return ord,
            },
        };
        rest = next;
    }
}

/// Compares the first word of an already rewritten `rest` with `#N#`: the order when the word
/// differs, or else what is left after that word.
fn after_word(bytes: &[u8], hash_first: bool) -> Result<Option<Vec<u8>>, Ordering> {
    let mut tokens = Tokens::new(bytes);
    let word = tokens.next_token().unwrap_or(&[]);
    let ord = if hash_first {
        compare_words(b"#N#", word)
    } else {
        compare_words(word, b"#N#")
    };
    if ord != Ordering::Equal || !tokens.has_next() {
        return Err(ord);
    }
    tokens.next_token();
    Ok(tokens.rest())
}

/// Compares two strings that hold at least one byte before any NUL byte, word by word, the way
/// PHP's loop does: while both sides still hold a word and had a dot after the last one.
fn compare_tokens(a: &mut Tokens<'_>, b: &mut Tokens<'_>) -> Ordering {
    let Some(first_a) = a.next_token() else {
        // A string that leaves no word at all (`.`, `.-`) makes PHP skip its loop.
        return Ordering::Less;
    };
    let Some(first_b) = b.next_token() else {
        return if first_a.first().is_some_and(u8::is_ascii_digit) {
            Ordering::Greater
        } else {
            compare_to_hash(a.rest())
        };
    };

    let (mut word_a, mut word_b) = (Some(first_a), Some(first_b));
    let (mut more_a, mut more_b) = (true, true);
    while let (Some(x), Some(y)) = (word_a, word_b) {
        let ord = compare_words(x, y);
        if ord != Ordering::Equal {
            return ord;
        }
        more_a = a.has_next();
        more_b = b.has_next();
        if more_a {
            word_a = a.next_token();
        }
        if more_b {
            word_b = b.next_token();
        }
        if !more_a || !more_b {
            break;
        }
    }

    if more_a {
        return compare_to_hash(a.rest());
    }
    if more_b {
        return compare_hash_to(b.rest());
    }
    Ordering::Equal
}

/// Compares two version strings using PHP's `version_compare` ordering rules.
///
/// Matches PHP's `version_compare($a, $b)` two-argument return value (`-1`, `0`, `1`) on 64-bit
/// PHP 8.5. PHP 8.5.14 started comparing numbers wider than 64 bits exactly; this follows the
/// pinned PHP 8.5.12, where they saturate at `PHP_INT_MAX`.
#[must_use]
pub fn php_version_compare(a: &str, b: &str) -> Ordering {
    let (bytes_a, bytes_b) = (a.as_bytes(), b.as_bytes());
    match (
        bytes_a.first().is_none_or(|&b| b == 0),
        bytes_b.first().is_none_or(|&b| b == 0),
    ) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => compare_tokens(&mut Tokens::new(bytes_a), &mut Tokens::new(bytes_b)),
    }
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

/// A string in PHP's numeric syntax: optional whitespace, an optional sign, digits with an
/// optional fraction or exponent, optional whitespace. Digits without a fraction or exponent
/// form an integer; one that does not fit in 64 bits is a float that overflowed.
struct PhpNumber {
    is_float: bool,
    overflow: i8,
    int: i64,
    float: f64,
}

const PHP_SPACE: &[u8] = b" \t\n\x0B\x0C\r";

fn parse_php_number(s: &str) -> Option<PhpNumber> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while bytes.get(i).is_some_and(|b| PHP_SPACE.contains(b)) {
        i += 1;
    }
    let first = i;
    let negative = match bytes.get(i) {
        Some(b'+') => {
            i += 1;
            false
        }
        Some(b'-') => {
            i += 1;
            true
        }
        _ => false,
    };
    let digits_start = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let integer_digits = &bytes[digits_start..i];
    let mut is_float = false;
    if bytes.get(i) == Some(&b'.') {
        if integer_digits.is_empty() && !bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        is_float = true;
        i += 1;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    } else if integer_digits.is_empty() {
        return None;
    }
    if bytes.get(i).is_some_and(|b| matches!(b, b'e' | b'E')) {
        is_float = true;
        i += 1;
        if bytes.get(i).is_some_and(|b| matches!(b, b'+' | b'-')) {
            i += 1;
        }
        let exponent_start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == exponent_start {
            return None;
        }
    }
    let last = i;
    while bytes.get(i).is_some_and(|b| PHP_SPACE.contains(b)) {
        i += 1;
    }
    if i != bytes.len() {
        return None;
    }

    let float = || s[first..last].parse::<f64>().ok();
    if !is_float {
        // Leading zeros do not count towards the magnitude.
        let significant = integer_digits
            .iter()
            .position(|&b| b != b'0')
            .map_or(&integer_digits[integer_digits.len()..], |at| {
                &integer_digits[at..]
            });
        let magnitude = significant.iter().try_fold(0u128, |acc, &b| {
            acc.checked_mul(10)?.checked_add(u128::from(b - b'0'))
        });
        let limit = if negative { 1u128 << 63 } else { (1u128 << 63) - 1 };
        return match magnitude {
            Some(magnitude) if magnitude <= limit => Some(PhpNumber {
                is_float: false,
                overflow: 0,
                int: if negative {
                    (magnitude as i128).wrapping_neg() as i64
                } else {
                    magnitude as i64
                },
                float: 0.0,
            }),
            Some(_) => Some(PhpNumber {
                is_float: true,
                overflow: if negative { -1 } else { 1 },
                int: 0,
                float: float()?,
            }),
            None => None,
        };
    }

    Some(PhpNumber {
        is_float: true,
        overflow: 0,
        int: 0,
        float: float()?,
    })
}

/// Whether PHP's loose `==` holds between two strings: two numeric strings compare as numbers,
/// and any other pair as text.
pub(crate) fn php_loose_string_eq(a: &str, b: &str) -> bool {
    let (Some(x), Some(y)) = (parse_php_number(a), parse_php_number(b)) else {
        return a == b;
    };

    // Two integers that overflowed the same way compare as text.
    if x.overflow != 0 && x.overflow == y.overflow && x.float == y.float {
        return a == b;
    }

    if x.is_float || y.is_float {
        let (dx, dy) = match (x.is_float, y.is_float) {
            (false, true) if y.overflow != 0 => return false,
            (false, true) => (x.int as f64, y.float),
            (true, false) if x.overflow != 0 => return false,
            (true, false) => (x.float, y.int as f64),
            // Equal infinities compare as text.
            _ if x.float == y.float && !x.float.is_finite() => return a == b,
            _ => (x.float, y.float),
        };
        return dx == dy;
    }

    x.int == y.int
}
