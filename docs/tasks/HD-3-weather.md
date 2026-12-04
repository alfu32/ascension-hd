# HD-3: Weather and fog

Plan: `docs/hd-plan.md`, section HD-3, which is the specification of the look. The owner,
2026-12-04: "environment more realistic with weather, fog".

Builds on HD-1 and HD-2 (`crates/ascension-hd/src/hd/`, the `atmosphere`, `post` and `shader`
hooks of public 0.177.0; public `app/docs/hd-seams.md`).

## What to build, mainly in `hd/atmosphere.rs`

- **Fog.**
  - Distance fog and height fog, coloured by the sky and the sun's light.
  - Thicker in valleys and low ground, near water, and at dawn and dusk; thin at noon.
  - The world must stay readable at playing distance: units and buildings in view are never
    lost in fog.
  - Best done through the shader hook in the terrain, object and model programs, so it is
    per pixel and cheap.
- **Weather by place and time.**
  - Rain: streaks, splashes, darker wet ground and a faint sheen.
  - Snow: flakes, with a white cover building slowly on the ground and on roofs where it lies.
  - Sandstorms in deserts: a brown haze and blowing sand.
  - Drifting clouds, with their shadows moving over the ground.
  - Lightning in storms: a flash of the sky, then a bolt in the distance.
- **Where and when.**
  - From the biome of the ground in view (`GroundInView`) and the latitude.
  - Timing from the match seed and the match tick only, through a deterministic schedule, so
    every HD player in a match sees the same weather. No wall clock and no random source of
    its own.
  - No weather in space; moons and asteroids have none.
- **Presentation only.** No access to the simulation. A match with a community client still
  plays with no desync (repeat the HD-1 network test).
- **A setting.** Weather can be turned down or off, through an environment variable for now,
  like the bloom. Public task 206 will bring launcher settings for editions.
- **Budget.** Under all weather, the public big-battle bench stays within +15 % of the community
  build, counting HD-2 too. Report the numbers with weather off, light and heavy.

## If a hook is not enough

If the atmosphere context lacks something (for example the biome over a wider area, wind, or
the season), stop and report exactly what is missing. It becomes a public task.

## Done when

- The gate passes here.
- **Screenshots** through `--script`, window only:
  - morning fog in a valley;
  - rain over a city;
  - snow at high latitude;
  - a sandstorm;
  - clouds with shadows;
  - a storm with lightning by night;
  - the community view of one of these places, for comparison.
  Store them as `docs/img/HD-3-*.png`.
- The bench numbers and the network test are reported.
