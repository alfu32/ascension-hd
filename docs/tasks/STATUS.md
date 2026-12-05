# HD task ledger

The single source of truth for HD work. The public repository's ledger
(`../rise-of-man/app/docs/tasks/STATUS.md`) tracks the public hooks (task 199) and direct
control (task 200).

| Task | Card | Branch | Implementer | State | Notes |
| --- | --- | --- | --- | --- | --- |
| HD-1 | `HD-1-program.md` | `hd/1-program` | Claude agent (Opus) | merged (0.177.0-hd.1) | public pin 0.177.0; 0 differing pixels against the public binary in three scenes; network match with a community client, 0 desyncs; gate green. Public gaps for later: `--version` and error prefix say rise-of-man, X window class rise-of-man |
| HD-2 | `HD-2-tracers.md` | `hd/2-tracers` | Claude agent (Opus) | merged (0.177.0-hd.2) | tracers move along the real path (speed x 1/60 s), shells glow along the arc, energy bolts with a glowing core and scorches, beams with running dashes, bloom (ASCENSION_HD_BLOOM=off); big battle +8.9 % frame time (bloom ~1 ms); network 0 desyncs. Open: one-tracer-in-N, hit surface, owner colour need public shot data (public task 206) |
| HD-3 | `HD-3-weather.md` | `hd/3-weather` | Claude agent (Opus) | merged (0.177.0-hd.3) | per-pixel fog and mist through the shader hook, cloud shadows, rain, snow cover, sandstorms, storms with lightning; schedule from the match tick; light by default (full over budget on Intel HD 530: +49 % GPU, storm +71 %), ASCENSION_HD_WEATHER=off/light/full; network 0 desyncs. Open: match seed, biome tags, wind, season, airless bodies, texture or vertex hook (public task 207) |
| HD-4 | `HD-4-models.md` | `hd/4-models` | Claude agent (Opus) | merged (0.177.0-hd.5) | eight models replaced (citizen, spearman, musketeer, rifleman, assault infantry, tank, city ancient and industrial) on the part kit with an HD figure and detail; dithered cross-fade to the community mesh (cities 52-68 tiles, units 18-28); roughness/metal/highlight on every model and HD ground (height-blended edges, colour drift, detail relief) through the shader hook; ASCENSION_HD_MODELS=off; big battle frame_ms_avg +17 % against community (fps 54.7 -> 42.5, HD-2+3 alone 49.5); network 0 desyncs. Open: WeakMaterial lacks frame uniforms, no planet relief or radius in the terrain program, shadows from the far mesh |
| HD-5 | `HD-5-sound.md` | `hd/5-sound` | Claude agent (Opus) | in progress | owner 2026-12-04: CC0 sounds only; starts when a build slot frees |
| HD-6 | direct control in HD | `hd/6-direct-control` | — | after public task 200 and HD-2 | owner 2026-12-04 |
| HD-3b | sharp cloud layer seen from ground, orbit and the star-system view (one texture, cheap) | `hd/3b-clouds` | — | after public task 207 | owner 2026-12-04: clouds visible from space |
| HD-7 | Linux packages: snap and AppImage like the public game, built from the same runner image; the bare CI binary of 0.177.0-hd.2 (ubuntu-24.04) drew no picture on the owner's machine (local builds fine; hd.4 moves the CI to 22.04 with a draw check) | `hd/7-packages` | — | later (owner 2026-12-05: "we'll fix it when we'll fix it") | owner 2026-12-05 |
