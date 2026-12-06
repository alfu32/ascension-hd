# Packaging the HD program

How the HD program will ship. It is sold on Steam later; until then its builds are test releases of
this repository, which is public for viewing only (CLAUDE.md, `LICENSE`).

## What ships

- **The binary** `ascension-hd` (`ascension-hd.exe` on Windows), built in release mode from
  this workspace. Like the public `rise-of-man`, it carries everything the game reads at run
  time:
  - the rules database: the public schema and seed are compiled in and built in memory at
    start;
  - the game's shaders, HUD artwork, fonts, launcher pictures, scripts and generated sounds,
    embedded by the public crates;
  - from HD-2 on, the HD shaders, embedded the same way.
- **HD assets** (`assets/`, see its README):
  - small files (shaders, short sounds) are embedded in the binary with `include_bytes!`;
  - large files (textures, meshes, long recordings), once there are any, ship in an `assets/`
    folder beside the binary. The program finds that folder next to its own executable
    (`std::env::current_exe()`), never through the working directory.
- **Licences:** `LICENSE` (this repository's), `THIRD-PARTY-NOTICES.md` (this repository's,
  which includes the public game's notices at the pinned tag), and the licence files of the
  fonts and crates the public game ships (its `licenses/` folder).
- **Beside it, on Linux:** a desktop entry and the icon. On Windows: the icon in the
  executable.

The program needs no installer and no rules file: it runs from any folder, as the public
portable archives do.

## What does not ship

- The public `rom` command-line program and its server (`rom serve`) are the public game's.
  HD players join any server of the same public version, and host with the launcher's Run a
  server, which the HD program has (it is the public launcher).
- The fleet (`rom-fleet`) is sold separately and never ships here.
- Nothing from this repository goes into the public downloads.

## Versions

- The HD version is `<public version>-hd.<n>`: `0.177.0-hd.1` is the first HD build on public
  0.177.0, `0.177.0-hd.2` the next one on the same public version.
- `version` in `[workspace.package]` of the root `Cargo.toml` is that version. Tags have no `v`
  prefix and equal it.
- The launcher and the window titles show "Ascension HD" and the public version, because the
  match, the rules and the network protocol are the public version's: an HD player at
  `0.177.0-hd.N` plays with community players at `0.177.0`.
- A new public pin starts again at `-hd.1` (`docs/pin.md`).

## Builds

- **CI** (`.github/workflows/ci.yml`): the quick gate on Linux for every push, pull request and
  tag; it never waits for the release builds.
- **Release** (`.github/workflows/release.yml`, owner 2026-12-05): only for an HD tag, or by
  hand (`gh workflow run release.yml --ref <branch>`). It builds for Linux x86_64 and aarch64
  (ubuntu-22.04), Windows x64 and arm64 (static C runtime) and macOS arm64 and x86_64, checks
  each binary's version from another folder, and on Linux checks that a short match under a
  virtual display draws a real picture. Linux also builds an AppImage with zsync update
  information (`tools/release/appimage.py`, tools pinned in `packaging/appimage-inputs.json`).
  Each package is a workflow artefact (90 days). A tag build then publishes them as a release of
  this repository, marked latest (owner 2026-12-06, for testing). The repository is public
  for viewing only (owner 2026-12-06): the licence grants no right to redistribute or host the
  builds.
- **Steam (later):** one depot each for Linux x86_64 and Windows x64, holding the binary,
  `assets/` and the licences. The Steam build is made from a tag by the CI, signed on Windows
  as the public game is.

## Checks before a release

- The gate is green.
- With the same script, seed and `ROM_STILL_CLOCK`, the HD program's pictures match the public
  binary's at the pinned tag wherever HD changes nothing.
- The HD program joins a public server at the pinned version and plays without a desync.

The public binaries at the pinned tag (`rise-of-man`, and `rom` for `rom serve` and
`rom client`) are built from the same git source, with the public lockfile, into a folder of
this workspace's `target/`:

```sh
cargo install --locked --git https://github.com/alfu32/ascension --tag <tag> \
  --root target/public-<tag> --target-dir target/public-<tag>/build rom-app rom-cli
```

How HD-1 ran them (0.177.0):

- **Pictures.** Both programs with `ROM_STILL_CLOCK=100`, `--seed 1 --players 2 --ai none
  --sun fixed --size 1280x800 --mute`, a script that places a small battle beside the city and
  pauses the match (`hud top 3`) at tick 80, and `--after 8 --screenshot <file>`; the same for a
  city in the Spacefaring age (`--seed 3 --age 10`) and the star-system view (`--universe
  --zoom-all --view system,home`). `compare -metric AE` counts the differing pixels.
- **Network.** `rom serve --bind 127.0.0.1 --humans 2 --ai none`; one seat taken by the public
  `rom client --bot --ticks 1600`, the other by `ascension-hd --connect … --bench 100` with
  `ROM_NET_READY=1` (it says ready at once). The server's `/status` gives the tick, the hash
  checks and the desyncs.
