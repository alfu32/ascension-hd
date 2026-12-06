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

## Owner feedback 2026-12-06

After playing the HD build (relayed by the orchestrator), the scope grows:

1. **One weather map, the same at every zoom.** "The cloud cover is too big and it doesn't show up
   at all zoom levels. Either something coherent that shows at all zoom levels, or we are better
   off without it." The cloud texture above becomes the planet's **weather map**: it turns over
   the planet, and HD-3's rain, snow, mist and fog follow where the camera is under it, so the
   ground, mid zoom, orbit and the star-system view show one picture. Less cloud in all than now.
2. **Weather now and then.** Mist, wind and rain happen too often; they should come now and then.
   Lightning in storms is far too frequent: keep it, sparingly.
3. **Snow that stays put.** "At mid-level zoom it looks like snow, close up it becomes grass, and
   at high zoom grass again." One snow cover drawn the same on near terrain, mid zoom and the far
   globe: seasonal snow at high latitudes coming and going smoothly with the public `Season`
   (12-day year), its edge with grass broken up by noise, four seasons at high latitudes, grass
   only near the equator. Find where HD's snow differs between zoom levels and fix it there.
   Check whether the community build (public 0.181.0) shows the same inconsistency; report it,
   do not change public code.

Added to Done when:

- Screenshots of one place at three zoom levels (close, mid, orbit), in winter and in summer,
  showing the same snow.
- Lightning strikes per minute in a storm, before and after.
- Weather frequency before and after: the share of game time with rain and with mist.

## Results (2026-12-06)

Measured with `weather::conditions` against the weather map, seed 1, a whole 12-day year, sun
cycling (share of game time; rain, snow, sand, storm, mist counted above 0.3, cloud above 0.5).

| Place | Cloud | Rain | Snow | Storm | Mist |
| --- | --- | --- | --- | --- | --- |
| Tropics 5 deg, before | 0.62 | 0.46 | 0 | 0.34 | 0.49 |
| Tropics 5 deg, after | 0.29 | 0.16 | 0 | 0.04 | 0.14 |
| Temperate 45 deg land, before | 0.52 | 0.34 | 0.05 | 0.24 | 0.30 |
| Temperate 45 deg land, after | 0.19 | 0.03 | 0.03 | 0 | 0.03 |
| Temperate 45 deg sea, after | 0.19 | 0.03 | 0.03 | 0 | 0.13 |
| High 62 deg, before | 0.50 | 0.13 | 0.20 | 0.09 | 0.16 |
| High 62 deg, after | 0.20 | 0.02 | 0.05 | 0 | 0.03 |

Sandstorms in the dry belt: 0.34 before, 0.12 after. Lightning in a full storm: 42 strikes a
minute before, 3 after (test `lightning_strikes_now_and_then_in_a_storm`).

Snow at three zooms: `docs/img/HD-3b-snow-three-zooms.png` (rows: HD winter, HD summer,
community; columns: 15, 60 and 500 tiles). HD-3 drew one snow amount, taken at the camera's
target, over the whole view, and showed a white "clouds from above" layer only at mid zoom; both
are gone. Community 0.181.0 draws its ice the same at every zoom.
