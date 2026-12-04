# HD-4: Models and textures

Plan: `docs/hd-plan.md`, section HD-4. The owner, 2026-12-04: "better meshing and textures".

Builds on HD-1 to HD-3 and the public `model` and `shader` hooks of 0.177.0 (public
`app/docs/hd-seams.md`: `model(look)` returns a `BakedModel`, a `WeakMaterial`, or both; the
pose uniforms are still set on a replacement material).

## Scope of this first pass

Big gains first. Not every model is in scope, and more follow in later cards.

- **Terrain materials.**
  - Through the shader hook, give the terrain program richer surfaces: procedural detail
    normals, height-blended transitions between grass, rock, sand and snow by slope and height,
    and micro-variation in colour so large areas do not look flat.
  - No image textures are needed for this pass: generate them procedurally in the shader or at
    startup on the render thread.
- **Units and buildings: higher-detail meshes for the most visible models,** through the model
  hook:
  - the citizen;
  - the main soldier of four age groups: ancient (spearman or swordsman), gunpowder (musketeer),
    industrial (rifleman), modern (assault infantry);
  - one main tank;
  - the city centre of two ages (ancient and industrial).
  Build them with the public part kit (`rom-kit`: composed parts baked into vertices, plain
  Rust), or procedurally, with more segments, bevels and secondary detail (belts, packs,
  helmets with rims, rivets and hatches on the tank, window frames and roof tiles on the
  buildings).
  - Silhouettes and proportions stay recognisably the same unit, so players of both editions
    read the battlefield the same way.
  - Same footprint and same height class.
- **Materials.** A physically based look (albedo, roughness, a little specular) for metal,
  cloth, stone and wood, through `WeakMaterial` and the shader hook. Team colour must stay as
  clear as in the community edition.
- **Levels of detail.** The detailed meshes are used within a camera distance. Beyond it, use the
  community mesh, with a switch that does not pop.
- **Budget.** The public big-battle bench, with HD-2 and HD-3 at their defaults, stays within
  +20 % of the community build on this machine. Report the numbers.

## Rules

- Assets are made by us or procedurally (CLAUDE.md here). If anything outside is used, record
  it in `THIRD-PARTY-NOTICES.md`, under a licence allowing a sold game. Nothing share-alike.
- **Presentation only.** Repeat the network test with a community client: 0 desyncs.
- If the model hook cannot do something needed (for example, it lacks a way to know a model's
  level of detail or its age), stop and report it as a missing public hook.

## Done when

- The gate passes here.
- **Screenshots** through `--script`, window only, HD beside community for each:
  - close-ups of each new model;
  - terrain at a hillside and at a coast;
  - a battle at playing distance.
  Store them as `docs/img/HD-4-*.png`.
- The bench and the network test are reported.
