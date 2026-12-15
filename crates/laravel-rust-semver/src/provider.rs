//! Laravel service provider for shared semver validation defaults.

use laravel::{
    container::{Container, Registrar},
    foundation::ServiceProvider,
};
use laravel_rust_semver_core::Stability;

use crate::SemverConfig;

/// Registers a shared [`SemverConfig`] singleton in a Laravel application container.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_semver::{SemverServiceProvider, Stability};
///
/// let builder = Application::configure().with_providers(|providers| {
///     providers.add(SemverServiceProvider::new().minimum_stability(Stability::Beta));
/// });
/// # let _ = builder;
/// ```
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct SemverServiceProvider {
    config: SemverConfig,
}

impl SemverServiceProvider {
    /// Creates a service provider with default settings (no minimum stability filter).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            config: SemverConfig::new(),
        }
    }

    /// Creates a service provider from an explicit [`SemverConfig`].
    #[must_use]
    pub const fn with_config(config: SemverConfig) -> Self {
        Self { config }
    }

    /// Sets the default minimum stability enforced by [`crate::SemverRule`] inside this application.
    #[must_use]
    pub const fn minimum_stability(mut self, stability: Stability) -> Self {
        self.config = self.config.minimum_stability(stability);
        self
    }
}

impl ServiceProvider for SemverServiceProvider {
    fn register(&self, app: &mut Registrar) {
        let config = self.config.clone();
        app.singleton(move |_| {
            let config = config.clone();
            async move { Ok(config) }
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.resolve::<SemverConfig>().await?;
        Ok(())
    }
}
