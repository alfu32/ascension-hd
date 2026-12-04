# HD task ledger

The single source of truth for HD work. The public repository's ledger
(`../rise-of-man/app/docs/tasks/STATUS.md`) tracks the public hooks (task 199) and direct
control (task 200).

| Task | Card | Branch | Implementer | State | Notes |
| --- | --- | --- | --- | --- | --- |
| HD-1 | `HD-1-program.md` | `hd/1-program` | Claude agent (Opus) | merged (0.177.0-hd.1) | public pin 0.177.0; 0 differing pixels against the public binary in three scenes; network match with a community client, 0 desyncs; gate green. Public gaps for later: `--version` and error prefix say rise-of-man, X window class rise-of-man |
| HD-2 | `HD-2-tracers.md` | `hd/2-tracers` | Claude agent (Opus) | merged (0.177.0-hd.2) | tracers move along the real path (speed x 1/60 s), shells glow along the arc, energy bolts with a glowing core and scorches, beams with running dashes, bloom (ASCENSION_HD_BLOOM=off); big battle +8.9 % frame time (bloom ~1 ms); network 0 desyncs. Open: one-tracer-in-N, hit surface, owner colour need public shot data (public task 206) |
| HD-3 | `HD-3-weather.md` | `hd/3-weather` | Claude agent (Opus) | in review | owner 2026-12-04; on 0.177.0-hd.2. Per-pixel fog and low mist, cloud shadows and clouds from above, wet ground and puddles, snow cover, lightning, in the game's programs through one uniform block; rain, snow, sand, bolts and a sky veil after the world; schedule from match tick, latitude, height and land (ASCENSION_HD_WEATHER=off/light/full). Big battle GPU time over HD-off on an HD 530: light +23 %, full storm +70 %; over budget on that card. Network 0 desyncs. Missing hooks: match seed (a constant stands in), biome/desert tags, wind, season, whether a body has air |
| HD-4 | models and textures | `hd/4-models` | — | queued after HD-1 | owner 2026-12-04 |
| HD-5 | recorded sound | `hd/5-sound` | — | queued after HD-1; sources need the owner | owner 2026-12-04 |
| HD-6 | direct control in HD | `hd/6-direct-control` | — | after public task 200 and HD-2 | owner 2026-12-04 |
