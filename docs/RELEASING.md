# Releasing rollcli

The workspace publishes two crates to crates.io: `roll-core`, the dice
library, and `rollcli`, which depends on it. `rollcli` is distributed in two
complementary ways:

- crates.io provides `cargo install rollcli`.
- GitHub Releases provides prebuilt `roll` binaries for users who do not have
  Rust installed.

Both include the `--3d` window. Building needs no system packages on any
platform. At run time the window needs a graphical session and a GPU driver
with Vulkan, Metal, DirectX 12 or OpenGL support; every other command works
without them.

## One-time repository setup

The `release.yml` workflow defaults to read-only access. Only its final GitHub
Release job receives `contents: write`, using the built-in `GITHUB_TOKEN`; no
personal access token is needed.

Keep crates.io publishing credentials outside the repository. A maintainer may
publish locally with Cargo credentials, or a future protected publishing
workflow can use a repository environment and trusted publishing.

## Release checklist

1. Create a release branch and update `version` in `Cargo.toml`. If
   `crates/roll-core` changed since its last release, bump its `version` in
   `crates/roll-core/Cargo.toml` too (semver: a breaking API change bumps the
   minor version while it is 0.x) and the matching `roll-core` requirement in
   the root `Cargo.toml`. Regenerate `Cargo.lock` through Cargo if needed, and
   update the Unreleased changelog.
2. Open a pull request into `main`; do not bypass its required quality,
   dependency-policy, and platform checks.
3. On the final release commit, run:

   ```sh
   cargo fmt -- --check
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked
   cargo test --locked -p roll-core --no-default-features
   cargo test --locked -p roll-core --all-features
   cargo +stable package --workspace --locked
   cargo publish --dry-run --locked -p roll-core
   ```

   `cargo package --workspace` packages `rollcli` against the local
   `roll-core`; it needs Cargo 1.90 or later, hence `+stable`. A dry run of
   `rollcli` alone only works once its `roll-core` version is on crates.io.

4. Merge the approved pull request and verify the required workflows passed for
   the exact merged commit.
5. Publish the verified packages from that commit, `roll-core` first (skip it
   if its version is already on crates.io):

   ```sh
   cargo publish --locked -p roll-core
   cargo publish --locked -p rollcli
   ```

   The release workflow packages `rollcli` against the published `roll-core`,
   so both must be on crates.io before the tag is pushed.

6. Create and push the matching annotated tag. For version `0.3.5`, use:

   ```sh
   git tag -a v0.3.5 -m "rollcli v0.3.5"
   git push origin v0.3.5
   ```

7. Watch the **Release binaries** GitHub Actions workflow. It validates the
   tag/version match, tests the package, then builds native archives for:

   | Platform | Asset | Contents |
   | --- | --- | --- |
   | Linux x86_64 | `roll-v<VERSION>-x86_64-unknown-linux-gnu.tar.gz` | `roll`, `roll-dice`, `roll-dice.desktop`, `roll-dice.png` |
   | macOS Apple Silicon | `roll-v<VERSION>-aarch64-apple-darwin.tar.gz` | `roll`, `roll-dice` |
   | macOS Apple Silicon | `roll-v<VERSION>-aarch64-apple-darwin.dmg` | `Roll Dice.app` and an Applications link |
   | Windows x86_64 | `roll-v<VERSION>-x86_64-pc-windows-msvc.zip` | `roll.exe`, `roll-dice.exe` |

8. Confirm the generated GitHub Release has those four assets and
   `SHA256SUMS.txt`. Download the assets, verify archive contents and checksums,
   and run the appropriate binary before announcing the release. Every archive
   includes the 3D window; the workflow only smoke-tests headless commands, so
   also open `roll --3d d20` on a desktop and click a die button, and launch
   the desktop app on each platform: `roll-dice.exe` from Explorer (icon shown,
   no console window), **Roll Dice.app** from the `.dmg`, and the Linux desktop
   entry installed as the README describes.

Never move, delete, or recreate a published release tag. Re-run the workflow
for the same tag when repairing a release-only failure.

## Desktop app packaging

The `roll-dice` executable is the 3D window for desktop launchers. Its
packaging files live in `packaging/`:

- `roll-dice.png`, `roll-dice.ico` and `roll-dice.icns` are drawn by
  `packaging/make-icons.py` (needs Pillow). Edit the script and re-run it to
  change the icon; the PNG is also embedded in the window.
- `build.rs` embeds `roll-dice.ico` and the version in both Windows
  executables through `winresource`. Building on Windows needs the Windows SDK
  resource compiler, which the GitHub runners have; without it the build only
  warns and the executables have no icon.
- `Info.plist` describes **Roll Dice.app**; the workflow fills in the version,
  signs the bundle ad hoc, and packs it into a `.dmg` with `hdiutil`.
- `roll-dice.desktop` is the Linux desktop entry. Its `StartupWMClass` matches
  the window's app id, `roll-dice`.

Releases are not code-signed. Windows SmartScreen may warn on first launch,
and macOS Gatekeeper blocks the app until the user allows it in **System
Settings → Privacy & Security**. Signing with a Windows code-signing
certificate, and an Apple Developer ID with notarization, would remove those
prompts; both need paid accounts and secrets in a protected release
environment.

## Failure handling

If crates.io publishing succeeds but the binary workflow fails, fix the
workflow or release-only packaging issue and re-run the workflow for the same
tag. Do not republish the crate. After the workflow fix is merged to `main`, use
the **Run workflow** action with the existing tag, or run:

```sh
gh workflow run release.yml -f tag=v0.4.0
```

Manual retries check out the immutable tag rather than building from `main`.
If the tag does not match `Cargo.toml`, the workflow deliberately stops before
creating a release.
