# Contributing

Thanks for improving `roll`. Small, focused pull requests are easiest to
review.

## What is in this repository

Not everything here is published on crates.io:

| Path | Package | Published |
| --- | --- | --- |
| `crates/roll-core/` | `roll-core`, the dice library | crates.io |
| `crates/roll-cli/` | `rollcli`, the `roll` command | crates.io and GitHub Releases |
| `crates/roll-web/` | `roll-web`, the browser version | GitHub Pages only (`publish = false`) |

A change to `crates/roll-cli/src/gui/` or `crates/roll-cli/src/shared/`
reaches both `roll --gui` and the web page, because `roll-web` compiles those
files too (see [Architecture](ARCHITECTURE.md#the-web-version)).

## Local setup

The repository pins its minimum supported Rust version (MSRV) in
`rust-toolchain.toml`. Rustup selects it automatically after cloning:

```sh
cargo build
cargo test
```

Run a command during development with:

```sh
cargo run -- 2d10+4
```

For interactive work, use `cargo run -- --tui` in a real terminal, or
`cargo run -- --gui` for the 3D dice window. No system packages are needed to
build either; the window loads X11/Wayland and GPU drivers at run time.

The first build takes several minutes because of the GUI and physics crates.
The physics crates are optimised even in debug builds (see the root `Cargo.toml`) so
throws stay smooth during development.

`cargo build` and `cargo test` at the root cover `roll-core` and `rollcli`
only. To work on the web version, follow
[`crates/roll-web/README.md`](../crates/roll-web/README.md): add the
`wasm32-unknown-unknown` target, install Trunk, build, and serve `dist/` with
`python3 serve.py`.

## Before opening a pull request

Run the same checks enforced by CI:

```sh
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo package --workspace --exclude roll-web --locked
# if you changed gui/ or shared/:
cargo clippy --locked -p roll-web --target wasm32-unknown-unknown -- -D warnings
```

CI also runs tests on Linux, macOS, Windows, and the current stable Rust
release. Coverage is measured with `cargo-llvm-cov`; the 33% line floor is a
regression guard based on the measured whole-application baseline, not a
coverage target.

## Guidelines

- Keep dice syntax and CLI flags backward-compatible unless the issue and PR
  clearly describe a breaking change.
- Add focused tests in the `roll-core` module you change
  (`crates/roll-core/src/parse.rs`, `roll.rs`, `probability.rs`,
  `distribution.rs`, ...): each has its own `tests` module.
- Keep terminal state/event logic separate from rendering when editing the TUI.
- In the 3D window, keep results coming from `roll_detailed()`; the physics
  only animates them. Add tests for geometry and physics changes in their
  modules, and include a screenshot in the pull request for visual changes.
- Document user-visible behavior in `README.md` and use
  `docs/DICE-SYNTAX.md` for expression-language changes.
- Keep `gui/` and `shared/` browser-safe: no `std::time::Instant`, threads,
  files or terminal access outside `#[cfg(not(target_arch = "wasm32"))]`.
- Avoid committing build output (including `crates/roll-web/dist/`),
  credentials, or generated release archives.

## Issues and pull requests

Describe the user-facing behavior, include representative dice expressions or
terminal output where helpful, and call out any effect on probability mode. See `AGENTS.md` and `.agents/skills/rust-cli/SKILL.md` for the
repository’s agent-oriented implementation guidance.
