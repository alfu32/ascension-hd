// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! What falls and blows (HD-3): rain streaks, snowflakes, blowing sand and dust, lightning bolts
//! and the veil over the sky, built on the CPU each frame into the glow mesh's reused lists
//! (`hd/glow.rs`).
//!
//! Drops, flakes and grains sit in a lattice of cells fixed to the planet, a few in each cell at
//! places hashed from the cell, so they stay where they are as the camera moves and every frame
//! is the same for the same time. Each falls (or blows) through one cell's length and starts
//! again, which, cell over cell, fills the air evenly. Only the cells of a slab over the ground
//! in view are visited: as wide as the view and as high as the camera.

use super::glow::{Layer, Mesh, Vtx, across, add, cross, dot, length, normalize, scale, sub};
use super::weather::{hash, noise};

/// About one pixel's width at one tile from the eye (a 45° view 800 pixels high), so the thin
/// things stay thin up close.
const PIXEL: f32 = 0.0012;

/// The air over the ground in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// The point looked at.
    pub centre: [f32; 3],
    /// Up there (a unit vector).
    pub up: [f32; 3],
    /// Distance from the planet's centre to the ground there, tiles.
    pub floor: f32,
    /// How far out from the centre, along the ground, the air is filled, tiles.
    pub reach: f32,
    /// How high above the ground, tiles.
    pub top: f32,
    /// The eye.
    pub eye: [f32; 3],
    /// Distance from the eye to the point looked at, tiles.
    pub distance: f32,
}

impl Volume {
    /// The lattice cell size for this volume: a power of two near a sixth of its reach, so the
    /// number of cells stays about the same at every zoom.
    pub fn cell(&self) -> f32 {
        let wanted = (self.reach / 6.0).max(0.25);
        2f32.powi(wanted.log2().round() as i32)
    }

    /// Calls `each` with the corner (lattice coordinates) of every cell that may hold a point of
    /// the slab.
    fn cells(&self, cell: f32, mut each: impl FnMut([i32; 3])) {
        let mid = add(self.centre, scale(self.up, self.top * 0.5));
        let extent: [f32; 3] = std::array::from_fn(|i| {
            let u = self.up[i].abs();
            self.reach * (1.0 - u * u).max(0.0).sqrt() + self.top * 0.5 * u + cell
        });
        let lo: [i32; 3] = std::array::from_fn(|i| ((mid[i] - extent[i]) / cell).floor() as i32);
        let hi: [i32; 3] = std::array::from_fn(|i| ((mid[i] + extent[i]) / cell).floor() as i32);
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    each([x, y, z]);
                }
            }
        }
    }

    /// How visible a point at `p` is: 1 inside the slab, fading at its rim, top and next to the
    /// eye; 0 outside.
    fn fade(&self, p: [f32; 3]) -> f32 {
        let height = length(p) - self.floor;
        if !(-0.5..=self.top).contains(&height) {
            return 0.0;
        }
        let off = sub(p, self.centre);
        let along = dot(off, self.up);
        let across_ground = length(sub(off, scale(self.up, along)));
        if across_ground > self.reach {
            return 0.0;
        }
        let near_eye = length(sub(p, self.eye)) / self.distance.max(1.0);
        (1.0 - smooth(0.7 * self.reach, self.reach, across_ground))
            * (1.0 - smooth(0.75 * self.top, self.top, height))
            * smooth(0.15, 0.45, near_eye)
    }
}

/// The light on the falling things: their colour scaled by the daylight (`light`, 0 to 1).
fn lit(rgb: [u8; 3], light: f32, alpha: f32) -> [u8; 4] {
    let k = 0.35 + 0.65 * light.clamp(0.0, 1.0);
    [
        (rgb[0] as f32 * k) as u8,
        (rgb[1] as f32 * k) as u8,
        (rgb[2] as f32 * k) as u8,
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// Rain: thin streaks falling fast, slanted by the `wind` (a vector along the ground, tiles a
/// second), `amount` from 0 to 1 at `seconds`.
pub fn rain(
    mesh: &mut Mesh,
    volume: &Volume,
    seed: u32,
    seconds: f32,
    amount: f32,
    wind: [f32; 3],
    light: f32,
) {
    if amount <= 0.0 {
        return;
    }
    let cell = volume.cell();
    let per_cell = 3;
    let speed = cell * 2.4;
    let length_of = cell * 0.3;
    let half = cell * 0.02;
    let eye = volume.eye;
    volume.cells(cell, |c| {
        for j in 0..per_cell {
            let s = seed ^ (0x7A11 + j);
            if hash(s, c) >= amount {
                continue;
            }
            let base = corner(c, cell, s);
            let up = normalize(base);
            let fall = normalize(sub(scale(wind, 0.12), up));
            let phase = fract(hash(s ^ 0x55, c) + seconds * speed / cell);
            let head = add(base, scale(fall, (phase - 0.5) * cell));
            let fade = volume.fade(head);
            if fade <= 0.0 {
                continue;
            }
            let tail = sub(head, scale(fall, length_of));
            let colour = lit([200, 212, 228], light, 0.42 * fade);
            let half = half.min(PIXEL * length(sub(head, eye)));
            streak(&mut mesh.blend, eye, tail, head, half, colour);
        }
    });
}

/// Snow: soft flakes drifting down and swaying, `amount` from 0 to 1 at `seconds`.
pub fn snow(
    mesh: &mut Mesh,
    volume: &Volume,
    seed: u32,
    seconds: f32,
    amount: f32,
    wind: [f32; 3],
    light: f32,
) {
    if amount <= 0.0 {
        return;
    }
    let cell = volume.cell();
    let per_cell = 4;
    let speed = cell * 0.28;
    let radius = (cell * 0.028).max(0.03);
    let eye = volume.eye;
    volume.cells(cell, |c| {
        for j in 0..per_cell {
            let s = seed ^ (0x5A0 + j);
            if hash(s, c) >= amount {
                continue;
            }
            let base = corner(c, cell, s);
            let up = normalize(base);
            let fall = normalize(sub(scale(wind, 0.05), up));
            let phase = fract(hash(s ^ 0x55, c) + seconds * speed / cell);
            let sway_dir = across(up, [0.0, 0.0, 1.0]);
            let wobble =
                (seconds * 1.3 + hash(s ^ 0x99, c) * std::f32::consts::TAU).sin() * cell * 0.06;
            let p = add(
                add(base, scale(fall, (phase - 0.5) * cell)),
                scale(sway_dir, wobble),
            );
            let fade = volume.fade(p);
            if fade <= 0.0 {
                continue;
            }
            let size =
                (radius * (0.7 + 0.6 * hash(s ^ 0x33, c))).min(2.5 * PIXEL * length(sub(p, eye)));
            let colour = lit([246, 248, 255], light, 0.9 * fade);
            flake(&mut mesh.blend, eye, up, p, size, colour);
        }
    });
}

/// Blowing sand: long low streaks racing along the `wind`, and slow dust clouds near the ground.
pub fn sand(
    mesh: &mut Mesh,
    volume: &Volume,
    seed: u32,
    seconds: f32,
    amount: f32,
    wind: [f32; 3],
    light: f32,
) {
    if amount <= 0.0 {
        return;
    }
    let low = Volume {
        top: volume.top.min(volume.reach * 0.3),
        ..*volume
    };
    let cell = low.cell();
    let speed = cell * 2.2;
    let half = (cell * 0.012).max(0.02);
    let eye = low.eye;
    low.cells(cell, |c| {
        for j in 0..3 {
            let s = seed ^ (0x5A4D + j);
            if hash(s, c) >= amount {
                continue;
            }
            let base = corner(c, cell, s);
            let up = normalize(base);
            let gust = normalize(add(project(wind, up), scale(up, -0.04)));
            let phase = fract(hash(s ^ 0x55, c) + seconds * speed / cell);
            let head = add(base, scale(gust, (phase - 0.5) * cell));
            let fade = low.fade(head) * (1.0 - smooth(0.0, low.top, length(head) - low.floor));
            if fade <= 0.0 {
                continue;
            }
            let tail = sub(head, scale(gust, cell * 0.55));
            let colour = lit([214, 170, 112], light, 0.45 * fade);
            let half = half.min(1.5 * PIXEL * length(sub(head, eye)));
            streak(&mut mesh.blend, eye, tail, head, half, colour);
        }
        // A cloud of dust in one cell of three.
        let s = seed ^ 0xD057;
        if hash(s, c) < amount * 0.34 {
            let base = corner(c, cell, s);
            let up = normalize(base);
            let drift = fract(hash(s ^ 0x77, c) + seconds * 0.25);
            let p = add(
                base,
                scale(normalize(project(wind, up)), (drift - 0.5) * cell),
            );
            let fade = low.fade(p);
            if fade > 0.0 {
                let pulse = (drift * std::f32::consts::PI).sin();
                let colour = lit([196, 150, 98], light, 0.16 * fade * pulse);
                mesh.disc(Layer::Blend, p, cell * 0.9, colour);
            }
        }
    });
}

/// A lightning bolt from the cloud base down to `ground` (with `up` there), `height` tiles long,
/// jagged by `shape`, at `brightness` (0 to 1); `size` sets its width (the camera's distance).
pub fn bolt(
    mesh: &mut Mesh,
    ground: [f32; 3],
    up: [f32; 3],
    height: f32,
    shape: u32,
    brightness: f32,
    size: f32,
) {
    if brightness <= 0.0 {
        return;
    }
    let side_a = across(up, [0.0, 0.0, 1.0]);
    let side_b = normalize(cross(up, side_a));
    let core = (size * 0.0011).max(0.02);
    let halo = core * 5.0;
    let white = [235, 240, 255, (255.0 * brightness) as u8];
    let blue = [120, 140, 255, (90.0 * brightness) as u8];
    let mut path = |from: [f32; 3], steps: u32, step: f32, salt: u32, width: f32| {
        let mut p = from;
        for k in 0..steps {
            let jog = |n: u32| noise(shape ^ salt, [k as f32 * 1.7, n as f32 * 3.1, 0.5]) - 0.5;
            let next = add(
                add(p, scale(up, -step)),
                add(
                    scale(side_a, jog(1) * step * 1.4),
                    scale(side_b, jog(2) * step * 1.4),
                ),
            );
            mesh.ribbon(p, next, halo * width, halo * width, blue, blue);
            mesh.ribbon(p, next, core * width, core * width, white, white);
            p = next;
        }
        p
    };
    let steps = 12;
    let step = height / steps as f32;
    let top = add(ground, scale(up, height));
    // The main channel, then two short branches off it.
    path(top, steps, step, 0, 1.0);
    let fork = add(top, scale(up, -step * 3.0));
    path(fork, 4, step * 0.8, 0x0B1, 0.55);
    let fork = add(top, scale(up, -step * 6.0));
    path(fork, 3, step * 0.7, 0x0B2, 0.45);
    // A glow where it strikes.
    mesh.disc(
        Layer::Add,
        add(ground, scale(up, 0.3)),
        halo * 3.0,
        [200, 210, 255, (120.0 * brightness) as u8],
    );
}

/// A flat veil over the whole view, `distance` in front of the eye: the overcast and the haze
/// over the sky (`blend`) and lightning's flash of the sky (`added`). Drawn after the world just
/// inside the far plane, it covers only the sky.
#[allow(clippy::too_many_arguments)]
pub fn veil(
    mesh: &mut Mesh,
    eye: [f32; 3],
    target: [f32; 3],
    camera_up: [f32; 3],
    fovy_deg: f32,
    aspect: f32,
    distance: f32,
    blend: [u8; 4],
    added: [u8; 4],
) {
    let forward = normalize(sub(target, eye));
    let right = across(forward, camera_up);
    let up = normalize(cross(right, forward));
    let hh = distance * (fovy_deg.to_radians() * 0.5).tan() * 1.4;
    let hw = hh * aspect.max(0.1) * 1.4;
    let at = add(eye, scale(forward, distance));
    let corner = |a: f32, b: f32| add(at, add(scale(right, a * hw), scale(up, b * hh)));
    let quad = [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    for (list, colour) in [(&mut mesh.blend, blend), (&mut mesh.add, added)] {
        if colour[3] == 0 {
            continue;
        }
        for i in [0, 1, 2, 0, 2, 3] {
            list.push(Vtx {
                p: quad[i],
                c: colour,
            });
        }
    }
}

/// A thin streak from `tail` (clear) to `head` (`colour`), facing the eye.
fn streak(
    out: &mut Vec<Vtx>,
    eye: [f32; 3],
    tail: [f32; 3],
    head: [f32; 3],
    half: f32,
    colour: [u8; 4],
) {
    let d = sub(head, tail);
    if length(d) < 1e-5 || colour[3] == 0 {
        return;
    }
    let side = scale(across(d, sub(eye, head)), half);
    let clear = [colour[0], colour[1], colour[2], 0];
    let (t0, t1) = (sub(tail, side), add(tail, side));
    let (h0, h1) = (sub(head, side), add(head, side));
    for (p, c) in [
        (t0, clear),
        (h0, colour),
        (h1, colour),
        (t0, clear),
        (h1, colour),
        (t1, clear),
    ] {
        out.push(Vtx { p, c });
    }
}

/// A small soft flake at `p` facing the eye: opaque in the middle, clear at its four tips.
fn flake(
    out: &mut Vec<Vtx>,
    eye: [f32; 3],
    up: [f32; 3],
    p: [f32; 3],
    radius: f32,
    colour: [u8; 4],
) {
    let view = sub(p, eye);
    let right = scale(across(view, up), radius);
    let top = scale(normalize(cross(right, view)), radius);
    let clear = [colour[0], colour[1], colour[2], 0];
    let tips = [add(p, right), add(p, top), sub(p, right), sub(p, top)];
    for k in 0..4 {
        for (q, c) in [(p, colour), (tips[k], clear), (tips[(k + 1) % 4], clear)] {
            out.push(Vtx { p: q, c });
        }
    }
}

/// The point of cell `c` (lattice coordinates, cells of `cell` tiles) hashed from `seed`.
fn corner(c: [i32; 3], cell: f32, seed: u32) -> [f32; 3] {
    [
        (c[0] as f32 + hash(seed ^ 0x1, c)) * cell,
        (c[1] as f32 + hash(seed ^ 0x2, c)) * cell,
        (c[2] as f32 + hash(seed ^ 0x3, c)) * cell,
    ]
}

/// `v` without its part along `up`.
pub fn project(v: [f32; 3], up: [f32; 3]) -> [f32; 3] {
    sub(v, scale(up, dot(v, up)))
}

fn fract(x: f32) -> f32 {
    x - x.floor()
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    super::weather::smoothstep(lo, hi, x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume() -> Volume {
        let up = [0.0, 1.0, 0.0];
        Volume {
            centre: [0.0, 100.0, 0.0],
            up,
            floor: 100.0,
            reach: 48.0,
            top: 24.0,
            eye: [0.0, 124.0, -40.0],
            distance: 48.0,
        }
    }

    fn mesh() -> Mesh {
        let mut m = Mesh::default();
        let v = volume();
        m.begin(v.eye, v.up);
        m
    }

    #[test]
    fn drops_fall_inside_the_air_over_the_ground_in_view() {
        let v = volume();
        let mut m = mesh();
        rain(&mut m, &v, 1, 3.0, 1.0, [1.0, 0.0, 0.0], 1.0);
        assert!(
            m.blend.len() > 600 * 6,
            "rain fills the view: {}",
            m.blend.len() / 6
        );
        assert!(
            m.blend.len() < 4000 * 6,
            "within the budget: {}",
            m.blend.len() / 6
        );
        for vtx in &m.blend {
            let h = length(vtx.p) - v.floor;
            assert!((-1.0..=v.top + 4.0).contains(&h), "height {h}");
        }
    }

    #[test]
    fn the_same_time_gives_the_same_drops_and_more_rain_more_drops() {
        let v = volume();
        let (mut a, mut b, mut light) = (mesh(), mesh(), mesh());
        rain(&mut a, &v, 1, 7.25, 0.8, [0.0; 3], 0.5);
        rain(&mut b, &v, 1, 7.25, 0.8, [0.0; 3], 0.5);
        assert_eq!(a.blend, b.blend);
        rain(&mut light, &v, 1, 7.25, 0.3, [0.0; 3], 0.5);
        assert!(light.blend.len() < a.blend.len());
        let mut none = mesh();
        rain(&mut none, &v, 1, 7.25, 0.0, [0.0; 3], 0.5);
        snow(&mut none, &v, 1, 7.25, 0.0, [0.0; 3], 0.5);
        sand(&mut none, &v, 1, 7.25, 0.0, [1.0, 0.0, 0.0], 0.5);
        assert!(none.is_empty());
    }

    #[test]
    fn flakes_and_sand_are_built() {
        let v = volume();
        let mut m = mesh();
        snow(&mut m, &v, 2, 1.0, 1.0, [0.0; 3], 1.0);
        assert!(m.blend.len() > 600 * 12);
        let mut s = mesh();
        sand(&mut s, &v, 2, 1.0, 1.0, [3.0, 0.0, 0.0], 1.0);
        assert!(!s.blend.is_empty());
        // Sand stays low.
        for vtx in &s.blend {
            assert!(length(vtx.p) - v.floor < v.reach * 0.3 + 12.0);
        }
    }

    #[test]
    fn the_cell_follows_the_zoom_in_powers_of_two() {
        let mut v = volume();
        assert_eq!(v.cell(), 8.0);
        v.reach = 200.0;
        assert_eq!(v.cell(), 32.0);
        v.reach = 6.0;
        assert_eq!(v.cell(), 1.0);
    }

    #[test]
    fn a_bolt_and_a_veil_are_drawn_added_and_blended() {
        let mut m = mesh();
        bolt(
            &mut m,
            [0.0, 100.0, 0.0],
            [0.0, 1.0, 0.0],
            30.0,
            9,
            1.0,
            48.0,
        );
        assert!(!m.add.is_empty());
        assert!(m.blend.is_empty());
        let mut veil_mesh = mesh();
        veil(
            &mut veil_mesh,
            [0.0, 124.0, -40.0],
            [0.0, 100.0, 0.0],
            [0.0, 1.0, 0.0],
            45.0,
            1.6,
            40.0,
            [100, 100, 100, 120],
            [0, 0, 0, 0],
        );
        assert_eq!(veil_mesh.blend.len(), 6);
        assert!(veil_mesh.add.is_empty());
    }
}
