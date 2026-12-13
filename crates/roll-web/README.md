# roll-web

The `roll --gui` 3D dice window in the browser, published at
**<https://volnuttz.github.io/roll/>**.

It is the same app as the desktop window: the `gui` and `shared` modules of
[`rollcli`](../roll-cli/) are compiled to WebAssembly together with egui, wgpu
and the rapier3d physics. Rolls come from the same
[`roll-core`](../roll-core/) code as the `roll` command.

> **Not on crates.io.** Unlike `roll-core` and `rollcli`, this crate is
> `publish = false` and keeps version `0.0.0`. It exists only in this
> repository: `.github/workflows/pages.yml` builds it and deploys it to GitHub
> Pages whenever `main` changes the code it is built from. Nothing in it is
> public API.

## In the browser

- Draws with WebGPU where the browser has it, otherwise WebGL2.
- Theme choices are saved in the browser's local storage.
- `?roll=` opens with a roll ready, for example
  <https://volnuttz.github.io/roll/?roll=adv%20d20%2B5>.
- Rolls show on the page only; nothing is printed to a terminal.
- Dice edges are less smooth than on the desktop: eframe's web renderer has
  no multisampling, so the tray draws with 1 sample instead of 4.

## Build and run locally

You need the WebAssembly target and [trunk](https://trunkrs.dev/) 0.22:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.2 --locked   # or a prebuilt release binary
```

From this directory:

```sh
trunk build                                        # quick debug build
trunk build --release --cargo-profile web-release  # what the site deploys
python3 serve.py                                   # http://localhost:8080/roll/
```

`serve.py` serves `dist/` under `/roll/`, the path GitHub Pages uses, with
`.wasm` as `application/wasm` and caching off. Pass `--port` to pick another
port. `trunk serve` also works and rebuilds on changes; open
<http://localhost:8080/roll/>.

The `web-release` profile (in the workspace `Cargo.toml`) optimises for size
with LTO, and trunk runs `wasm-opt -Oz` on release builds.

## Keeping the shared code browser-safe

`src/lib.rs` compiles `crates/roll-cli/src/gui/` and `crates/roll-cli/src/shared/`
straight from `rollcli`, so code there must build for `wasm32-unknown-unknown`:

- use `web_time::Instant`, not `std::time::Instant` (which panics in browsers);
- no threads, file system or processes;
- keep the desktop-only entry point (`gui::run`) behind
  `#[cfg(not(target_arch = "wasm32"))]`.

CI checks this with
`cargo clippy -p roll-web --target wasm32-unknown-unknown -- -D warnings`.
getrandom needs `--cfg getrandom_backend="wasm_js"` for the browser; the
workspace's `.cargo/config.toml` sets it for that target.
