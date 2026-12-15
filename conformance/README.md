# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
composer/semver 3.6.1 and writes the results to `fixtures/`. Both the Rust port (owner) and the Go
port (follower) test against `fixtures/`.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins composer/semver 3.6.1
├── fixtures/    PHP's output, generated and committed, with provenance (includes fn + args + out)
└── generate.sh  the regeneration command named in parity.toml
```

## Fixture count rule

`[fixtures] count` in `parity.toml` is the total number of case entries in `cases` across every
`conformance/fixtures/*.json` file.

## Regeneration

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

Never edit a fixture by hand. The `php-parity` skill describes cases, diffs and differences from PHP.
