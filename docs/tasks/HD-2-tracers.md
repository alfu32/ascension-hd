# HD-2: Tracers and energy bolts

Plan: `docs/hd-plan.md`, section HD-2, which is the specification of the look. The owner,
2026-12-04 (verbatim, see the plan): "seeing bullets as tracers ( actually we could do that
even today using dashed lines ... just the dashing has to move in a physically quasi correct
way ), laser rays rendered with more plasticity (maybe also dashed animated lines too) ( … ok i
know its not realistic at all, but thats the visual plasticity that i'm aiming for )". Say
"energy bolts with a glowing core"; never name a film as the reference (CLAUDE.md).

Builds on HD-1 (`crates/ascension-hd/src/hd/`, with the community defaults in place) and the
public hooks of 0.177.0 (public `app/docs/hd-seams.md`: `shots`, `post_process`, `shader`).

## What to build, in `hd/shots.rs` and `hd/post.rs`

- **Bullets as tracers.**
  - Short bright streaks travel along the shot's real flight path, at its own speed, from the
    `ShotFlight` state (muzzle, target, speed, age, weapon look).
  - Streak length = speed × a short exposure (about 1/60 s), clamped.
  - Automatic weapons show one tracer in N rounds (N = 4 or 5); the other rounds are faint or
    unseen.
  - Ballistic weapons (shells, mortars, artillery) follow their arc, as the community renderer
    already computes it.
  - A brief muzzle glow, and a spark or a puff on impact, chosen from what was hit if the
    flight data tells (ground, building, vehicle, water); otherwise one generic spark.
- **Energy bolts** (energy and beam weapons of the later ages).
  - Thick, saturated bolts with a white-hot core and a coloured halo, in the player's colour or
    the weapon's.
  - Drawn additively; the halo is soft.
  - Slow enough to follow with the eye, with a short fading trail.
  - On impact, a flash and a scorch mark that fades within a few seconds.
- **Continuous beams.** The same core and halo, with a shimmer of animated dashes travelling
  along the beam from the muzzle, and a hot spot where the beam hits.
- **Bloom,** through `post_process`: a cheap threshold and blur on bright pixels, so the cores
  and the tracers glow. Keep it subtle in daylight and stronger at night. One setting turns it
  off.
- **Budget.**
  - A cap on tracers, bolts and scorches alive at once, as the community renderer has.
  - The frame time of the public `--bench` universe big-battle run must stay within +15 % of
    the community build's on this machine. Report both numbers.
  - No allocation per frame without bound.
- **Rules unchanged.** Presentation only; no simulation access. A match with a community
  client still plays with no desync (repeat the HD-1 network test).

## If a hook is not enough

If `shots` does not expose something the look needs (for example the hit surface, the
player's colour or the weapon's family), stop and report exactly what is missing. It becomes a
public task with a default that changes nothing. Do not work round it with guesses.

## Done when

- The gate passes here.
- **Screenshots** through `--script`, with `ROM_STILL_CLOCK` where a still frame helps, window
  only:
  - an industrial-age firefight with tracers;
  - an artillery shell in its arc;
  - energy bolts and a beam of a late age, by night and by day;
  - the same battle in the community build, for comparison.
  Store them under `docs/img/HD-2-*.png` in this repository (private).
- Bench numbers before and after.
- The network test passes.
