# HD-8: One periodic climate function for weather and ground cover, baked per planet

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

Owner, 2026-12-06 (chat, follow-up): "weather patterns and ground cover pattern is (can be) a
single parametrised function (periodic obviously), maybe you can find such equations in
scientific publications and simply use them or derive a simplified version for our use."

## Change

Replace HD-3b's separate rules (snow line by latitude, cloud coverage table, schedule) with one
model: a function of the place's fixed parameters and the phase of the year, periodic in the year,
whose outputs are temperature, rain likelihood, cloud, rain/snow/storm and ground cover.

1. **Derive it first** in `docs/climate-model.md`, with references, simplified for a game, and get
   the numbers right before writing shaders. Starting points (use, check, simplify):
   - **Temperature:** the seasonal energy-balance model with its closed-form linear solution
     (Sellers 1969; Budyko 1969; North 1975; North, Cahalan & Coakley 1981, Rev. Geophys.):
     `T(φ,τ) = T0 + T2·P2(sin φ) + A(C)·sin φ·cos(2πτ − λ(C)) − Γ·h`, with
     `A(C) = S1/√(B² + (Cω)²)`, `λ(C) = atan(Cω/B)`. C, the heat capacity, comes from geography
     (high over sea and coasts, low inland: mild, late seasons at sea; strong, early ones inland);
     Γ the lapse rate; h the elevation. One axis tilt and year for every planet (the public
     season, 12-day year).
   - **Rain likelihood (climate):** bands that follow the sun: the ITCZ at
     `φ_I(τ) = φ_I0·sin(2πτ − λ_I)` (Lindzen & Hou 1988), dry subtropical belts near ±30°, storm
     tracks near ±50° shifting poleward in summer; times moisture `exp(−d/L)` (d distance to sea);
     plus orographic rain on slopes facing the band's wind and a rain shadow behind them (a
     simplified upslope form of Smith & Barstad 2004).
   - **Weather:** a noise field advected by the zonal wind of each band (trade easterlies,
     mid-latitude westerlies, polar easterlies: differential, not a solid turn), looping over the
     year so the whole function is periodic. Cloud where the noise passes the climate's threshold;
     rain or storm deeper in; snow instead of rain where T < 0 °C; storms where rain likelihood
     and T are both high.
   - **Ground cover:** snow lying where T (lagged a little, so snow builds and melts) is below
     freezing; vegetation tone from T and rain (Köppen-like: desert, steppe, forest, tundra),
     browning in a dry season.
   Keep the owner's HD-3b amounts: rain about a tenth of the time in the middle latitudes, storms
   rare, lightning about 3 a minute in a full storm.
2. **Bake once per planet** (as the weather map is made today: a few rows a frame, never holding
   up a frame, kept with it): latitude, elevation, heat capacity, distance to sea / moisture,
   upslope against the band's wind, and anything else the model needs that is fixed for the
   planet. Per frame only the time terms are evaluated (a few cos/exp and one advected noise per
   pixel, or per texel of a coarse map updated slowly). Geography comes from the terrain the
   public game exposes (the existing hooks, `samplers`, the frame's world); if something needed
   is not exposed, stop and report it as a hook for the public repository, whose defaults must
   keep the community edition unchanged.
3. **One source for every zoom:** the cloud layer from orbit and in the system view, cloud
   shadows, rain, storms, mist and snow on the ground all read this one function
   (`weather::conditions` on the CPU and the shaders agree).
4. Everything from the match seed, the body and the terrain only: two HD clients in one match make
   identical maps (checksums).

## Done when

- HD gate green (`cargo fmt`, clippy `-D warnings`, tests). Tests: the function is periodic (τ
  and τ+1 give the same state); the baked maps are the same for the same seed and terrain; on an
  Earth-like test planet the dry belts, rain belts and snow lines fall where Earth's do (report a
  latitude table); inland seasons swing harder and earlier than coastal ones; a mountain whitens
  before the plain beside it; a desert rains less than a coast at the same latitude.
- `docs/climate-model.md`: the equations, every constant and its source, what was simplified.
- **Bench** (orbit and ground, as HD-3b measured them) before and after, and the time and memory
  to bake one planet.
- **Screenshots** (game window only; never the desktop): one planet from orbit in winter and in
  summer; a mountain range with snow while the plain is green; clouds raining over a coast while
  the desert beside it stays dry.
- Network match with a community client: 0 desyncs (presentation only).

Pin: the public release the HD repository is pinned to when the task starts.
