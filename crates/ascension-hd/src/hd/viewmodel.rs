// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The view model of direct control (HD-6): what a soldier holds in first person and the frame
//! of the cockpit around a pilot's view, as flat-lit triangles in the camera's space (x right,
//! y up, the view down −z, metres-like units from the eye). Pure geometry, no GPU: built each
//! frame into a reused list and drawn by [`super::direct`].
//!
//! The weapons are simple shapes of the soldier's era ([`Arms`]): a spear, a sword, a sling, a
//! bow, a crossbow, a musket, a bolt-action rifle, an automatic rifle, a launcher, an energy
//! rifle. They sit low on the right of the picture, pointing a little in toward its middle, so
//! most of them shows above the HUD's lower panels.

use super::glow::{add, cross, dot, length, normalize, scale, sub};
use crate::units::Arms;

/// The view model's own vertical field of view, degrees: it does not follow the world's.
pub const FOVY: f32 = 50.0;

/// A triangle with its shaded colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tri {
    /// Corners in the camera's space.
    pub p: [[f32; 3]; 3],
    /// Colour after lighting, opaque.
    pub c: [u8; 4],
}

/// How the view model is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Unit vector toward the sun, in the camera's space.
    pub sun_dir: [f32; 3],
    /// The sun's strength on it: 0 at night, 1 in full day.
    pub sun: f32,
    /// Light from all round (sky, night), per channel.
    pub ambient: [f32; 3],
    /// The muzzle flash lighting it, 0 to 1.
    pub flash: f32,
}

impl Light {
    /// A plain daylight, for tests and for the cockpit in space.
    pub const DAY: Light = Light {
        sun_dir: [0.4, 0.8, 0.45],
        sun: 1.0,
        ambient: [0.42, 0.44, 0.5],
        flash: 0.0,
    };

    fn shade(&self, normal: [f32; 3], albedo: [u8; 3]) -> [u8; 4] {
        let n = normalize(normal);
        let diffuse = dot(n, self.sun_dir).max(0.0) * self.sun * 0.75;
        // The flash comes from ahead of the weapon, a little below the eye.
        let from_flash = dot(n, normalize([-0.2, 0.3, -1.0])).max(0.0) * self.flash;
        let warm = [1.0, 0.72, 0.4];
        let lit = |i: usize| {
            let k = self.ambient[i] + diffuse + 0.9 * from_flash * warm[i];
            (f32::from(albedo[i]) * k).clamp(0.0, 255.0) as u8
        };
        [lit(0), lit(1), lit(2), 255]
    }
}

/// What a view model glows with (drawn added, after the solid shapes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glow {
    /// A soft spot: where, how large and its colour (alpha is its strength).
    Spot([f32; 3], f32, [u8; 4]),
    /// A soft line from one point to another, of a half-width, and its colour.
    Line([f32; 3], [f32; 3], f32, [u8; 4]),
}

/// A view model of one frame: its triangles, its glows and where its muzzle is.
#[derive(Debug, Default)]
pub struct ViewModel {
    /// Solid shapes, flat-lit.
    pub tris: Vec<Tri>,
    /// Glowing marks (instruments, coils).
    pub glows: Vec<Glow>,
    /// The muzzle, for the flash; `None` without a firearm.
    pub muzzle: Option<[f32; 3]>,
}

impl ViewModel {
    /// Empties it, keeping its memory.
    pub fn clear(&mut self) {
        self.tris.clear();
        self.glows.clear();
        self.muzzle = None;
    }

    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty() && self.glows.is_empty()
    }
}

/// A frame for building: an origin and three axes in the camera's space.
#[derive(Clone, Copy, Debug)]
struct Frame {
    origin: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    fwd: [f32; 3],
}

impl Frame {
    /// The frame at `origin` looking along `fwd`, with `up_hint` turned square to it.
    fn looking(origin: [f32; 3], fwd: [f32; 3], up_hint: [f32; 3]) -> Frame {
        let fwd = normalize(fwd);
        let right = normalize(cross(fwd, up_hint));
        let up = cross(right, fwd);
        Frame {
            origin,
            right,
            up,
            fwd,
        }
    }

    /// The point `(x right, y up, f forward)` of the frame.
    fn at(&self, p: [f32; 3]) -> [f32; 3] {
        add(
            self.origin,
            add(
                scale(self.right, p[0]),
                add(scale(self.up, p[1]), scale(self.fwd, p[2])),
            ),
        )
    }

    /// The direction `(x, y, f)` of the frame.
    fn dir(&self, d: [f32; 3]) -> [f32; 3] {
        add(
            scale(self.right, d[0]),
            add(scale(self.up, d[1]), scale(self.fwd, d[2])),
        )
    }
}

/// Builds shapes into a view model with one light.
struct Builder<'a> {
    out: &'a mut ViewModel,
    light: Light,
}

impl Builder<'_> {
    fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], albedo: [u8; 3]) {
        let mut n = cross(sub(b, a), sub(c, a));
        if length(n) < 1e-12 {
            return;
        }
        // Lit from the side that faces the eye (the eye is at the origin): the faces seen.
        let centre = scale(add(a, add(b, c)), 1.0 / 3.0);
        if dot(n, centre) > 0.0 {
            n = scale(n, -1.0);
        }
        let colour = self.light.shade(n, albedo);
        self.out.tris.push(Tri {
            p: [a, b, c],
            c: colour,
        });
    }

    fn quad(&mut self, q: [[f32; 3]; 4], albedo: [u8; 3]) {
        self.tri(q[0], q[1], q[2], albedo);
        self.tri(q[0], q[2], q[3], albedo);
    }

    /// A four-sided bar from `a` to `b` (camera space), `half` (across, up) at `a` and `half_b`
    /// at `b`, its up toward `up_hint`.
    fn bar(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        half: (f32, f32),
        half_b: (f32, f32),
        up_hint: [f32; 3],
        albedo: [u8; 3],
    ) {
        let axis = sub(b, a);
        if length(axis) < 1e-6 {
            return;
        }
        let f = Frame::looking(a, axis, up_hint);
        let corners = |at: [f32; 3], (w, h): (f32, f32)| {
            [
                add(at, f.dir([-w, -h, 0.0])),
                add(at, f.dir([w, -h, 0.0])),
                add(at, f.dir([w, h, 0.0])),
                add(at, f.dir([-w, h, 0.0])),
            ]
        };
        let ca = corners(a, half);
        let cb = corners(b, half_b);
        for k in 0..4 {
            let j = (k + 1) % 4;
            self.quad([ca[k], ca[j], cb[j], cb[k]], albedo);
        }
        self.quad(ca, albedo);
        self.quad(cb, albedo);
    }

    /// A round bar (eight sides) from `a` to `b`, radius `ra` at `a` and `rb` at `b`.
    fn tube(&mut self, a: [f32; 3], b: [f32; 3], ra: f32, rb: f32, albedo: [u8; 3]) {
        const SIDES: usize = 8;
        let axis = sub(b, a);
        if length(axis) < 1e-6 {
            return;
        }
        let f = Frame::looking(a, axis, [0.0, 1.0, 0.0]);
        let ring = |at: [f32; 3], r: f32, k: usize| {
            let t = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            add(at, f.dir([t.cos() * r, t.sin() * r, 0.0]))
        };
        for k in 0..SIDES {
            let j = k + 1;
            self.quad(
                [
                    ring(a, ra, k),
                    ring(a, ra, j),
                    ring(b, rb, j),
                    ring(b, rb, k),
                ],
                albedo,
            );
            self.tri(a, ring(a, ra, j), ring(a, ra, k), albedo);
            self.tri(b, ring(b, rb, k), ring(b, rb, j), albedo);
        }
    }

    /// A bar given in the frame `f`'s own coordinates.
    #[allow(clippy::too_many_arguments)]
    fn bar_in(
        &mut self,
        f: &Frame,
        a: [f32; 3],
        b: [f32; 3],
        half: (f32, f32),
        half_b: (f32, f32),
        albedo: [u8; 3],
    ) {
        self.bar(f.at(a), f.at(b), half, half_b, f.up, albedo);
    }

    /// A tube given in the frame `f`'s own coordinates.
    fn tube_in(&mut self, f: &Frame, a: [f32; 3], b: [f32; 3], ra: f32, rb: f32, albedo: [u8; 3]) {
        self.tube(f.at(a), f.at(b), ra, rb, albedo);
    }
}

const WOOD: [u8; 3] = [112, 70, 38];
const DARK_WOOD: [u8; 3] = [78, 48, 28];
const STEEL: [u8; 3] = [74, 78, 84];
const BRIGHT_STEEL: [u8; 3] = [170, 176, 184];
const BRASS: [u8; 3] = [178, 140, 62];
const POLYMER: [u8; 3] = [46, 48, 45];
const OLIVE: [u8; 3] = [84, 92, 62];
const SHELL: [u8; 3] = [196, 202, 210];
const LEATHER: [u8; 3] = [92, 60, 36];
const STONE: [u8; 3] = [128, 124, 116];
const CORD: [u8; 3] = [150, 128, 92];
const COCKPIT: [u8; 3] = [52, 56, 62];
const COCKPIT_EDGE: [u8; 3] = [96, 102, 110];
/// Energy coils and the cockpit's instruments.
const COIL: [u8; 3] = [90, 220, 255];
const INSTRUMENT: [u8; 3] = [110, 255, 150];

/// Where the weapon's grip sits in the camera's space, and the point far ahead it aims at.
const GRIP: [f32; 3] = [0.19, -0.15, -0.5];
const AIM: [f32; 3] = [0.0, 0.0, -8.0];

/// How hard each weapon kicks, as a share of the strongest.
pub fn kick(arms: Arms) -> f32 {
    match arms {
        Arms::None | Arms::Sling => 0.0,
        Arms::Spear | Arms::Sword => 0.5,
        Arms::Bow | Arms::Crossbow => 0.35,
        Arms::Energy => 0.45,
        Arms::AutoRifle => 0.6,
        Arms::Rifle => 0.9,
        Arms::Musket | Arms::Launcher => 1.0,
    }
}

/// The sleeve and the hand of a soldier with these arms: (sleeve, hand).
fn clothes(arms: Arms) -> ([u8; 3], [u8; 3]) {
    match arms {
        Arms::None | Arms::Spear | Arms::Sling | Arms::Bow => ([150, 120, 86], [176, 132, 100]),
        Arms::Sword | Arms::Crossbow => ([120, 116, 108], [96, 72, 52]),
        Arms::Musket => ([52, 70, 140], [176, 132, 100]),
        Arms::Rifle => ([104, 96, 66], [150, 112, 84]),
        Arms::AutoRifle | Arms::Launcher => ([82, 90, 70], [58, 56, 52]),
        Arms::Energy => ([70, 78, 96], [40, 44, 52]),
    }
}

/// Builds the weapon `arms` into `out`, kicked back by `recoil` (0 to 1), lit by `light`.
pub fn weapon(out: &mut ViewModel, arms: Arms, recoil: f32, light: Light) {
    out.clear();
    if arms == Arms::None {
        return;
    }
    let r = recoil.clamp(0.0, 1.0) * kick(arms);
    let rest = normalize(sub(AIM, GRIP));
    // The kick: back along the weapon, a little up, the muzzle rising.
    let rise = 0.09 * r;
    let fwd = normalize(add(rest, [0.0, rise, 0.0]));
    let grip = add(add(GRIP, scale(rest, -0.06 * r)), [0.0, 0.012 * r, 0.0]);
    let (frame, muzzle) = match arms {
        Arms::Spear | Arms::Sword => {
            // Held ready, the point up and in.
            let f = Frame::looking(
                add(grip, [0.02, -0.02, 0.0]),
                add(
                    fwd,
                    [-0.08, if arms == Arms::Sword { 0.75 } else { 0.18 }, 0.0],
                ),
                [0.0, 1.0, 0.0],
            );
            (f, None)
        }
        Arms::Bow => {
            let f = Frame::looking(
                [-0.10 + 0.02 * r, -0.08, -0.52 + 0.04 * r],
                fwd,
                [0.25, 1.0, 0.0],
            );
            (f, None)
        }
        Arms::Sling => {
            // The hand raised, the loaded sling hanging from it.
            let f = Frame::looking(add(grip, [0.02, 0.17, -0.1]), fwd, [0.0, 1.0, 0.0]);
            (f, None)
        }
        Arms::Launcher => {
            // On the shoulder, higher and nearer the eye.
            let f = Frame::looking(add(grip, [0.04, 0.06, 0.02]), fwd, [0.0, 1.0, 0.0]);
            (f, Some(f.at([0.0, 0.0, 0.55])))
        }
        _ => {
            let f = Frame::looking(grip, fwd, [0.0, 1.0, 0.0]);
            (f, None)
        }
    };
    let mut b = Builder { out, light };
    let (sleeve, hand) = clothes(arms);
    let muzzle = muzzle.or_else(|| match arms {
        Arms::Musket => Some(musket(&mut b, &frame)),
        Arms::Rifle => Some(rifle(&mut b, &frame)),
        Arms::AutoRifle => Some(auto_rifle(&mut b, &frame)),
        Arms::Energy => Some(energy(&mut b, &frame, r)),
        Arms::Crossbow => {
            crossbow(&mut b, &frame);
            None
        }
        Arms::Spear => {
            spear(&mut b, &frame);
            None
        }
        Arms::Sword => {
            sword(&mut b, &frame);
            None
        }
        Arms::Sling => {
            sling(&mut b, &frame);
            None
        }
        Arms::Bow => {
            bow(&mut b, &frame);
            None
        }
        Arms::Launcher => {
            launcher(&mut b, &frame);
            None
        }
        Arms::None => None,
    });
    // The hands, and the right sleeve running out of the picture.
    if arms != Arms::Bow {
        let right_hand = frame.at([0.0, -0.035, 0.0]);
        b.bar(
            sub(right_hand, frame.dir([0.0, 0.0, 0.045])),
            add(right_hand, frame.dir([0.0, 0.0, 0.045])),
            (0.032, 0.045),
            (0.03, 0.042),
            frame.up,
            hand,
        );
        b.bar(
            add(right_hand, frame.dir([0.01, -0.02, -0.04])),
            [0.34, -0.42, -0.2],
            (0.05, 0.045),
            (0.075, 0.07),
            [0.0, 1.0, 0.0],
            sleeve,
        );
    }
    let fore = match arms {
        Arms::Musket | Arms::Rifle => Some([0.0, -0.01, 0.38]),
        Arms::AutoRifle | Arms::Energy => Some([0.0, -0.01, 0.30]),
        Arms::Crossbow => Some([0.0, -0.01, 0.22]),
        Arms::Launcher => Some([0.0, -0.075, 0.18]),
        Arms::Spear => Some([0.0, -0.02, 0.42]),
        Arms::Bow => Some([0.0, 0.0, 0.0]),
        _ => None,
    };
    if let Some(at) = fore {
        let left_hand = frame.at(at);
        b.bar(
            sub(left_hand, frame.dir([0.0, 0.0, 0.04])),
            add(left_hand, frame.dir([0.0, 0.0, 0.04])),
            (0.034, 0.04),
            (0.032, 0.038),
            frame.up,
            hand,
        );
        b.bar(
            add(left_hand, frame.dir([-0.02, -0.02, -0.03])),
            [-0.05, -0.46, -0.26],
            (0.045, 0.042),
            (0.07, 0.065),
            [0.0, 1.0, 0.0],
            sleeve,
        );
    }
    out.muzzle = muzzle;
}

fn rifle(b: &mut Builder<'_>, f: &Frame) -> [f32; 3] {
    b.bar_in(
        f,
        [0.0, -0.07, -0.30],
        [0.0, -0.005, 0.02],
        (0.022, 0.055),
        (0.018, 0.03),
        WOOD,
    );
    b.bar_in(
        f,
        [0.0, 0.03, -0.02],
        [0.0, 0.03, 0.20],
        (0.017, 0.02),
        (0.017, 0.02),
        STEEL,
    );
    b.bar_in(
        f,
        [0.0, 0.012, 0.12],
        [0.0, 0.018, 0.56],
        (0.02, 0.022),
        (0.016, 0.017),
        WOOD,
    );
    b.tube_in(
        f,
        [0.0, 0.036, 0.18],
        [0.0, 0.036, 0.78],
        0.011,
        0.01,
        STEEL,
    );
    b.bar_in(
        f,
        [0.0, 0.05, 0.74],
        [0.0, 0.05, 0.76],
        (0.003, 0.012),
        (0.003, 0.012),
        STEEL,
    );
    b.bar_in(
        f,
        [0.02, 0.045, 0.05],
        [0.06, 0.03, 0.06],
        (0.006, 0.006),
        (0.006, 0.006),
        STEEL,
    );
    b.tube_in(
        f,
        [0.06, 0.03, 0.06],
        [0.075, 0.03, 0.06],
        0.011,
        0.011,
        STEEL,
    );
    b.bar_in(
        f,
        [0.0, -0.03, 0.0],
        [0.0, -0.03, 0.08],
        (0.004, 0.012),
        (0.004, 0.012),
        STEEL,
    );
    f.at([0.0, 0.036, 0.79])
}

fn musket(b: &mut Builder<'_>, f: &Frame) -> [f32; 3] {
    b.bar_in(
        f,
        [0.0, -0.08, -0.32],
        [0.0, -0.005, 0.02],
        (0.024, 0.06),
        (0.018, 0.03),
        DARK_WOOD,
    );
    b.bar_in(
        f,
        [0.0, 0.01, 0.0],
        [0.0, 0.02, 0.88],
        (0.02, 0.022),
        (0.016, 0.016),
        DARK_WOOD,
    );
    b.tube_in(
        f,
        [0.0, 0.034, 0.0],
        [0.0, 0.034, 0.97],
        0.012,
        0.011,
        STEEL,
    );
    b.tube_in(f, [0.0, 0.0, 0.2], [0.0, 0.0, 0.92], 0.004, 0.004, STEEL);
    for at in [0.35, 0.6, 0.85] {
        b.tube_in(
            f,
            [0.0, 0.024, at],
            [0.0, 0.024, at + 0.015],
            0.03,
            0.03,
            BRASS,
        );
    }
    b.bar_in(
        f,
        [0.024, 0.02, -0.02],
        [0.024, 0.02, 0.09],
        (0.004, 0.02),
        (0.004, 0.016),
        STEEL,
    );
    b.bar_in(
        f,
        [0.025, 0.045, 0.0],
        [0.03, 0.06, 0.02],
        (0.005, 0.004),
        (0.004, 0.004),
        STEEL,
    );
    f.at([0.0, 0.034, 0.98])
}

fn auto_rifle(b: &mut Builder<'_>, f: &Frame) -> [f32; 3] {
    b.bar_in(
        f,
        [0.0, -0.03, -0.28],
        [0.0, 0.005, -0.02],
        (0.02, 0.05),
        (0.018, 0.03),
        POLYMER,
    );
    b.bar_in(
        f,
        [0.0, 0.025, -0.02],
        [0.0, 0.025, 0.22],
        (0.024, 0.035),
        (0.024, 0.035),
        STEEL,
    );
    b.bar_in(
        f,
        [0.0, -0.01, 0.0],
        [0.0, -0.11, -0.035],
        (0.016, 0.022),
        (0.014, 0.02),
        POLYMER,
    );
    b.bar_in(
        f,
        [0.0, -0.01, 0.1],
        [0.0, -0.17, 0.15],
        (0.013, 0.032),
        (0.013, 0.03),
        POLYMER,
    );
    b.bar_in(
        f,
        [0.0, 0.025, 0.22],
        [0.0, 0.025, 0.43],
        (0.026, 0.03),
        (0.024, 0.028),
        POLYMER,
    );
    b.tube_in(f, [0.0, 0.03, 0.43], [0.0, 0.03, 0.58], 0.009, 0.009, STEEL);
    b.tube_in(f, [0.0, 0.03, 0.58], [0.0, 0.03, 0.62], 0.013, 0.013, STEEL);
    b.bar_in(
        f,
        [0.0, 0.08, 0.04],
        [0.0, 0.08, 0.15],
        (0.018, 0.02),
        (0.018, 0.02),
        POLYMER,
    );
    b.out.glows.push(Glow::Spot(
        f.at([0.0, 0.08, 0.035]),
        0.006,
        [255, 60, 40, 200],
    ));
    f.at([0.0, 0.03, 0.63])
}

fn energy(b: &mut Builder<'_>, f: &Frame, recoil: f32) -> [f32; 3] {
    b.bar_in(
        f,
        [0.0, -0.02, -0.26],
        [0.0, 0.02, 0.45],
        (0.03, 0.05),
        (0.024, 0.034),
        SHELL,
    );
    b.bar_in(
        f,
        [0.0, -0.01, 0.0],
        [0.0, -0.11, -0.03],
        (0.016, 0.022),
        (0.014, 0.02),
        STEEL,
    );
    b.tube_in(f, [0.0, 0.03, 0.45], [0.0, 0.03, 0.62], 0.022, 0.016, STEEL);
    let pulse = (170.0 + 85.0 * recoil.clamp(0.0, 1.0)) as u8;
    for at in [0.48, 0.53, 0.58] {
        b.tube_in(
            f,
            [0.0, 0.03, at],
            [0.0, 0.03, at + 0.012],
            0.027,
            0.027,
            COIL,
        );
        b.out.glows.push(Glow::Spot(
            f.at([0.0, 0.03, at]),
            0.04,
            [90, 220, 255, pulse],
        ));
    }
    b.out.glows.push(Glow::Line(
        f.at([0.031, 0.0, -0.15]),
        f.at([0.026, 0.02, 0.4]),
        0.006,
        [90, 220, 255, 150],
    ));
    f.at([0.0, 0.03, 0.63])
}

fn launcher(b: &mut Builder<'_>, f: &Frame) {
    b.tube_in(f, [0.0, 0.0, -0.3], [0.0, 0.0, 0.55], 0.05, 0.05, OLIVE);
    b.tube_in(f, [0.0, 0.0, 0.5], [0.0, 0.0, 0.56], 0.058, 0.058, STEEL);
    b.bar_in(
        f,
        [-0.06, 0.04, 0.0],
        [-0.06, 0.04, 0.12],
        (0.012, 0.025),
        (0.012, 0.025),
        STEEL,
    );
    b.bar_in(
        f,
        [0.0, -0.05, 0.0],
        [0.0, -0.12, -0.02],
        (0.014, 0.02),
        (0.012, 0.018),
        POLYMER,
    );
}

fn crossbow(b: &mut Builder<'_>, f: &Frame) {
    b.bar_in(
        f,
        [0.0, -0.05, -0.26],
        [0.0, 0.01, 0.46],
        (0.022, 0.04),
        (0.018, 0.022),
        WOOD,
    );
    // The prod: two limbs bent forward from the head.
    let head = [0.0, 0.03, 0.44];
    let tips = [[-0.27, 0.03, 0.36], [0.27, 0.03, 0.36]];
    for tip in tips {
        let mid = [tip[0] * 0.5, 0.03, 0.43];
        b.bar_in(f, head, mid, (0.012, 0.012), (0.01, 0.009), STEEL);
        b.bar_in(f, mid, tip, (0.01, 0.009), (0.006, 0.006), STEEL);
        b.tube_in(f, tip, [0.0, 0.035, 0.14], 0.002, 0.002, CORD);
    }
    b.tube_in(
        f,
        [0.0, 0.045, 0.14],
        [0.0, 0.045, 0.44],
        0.006,
        0.006,
        DARK_WOOD,
    );
    b.bar_in(
        f,
        [0.0, 0.045, 0.44],
        [0.0, 0.045, 0.49],
        (0.009, 0.003),
        (0.0, 0.0),
        BRIGHT_STEEL,
    );
}

fn spear(b: &mut Builder<'_>, f: &Frame) {
    b.tube_in(f, [0.0, 0.0, -0.25], [0.0, 0.0, 1.3], 0.016, 0.014, WOOD);
    b.tube_in(f, [0.0, 0.0, 1.28], [0.0, 0.0, 1.36], 0.018, 0.014, STEEL);
    b.bar_in(
        f,
        [0.0, 0.0, 1.34],
        [0.0, 0.0, 1.44],
        (0.012, 0.004),
        (0.036, 0.005),
        BRIGHT_STEEL,
    );
    b.bar_in(
        f,
        [0.0, 0.0, 1.44],
        [0.0, 0.0, 1.6],
        (0.036, 0.005),
        (0.0, 0.0),
        BRIGHT_STEEL,
    );
}

fn sword(b: &mut Builder<'_>, f: &Frame) {
    b.tube_in(f, [0.0, 0.0, -0.1], [0.0, 0.0, 0.06], 0.015, 0.014, LEATHER);
    b.tube_in(f, [0.0, 0.0, -0.13], [0.0, 0.0, -0.1], 0.022, 0.02, BRASS);
    b.bar_in(
        f,
        [-0.1, 0.0, 0.065],
        [0.1, 0.0, 0.065],
        (0.012, 0.012),
        (0.012, 0.012),
        BRASS,
    );
    b.bar_in(
        f,
        [0.0, 0.0, 0.07],
        [0.0, 0.0, 0.74],
        (0.024, 0.005),
        (0.016, 0.004),
        BRIGHT_STEEL,
    );
    b.bar_in(
        f,
        [0.0, 0.0, 0.74],
        [0.0, 0.0, 0.82],
        (0.016, 0.004),
        (0.0, 0.0),
        BRIGHT_STEEL,
    );
}

fn sling(b: &mut Builder<'_>, f: &Frame) {
    let pouch = [0.01, -0.15, 0.06];
    b.tube_in(f, [-0.01, -0.02, 0.0], pouch, 0.003, 0.003, CORD);
    b.tube_in(f, [0.02, -0.02, 0.0], pouch, 0.003, 0.003, CORD);
    b.bar_in(
        f,
        [0.01, -0.15, 0.03],
        [0.01, -0.16, 0.09],
        (0.025, 0.012),
        (0.025, 0.012),
        LEATHER,
    );
    b.tube_in(
        f,
        [0.01, -0.14, 0.045],
        [0.01, -0.14, 0.075],
        0.02,
        0.02,
        STONE,
    );
}

fn bow(b: &mut Builder<'_>, f: &Frame) {
    // The stave: an arc through the grip, bent toward the target; the string drawn back.
    const SEGMENTS: usize = 6;
    let point = |t: f32| {
        let y = t * 0.62;
        [0.0, y, 0.09 * (1.0 - (t * t))]
    };
    for k in 0..SEGMENTS * 2 {
        let t0 = -1.0 + k as f32 / SEGMENTS as f32;
        let t1 = -1.0 + (k + 1) as f32 / SEGMENTS as f32;
        let r = |t: f32| 0.016 - 0.009 * t.abs();
        b.tube_in(f, point(t0), point(t1), r(t0), r(t1), DARK_WOOD);
    }
    let nock = [0.0, 0.0, -0.32];
    b.tube_in(f, point(-1.0), nock, 0.002, 0.002, CORD);
    b.tube_in(f, point(1.0), nock, 0.002, 0.002, CORD);
    b.tube_in(f, nock, [0.0, 0.0, 0.3], 0.005, 0.005, WOOD);
    b.bar_in(
        f,
        [0.0, 0.0, 0.3],
        [0.0, 0.0, 0.36],
        (0.012, 0.003),
        (0.0, 0.0),
        STONE,
    );
    // The drawing hand at the nock.
    let hand = f.at([0.01, 0.0, -0.34]);
    b.bar(
        sub(hand, f.dir([0.0, 0.0, 0.04])),
        add(hand, f.dir([0.0, 0.0, 0.04])),
        (0.03, 0.04),
        (0.03, 0.04),
        f.up,
        clothes(Arms::Bow).1,
    );
}

/// What the cockpit's instruments show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Instruments {
    /// Speed as a share of the top speed.
    pub speed: f32,
    /// Height above the ground, tiles (`None` in space).
    pub altitude: Option<f32>,
    /// The heading, degrees clockwise from north (`None` in space).
    pub bearing: Option<f32>,
}

/// Builds the frame of a cockpit around the view into `out` for a picture of `aspect` (width
/// over height), with a head-up display of `instruments`: canopy pillars at the sides, the
/// canopy's bow under the top of the picture, the coaming low down, and green marks in the
/// glass. Everything stays clear of the middle, where the craft and the reticle are.
pub fn cockpit(out: &mut ViewModel, aspect: f32, instruments: Instruments, light: Light) {
    out.clear();
    let half_h = (FOVY.to_radians() * 0.5).tan();
    let half_w = half_h * aspect;
    // A point of the picture (x, y from −1 to 1) at `depth` ahead of the eye.
    let at = |x: f32, y: f32, depth: f32| [x * half_w * depth, y * half_h * depth, -depth];
    let toward_eye = [0.0, 0.0, 1.0];
    let mut b = Builder { out, light };
    const D: f32 = 0.6;
    for side in [-1.0f32, 1.0] {
        // The pillar, leaning in toward the top.
        b.bar(
            at(1.08 * side, -1.1, D),
            at(0.8 * side, 0.6, D),
            (0.03, 0.01),
            (0.022, 0.01),
            toward_eye,
            COCKPIT,
        );
        b.bar(
            at(1.04 * side, -1.1, D * 0.98),
            at(0.775 * side, 0.6, D * 0.98),
            (0.006, 0.004),
            (0.005, 0.004),
            toward_eye,
            COCKPIT_EDGE,
        );
    }
    // The bow of the canopy: an arch across the top, meeting the pillars.
    const ARCH: usize = 10;
    let arch = |k: usize| {
        let x = -0.8 + 1.6 * k as f32 / ARCH as f32;
        let y = 0.6 + 0.07 * (1.0 - (x / 0.8).powi(2));
        at(x, y, D)
    };
    for k in 0..ARCH {
        b.bar(
            arch(k),
            arch(k + 1),
            (0.016, 0.008),
            (0.016, 0.008),
            toward_eye,
            COCKPIT,
        );
    }
    // The coaming over the instrument panel, low down.
    b.bar(
        at(-1.1, -0.58, D),
        at(1.1, -0.58, D),
        (0.05, 0.03),
        (0.05, 0.03),
        toward_eye,
        COCKPIT,
    );
    b.bar(
        at(-1.1, -0.52, D * 0.99),
        at(1.1, -0.52, D * 0.99),
        (0.004, 0.004),
        (0.004, 0.004),
        toward_eye,
        COCKPIT_EDGE,
    );
    let glow = |a: u8| [INSTRUMENT[0], INSTRUMENT[1], INSTRUMENT[2], a];
    // Instruments on the panel, below the coaming.
    for k in 0..5 {
        let x = -0.5 + 0.25 * k as f32;
        b.out
            .glows
            .push(Glow::Spot(at(x, -0.7, D), 0.012, glow(170)));
    }
    // The head-up display, in the glass ahead: a speed tape on the left, a height tape on the
    // right and a heading tape at the top, their marks running with the numbers.
    const HUD: f32 = 1.0;
    const STEP: f32 = 0.06;
    let tape = |b: &mut Builder<'_>, x: f32, value: f32, sign: f32| {
        b.out.glows.push(Glow::Line(
            at(x, -0.24, HUD),
            at(x, 0.24, HUD),
            0.0016,
            glow(110),
        ));
        let offset = (value / STEP).rem_euclid(1.0) * STEP;
        let mut y = -0.24 + STEP - offset;
        let mut k = 0;
        while y < 0.24 && k < 16 {
            b.out.glows.push(Glow::Line(
                at(x, y, HUD),
                at(x + sign * 0.03, y, HUD),
                0.0016,
                glow(150),
            ));
            y += STEP;
            k += 1;
        }
        // The pointer at the tape's middle.
        b.out.glows.push(Glow::Line(
            at(x - sign * 0.045, 0.0, HUD),
            at(x - sign * 0.01, 0.0, HUD),
            0.0022,
            glow(220),
        ));
    };
    tape(&mut b, -0.34, instruments.speed * 6.0, -1.0);
    if let Some(altitude) = instruments.altitude {
        tape(&mut b, 0.34, altitude * 0.5, 1.0);
    }
    if let Some(bearing) = instruments.bearing {
        let offset = (bearing / 10.0).rem_euclid(1.0) * 0.05;
        let mut x = -0.22 + 0.05 - offset;
        let mut k = 0;
        while x < 0.22 && k < 12 {
            b.out.glows.push(Glow::Line(
                at(x, 0.42, HUD),
                at(x, 0.45, HUD),
                0.0016,
                glow(150),
            ));
            x += 0.05;
            k += 1;
        }
        b.out.glows.push(Glow::Line(
            at(0.0, 0.38, HUD),
            at(0.0, 0.405, HUD),
            0.0022,
            glow(220),
        ));
    }
    // A glint on the canopy glass.
    b.out.glows.push(Glow::Line(
        at(-0.72, 0.5, D),
        at(-0.5, 0.2, D),
        0.01,
        [255, 255, 255, 18],
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a point of the camera's space lands in the picture (x, y from −1 to 1).
    fn on_picture(p: [f32; 3], aspect: f32) -> (f32, f32) {
        let half_h = (FOVY.to_radians() * 0.5).tan();
        let depth = -p[2];
        (p[0] / (depth * half_h * aspect), p[1] / (depth * half_h))
    }

    const ALL: [Arms; 11] = [
        Arms::None,
        Arms::Spear,
        Arms::Sword,
        Arms::Sling,
        Arms::Bow,
        Arms::Crossbow,
        Arms::Musket,
        Arms::Rifle,
        Arms::AutoRifle,
        Arms::Launcher,
        Arms::Energy,
    ];

    #[test]
    fn every_weapon_sits_ahead_of_the_eye_low_on_the_right() {
        let mut vm = ViewModel::default();
        for arms in ALL {
            weapon(&mut vm, arms, 0.0, Light::DAY);
            if arms == Arms::None {
                assert!(vm.is_empty());
                continue;
            }
            assert!(vm.tris.len() > 20, "{arms:?}: {}", vm.tris.len());
            assert!(vm.tris.len() < 1500, "{arms:?}: cheap");
            for t in &vm.tris {
                for p in t.p {
                    assert!(p[2] < -0.05, "{arms:?}: ahead of the eye {p:?}");
                    assert!(p.iter().all(|v| v.is_finite()));
                }
            }
            // Some of it shows above the HUD's lower panels (the lowest quarter).
            let shown = vm
                .tris
                .iter()
                .flat_map(|t| t.p)
                .map(|p| on_picture(p, 16.0 / 9.0))
                .filter(|&(x, y)| x.abs() < 1.0 && (-0.45..0.9).contains(&y))
                .count();
            assert!(shown > 12, "{arms:?}: {shown} corners shown");
        }
    }

    #[test]
    fn firearms_have_a_muzzle_and_recoil_kicks_it_up_and_back() {
        let mut vm = ViewModel::default();
        for arms in [
            Arms::Musket,
            Arms::Rifle,
            Arms::AutoRifle,
            Arms::Energy,
            Arms::Launcher,
        ] {
            weapon(&mut vm, arms, 0.0, Light::DAY);
            let rest = vm.muzzle.expect("a muzzle");
            let (x, y) = on_picture(rest, 16.0 / 9.0);
            assert!(
                x > -0.2 && x < 0.6 && y > -0.45 && y < 0.2,
                "{arms:?}: {x} {y}"
            );
            weapon(&mut vm, arms, 1.0, Light::DAY);
            let kicked = vm.muzzle.unwrap();
            assert!(kicked[1] > rest[1], "{arms:?}: the muzzle rises");
            assert!(kicked[2] > rest[2], "{arms:?}: back toward the eye");
        }
        for arms in [Arms::None, Arms::Spear, Arms::Sword, Arms::Bow, Arms::Sling] {
            weapon(&mut vm, arms, 0.0, Light::DAY);
            assert!(vm.muzzle.is_none(), "{arms:?}");
        }
    }

    #[test]
    fn the_light_shades_the_faces_and_the_flash_warms_them() {
        let mut day = ViewModel::default();
        weapon(&mut day, Arms::Rifle, 0.0, Light::DAY);
        let night_light = Light {
            sun: 0.0,
            ambient: [0.12, 0.13, 0.18],
            ..Light::DAY
        };
        let mut night = ViewModel::default();
        weapon(&mut night, Arms::Rifle, 0.0, night_light);
        let sum = |vm: &ViewModel| vm.tris.iter().map(|t| u32::from(t.c[0])).sum::<u32>();
        assert!(sum(&night) * 2 < sum(&day));
        let mut flash = ViewModel::default();
        weapon(
            &mut flash,
            Arms::Rifle,
            0.0,
            Light {
                flash: 1.0,
                ..night_light
            },
        );
        assert!(sum(&flash) > sum(&night));
        assert!(day.tris.iter().all(|t| t.c[3] == 255));
    }

    #[test]
    fn the_cockpit_frames_the_picture_and_keeps_its_middle_clear() {
        let mut vm = ViewModel::default();
        let instruments = Instruments {
            speed: 0.8,
            altitude: Some(12.0),
            bearing: Some(95.0),
        };
        cockpit(&mut vm, 16.0 / 9.0, instruments, Light::DAY);
        assert!(vm.tris.len() > 50 && vm.glows.len() > 20);
        for t in &vm.tris {
            for p in t.p {
                let (x, y) = on_picture(p, 16.0 / 9.0);
                assert!(
                    x.abs() > 0.65 || y > 0.5 || y < -0.38,
                    "the solid frame keeps clear of the middle: {x} {y}"
                );
            }
        }
        // The tapes run with the numbers.
        let mut faster = ViewModel::default();
        cockpit(
            &mut faster,
            16.0 / 9.0,
            Instruments {
                speed: 0.83,
                ..instruments
            },
            Light::DAY,
        );
        assert_ne!(vm.glows, faster.glows);
        // In space: no height or heading tape.
        let mut space = ViewModel::default();
        cockpit(&mut space, 16.0 / 9.0, Instruments::default(), Light::DAY);
        assert!(space.glows.len() < vm.glows.len());
    }
}
