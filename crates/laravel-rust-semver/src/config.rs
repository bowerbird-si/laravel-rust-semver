//! Application-level semver validation defaults.

use laravel_rust_semver_core::Stability;

/// Shared configuration registered by [`crate::SemverServiceProvider`].
///
/// Controls default validation policy (such as minimum stability) when a [`crate::SemverRule`]
/// does not specify its own policy explicitly.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SemverConfig {
    minimum_stability: Option<Stability>,
}

impl SemverConfig {
    /// Creates a configuration with no minimum stability restriction (any valid Composer version
    /// is accepted).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            minimum_stability: None,
        }
    }

    /// Sets the default minimum stability accepted by [`crate::SemverRule`].
    ///
    /// Stability ranks from strictest to loosest: `Stable` > `Rc` > `Beta` > `Alpha` > `Dev`.
    #[must_use]
    pub const fn minimum_stability(mut self, stability: Stability) -> Self {
        self.minimum_stability = Some(stability);
        self
    }

    /// Returns the configured minimum stability, if any.
    #[must_use]
    pub const fn get_minimum_stability(&self) -> Option<Stability> {
        self.minimum_stability
    }
}

pub(crate) const fn stability_meets_minimum(actual: Stability, minimum: Stability) -> bool {
    stability_rank(actual) >= stability_rank(minimum)
}

const fn stability_rank(stability: Stability) -> u8 {
    match stability {
        Stability::Dev => 0,
        Stability::Alpha => 1,
        Stability::Beta => 2,
        Stability::Rc => 3,
        Stability::Stable => 4,
        _ => 0,
    }
}
