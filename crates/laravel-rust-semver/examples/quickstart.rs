//! Quick start: the README shows this program, and CI builds and runs it.

use laravel_rust_semver::{Intervals, Semver, VersionParser};

fn main() -> Result<(), laravel_rust_semver::Error> {
    let normalized = VersionParser::normalize("v1.4.2-beta.1")?;
    let matches = Semver::satisfies("1.4.2", "^1.2 || ^2.0")?;
    let sorted = Semver::sort(&["2.0.0", "1.2.0-alpha1", "1.2.0", "1.10.0"])?;

    let narrow = VersionParser::parse_constraints("^1.4")?;
    let wide = VersionParser::parse_constraints("^1.2 || ^2.0")?;
    let subset = Intervals::is_subset_of(&narrow, &wide);

    println!("normalized: {normalized}");
    println!("matches ^1.2 || ^2.0: {matches}");
    println!("sorted: {}", sorted.join(", "));
    println!("^1.4 subset of ^1.2 || ^2.0: {subset}");

    Ok(())
}
