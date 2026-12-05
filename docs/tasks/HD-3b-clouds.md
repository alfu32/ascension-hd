# HD-3b: A cloud layer seen from the ground, from orbit and in the star-system view

Owner, 2026-12-04: clouds visible from space. Builds on HD-3 (weather and fog) and the public
hooks of 0.181.0 (public task 207). Pin stays at public 0.181.0; do not move it.

## Read first

- `CLAUDE.md`, `docs/hd-plan.md`, `docs/tasks/STATUS.md`.
- The public `app/docs/hd-seams.md` at tag 0.181.0
  (`git -C /home/alfu64/Development/rise-of-man show 0.181.0:app/docs/hd-seams.md`): the frame
  context (`seed`, `air`, `wind`, `season`, `world`), `samplers(name)` and
  `body_in_space(world, body, frame)` with `BodyInView`.
- `crates/ascension-hd/src/hd/weather.rs` and `atmosphere.rs` (HD-3's schedule of clouds and
  rain, already driven by the frame's seed, wind and season since HD-6).

## Change

- **One cloud texture per planet** made procedurally before the first frame from the match seed
  and the body id (tileable noise, a few octaves, coverage from HD-3's weather schedule over the
  year). Same for every player of a match. Small: 1024×512 or less, one channel.
- **From orbit and the star-system view:** draw it through `body_in_space` as a shell a little
  above each body with `air`, turning slowly with the wind, lit by `toward_star` (bright on the
  day side, dark on the night side, a soft terminator). Faded by `opacity`. No clouds on bodies
  without air.
- **From the ground:** the same layer seen from below as a cloud deck: cloud shadows drifting
  over the ground (bind the texture through `samplers` to HD's terrain or object program and
  darken lit ground under it), and, when the camera is high, a thin layer between camera and
  ground. Keep HD-3's rain and fog where they are; they should agree with the cloud cover above.
- **A setting** turns the layer off: `ASCENSION_HD_CLOUDS=off`.
- **Cheap:** one texture, one draw per body, no per-frame regeneration.

## Done when

- **Gate:** green (`cargo fmt --all --check`, clippy with `-D warnings`,
  `cargo test --workspace --locked`), under the memory-capped wrapper.
- **Tests:** the texture is the same for the same seed and body and differs between bodies; no
  clouds on an airless body; coverage follows the weather schedule.
- **Screenshots** (game window only), each HD beside community:
  - the home planet from orbit (zoomed out on the globe), clouds on the day side and dark on
    the night side;
  - the star-system view with two planets with air and one airless body;
  - a city on the ground with cloud shadows on it.
- **Network:** an HD client joins a public 0.181.0 `rom serve` and plays 1600 ticks with 0
  desyncs, and two HD clients of one match show the same clouds.
- **Bench:** frame time with and without the layer, from orbit and on the ground.
- **Ledger:** HD-3b row in `docs/tasks/STATUS.md`.
