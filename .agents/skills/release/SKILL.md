---
name: roll-release
description: Prepare and verify a rollcli crates.io and GitHub binary release.
---

# rollcli release procedure

Read `docs/RELEASING.md` before changing a release or distribution workflow.

Release invariants:

- `crates/roll-cli/Cargo.toml` is the single version source; release tags must be `v<version>`.
- Run the complete Rust validation suite and `cargo publish --dry-run` before a
  real publish.
- Publish to crates.io from the final commit, then create and push its matching
  annotated tag. The tag triggers GitHub binary builds.
- Never expose a crates.io token in workflow files or logs.
- Verify the GitHub release contains all expected archives and
  `SHA256SUMS.txt` before announcing it.
- Only `roll-core` and `rollcli` are released to crates.io. `roll-web`
  (`crates/roll-web/`, `publish = false`) is never versioned, packaged or
  published; exclude it from `cargo package --workspace`. The same tag
  deploys it to GitHub Pages through `pages.yml`; check that run and the site.

The GitHub workflow uses native hosted runners for Linux x86_64, macOS Apple
Silicon, and Windows x86_64. Keep that matrix aligned with the archives listed
in the release documentation.

Every binary includes the `--gui` window. The workflow's headless smoke tests
only prove that plain rolls work without a display; before announcing, open
`roll --gui d20` from a downloaded archive on a desktop and click a die button.
