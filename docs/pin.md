# Moving the pin

The HD program builds on the public game's crates at one release tag of
`https://github.com/alfu32/ascension`. The tag is written several times in the root
`Cargo.toml`:

- `rom-app`, `rom-match`, `rom-rules` and `rom-models` in `[workspace.dependencies]`;
- `gpui-component` and `xattr` in `[patch.crates-io]` (the public workspace's vendored patches,
  taken from the same tag).

All of them must name the same tag.

## Steps

1. Pick a public release that is tagged and published. Read its `app/docs/hd-seams.md` and its
   release notes for hook changes.
2. Check the public workspace at that tag for changes the HD workspace must copy:
   - `[patch.crates-io]` entries in `app/Cargo.toml` (a new vendored crate needs a new line here);
   - the toolchain in `app/rust-toolchain.toml` (copy it to `rust-toolchain.toml` here);
   - the `[profile.dev.package.*]` entries;
   - the native packages its `.github/workflows/ci.yml` installs (copy them to this repository's
     workflow).
3. In one commit of its own, and nothing else in it:
   - replace the tag in every place in `Cargo.toml`;
   - set `version` in `[workspace.package]` to `<new public version>-hd.1`;
   - start the lockfile from the public one, so every shared crate has the public game's exact
     version: `git -C <public checkout> show <tag>:app/Cargo.lock > Cargo.lock`, then
     `cargo fetch` (cargo rewrites the public crates as git sources and adds `ascension-hd`).
4. Build and test: the gate (`cargo fmt --all --check`,
   `cargo clippy --workspace --all-targets --locked -- -D warnings`,
   `cargo test --workspace --locked`). Fix what the new hooks broke in a following commit.
5. Check that the HD program still draws like the community edition where HD changes nothing
   yet, and that it joins a public server of the same version (`docs/packaging.md`, checks).

Subject of the commit: `Pin the public game at <tag>`.

On a slow connection, cargo's first fetch of the public repository can take long. Cargo keeps
it as a bare repository under `~/.cargo/git/db/ascension-<hash>/`; it may be filled from a local
clone of the public repository instead (`git -C <db> fetch <clone>
'+refs/tags/<tag>:refs/remotes/origin/tags/<tag>'`), then `cargo fetch --offline` resolves the
tag from it. Git checks every object by its hash, so the result is the same commit as the
tag on GitHub (compare with `git ls-remote https://github.com/alfu32/ascension refs/tags/<tag>`).

## Rules

- Never a branch, a commit hash or a path into a local checkout as the final pin: always a
  published release tag, so every build of one HD version uses the same public code.
- A hook the HD program needs and the public crates lack is added in the public repository
  first, as a public task with a default that changes nothing for the community edition. The HD
  program pins the release that carries it.
- The HD program and the community edition play in one match only at the same public version:
  the network protocol, rules and simulation are the public ones at the tag.
