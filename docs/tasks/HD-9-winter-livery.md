# HD-9: Winter that keeps the player colours, and snow that does not depend on light

Owner, 2026-12-06 (chat), playing 0.185.0-hd.1:

- "the winter livery has too much white, the player colours are difficult to see";
- "some buildings north don't become a white decoration while some south do become one. fix
  this." Owner's answer: keep opposite seasons in the two hemispheres (as on Earth) and snow on
  high ground; fix only what is inconsistent.

Cause found in `assets/shaders/weather.glsl` (`hdWeather`, "Snow lying on what faces up"): snow
covers buildings and units (`kind == 3`) up to 80 % of their up-facing surfaces, player colours
included; and whether snow lies depends on `level`, the surface's light
(`smoothstep(0.3, 0.85, level)`), so a building in shade or on the night side carries less snow
than the same building in the sun.

The standard game gets the patches and the lights too (owner, 2026-12-06; public task 222, which
also exposes where the strings are). Until the HD pin reaches that release, HD-9 places the
strings itself with the same rule; afterwards it reads the public data and only draws the glow.

A small fix ahead of the larger work (the public climate model, public task 222, then HD-8 as
the premium layer); the same rules go into public task 222.

## Change

1. Snow lying depends only on the climate (latitude, height, season), the surface's orientation
   (`dot(n, up)`) and the noise, never on its light: the same latitude, height and orientation
   carry the same snow, by day and by night.
2. Buildings: snow only on surfaces facing up (roofs, ledges), at most about a third of the
   building's look; units: at most a light dusting (or none; say which reads better); never on
   the player-colour parts (find how the shader knows them: the material, a uniform or the
   vertex colour; if it cannot tell them, stop and report the hook needed).
3. **Patches, not a coat** (owner, 2026-12-06: "decorate the buildings with a few patches of
   white in winter"): on buildings the snow shows as a few patches on roofs and ledges (broken up
   by the noise, a different pattern per building), not a uniform cover.
4. **Winter lights** (owner, same day: "maybe add Christmas lights randomly: strings of colour
   light-emitting points that flicker"): in winter, a random share of buildings (deterministic
   from the match seed and the building's id, say a quarter; more on cities than on military
   buildings) carry strings of small coloured lights along their roof edges and eaves (from the
   model's bounds or its top edges), in warm colours (red, green, gold, blue, white), each point
   flickering or chasing gently at its own phase. They glow through HD-2's bloom, show most at
   dusk and night and faintly by day, and come and go with the local season (the same winter
   that lays the snow), on any planet with a winter. Cheap: one instanced draw of points or
   billboards for all strings in view, none beyond a distance; switchable with
   `ASCENSION_HD_LIGHTS=off`. Never on units, ruins or buildings under construction.
5. `ASCENSION_HD_SEASON` still pins a season for pictures.

## Done when

- HD gate green. A test (or a shader-side check in the existing weather tests) that the snow
  amount for the same place and normal is the same at two light levels.
- **Screenshots** (game window only; never the desktop), with `ASCENSION_HD_SEASON` in winter:
  a city at high latitude with snow on its roofs and its player colours clearly visible; units in
  snow with their colours visible; two buildings at the same latitude, one in sun and one in
  shade (or across the terminator), with the same snow; a winter city at dusk and at night with
  its strings of lights (a short clip or two frames showing the flicker).
- **Bench:** frame time with and without the lights over a large winter city.

## Since public 0.189.0 (orchestrator, 2026-12-07)

Public task 222 shipped in 0.189.0: the standard game now has the climate model (crate
`rom-climate`), seasonal snow by latitude, height and season (never by light), a few snow patches
on roofs (at most about a third, never on player colours), a light dusting on units, and winter
lights on about a quarter of buildings. It exposes them to editions: `FrameContext::climate`
(`ClimateFrame`: the bake, year, tick, the GL ids of the climate fields and state textures, the
settings), the hooks `climate_baked`, `cloud_layer` and `winter_lights(world, &[WinterLight],
frame) -> bool`, and the replaceable programs `climate`, `clouds`, `winter_lights`
(`app/docs/hd-seams.md` and `app/docs/climate-model.md` in the public repository).

So HD-9 becomes:

1. Move the pin to public **0.189.0** (all `tag = ` lines in `Cargo.toml`, then `cargo update`)
   and fix whatever the newer public API needs (keep the HD behaviour otherwise).
2. HD's own snow (`hdWeather` in `assets/shaders/weather.glsl`) must agree with the standard
   game's: read snow cover and season from the public climate state (the state textures in
   `ClimateFrame`, or `climate()`/`sky()` on the CPU), never from the light; on buildings and
   units keep the public rules (patches up to about a third on roofs, units dusted, player
   colours never covered). Where HD and the standard game would both draw snow, draw it once.
   No hemisphere may differ from the standard game's season.
3. Winter lights: use the `winter_lights` hook (the public game places the strings; HD draws
   them) with HD-2's bloom and a richer flicker; `ASCENSION_HD_LIGHTS=off` hands them back to
   the standard drawing; never re-derive which buildings carry them.
4. `ASCENSION_HD_SEASON` maps onto the public `ClimateSettings::fixed_season` (one source of
   truth for the season).

Items 1–5 of "Change" above stand as the target look; the screenshots and bench in "Done when"
stand, plus one standard-game screenshot of the same place for comparison.

Pin: public 0.189.0.

## Result (implementer, 2026-12-07)

- Pin on public 0.189.0; no API change was needed. HD no longer lays snow: the game's own programs
  draw it from the climate, and HD takes the season, the winter depth and the snow cover from
  `FrameContext::climate`. `ASCENSION_HD_SEASON` sets `ROM_SEASON` (the public `fixed_season`).
- Winter lights: `winter_lights` hook, `hd/lights.rs`; `ASCENSION_HD_LIGHTS=off` hands them back.
- Pictures `docs/img/HD-9-*.png`, scripts `docs/tasks/HD-9-*-script.txt`.
- Not verified: `--sun midnight` shows no roof patches in either edition (the public game's own
  behaviour, to look into in the public repository); `ROM_STILL_CLOCK` keeps the climate state
  from drawing (no snow); use the real sun orbit for night pictures.
