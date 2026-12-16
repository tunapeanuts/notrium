# Contributing to notrium

Notrium is a local Markdown editor built with Rust and Ratatui. Rust 1.88 or newer is required.

## Before opening a pull request

```bash
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

To try your change, open the sample notes with `cargo run -- demo-vault`.

`cargo test --offline` also works after dependencies have been downloaded. Include a focused test when changing note persistence, input behavior, link resolution, or cache invalidation. Tests should create their own temporary vaults and should not depend on files that a user may add to `demo-vault/`.

## Performance work

The ignored `perf_smoke_thousand_notes` test measures vault loading, search, and frames rendered with Ratatui's `TestBackend`:

```bash
NOTRIUM_BENCH_NOTES=10000 NOTRIUM_BENCH_LINKS=cycle cargo test --release --locked perf_smoke_thousand_notes -- --ignored --nocapture
```

Set `NOTRIUM_BENCH_LINKS` to `none`, `chain`, or `hub` to measure other link shapes. Compare before and after runs with the same note count, terminal size, and build profile. The results exclude terminal transfer time. See [the architecture and performance notes](docs/architecture.md) for the module map and measurement limits.

Keep changes to theme drawing separate from performance changes when possible, so visual differences can be reviewed independently.
