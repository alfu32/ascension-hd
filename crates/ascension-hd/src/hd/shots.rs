// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Tracers and energy bolts (HD-2). Every luminous part of the projectiles is drawn here in
//! place of the game's streaks, beams and glows (the game's projectile models and smoke stay):
//!
//! - **Tracers.** A bullet is a short bright streak that travels along its real flight path at
//!   its own speed: its head is where the shot is this frame, its length the way it covers in a
//!   short exposure (1/60 s), clamped. It grows out of the muzzle and runs into the target.
//! - **Shells** keep the game's model on their arc, with a hot glow trailing along the same arc;
//!   **rockets and missiles** a flame at the tail.
//! - **Energy bolts with a glowing core:** a white-hot core, a coloured halo that fades softly,
//!   a short fading trail behind, a flash where they strike and a scorch that fades in seconds.
//! - **Beams:** the same core and halo, with bright dashes running along the beam from the
//!   muzzle, and a hot spot where it hits.
//! - A brief muzzle glow; sparks thrown off and falling where a shot strikes, a fireball where a
//!   shell or a rocket does.
//!
//! What was hit is not in the flight data, so every strike throws the same sparks; the colours
//! are the weapon's. Presentation only: everything comes from the flights the `shots` hook
//! gives, copied, and nothing here reaches the simulation.

use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread};
use rom_app::rom_render::{ProjectileGeometry, ProjectileKind, ShotFlight, Shots, WorldPass};

use super::glow::{self, Layer, Mesh, add, dot, length, lerp, noise, normalize, scale, sub};

/// The exposure a streak shows, render ticks (1/60 s at 20 ticks a second).
const EXPOSURE_TICKS: f32 = 20.0 / 60.0;
/// Shortest and longest tracer, tiles.
const TRACER_MIN: f32 = 0.3;
const TRACER_MAX: f32 = 3.0;
/// Most projectiles drawn in flight in one frame; the rest are left out.
pub const MAX_BODIES: usize = 1200;
/// Most strikes (sparks, flashes, fireballs) drawn in one frame.
pub const MAX_IMPACTS: usize = 600;
/// Most scorches kept at once; a new one replaces the oldest.
pub const MAX_SCORCHES: usize = 256;
/// Most dashes running along one beam.
const MAX_DASHES: usize = 48;
/// Render ticks a scorch on the ground takes to fade, and a burn on what was hit.
const SCORCH_TICKS: f64 = 70.0;
const EMBER_TICKS: f64 = 30.0;
/// Render ticks the muzzle glows after a shot.
pub const MUZZLE_TICKS: f64 = 1.5;
/// Render ticks of the sparks and fireballs, and of the flash, where a shot strikes (the game
/// keeps a landed flight for 10).
const SPARK_TICKS: f64 = 8.0;
const FLASH_TICKS: f64 = 5.0;
/// Height above the ground of the point a shot at the ground is aimed at, tiles (the game's).
const GROUND_AIM: f32 = 0.5;
/// How much larger shots to or from a ship aloft are drawn (the game's).
const LARGE: f32 = 2.5;
/// Dashes along a beam: spacing, length, and speed from the muzzle in tiles a tick.
const DASH_SPACING: f32 = 1.4;
const DASH_LENGTH: f32 = 0.55;
const DASH_SPEED: f32 = 1.6;
const DASH: [u8; 3] = [215, 248, 255];
/// Fall of a spark, tiles a tick a tick.
const GRAVITY: f32 = 0.012;

const TRACER_CORE: [u8; 3] = [255, 250, 228];
const TRACER_HALO: [u8; 3] = [255, 150, 55];
const FIRE: [u8; 3] = [255, 150, 50];
const HOT: [u8; 3] = [255, 205, 140];
const WHITE: [u8; 3] = [255, 255, 255];
/// The weapons' colours: energy bolts violet, beams cyan, rail shots pale blue, the flash of a
/// projectile a shield shot down blue.
const BOLT: [u8; 3] = [178, 70, 255];
const BEAM: [u8; 3] = [50, 200, 255];
const RAIL: [u8; 3] = [160, 215, 255];
const SHIELD: [u8; 3] = [120, 215, 255];

/// How a kind of projectile is drawn here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    /// A bullet: a moving tracer, sparks where it strikes.
    Tracer,
    /// A crossbow bolt: a faint streak, no glow.
    Faint,
    /// Arrows and stones: the game's model and dust only.
    Plain,
    /// A shell: a hot glow trailing along its arc, a fireball.
    Shell,
    /// A rocket or a missile: a flame at the tail, a fireball.
    Flame,
    /// A torpedo: the game's model and wake, a fireball.
    Torpedo,
    /// A kamikaze drone's dive: a short orange streak, a small fireball.
    Drone,
    /// An energy bolt with a glowing core.
    Bolt,
    /// A beam held from muzzle to target, with running dashes.
    Beam,
    /// A rail shot: a straight core and halo that fade.
    Rail,
}

impl Style {
    fn of(kind: ProjectileKind) -> Style {
        match kind {
            ProjectileKind::Bullet => Style::Tracer,
            ProjectileKind::Bolt => Style::Faint,
            ProjectileKind::Arrow | ProjectileKind::Stone => Style::Plain,
            ProjectileKind::Shell => Style::Shell,
            ProjectileKind::Rocket | ProjectileKind::Missile => Style::Flame,
            ProjectileKind::Torpedo => Style::Torpedo,
            ProjectileKind::Drone => Style::Drone,
            ProjectileKind::Plasma => Style::Bolt,
            ProjectileKind::Beam => Style::Beam,
            ProjectileKind::Railgun => Style::Rail,
        }
    }

    /// The muzzle's glow when it fires: radius in tiles and colour.
    fn muzzle(self) -> Option<(f32, [u8; 3])> {
        match self {
            Style::Tracer => Some((0.3, HOT)),
            Style::Shell => Some((0.7, HOT)),
            Style::Bolt => Some((0.4, BOLT)),
            Style::Beam => Some((0.35, BEAM)),
            Style::Rail => Some((0.45, RAIL)),
            Style::Faint | Style::Plain | Style::Flame | Style::Torpedo | Style::Drone => None,
        }
    }

    /// Whether a strike leaves a scorch.
    fn scorches(self) -> bool {
        matches!(self, Style::Bolt | Style::Beam)
    }
}

/// The glow at a muzzle when a kind of projectile is fired: its radius in tiles and its colour;
/// `None` for one that shows none (arrows, stones, rockets…).
pub fn muzzle_of(kind: ProjectileKind) -> Option<(f32, [u8; 3])> {
    Style::of(kind).muzzle()
}

/// A muzzle's glow at `at` of `radius` and `colour`, `glow` from 1 as it fires to 0
/// [`MUZZLE_TICKS`] later: a coloured halo and a white core (also the flash at the muzzle of a
/// weapon held in first person, HD-6).
pub fn muzzle_glow(mesh: &mut Mesh, at: [f32; 3], radius: f32, colour: [u8; 3], glow: f32) {
    let glow = glow.clamp(0.0, 1.0);
    mesh.disc(
        Layer::Add,
        at,
        radius * (0.6 + 0.4 * glow),
        rgba(colour, 0.8 * glow),
    );
    mesh.disc(Layer::Add, at, radius * 0.35, rgba(WHITE, glow));
}

/// The height of a kind's arc at mid-flight as a share of the distance, as the game draws it;
/// only used where the flight's own position cannot tell it.
fn arc_share(kind: ProjectileKind) -> f32 {
    match kind {
        ProjectileKind::Arrow => 0.14,
        ProjectileKind::Bolt => 0.05,
        ProjectileKind::Stone => 0.25,
        ProjectileKind::Shell => 0.15,
        ProjectileKind::Rocket => 0.06,
        ProjectileKind::Missile => 0.1,
        _ => 0.0,
    }
}

/// The way of one flight: a line from the muzzle to the target, lifted into an arc.
#[derive(Clone, Copy, Debug)]
struct Path {
    from: [f32; 3],
    to: [f32; 3],
    up: [f32; 3],
    peak: f32,
    distance: f32,
}

impl Path {
    fn of(f: &ShotFlight) -> Path {
        let distance = length(sub(f.to, f.from));
        let up = f.up;
        // The flight's own position tells the height of its arc; near either end it cannot, and
        // the game's share of the distance stands in.
        let p = f.progress;
        let w = 4.0 * p * (1.0 - p);
        let peak = if f.aloft {
            0.0
        } else if w > 0.2 {
            dot(sub(f.position, lerp(f.from, f.to, p)), up) / dot(up, up).max(1e-9) / w
        } else {
            (arc_share(f.kind) * distance).min(6.0)
        };
        Path {
            from: f.from,
            to: f.to,
            up,
            peak,
            distance: distance.max(0.01),
        }
    }

    /// Where it is `t` (0 to 1) along its way.
    fn point(&self, t: f32) -> [f32; 3] {
        let lift = self.peak * 4.0 * t * (1.0 - t);
        add(lerp(self.from, self.to, t), scale(self.up, lift))
    }

    /// Its direction of travel at `t`.
    fn heading(&self, t: f32) -> [f32; 3] {
        let rise = self.peak * 4.0 * (1.0 - 2.0 * t);
        normalize(add(sub(self.to, self.from), scale(self.up, rise)))
    }

    /// The share of the way `tiles` long.
    fn share(&self, tiles: f32) -> f32 {
        tiles / self.distance
    }
}

/// A mark left where an energy bolt or a beam struck.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scorch {
    /// Where it lies: on the ground, or the burn on what was hit.
    at: [f32; 3],
    /// Away from the ground there.
    normal: [f32; 3],
    /// Render tick of the strike.
    born: f64,
    size: f32,
    /// On the ground (a dark mark) or on what was hit (a burn that cools).
    ground: bool,
    seed: u32,
}

/// The HD projectiles: what they drew this frame and the scorches they left.
#[derive(Debug, Default)]
pub struct Tracers {
    mesh: Mesh,
    scorches: Vec<Scorch>,
    /// The render tick of the last frame: a strike between it and this frame's leaves a
    /// scorch.
    last_now: Option<f64>,
    /// Projectiles and strikes drawn last frame.
    drawn: (usize, usize),
}

impl Tracers {
    /// Loads the GPU objects the projectiles draw with: none, they are streamed each frame.
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread) -> Tracers {
        Tracers::default()
    }

    /// Each frame of a planet, before the game draws its projectiles: takes over the game's
    /// streaks, beams and glows (its models and smoke stay) and draws the HD ones.
    pub fn draw(
        &mut self,
        world: &mut WorldPass<'_, '_, '_>,
        shots: &Shots<'_>,
        geometry: &mut ProjectileGeometry,
    ) {
        let frame = shots.frame();
        self.build(shots.flights(), shots.now(), frame.eye, frame.up);
        geometry.glow.clear();
        geometry.lines.clear();
        glow::draw(world, &self.mesh);
    }

    /// Builds what `flights` draw at render tick `now` seen from `eye` (with `up` the camera's
    /// up), and keeps the scorches of the strikes since the last frame.
    pub fn build(
        &mut self,
        flights: impl Iterator<Item = ShotFlight>,
        now: f64,
        eye: [f32; 3],
        up: [f32; 3],
    ) {
        self.mesh.begin(eye, up);
        let last = match self.last_now {
            // A loaded game or a new match: time went back.
            Some(last) if now + 1.0 < last => {
                self.scorches.clear();
                now
            }
            Some(last) => last,
            None => now,
        };
        self.last_now = Some(now);
        let (mut bodies, mut impacts) = (0, 0);
        for f in flights {
            if f.age < 0.0 {
                continue;
            }
            let style = Style::of(f.kind);
            let path = Path::of(&f);
            let s = if f.large { LARGE } else { 1.0 };
            if !f.landed {
                if bodies < MAX_BODIES {
                    bodies += 1;
                    self.body(&f, style, &path, s, now);
                }
                continue;
            }
            if f.end > last && f.end <= now && style.scorches() && !f.intercepted {
                self.scorch(&f, s);
            }
            let since = now - f.end;
            if impacts < MAX_IMPACTS && since < SPARK_TICKS {
                impacts += 1;
                self.impact(&f, style, &path, s, since as f32);
            }
        }
        self.drawn = (bodies, impacts);
        self.draw_scorches(now);
    }

    /// The projectile `f` on its way.
    fn body(&mut self, f: &ShotFlight, style: Style, path: &Path, s: f32, now: f64) {
        if f.age < MUZZLE_TICKS
            && let Some((radius, colour)) = style.muzzle()
        {
            let glow = 1.0 - (f.age / MUZZLE_TICKS) as f32;
            muzzle_glow(&mut self.mesh, f.from, radius * s, colour, glow);
        }
        let seed = seed_of(f);
        match style {
            Style::Tracer | Style::Faint | Style::Drone => {
                for copy in 0..u32::from(f.count.max(1)) {
                    // A volley: each round a little behind the first.
                    let lag = if copy == 0 {
                        0.0
                    } else {
                        noise(seed, copy) * 0.08
                    };
                    let t = f.progress - lag;
                    if t > 0.0 {
                        self.streak(f, style, path, s, t);
                    }
                }
            }
            Style::Shell => self.shell(path, s, f.progress),
            Style::Flame => self.flame(path, s, f.progress, now, seed),
            Style::Bolt => self.bolt(f, path, s, now, seed),
            Style::Beam => self.beam(f, s, now, seed),
            Style::Rail => self.rail(f, s),
            Style::Plain | Style::Torpedo => {}
        }
    }

    /// A tracer (or a faint bolt, or a drone's dive) whose head is `t` along its way.
    fn streak(&mut self, f: &ShotFlight, style: Style, path: &Path, s: f32, t: f32) {
        let back = path.share(tracer_length(f.speed, s)).min(t);
        let head = path.point(t);
        let mid = path.point(t - back * 0.5);
        let tail = path.point(t - back);
        let (core, halo, core_half, halo_half) = match style {
            Style::Tracer => (TRACER_CORE, TRACER_HALO, 0.045, 0.16),
            Style::Drone => (HOT, FIRE, 0.04, 0.14),
            _ => ([215, 195, 150], [0, 0, 0], 0.025, 0.0),
        };
        let faint = style == Style::Faint;
        let core_alpha = if faint { 0.35 } else { 1.0 };
        // Bright over its whole length, fading only at the tail end.
        for (a, b, ka, kb) in [(tail, mid, 0.0, 0.85), (mid, head, 0.85, 1.0)] {
            if !faint {
                self.mesh.ribbon(
                    a,
                    b,
                    halo_half * s,
                    halo_half * s,
                    rgba(halo, 0.55 * ka),
                    rgba(halo, 0.55 * kb),
                );
            }
            self.mesh.ribbon(
                a,
                b,
                core_half * s * (0.4 + 0.6 * ka),
                core_half * s * (0.4 + 0.6 * kb),
                rgba(core, core_alpha * ka),
                rgba(core, core_alpha * kb),
            );
        }
        if !faint {
            self.mesh.disc(Layer::Add, head, 0.14 * s, rgba(core, 0.7));
        }
    }

    /// A shell `t` along its arc: a hot glow trailing behind the game's model, curving with it.
    fn shell(&mut self, path: &Path, s: f32, t: f32) {
        const SEGMENTS: usize = 4;
        let near = path.share(0.3 * s);
        let far = path.share(1.8 * s);
        if t <= near {
            return;
        }
        let at = |k: usize| (t - near - (far - near) * k as f32 / SEGMENTS as f32).max(0.0);
        let fade = |k: usize| 1.0 - k as f32 / SEGMENTS as f32;
        for k in 0..SEGMENTS {
            let (ta, tb) = (at(k + 1), at(k));
            if tb <= 0.0 {
                break;
            }
            self.mesh.ribbon(
                path.point(ta),
                path.point(tb),
                0.06 * s * fade(k + 1),
                0.06 * s * fade(k),
                rgba(FIRE, 0.6 * fade(k + 1)),
                rgba(FIRE, 0.6 * fade(k)),
            );
        }
        self.mesh
            .disc(Layer::Add, path.point(t - near), 0.16 * s, rgba(HOT, 0.6));
    }

    /// The flame at the tail of a rocket or a missile `t` along its way.
    fn flame(&mut self, path: &Path, s: f32, t: f32, now: f64, seed: u32) {
        let tail = path.point((t - path.share(0.5 * s)).max(0.0));
        let dir = path.heading(t);
        let flicker = 0.8 + 0.2 * ((now as f32) * 3.1 + noise(seed, 1) * 6.0).sin();
        let tongue = sub(tail, scale(dir, 0.7 * s * flicker));
        self.mesh
            .ribbon(tongue, tail, 0.0, 0.13 * s, rgba(FIRE, 0.0), rgba(HOT, 0.9));
        self.mesh
            .disc(Layer::Add, tail, 0.3 * s * flicker, rgba(FIRE, 0.7));
    }

    /// An energy bolt with a glowing core: a white-hot core, a coloured halo, a fading trail.
    fn bolt(&mut self, f: &ShotFlight, path: &Path, s: f32, now: f64, seed: u32) {
        let t = f.progress;
        let body = (f.speed * EXPOSURE_TICKS).clamp(0.5, 1.2) * s;
        let back = path.share(body).min(t);
        let head = path.point(t);
        let tail = path.point(t - back);
        let pulse = 1.0 + 0.15 * ((now as f32) * 4.0 + noise(seed, 2) * 6.0).sin();
        // The trail, narrowing and fading back towards the muzzle.
        let trail_back = path.share(1.8 * s).min(t - back);
        if trail_back > 0.0 {
            let end = path.point(t - back - trail_back);
            self.mesh.ribbon(
                end,
                tail,
                0.03 * s,
                0.14 * s,
                rgba(BOLT, 0.0),
                rgba(BOLT, 0.55),
            );
        }
        // The halo, outer then inner, then the core over it.
        self.mesh.ribbon(
            tail,
            head,
            0.3 * s * pulse,
            0.4 * s * pulse,
            rgba(BOLT, 0.35),
            rgba(BOLT, 0.5),
        );
        self.mesh.ribbon(
            tail,
            head,
            0.12 * s,
            0.16 * s,
            rgba(BOLT, 0.75),
            rgba(BOLT, 0.9),
        );
        self.mesh.ribbon(
            tail,
            head,
            0.045 * s,
            0.065 * s,
            rgba(WHITE, 0.85),
            rgba(WHITE, 1.0),
        );
        self.mesh
            .disc(Layer::Add, head, 0.45 * s * pulse, rgba(BOLT, 0.55));
        self.mesh.disc(Layer::Add, head, 0.13 * s, rgba(WHITE, 1.0));
    }

    /// A beam held from muzzle to target, with dashes running along it from the muzzle.
    fn beam(&mut self, f: &ShotFlight, s: f32, now: f64, seed: u32) {
        // Rises at once, fades over its last ticks.
        let envelope = ((f.age / 0.5).min(1.0) * ((f.end - now) / 1.5).clamp(0.0, 1.0)) as f32;
        if envelope <= 0.0 {
            return;
        }
        let flicker = 0.85 + 0.15 * ((now as f32) * 2.7 + noise(seed, 0) * 6.0).sin();
        let (a, b) = (f.from, f.to);
        for (half, colour, alpha) in [
            (0.32 * s * flicker, BEAM, 0.25),
            (0.12 * s, BEAM, 0.5),
            (0.04 * s, WHITE, 0.45),
        ] {
            let c = rgba(colour, alpha * envelope);
            self.mesh.ribbon(a, b, half, half, c, c);
        }
        self.dashes(a, b, s, f.age as f32, envelope);
        // The hot spot where it hits.
        self.mesh
            .disc(Layer::Add, b, 0.9 * s * flicker, rgba(BEAM, 0.6 * envelope));
        self.mesh
            .disc(Layer::Add, b, 0.3 * s, rgba(WHITE, envelope));
    }

    /// Bright dashes running along the beam from `a` to `b`, `age` ticks after it started.
    fn dashes(&mut self, a: [f32; 3], b: [f32; 3], s: f32, age: f32, envelope: f32) {
        let distance = length(sub(b, a));
        if distance < 1e-3 {
            return;
        }
        let spacing = DASH_SPACING * s;
        let half_length = DASH_LENGTH * s * 0.5;
        let travelled = (age * DASH_SPEED * s).rem_euclid(spacing);
        let (half, glow_half) = (0.06 * s, 0.17 * s);
        for k in 0..MAX_DASHES {
            let centre = travelled + k as f32 * spacing;
            if centre - half_length > distance {
                break;
            }
            let lo = (centre - half_length).max(0.0) / distance;
            let mid = centre.min(distance) / distance;
            let hi = (centre + half_length).min(distance) / distance;
            let (pl, pm, ph) = (lerp(a, b, lo), lerp(a, b, mid), lerp(a, b, hi));
            let (clear, bright) = (rgba(DASH, 0.0), rgba(DASH, envelope));
            let (dim, glow) = (rgba(BEAM, 0.0), rgba(BEAM, 0.5 * envelope));
            self.mesh.ribbon(pl, pm, glow_half, glow_half, dim, glow);
            self.mesh.ribbon(pm, ph, glow_half, glow_half, glow, dim);
            self.mesh.ribbon(pl, pm, half, half, clear, bright);
            self.mesh.ribbon(pm, ph, half, half, bright, clear);
        }
    }

    /// A rail shot: a straight core and halo that fade as it is shown.
    fn rail(&mut self, f: &ShotFlight, s: f32) {
        let fade = 1.0 - f.progress;
        for (half, colour, alpha) in [(0.2 * s, RAIL, 0.4), (0.04 * s, WHITE, 1.0)] {
            let c = rgba(colour, alpha * fade);
            self.mesh.ribbon(f.from, f.to, half, half, c, c);
        }
    }

    /// What the flight `f` leaves where it landed, `since` render ticks ago.
    fn impact(&mut self, f: &ShotFlight, style: Style, path: &Path, s: f32, since: f32) {
        let seed = seed_of(f);
        let dir = path.heading(f.progress);
        let spray = |n: u32, colour: [u8; 3], size: f32| Spray {
            dir,
            up: f.up,
            s: size,
            n,
            colour,
            seed,
        };
        if f.intercepted {
            // A shield shot it down where it is now.
            self.flash(f.position, s, SHIELD, since);
            self.sparks(f.position, spray(8, SHIELD, s), since);
            return;
        }
        let at = f.to;
        match style {
            Style::Tracer | Style::Rail => {
                self.flash(at, 0.25 * s, HOT, since);
                self.sparks(at, spray(6, HOT, s), since);
            }
            Style::Shell | Style::Flame | Style::Torpedo => {
                self.fireball(at, 1.1 * s, since);
                self.sparks(at, spray(10, HOT, 1.6 * s), since);
            }
            Style::Drone => {
                self.fireball(at, 0.6 * s, since);
                self.sparks(at, spray(6, HOT, s), since);
            }
            Style::Bolt => {
                self.flash(at, 1.1 * s, BOLT, since);
                self.flash(at, 0.4 * s, WHITE, since);
                self.sparks(at, spray(7, [220, 170, 255], s), since);
            }
            Style::Beam => {
                // The hot spot cools.
                let k = since / SPARK_TICKS as f32;
                self.mesh
                    .disc(Layer::Add, at, 0.7 * s, rgba(BEAM, 0.5 * (1.0 - k)));
                self.mesh
                    .disc(Layer::Add, at, 0.25 * s, rgba(WHITE, 1.0 - k));
                self.sparks(at, spray(5, DASH, s), since);
            }
            Style::Faint | Style::Plain => {}
        }
    }

    /// A flash of `radius` tiles growing and fading over [`FLASH_TICKS`].
    fn flash(&mut self, at: [f32; 3], radius: f32, colour: [u8; 3], since: f32) {
        let k = since / FLASH_TICKS as f32;
        if k < 1.0 {
            self.mesh.disc(
                Layer::Add,
                at,
                radius * (0.5 + 0.7 * k),
                rgba(colour, 1.0 - k),
            );
        }
    }

    /// A fireball: white at first, then orange, growing and fading.
    fn fireball(&mut self, at: [f32; 3], size: f32, since: f32) {
        let k = since / SPARK_TICKS as f32;
        if k >= 1.0 {
            return;
        }
        self.mesh.disc(
            Layer::Add,
            at,
            size * (0.5 + 0.8 * k),
            rgba(FIRE, 0.9 * (1.0 - k)),
        );
        if k < 0.4 {
            self.mesh
                .disc(Layer::Add, at, size * 0.45, rgba(WHITE, 1.0 - k / 0.4));
        }
    }

    /// Sparks thrown back off a strike at `at`, falling as they fly, `since` render ticks after
    /// it, each drawn as the streak it makes in a short exposure.
    fn sparks(&mut self, at: [f32; 3], spray: Spray, since: f32) {
        let k = since / SPARK_TICKS as f32;
        if k >= 1.0 {
            return;
        }
        let Spray {
            dir,
            up,
            s,
            n,
            colour,
            seed,
        } = spray;
        let up = normalize(up);
        let position = |v: [f32; 3], a: f32| -> [f32; 3] {
            add(add(at, scale(v, a)), scale(up, -GRAVITY * s * a * a))
        };
        for i in 0..n {
            let random = [
                noise(seed, i * 3 + 20) - 0.5,
                noise(seed, i * 3 + 21) - 0.5,
                noise(seed, i * 3 + 22) - 0.5,
            ];
            let way = normalize(add(
                add(scale(dir, -0.6), scale(up, 0.7)),
                scale(random, 1.8),
            ));
            let v = scale(way, 0.22 * s * (0.5 + noise(seed, i + 40)));
            let head = position(v, since);
            let tail = position(v, (since - 0.8).max(0.0));
            self.mesh.ribbon(
                tail,
                head,
                0.012 * s,
                0.025 * s,
                rgba(colour, 0.0),
                rgba(colour, 1.0 - k),
            );
        }
    }

    /// Keeps the scorch of an energy bolt or a beam that struck between the last frame and
    /// this one: a mark on the ground when it was fired at the ground, else a burn on what was
    /// hit. A full list gives up its oldest.
    fn scorch(&mut self, f: &ShotFlight, s: f32) {
        let ground = f.target.is_none() && !f.aloft;
        let normal = normalize(f.to);
        let at = if ground {
            sub(f.to, scale(normal, GROUND_AIM))
        } else {
            f.to
        };
        if self.scorches.len() >= MAX_SCORCHES {
            self.scorches.remove(0);
        }
        self.scorches.push(Scorch {
            at,
            normal,
            born: f.end,
            size: s,
            ground,
            seed: seed_of(f),
        });
    }

    /// Draws the scorches kept at render tick `now`; those that have faded are dropped.
    fn draw_scorches(&mut self, now: f64) {
        self.scorches.retain(|sc| {
            let life = if sc.ground { SCORCH_TICKS } else { EMBER_TICKS };
            now - sc.born < life
        });
        for sc in &self.scorches {
            let age = (now - sc.born).max(0.0);
            if sc.ground {
                let k = (age / SCORCH_TICKS) as f32;
                let lift = scale(sc.normal, 0.03);
                self.mesh.ground_disc(
                    Layer::Blend,
                    add(sc.at, lift),
                    sc.normal,
                    0.5 * sc.size,
                    [16, 11, 8, (210.0 * (1.0 - k * k)) as u8],
                    sc.seed,
                );
                if k < 0.35 {
                    let heat = 1.0 - k / 0.35;
                    self.mesh.ground_disc(
                        Layer::Add,
                        add(sc.at, scale(lift, 1.5)),
                        sc.normal,
                        0.3 * sc.size,
                        rgba(cooling(heat), heat),
                        sc.seed.wrapping_add(1),
                    );
                }
            } else {
                let heat = 1.0 - (age / EMBER_TICKS) as f32;
                self.mesh.disc(
                    Layer::Add,
                    sc.at,
                    0.22 * sc.size,
                    rgba(cooling(heat), 0.8 * heat),
                );
            }
        }
    }
}

/// How sparks fly off a strike.
#[derive(Clone, Copy, Debug)]
struct Spray {
    /// The way the shot travelled.
    dir: [f32; 3],
    /// Away from the ground.
    up: [f32; 3],
    /// Size factor.
    s: f32,
    /// How many.
    n: u32,
    colour: [u8; 3],
    seed: u32,
}

/// A number that tells one shot from another, the same every frame.
fn seed_of(f: &ShotFlight) -> u32 {
    f.shooter ^ (f.fired_tick as u32).rotate_left(16)
}

/// The length of a tracer at `speed` tiles a tick: the way it covers in the exposure, clamped.
fn tracer_length(speed: f32, s: f32) -> f32 {
    (speed * EXPOSURE_TICKS).clamp(TRACER_MIN, TRACER_MAX) * s
}

/// The colour of hot matter cooling: pale orange when `heat` is 1, dark red towards 0.
fn cooling(heat: f32) -> [u8; 3] {
    let h = heat.clamp(0.0, 1.0);
    [
        (150.0 + 105.0 * h) as u8,
        (30.0 + 170.0 * h * h) as u8,
        (5.0 + 110.0 * h * h * h) as u8,
    ]
}

fn rgba(c: [u8; 3], alpha: f32) -> [u8; 4] {
    [c[0], c[1], c[2], (alpha.clamp(0.0, 1.0) * 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: [f32; 3] = [5.0, 50.0, 30.0];
    const UP: [f32; 3] = [0.0, 1.0, 0.0];

    /// A flight of `kind` from (0, 40, 0) to (10, 40, 0) at two tiles a tick, fired at tick 100
    /// and landing at 105, as the game reports it at `now` (on an arc `peak` tiles high).
    fn flight(kind: ProjectileKind, now: f64, peak: f32) -> ShotFlight {
        let (start, end) = (100.0, 105.0);
        let from = [0.0, 40.0, 0.0];
        let to = [10.0, 40.0, 0.0];
        let progress = (((now - start) / (end - start)) as f32).clamp(0.0, 1.0);
        let path = Path {
            from,
            to,
            up: UP,
            peak,
            distance: 10.0,
        };
        ShotFlight {
            kind,
            shooter: 7,
            target: Some(9),
            fired_tick: 100,
            start,
            end,
            from,
            to,
            up: UP,
            position: path.point(progress),
            direction: path.heading(progress),
            speed: 2.0,
            age: now - start,
            progress,
            landed: now >= end,
            intercepted: false,
            count: 1,
            aloft: false,
            large: false,
        }
    }

    /// Whether `p` lies on the line of fire: the middle of a ribbon, not its edges or the rim
    /// of a glow.
    fn on_line(p: [f32; 3]) -> bool {
        p[1] == 40.0 && p[2] == 0.0
    }

    fn build(tracers: &mut Tracers, flights: &[ShotFlight], now: f64) {
        tracers.build(flights.iter().copied(), now, EYE, UP);
    }

    /// The farthest point of the tracer's core at full brightness: its head.
    fn head(t: &Tracers) -> f32 {
        t.mesh
            .add
            .iter()
            .filter(|v| v.c[..3] == TRACER_CORE && v.c[3] == 255)
            .map(|v| v.p[0])
            .fold(f32::MIN, f32::max)
    }

    #[test]
    fn a_tracer_travels_along_its_path_at_its_own_speed() {
        let mut t = Tracers::default();
        let mut heads = Vec::new();
        for now in [101.0, 102.0, 103.0] {
            build(&mut t, &[flight(ProjectileKind::Bullet, now, 0.0)], now);
            heads.push(head(&t));
        }
        // Two tiles a tick, as the flight says.
        for (head, x) in heads.iter().zip([2.0, 4.0, 6.0]) {
            assert!((head - x).abs() < 1e-3, "{heads:?}");
        }
    }

    #[test]
    fn a_tracer_is_as_long_as_its_way_in_the_exposure() {
        assert!((tracer_length(2.0, 1.0) - 2.0 / 3.0).abs() < 1e-4);
        assert_eq!(tracer_length(0.01, 1.0), TRACER_MIN);
        assert_eq!(tracer_length(100.0, 1.0), TRACER_MAX);
        assert_eq!(tracer_length(100.0, LARGE), TRACER_MAX * LARGE);
        let mut t = Tracers::default();
        build(&mut t, &[flight(ProjectileKind::Bullet, 103.0, 0.0)], 103.0);
        // The core runs from the tail (clear) to the head, two thirds of a tile.
        let core: Vec<f32> = t
            .mesh
            .add
            .iter()
            .filter(|v| v.c[..3] == TRACER_CORE && on_line(v.p))
            .map(|v| v.p[0])
            .collect();
        let lo = core.iter().copied().fold(f32::MAX, f32::min);
        let hi = core.iter().copied().fold(f32::MIN, f32::max);
        assert!((hi - lo - 2.0 / 3.0).abs() < 1e-3, "{lo} {hi}");
    }

    #[test]
    fn a_tracer_grows_out_of_the_muzzle() {
        let mut t = Tracers::default();
        build(&mut t, &[flight(ProjectileKind::Bullet, 100.1, 0.0)], 100.1);
        let core: Vec<f32> = t
            .mesh
            .add
            .iter()
            .filter(|v| v.c[..3] == TRACER_CORE && on_line(v.p))
            .map(|v| v.p[0])
            .collect();
        assert!(!core.is_empty());
        assert!(
            core.iter().all(|x| *x >= -1e-4),
            "nothing behind the muzzle"
        );
    }

    #[test]
    fn a_shell_trail_follows_its_arc() {
        let f = flight(ProjectileKind::Shell, 103.0, 1.5);
        assert!(
            (Path::of(&f).peak - 1.5).abs() < 1e-3,
            "the arc is read from the position"
        );
        let mut t = Tracers::default();
        build(&mut t, &[f], 103.0);
        // The middle line of the trail lies on the arc.
        let on_arc = |p: [f32; 3]| {
            let x = p[0] / 10.0;
            (p[1] - (40.0 + 1.5 * 4.0 * x * (1.0 - x))).abs() < 1e-3
        };
        let middle: Vec<_> = t
            .mesh
            .add
            .iter()
            .filter(|v| v.c[..3] == FIRE && v.c[3] > 0)
            .collect();
        assert!(middle.len() >= 4);
        assert!(middle.iter().all(|v| on_arc(v.p)), "{middle:?}");
    }

    #[test]
    fn the_arc_falls_back_to_the_games_share_at_its_ends() {
        let f = flight(ProjectileKind::Shell, 105.0, 1.5);
        assert!((Path::of(&f).peak - 1.5).abs() < 1e-4, "0.15 of 10 tiles");
        let mut aloft = flight(ProjectileKind::Shell, 102.0, 0.0);
        aloft.aloft = true;
        assert_eq!(Path::of(&aloft).peak, 0.0);
    }

    #[test]
    fn energy_bolts_have_a_white_core_a_coloured_halo_and_a_trail() {
        let mut t = Tracers::default();
        build(&mut t, &[flight(ProjectileKind::Plasma, 102.0, 0.0)], 102.0);
        let add = &t.mesh.add;
        assert!(add.iter().any(|v| v.c == [255, 255, 255, 255]), "core");
        assert!(add.iter().any(|v| v.c[..3] == BOLT && v.c[3] > 200), "halo");
        // The trail reaches back towards the muzzle, behind the bolt's body (x 2.8 to 4).
        assert!(add.iter().any(|v| v.c[..3] == BOLT && v.p[0] < 2.0));
        assert!(t.mesh.blend.is_empty());
    }

    #[test]
    fn beam_dashes_run_from_the_muzzle() {
        let dash_middles = |age: f64| {
            let now = 100.0 + age;
            let mut f = flight(ProjectileKind::Beam, now, 0.0);
            f.end = 106.0;
            f.landed = false;
            let mut t = Tracers::default();
            build(&mut t, &[f], now);
            let mut xs: Vec<f32> = t
                .mesh
                .add
                .iter()
                .filter(|v| v.c[..3] == DASH && v.c[3] == 255 && v.p[1] == 40.0)
                .map(|v| v.p[0])
                .collect();
            xs.sort_by(f32::total_cmp);
            xs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            xs
        };
        let (a, b) = (dash_middles(1.0), dash_middles(1.25));
        assert!(a.len() >= 5, "{a:?}");
        // A quarter tick later every dash is 0.4 tiles farther from the muzzle (the last ones
        // run into the target).
        for (x0, x1) in a.iter().zip(&b).take(5) {
            assert!((x1 - x0 - DASH_SPEED * 0.25).abs() < 1e-3, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_bolt_fired_at_the_ground_leaves_one_scorch_that_fades() {
        let mut t = Tracers::default();
        let at_ground = |now: f64| {
            let mut f = flight(ProjectileKind::Plasma, now, 0.0);
            f.target = None;
            f
        };
        build(&mut t, &[at_ground(104.0)], 104.0);
        assert!(t.scorches.is_empty());
        build(&mut t, &[at_ground(105.5)], 105.5);
        build(&mut t, &[at_ground(106.0)], 106.0);
        assert_eq!(t.scorches.len(), 1, "one strike, one scorch");
        let scorch = t.scorches[0];
        assert!(scorch.ground);
        // Under the point aimed at.
        let under = sub(
            [10.0, 40.0, 0.0],
            scale(normalize([10.0, 40.0, 0.0]), GROUND_AIM),
        );
        assert!(length(sub(scorch.at, under)) < 1e-4);
        assert!(!t.mesh.blend.is_empty(), "a dark mark on the ground");
        build(&mut t, &[], 105.0 + SCORCH_TICKS - 1.0);
        assert_eq!(t.scorches.len(), 1);
        build(&mut t, &[], 105.0 + SCORCH_TICKS + 1.0);
        assert!(t.scorches.is_empty() && t.mesh.is_empty());
    }

    #[test]
    fn a_strike_on_a_unit_burns_and_cools() {
        let mut t = Tracers::default();
        build(&mut t, &[flight(ProjectileKind::Beam, 104.0, 0.0)], 104.0);
        build(&mut t, &[flight(ProjectileKind::Beam, 105.0, 0.0)], 105.0);
        assert_eq!(t.scorches.len(), 1);
        assert!(!t.scorches[0].ground);
        build(&mut t, &[], 105.0 + EMBER_TICKS + 1.0);
        assert!(t.scorches.is_empty());
    }

    #[test]
    fn time_going_back_forgets_the_scorches() {
        let mut t = Tracers::default();
        build(&mut t, &[flight(ProjectileKind::Plasma, 104.0, 0.0)], 104.0);
        build(&mut t, &[flight(ProjectileKind::Plasma, 105.0, 0.0)], 105.0);
        assert_eq!(t.scorches.len(), 1);
        build(&mut t, &[], 10.0);
        assert!(t.scorches.is_empty());
    }

    #[test]
    fn the_caps_bound_what_is_drawn_and_kept() {
        let many: Vec<ShotFlight> = (0..2000)
            .map(|i| {
                let mut f = flight(ProjectileKind::Plasma, 103.0, 0.0);
                f.shooter = i;
                f
            })
            .collect();
        // Every one lands between two frames.
        let landing: Vec<ShotFlight> = many
            .iter()
            .map(|f| {
                let mut f = *f;
                f.landed = true;
                f.progress = 1.0;
                f.position = f.to;
                f.age = 5.5;
                f
            })
            .collect();
        let mut t = Tracers::default();
        build(&mut t, &many, 103.0);
        assert_eq!(t.drawn.0, MAX_BODIES);
        build(&mut t, &landing, 105.5);
        assert_eq!(t.drawn.1, MAX_IMPACTS);
        assert_eq!(t.scorches.len(), MAX_SCORCHES);
        // The memory stays bounded frame after frame.
        let capacity = t.mesh.add.capacity();
        for _ in 0..5 {
            build(&mut t, &many, 103.0);
            build(&mut t, &landing, 105.5);
        }
        assert_eq!(t.mesh.add.capacity(), capacity);
        assert_eq!(t.scorches.len(), MAX_SCORCHES);
    }

    #[test]
    fn a_shot_a_shield_downed_flashes_where_it_was_hit() {
        let mut f = flight(ProjectileKind::Shell, 104.0, 0.0);
        f.intercepted = true;
        f.landed = true;
        f.progress = 0.75;
        f.position = [7.5, 40.0, 0.0];
        f.end = 103.75;
        let mut t = Tracers::default();
        build(&mut t, &[f], 104.0);
        assert!(t.mesh.add.iter().any(|v| v.c[..3] == SHIELD && v.c[3] > 0));
        assert!(t.scorches.is_empty());
    }

    #[test]
    fn every_kind_draws_once_fired_and_nothing_before() {
        for kind in ProjectileKind::ALL {
            let mut t = Tracers::default();
            build(&mut t, &[flight(kind, 99.0, 0.0)], 99.0);
            assert!(t.mesh.is_empty(), "{kind:?} not fired yet");
            let mut drew = false;
            for now in [100.2, 102.0, 105.5] {
                build(&mut t, &[flight(kind, now, 0.0)], now);
                drew |= !t.mesh.is_empty();
            }
            // Arrows and stones are the game's models and dust only.
            let quiet = matches!(kind, ProjectileKind::Arrow | ProjectileKind::Stone);
            assert_eq!(drew, !quiet, "{kind:?}");
        }
    }
}
