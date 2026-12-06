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
3. Show nothing else new; `ASCENSION_HD_SEASON` still pins a season for pictures.

## Done when

- HD gate green. A test (or a shader-side check in the existing weather tests) that the snow
  amount for the same place and normal is the same at two light levels.
- **Screenshots** (game window only; never the desktop), with `ASCENSION_HD_SEASON` in winter:
  a city at high latitude with snow on its roofs and its player colours clearly visible; units in
  snow with their colours visible; two buildings at the same latitude, one in sun and one in
  shade (or across the terminator), with the same snow.

Pin: public 0.185.0.
