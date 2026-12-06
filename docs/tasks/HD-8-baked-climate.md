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

**Rule (owner, 2026-12-06):** the weather and ground cover of a planet are a pure function of
(planet, tick). Nothing is stepped through time and no state is carried between frames: when the
camera reaches a planet, the function is evaluated at the current tick and the planet is already in
its right state, as if it had been running all along. Planets not in view cost nothing; the
per-frame climate pass runs only for the planet in view. The only one-time cost is the bake (seed
and terrain only), started in the background at match start or on entering a star system, before
the planet is first seen; a dropped bake is rebuilt identically. The moving weather is the noise
read at the place moved back by its band's wind times the elapsed time, wrapped over the year.
A test: zooming in at tick t, or evaluating at t after watching from t0, gives the same picture.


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
   - **Neighbours (owner, 2026-12-06: "the function is an integral, it depends on neighbouring
     points"):** with real geography the model is a PDE, not the uniform-planet closed form:
     heat diffuses (`C ∂T/∂t = Q·S(x,τ)(1−α) − (A + B·T) + ∇·(D∇T)`), moisture is carried along
     the band winds, snow integrates snowfall minus melt over time. The forcing is periodic and
     the equations linear, so solve them **once per planet in the frequency domain**: annual mean
     and first harmonic (second if the derivation shows it matters), each a steady elliptic
     equation on the grid (`B·T̄ − ∇·(D∇T̄) = S̄`, `(B + iωC(x))·T̂₁ − ∇·(D∇T̂₁) = Ŝ₁`), by
     Jacobi or multigrid iterations (GPU ping-pong render textures or CPU; report the iterations
     and the time to converge). Moisture: the same, as a sweep along each row (zonal winds). Snow:
     integrate one year per texel at bake (about 64 steps) and store the day it settles and the
     day it is gone. No snow–albedo feedback (it would make the system non-linear). After the
     bake every per-frame value is pointwise: `T = T̄ + |T̂₁|·cos(2πτ − arg T̂₁)`.
     The closed form above must be what the solve gives on a uniform planet (a test).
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
3. **Evaluate on the GPU** (owner, 2026-12-06: the function is discrete and built on surface
   gradients, so solve it in a shader):
   - **Static fields** (the solved means and harmonics of each field, the snow days, latitude,
     elevation, its gradient, heat capacity, distance to sea and
     moisture, upslope and rain shadow along the band's wind) are baked once per planet into a
     float texture on the latitude-longitude grid (the weather map's 1024×512 or 512×256; say
     which). Pointwise terms and the gradient (finite differences of the height texture) may be a
     fragment pass; distance to sea and the rain shadow (a sum upwind along each row, the bands'
     winds being zonal) may stay on the CPU, as they run once; use jump flooding only if the CPU
     bake shows in the timings.
   - **Climate state per frame** (temperature, rain likelihood, cloud, precipitation type, snow
     lying, vegetation tone): one fragment pass into a small render texture from the static
     texture, the year phase and the advected noise, each frame or every few frames; the ground,
     cloud-layer, shadow and snow shaders only sample it. Its cost must not depend on the screen
     size or the zoom.
   - **Fine correction per pixel:** snow lines on ridges use the fine height,
     `T_pixel = T_grid − Γ·(h_pixel − h_grid)`, so a coarse grid does not blur mountain snow.
   - **CPU values** (rain and snow particles, sound, lightning near the camera) come from the same
     formula evaluated on the CPU at that point; never read the texture back from the GPU.
   - raylib only (render textures and fragment shaders on GL 3.3; no compute shaders), on the
     render thread.
4. **One source for every zoom:** the cloud layer from orbit and in the system view, cloud
   shadows, rain, storms, mist and snow on the ground all read this one function
   (`weather::conditions` on the CPU and the shaders agree).
5. Everything from the match seed, the body and the terrain only. The CPU-baked static fields are
   identical between two HD clients (checksums); the GPU state may differ in the last bits
   between graphics cards (presentation only), so compare it within a tolerance.

## Done when

- HD gate green (`cargo fmt`, clippy `-D warnings`, tests). Tests: the function is periodic (τ
  and τ+1 give the same state); the baked maps are the same for the same seed and terrain; on an
  Earth-like test planet the dry belts, rain belts and snow lines fall where Earth's do (report a
  latitude table); inland seasons swing harder and earlier than coastal ones; a mountain whitens
  before the plain beside it; a desert rains less than a coast at the same latitude.
- `docs/climate-model.md`: the equations, every constant and its source, what was simplified.
- **Bench** (orbit and ground, as HD-3b measured them) before and after, at two window sizes (the
  frame time must no longer grow with the pixel count for the weather), the GPU time of the
  per-frame climate pass, and the time and memory to bake one planet.
- **Screenshots** (game window only; never the desktop): one planet from orbit in winter and in
  summer; a mountain range with snow while the plain is green; clouds raining over a coast while
  the desert beside it stays dry.
- Network match with a community client: 0 desyncs (presentation only).

Pin: the public release the HD repository is pinned to when the task starts.
