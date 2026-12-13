# AGENTS.md

## Project

`rollcli` is a Rust command-line dice roller. The Cargo workspace has three
crates, and only the first two are published on crates.io:

- `roll-core` (`crates/roll-core/`): the `no_std` dice library for
  integrations. Published.
- `rollcli` (`crates/roll-cli/`): the executable and library named `roll`;
  the library re-exports `roll-core`. Published.
- `roll-web` (`crates/roll-web/`): the 3D window as a web page on GitHub
  Pages. `publish = false`, version `0.0.0`: never bump, package or publish
  it.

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
- Keep `roll-core` `no_std` (`core` + `alloc`) and free of front-end
  dependencies; it depends only on `rand` and optional `serde`. CLI, TUI and
  3D window dependencies belong to `rollcli`.
- Keep `crates/roll-cli/src/gui/` and `crates/roll-cli/src/shared/`
  browser-safe: `roll-web` compiles them for wasm32 with `#[path]`. Use
  `web_time::Instant`; put native-only code behind
  `#[cfg(not(target_arch = "wasm32"))]`; add any new dependency they use to
  `crates/roll-web/Cargo.toml` too.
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
# roll-core on its own, as other projects use it:
cargo test -p roll-core --no-default-features
cargo test -p roll-core --all-features
cargo build -p roll-core --no-default-features --target wasm32-unknown-unknown
cargo run -p roll-core --example basic
# benchmarks (criterion; reports in target/criterion/):
cargo bench -p roll-core
cargo bench --bench physics
# roll-web (not in default-members; wasm32 only):
cargo clippy -p roll-web --target wasm32-unknown-unknown -- -D warnings
cd crates/roll-web && trunk build --release --cargo-profile web-release && python3 serve.py
```

## Code map

- `docs/ARCHITECTURE.md`: crates, module boundaries and command flow.
- `crates/roll-core/`: the dice library (parser, rolls, probability).
- `docs/DICE-SYNTAX.md`: public dice-expression language reference.
- `crates/roll-cli/src/main.rs` and `crates/roll-cli/src/cli/`: flags, one-off rolls and probabilities, and
  the REPL.
- `crates/roll-cli/src/gui/`: the `--gui` window (egui app, wgpu renderer). `crates/roll-cli/src/tui/`: the
  `--tui` terminal UI. Both build on `crates/roll-cli/src/shared/` (rolling, the prompt's dice
  pool, colours, and in `sim/` the die geometry and rapier3d physics). See the
  module table in `docs/ARCHITECTURE.md`.
- `.github/workflows/quality.yml`: pull-request and main-branch validation
  (format, clippy, tests on Linux/macOS/Windows, coverage, packaging).
- `.github/workflows/dependency-audit.yml`: `cargo audit` and `cargo deny`
  licence, ban and source policy (`deny.toml`).
- `crates/roll-web/`: the web entry point (`src/lib.rs`), `index.html`,
  `Trunk.toml` and `serve.py`; see its `README.md`.
- `.github/workflows/release.yml`: builds and publishes binaries from version
  tags.
- `.github/workflows/pages.yml`: builds `roll-web` with Trunk and deploys it to
  GitHub Pages on pushes to `main` that touch its sources.
