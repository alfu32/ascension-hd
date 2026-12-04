# HD edition plan

Owner, 2026-12-04 (verbatim): "we need to start developing the alternative HD version models ->
better meshing and textures, better effects, seeing bullets as tracers ( actually we could do
that even today using dashed lines ... just the dashing has to move in a physically quasi
correct way ), laser rays rendered with more plasticity (maybe also dashed animated lines too)
( like in [a film saga], ok i know its not realistic at all, but thats the visual plasticity that
i'm aiming for ), environment more realistic with weather, fog, and utimately the possibility for
the player to take any of the units and play them as if they would play an FPS ( planes and
spaceships included ). better and more realistic sound effects ( the curent community edition
uses midi instruments for these effects basically ). I dont want the free version ( lets call it
community version ... ) to be impacted."

Decisions (owner, 2026-12-04):
- **Repository:** this private repository.
- **Program:** a separate HD program; the community download is unchanged, and both play in one
  match.
- **Direct control:** taking direct control of a unit is free in every edition. It is built in
  the public repository (public task 200), and HD only gives it better looks (HD-6).

## Order

| Card | What | Depends on |
| --- | --- | --- |
| HD-1 | The HD program: workspace pinned to the public release with the hooks; `ascension-hd` binary; window title "Ascension HD"; private CI build; packaging notes | public task 199 released |
| HD-2 | Tracers and energy bolts | HD-1 |
| HD-3 | Weather and fog | HD-1 |
| HD-4 | Models and textures | HD-1 |
| HD-5 | Recorded sound | HD-1 |
| HD-6 | Direct control in HD: cockpit and first-person polish, recoil, muzzle flash, camera shake | public task 200 (built first, a thin layer on the existing orders), HD-2 |

HD-2 comes first after HD-1, because it is what the owner asked for first. HD-3 to HD-5 can run
in parallel, within the memory budget.

## HD-2: Tracers and energy bolts

- **Bullets as tracers.**
  - Short bright dashes travel along the real flight path at the projectile's own speed (the
    public `ShotView` and flight state already carry muzzle, target, speed and time). They are
    not a static dashed line.
  - Dash length is proportional to speed times a short exposure time, like a camera's streak.
  - One tracer in N rounds for automatic weapons; the others are faint or unseen.
  - Ballistic weapons drop along their arc.
  - A brief glow at the muzzle, and a spark or puff on impact by surface (earth, stone, metal,
    water).
- **Energy bolts (cinematic, not realistic).**
  - Thick saturated bolts: a white-hot core and a coloured halo in the player's colour (or the
    weapon's), additive and bloomed.
  - Speed as the rules set it (owner, 2026-12-04: "energy bolts are ok as they are right now …
    they look fast but not that fast … so its ok"), with a short fading trail.
  - On impact, a flash and a scorch that fades.
- **Continuous beams** get the same core-and-halo look, with a moving shimmer along the beam
  (animated dashes travelling from the muzzle) and a hot spot where it hits.
- **Bloom post-process,** through the post-process hook.
- **Budget:** a cap on tracers and bolts in flight, as the community renderer has; under it,
  the frame time stays within the bench budget on the owner's laptop (GTX 960M).

## HD-3: Weather and fog

- **Distance and height fog,** coloured by sky and sun, thicker in valleys and at dawn.
- **Weather by biome and season of the match:**
  - rain (streaks, splashes, wet darker ground, puddle shine);
  - snow (flakes, white cover building up slowly);
  - sandstorms in deserts;
  - drifting clouds and cloud shadows;
  - lightning in storms.
- **Presentation only,** from the match seed and the match time, so every HD player in a match
  sees the same weather. It never changes the rules.
- A setting to turn weather down or off.

## HD-4: Models and textures

- **Meshes.** Higher-detail meshes for units and buildings, replacing the community part kit
  models by key through the model hook. They start with the most visible ones: citizens, the
  main soldiers and vehicles of each age, and the city centres.
- **Textures and materials.** PBR-style materials (albedo, normal and roughness) for terrain,
  buildings and units; terrain blending by biome.
- **Where they come from:** procedurally generated, authored by us (Meshcraft), or under a
  licence that allows use in a sold game. Each source is recorded.
- **Levels of detail** keep the frame time within budget.

## HD-5: Recorded sound

- **Recorded sounds** replace the generated ones by the same names (`unit.<kind>.fight.N` and so
  on), through the sound hook.
- **Surroundings.** Reverb by surroundings (open land, city, forest, space has none), and
  distance filtering.
- **Sources:** our own recordings, CC0, or bought libraries whose licence allows a sold game.
  Each is recorded in `THIRD-PARTY-NOTICES.md`.
- **Mixing.** Loudness matched to the community mix (−16 LUFS programme level), so that HD
  players are not louder.

## HD-6: Direct control in HD

- The first-person and chase cameras of public task 200, with HD touches:
  - a weapon and cockpit view model;
  - muzzle flash and recoil;
  - camera shake on hits and explosions;
  - engine sound up close;
  - motion blur at speed for aircraft and spaceships.
