# Contributing

Start with [AGENTS.md](AGENTS.md). Keep pull requests focused and include regression
tests for lifecycle or security changes. Documentation accompanies behavior changes.

## Checks

Install the toolchain declared in `rust-toolchain.toml`, including rustfmt and clippy.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

CI runs these on Windows and Linux. Linux checks exercise the portable foundation,
not Windows process integration. A passing core suite is not proof of Studio or
remote connectivity.

## Dependencies

Commit Cargo.lock. Review maintenance, licenses, features, transitive cost, and
security before adding dependencies. The current serde dependency defines typed
wire envelopes; serde_json handles MCP-compatible JSON values. The serde-saphyr dependency provides bounded YAML parsing/serialization on Rust
1.89. The jsonschema
dependency validates tool arguments at runtime; default features are disabled to exclude network/file retrieval. See docs/catalog-and-mcp.md for the
supported profile and limits.

## Changes

- Domain/state changes: `src/model.rs`, `src/requests.rs`, and integration tests.
- Permission decisions: `src/policy.rs`; keep settings changes separate from approval.
- Future adapters: depend on the core, not the other way around.
- Do not add real credentials or production/private place contents as fixtures.
- Use descriptive commit messages and plain, factual UI copy.
