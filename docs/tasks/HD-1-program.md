# HD-1: The HD program on the public hooks

Plan: `docs/hd-plan.md`. Public prerequisite: task 199, released in public **0.177.0** (hooks
described in the public `app/docs/hd-seams.md`).

## What this task does

The first build of the HD program. It draws and sounds exactly like the community edition,
but it is its own program, built here, on the public crates pinned to a release tag. HD-2 to
HD-6 fill it in.

- **Workspace.**
  - A Cargo workspace at the repository root, with a binary crate `ascension-hd`, binary name
    `ascension-hd`.
  - It depends on the public crates through git, pinned to the tag:
    `rom-app = { git = "https://github.com/alfu32/ascension", tag = "0.177.0" }`, and the same
    for `rom-render` and `rom-audio` only where they are needed (or through `rom_app`'s
    re-exports).
  - Carry the public workspace's `[patch]` entries and pinned versions, which `rom-app` needs
    to build (the vendored `gpui-component`, `xattr` and the pinned gpui and raylib): read
    the public `app/Cargo.toml` at the tag.
  - Copy the vendored code only if `[patch]` cannot point at the public repository through
    git. If it must be copied, keep its licence files.
  - Same Rust toolchain (`rust-toolchain.toml`, 1.99.1) and edition 2024.
- **Program.**
  - `main.rs` calls `rom_app::run(edition)`. The edition is named "Ascension HD", so the
    window title and the launcher's version line say so.
  - It carries a render extension (an `hd` module) whose methods, for now, all keep the
    community defaults, and an `EditionSound` with no overrides.
  - The structure must be ready for HD-2 to HD-5 to each add their own module: `shots`,
    `atmosphere` and `post`, `models`, `sound`.
- **Assets.** An `assets/` folder, with a short README on where files go and how their
  sources and licences are recorded (`THIRD-PARTY-NOTICES.md` here).
- **Gate.** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D
  warnings` and `cargo test --workspace --locked`, all green. Add a test that the edition is
  named "Ascension HD" and that the community defaults are in place.
- **CI.** A private GitHub Actions workflow that runs the gate on Linux, and builds the binary
  on a tag. No public artefacts: releases stay private (CLAUDE.md).
- **Packaging notes.** `docs/packaging.md` covers how the HD binary will ship (Steam later),
  what it needs beside the binary (the rules database, assets), and the version scheme
  `<public version>-hd.<n>`.
- **Moving the pin.** A short `docs/pin.md` explains how to move the public tag in one commit
  of its own, and to build and test after.

## Proof

- **The program runs.** Take a screenshot through the game's `--script` path (window only,
  never the desktop) showing a match in the HD program. The title or version line must say
  "Ascension HD".
- **It draws like the community edition.** With `ROM_STILL_CLOCK` (public task 199) and the
  same script and seed, the HD program and the public 0.177.0 binary give pictures with 0
  differing pixels.
- **It plays with the community edition.** Run a short local network match: the public
  `rom serve` or the launcher's server at 0.177.0 as host, and the HD program joining.
  Report that both reach the same tick without a desync.

## Rules

- Everything in `CLAUDE.md` here and in the public `AGENTS.md`.
- Nothing from this repository goes into the public one. If a hook is missing, stop and
  report it: it becomes a public task first.
