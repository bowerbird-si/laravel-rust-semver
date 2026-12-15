//! Rust port of composer/semver: semantic version parsing, constraints, comparison, sorting and intervals.
//!
//! Upstream: <https://github.com/composer/semver>
//!
//! ```
//! assert_eq!(laravel_rust_semver::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_semver::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
