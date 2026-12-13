# Releasing rollcli

The workspace publishes two crates to crates.io: `roll-core`, the dice
library, and `rollcli`, which depends on it. `rollcli` is distributed in two
complementary ways:

- crates.io provides `cargo install rollcli`.
- GitHub Releases provides prebuilt `roll` binaries for users who do not have
  Rust installed.

Both include the `--gui` window. Building needs no system packages on any
platform. At run time the window needs a graphical session and a GPU driver
with Vulkan, Metal, DirectX 12 or OpenGL support; every other command works
without them.

The workspace also holds `roll-web` (`crates/roll-web/`), the browser version
of the window. It is **not** published to crates.io (`publish = false`), has
no version of its own and never gets a `cargo publish`. The same version tag
deploys it to GitHub Pages at <https://volnuttz.github.io/roll/>, so the site
always matches the latest released `roll`. Version bumps, semver checks and
`cargo publish` below apply only to `roll-core` and `rollcli`.

## One-time repository setup

The `release.yml` workflow defaults to read-only access. Only its final GitHub
Release job receives `contents: write`, using the built-in `GITHUB_TOKEN`; no
personal access token is needed.

Keep crates.io publishing credentials outside the repository. A maintainer may
publish locally with Cargo credentials, or a future protected publishing
workflow can use a repository environment and trusted publishing.

For the web version, once:

1. In **Settings → Pages**, set **Source** to **GitHub Actions**. Nothing is
   committed for the site: `pages.yml` builds it and uploads it as an
   artifact.
2. In **Settings → Environments → github-pages**, add a deployment tag rule
   for `v*`. GitHub creates the environment allowing only the default branch,
   so without the rule, deploys from release tags are rejected.
3. Run the **GitHub Pages** workflow once from `main` to publish the
   site before the next tag.

`pages.yml` asks for `pages: write` and `id-token: write` in its deploy job
only.

## Release checklist

1. Create a release branch and update `version` in `crates/roll-cli/Cargo.toml`. If
   `crates/roll-core` changed since its last release, bump its `version` in
   `crates/roll-core/Cargo.toml` too (semver: a breaking API change bumps the
   minor version while it is 0.x) and the matching `roll-core` requirement in
   `crates/roll-cli/Cargo.toml`. Regenerate `Cargo.lock` through Cargo if needed, and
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
   cargo +stable package --workspace --exclude roll-web --locked
   cargo publish --dry-run --locked -p roll-core
   cargo +stable semver-checks -p roll-core
   ```

   `cargo semver-checks` (`cargo install cargo-semver-checks --locked`)
   compares `roll-core`'s public API with its latest version on crates.io and
   fails if the new `version` is too small for the changes, for example a
   0.1.x patch that marks an enum `#[non_exhaustive]`. It does not check every
   kind of change (a changed return type, for one), so also read the
   changelog's **Breaking** entries. Skip it when `roll-core` did not change.

   `cargo package --workspace` packages `rollcli` against the local
   `roll-core`; it needs Cargo 1.90 or later, hence `+stable`. `roll-web` is
   excluded because it is never packaged. A dry run of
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

   | Platform | Archive |
   | --- | --- |
   | Linux x86_64 | `roll-v<VERSION>-x86_64-unknown-linux-gnu.tar.gz` |
   | macOS Apple Silicon | `roll-v<VERSION>-aarch64-apple-darwin.tar.gz` |
   | Windows x86_64 | `roll-v<VERSION>-x86_64-pc-windows-msvc.zip` |

   The Linux binary is built in a Debian 11 container (pinned by digest in
   `release.yml`) so that it needs glibc 2.31 at most; building on
   `ubuntu-latest` would require that runner's much newer glibc. The job
   fails if the binary needs anything newer than 2.31.

8. Confirm the generated GitHub Release has those three archives and
   `SHA256SUMS.txt`. Download the assets, verify archive contents and checksums,
   and run the appropriate binary before announcing the release. Every archive
   includes the 3D window; the workflow only smoke-tests headless commands, so
   also open `roll --gui d20` on a desktop and click a die button.

9. Watch the **GitHub Pages** workflow started by the same tag. Its
   summary lists the size of each file. Open <https://volnuttz.github.io/roll/>
   (reload without the cache), throw a roll, and check the browser console for
   errors. If only this workflow fails, fix it on `main` and run it by hand:
   it deploys whatever ref it runs on, so pick the tag in **Use workflow from**.

Never move, delete, or recreate a published release tag. Re-run the workflow
for the same tag when repairing a release-only failure.

## Failure handling

If crates.io publishing succeeds but the binary workflow fails, fix the
workflow or release-only packaging issue and re-run the workflow for the same
tag. Do not republish the crate. After the workflow fix is merged to `main`, use
the **Run workflow** action with the existing tag, or run:

```sh
gh workflow run release.yml -f tag=v0.4.0
```

Manual retries check out the immutable tag rather than building from `main`.
If the tag does not match `crates/roll-cli/Cargo.toml`, the workflow deliberately stops before
creating a release.
