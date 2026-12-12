# AGENTS.md

## Project

`rollcli` is a Rust command-line dice roller. The published crate is named
`rollcli`, while the executable and library are named `roll`.

## Working agreement

- Keep changes focused and preserve the public dice-expression syntax and CLI
  flags unless the task explicitly changes them.
- Run `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo test` before handing off Rust changes.
- Update `README.md` for user-facing commands and `docs/RELEASING.md` for any
  distribution-process change.
- Do not edit `Cargo.lock` by hand. Regenerate it through Cargo when dependency
  changes require it.
- Keep the MSRV (Rust 1.88, `rust-toolchain.toml`). Several GUI crates are held
  back for it (eframe/egui 0.33, egui-wgpu 0.33, rapier3d 0.32); check
  `rust-version` before bumping them.
- Keep `src/lib.rs` usable with `default-features = false` (only `rand`).
  Dependencies for the CLI, TUI or 3D window are optional and enabled by the
  `app` feature.
- New dependencies must pass `cargo deny check licenses bans sources`. Prefer a
  scoped exception in `deny.toml` over widening the allow list.

## Commands

```sh
cargo build
cargo build --release
cargo run -- 2d10+4
cargo test
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
# The library on its own, as other projects use it:
cargo test --no-default-features --features serde
cargo run --example library --no-default-features
```

## Code map

- `docs/ARCHITECTURE.md`: module boundaries and command flow.
- `docs/DICE-SYNTAX.md`: public dice-expression language reference.
- `src/dice3d/`: the `--3d` window (egui app, wgpu renderer, rapier3d
  physics, die geometry). See the module table in `docs/ARCHITECTURE.md`.
- `.github/workflows/quality.yml`: pull-request and main-branch validation
  (format, clippy, tests on Linux/macOS/Windows, coverage, packaging).
- `.github/workflows/dependency-audit.yml`: `cargo audit` and `cargo deny`
  licence, ban and source policy (`deny.toml`).
- `.github/workflows/release.yml`: builds and publishes binaries from version
  tags.
