# Releasing marea

All workspace crates share one version (`[workspace.package] version`).
Generated projects point at `v{version}` (`marea_cli::MAREA_TAG` is derived
from it), so the tag must exist before anyone generates against it.

1. On a branch: bump `version` in the root `Cargo.toml`, run
   `cargo check --workspace` (updates `Cargo.lock`), and move
   `CHANGELOG.md`'s "Unreleased" entries under `## vX.Y.Z — DD/MM/YYYY`.
2. Open a PR and wait for both workflows (Workspace, Scaffolder) to pass,
   then merge.
3. Tag the merge commit on `main` and push the tag:
   ```sh
   git checkout main && git pull
   git tag -a vX.Y.Z -m "marea vX.Y.Z"
   git push origin vX.Y.Z
   ```
4. Verify a git-sourced project builds against the tag:
   ```sh
   cargo run -p marea-cli -- new /tmp/probe --deps git \
     --config crates/marea-cli/tests/combos/synced.toml
   ```
5. Apps: bump `tag = "vX.Y.Z"` on **every** marea crate at once (mixed tags,
   or mixing tag and path, resolve marea twice).

A wavesyncdb bump is a lockfile change (`cargo update -p wavesyncdb`), so it
ships in a marea release like any other change. Read wavesyncdb's CHANGELOG
for wire breaks; when there is one, call it out at the top of the release
notes. Apps of one mesh must upgrade together.
