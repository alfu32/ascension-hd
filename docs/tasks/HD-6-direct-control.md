# HD-6: Direct control in HD, on the public pin 0.181.0

Plan: `docs/hd-plan.md`, section HD-6. Direct control itself is public and free in every
edition (public tasks 200–202); HD gives it better looks only. Owner, 2026-12-04: direct control
is built first and released with priority.

Two parts, in order, each its own commit.

## Part 1: move the pin to 0.181.0

Follow `docs/pin.md` exactly (one commit "Pin the public game at 0.181.0", version
`0.181.0-hd.1`, lockfile started from the public one at that tag), then fix what broke in a
following commit. What changed in the public hooks since 0.177.0 (read the public
`app/docs/hd-seams.md` at tag 0.181.0 and the release notes of 0.177.1 to 0.181.0):

- `FrameContext` is `Clone`, not `Copy`, and gains `seed`, `world` (`WorldInfo`), `biome`,
  `air`, `wind`, `season`, `controlled` (`ControlledUnit`). New trait methods `samplers(name)`
  and `body_in_space(world, body, frame)`. `Surroundings` gains `buildings` and `built_up`.
  `Edition` gains `app_id`; `Edition::program()` names `--version` and messages.
- `EntityView` gained `aim` (public task 203).
- **Trees (public task 204):** the public object shader carries a tree fade in the instance
  transform's last cell. If HD-4's shader edits touch the object shader, they must read the fade
  from that cell and reset it to 1, as the public `object.vs` does; otherwise blending trees
  draw wrong. Check close and far forests in HD against the community edition.
- Prices and ships changed (0.178.0, 0.180.0): rules only, nothing for HD to do, but HD's
  network check must run against a public 0.181.0 server.

Then use the new data where it is cheap and obvious:
- HD-5 sound: add the city room using `Surroundings.built_up` (its `rooms.rs` was written to
  take it).
- HD-3 weather: take the seed, wind and season from the frame instead of HD's own guesses, and
  skip weather where `air` is false.
- Set the edition's `app_id` to `ascension-hd` and its name for `--version`.

## Part 2: direct control in HD

From `FrameContext.controlled` (view, position, heading, speed, `since_fired`, `since_hit`,
`camera`):
- **A weapon or cockpit view model** in first person: a simple procedural weapon for foot
  soldiers of the unit's era, a cockpit frame for aircraft and spaceships. Chase view keeps the
  unit model as now.
- **Muzzle flash and recoil** when `since_fired` resets: a short kick of the view model and a
  flash at its muzzle (reuse HD-2's muzzle glow).
- **Camera shake** when `since_hit` resets and near explosions, small and short. A setting
  turns it off (`ASCENSION_HD_SHAKE=off`), for players who get motion sick.
- **Engine sound up close** for the controlled vehicle, aircraft or ship, from HD-5's
  recordings, louder in first person.
- **Motion blur at speed** for aircraft and spaceships only, in `post_process`, light, and off
  with `ASCENSION_HD_BLUR=off`.
- Nothing changes the orders sent: direct control stays the public layer.

## Done when

- **Gate:** green (`cargo fmt --all --check`, clippy with `-D warnings`,
  `cargo test --workspace --locked`).
- **Network:** the HD client joins a public `rom serve` 0.181.0 and plays 1600 ticks with 0
  desyncs (as HD-4 and HD-5 did).
- **Trees:** HD and community forests compared close and far: no wrong blending.
- **Screenshots** (window only), each HD beside community:
  - a rifleman in first person, firing (flash, recoil);
  - a jet under control at speed (cockpit, blur);
  - a tank in chase view being hit (shake visible as an offset between two frames is enough).
- **Bench:** frame time with direct control on, HD against community, same scene.
- **Ledger:** `docs/tasks/STATUS.md` rows for the pin, HD-6 and the pin note.
