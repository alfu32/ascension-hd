# CLAUDE.md: Ascension HD

The HD edition of Ascension — Rise of Man. **This repository is public for viewing only**
(owner, 2026-12-06: GitHub charges for releases of private repositories); its `LICENSE` grants
no right but viewing. Nothing from it may enter the community repository `alfu32/ascension`, in code, data, comments, commit messages or
issues there. The public repository only gains hooks whose defaults keep the community edition
unchanged.

## How it relates to the public game

- The game, its rules, launcher, network play and the community renderer live in the public
  repository (`../rise-of-man`, remote `git@github.com:alfu32/ascension.git`).
- This repository builds a separate program, the HD program. It depends on the public crates
  through git, **pinned to a release tag**, and plugs in through the hooks described in the
  public `app/docs/hd-seams.md` (public task 199):
  - `rom_app::run(Edition)`;
  - the render extension (shots, atmosphere, post-process, model/material/shader overrides);
  - sound overrides by name.
- **The simulation is shared.** HD changes only what is drawn and heard, so HD and community
  players play together in one match. Nothing here may reach the simulation, its orders or its
  hash.
- **Moving the pin.** To use a newer public release, move the pinned tag in one commit of its
  own, and build and test.

## Rules

- Every rule in the public `AGENTS.md` applies here too: determinism where it applies, naming
  (no names of other games, studios or fiction; never write the name of a film saga as a
  reference for the bolt look; say "energy bolts with a glowing core"), the pinned toolchain,
  graphics threading, the gate, the copyright header, the licences, and closing windows only
  through the application.
- **`unsafe`** is allowed in the HD program's drawing code, as in the public `rom-app` and
  `rom-render` (raylib calls the safe API lacks), each block with a one-line SAFETY reason.
- **Hooks first.** If an HD feature needs a hook the public crates do not have, add it in the
  public repository first, as a public task, with a default that changes nothing for the
  community edition. Then pin the release that carries it.
- **Assets.** Models, textures and sounds are made by us, procedurally generated, or taken under
  licences that allow use in a sold game, recorded in `THIRD-PARTY-NOTICES.md`. No share-alike
  and no GPL.
- **Gate for this repository:** `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and
  `cargo test --workspace --locked`. Add screenshots of each visual change, taken through the
  game's `--script` path (window only, never the desktop).
- **Releases** are test builds published in this repository (owner 2026-12-06; Steam later). Tags have no `v` prefix. The HD version is
  `<public version>-hd.<n>`: for example `0.175.0-hd.1` is the first HD build on public 0.175.0.

## Orchestration

- The same as the public `CLAUDE.md`.
- Task cards are in `docs/tasks/`, the ledger is `docs/tasks/STATUS.md`, and issues are in this
  repository's own tracker.
- Worktrees are in `../ascension-hd-worktrees/<task>`.
- At most two build-heavy agents in total across both repositories (31 GB machine).

## Plan

`docs/hd-plan.md`.
