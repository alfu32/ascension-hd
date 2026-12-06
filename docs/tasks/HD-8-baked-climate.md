# HD-8: Snow and climate baked once per planet, from its geography

Owner, 2026-12-06 (chat): "the weather pattern gradient and ground cover overlayer can be computed
once for each planet … they might also be dependent on the actual geography of the planet (we
consider the same planetary axis tilt for all)."

Today (HD-3b, 0.181.0-hd.2):

- the weather map (`crates/ascension-hd/src/hd/cloudmap.rs`) is already made once per planet and
  turned by an offset, but from the match seed and the body id only: it ignores geography;
- the snow lying on the ground (`hdSnowLying` in `assets/shaders/weather.glsl`) is computed per
  pixel every frame from latitude, two 3D noise samples and height, compared with the season.

Everything there but the season is fixed for a planet, and every planet shares the public season
(12-day year, one axis tilt).

## Change

1. **Snow threshold map**, baked once per planet before it is first drawn (the same way and at
   the same moment as the weather map: a few rows a frame, never holding up a frame, kept with
   it): each texel holds the depth of winter (0–1) at which snow starts lying there. The shader
   reads it and compares with `hdSeason`; the fine patches near the camera stay per pixel. The
   picture with the geography terms below switched off must match today's at every zoom.
2. **Geography in the snow** (from the terrain the public game exposes; use the existing hooks,
   `samplers`, the frame's world; if something you need is not exposed, stop and report it as a
   hook for the public repository, whose defaults must keep the community edition unchanged):
   high ground whitens first and stays white longest; water freezes only at high latitudes (sea
   ice, with its own look); coasts milder than continental interiors; deserts and dry ground
   mostly bare.
3. **Climate map**, baked once per planet, fixed to the ground (it does not turn): wet over seas
   and coasts, drier inland and over deserts, rain on the windward side of mountain ranges (the
   public prevailing wind) and a dry shadow behind them. The turning cloud map is weighted by it
   where weather is decided (`weather::conditions` and the shader), so clouds drift past and rain
   where the ground is wet. The overall amounts stay as the owner set them in HD-3b (rain about a
   tenth of the time in the middle latitudes, storms rare, lightning 3 a minute in a full storm).
4. Everything from the match seed, the body and the terrain only: two HD clients in one match make
   identical maps (checksums).

## Done when

- HD gate green (`cargo fmt`, clippy `-D warnings`, tests). Tests: the threshold map with the
  geography switched off equals the per-pixel formula on sample points; the maps are the same for
  the same seed and terrain; a mountain whitens before the plain beside it; a desert rains less
  than a coast at the same latitude.
- **Bench** (orbit and ground, as HD-3b measured them) before and after, and the time and memory
  to bake one planet.
- **Screenshots** (game window only; never the desktop): one planet from orbit in winter and in
  summer; a mountain range with snow while the plain is green; clouds raining over a coast while
  the desert beside it stays dry.
- Network match with a community client: 0 desyncs (presentation only).

Pin: the public release the HD repository is pinned to when the task starts.
