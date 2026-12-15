# Getting started

Install `laravel-rust-semver` or `laravel-rust-semver-core`, normalize versions, check constraints, and wire up Laravel validation in five minutes.

## Prerequisites

- Rust 1.99 or newer (edition 2024).
- `laravel-rust` 0.3 if you use the Laravel adapter crate (`laravel-rust-semver`).

## Installation

Add the Laravel adapter from Git while the package is pre-release:

```shellscript
cargo add --git https://github.com/bowerbird-si/laravel-rust-semver laravel-rust-semver
```

Or add it directly in `Cargo.toml`:

```toml
[dependencies]
laravel-rust-semver = { git = "https://github.com/bowerbird-si/laravel-rust-semver" }
```

If your project does not use Laravel for Rust, depend on the framework-free core crate instead:

```shellscript
cargo add --git https://github.com/bowerbird-si/laravel-rust-semver laravel-rust-semver-core
```

## Parse, match, and sort versions

Every core type is re-exported from `laravel_rust_semver`:

```rust
use laravel_rust_semver::{Intervals, Semver, VersionParser};

fn main() -> Result<(), laravel_rust_semver::Error> {
    let normalized = VersionParser::normalize("v1.4.2-beta.1")?;
    let matches = Semver::satisfies("1.4.2", "^1.2 || ^2.0")?;
    let sorted = Semver::sort(&["2.0.0", "1.2.0-alpha1", "1.2.0", "1.10.0"])?;

    let narrow = VersionParser::parse_constraints("^1.4")?;
    let wide = VersionParser::parse_constraints("^1.2 || ^2.0")?;
    let subset = Intervals::is_subset_of(&narrow, &wide);

    assert_eq!(normalized, "1.4.2.0-beta1");
    assert!(matches);
    assert_eq!(sorted, vec!["1.2.0-alpha1", "1.2.0", "1.10.0", "2.0.0"]);
    assert!(subset);
    Ok(())
}
```

## Validate versions in Laravel for Rust

Attach `SemverRule` and `SemverConstraintRule` to validated structs or `Rules` builders. Register `SemverServiceProvider` when you want an application-wide default minimum stability:

```rust
use laravel::{Application, validation::Validate};
use laravel_rust_semver::{
    SemverConstraintRule, SemverRule, SemverServiceProvider, Stability,
};
use serde::Deserialize;

#[derive(Deserialize, Validate)]
struct ReleasePayload {
    #[validate(required, SemverRule::new())]
    version: String,
    #[validate(required, SemverConstraintRule::new())]
    php: String,
}

async fn validate_release() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SemverServiceProvider::new().minimum_stability(Stability::Stable));
        })
        .try_create()?;
    app.boot().await?;

    app.scope(async || {
        let payload = ReleasePayload {
            version: "1.4.2".into(),
            php: "^8.4".into(),
        };
        payload.validate().await?;
        Ok(())
    })
    .await
}
```

## Next

- Learn how Composer constraint expressions and intervals work in [Constraints and intervals](constraints-and-intervals.md).
- Explore complete task recipes in the [Cookbook](cookbook.md).
- Porting existing PHP code? Read [Migrating from PHP](migrating-from-php.md).
