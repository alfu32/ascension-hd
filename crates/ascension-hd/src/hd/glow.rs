// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Soft light in the world (HD-2): camera-facing ribbons and discs whose colour fades to nothing
//! at their edges, built on the CPU each frame into reused vertex lists and drawn in raylib's
//! immediate mode, additive (glows) or blended (scorches), without writing depth.

use rom_app::rom_render::raylib::consts::BlendMode;
use rom_app::rom_render::raylib::ffi;
use rom_app::rom_render::raylib::prelude::{Color, RaylibBlendModeExt, RaylibDraw};
use rom_app::rom_render::raylib::rlgl::{DrawMode, RaylibRlgl};

/// One vertex: a position in the world (tiles, the planet's centre at the origin) and a colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vtx {
    /// Position.
    pub p: [f32; 3],
    /// Colour and opacity.
    pub c: [u8; 4],
}

/// The triangles of one frame: added light, and dark marks blended over the ground.
#[derive(Debug, Default)]
pub struct Mesh {
    /// Glows, added to the picture.
    pub add: Vec<Vtx>,
    /// Scorches, blended over the picture.
    pub blend: Vec<Vtx>,
    /// The eye the ribbons and discs face, and the world's up for the discs.
    eye: [f32; 3],
    up: [f32; 3],
}

/// Which list a shape goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Added light.
    Add,
    /// Blended over what is behind.
    Blend,
}

impl Mesh {
    /// Empties both lists (keeping their memory) and sets the eye the shapes face.
    pub fn begin(&mut self, eye: [f32; 3], up: [f32; 3]) {
        self.add.clear();
        self.blend.clear();
        self.eye = eye;
        self.up = normalize(up);
    }

    /// Vertices in both lists.
    pub fn len(&self) -> usize {
        self.add.len() + self.blend.len()
    }

    /// Whether nothing is to be drawn.
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.blend.is_empty()
    }

    fn list(&mut self, layer: Layer) -> &mut Vec<Vtx> {
        match layer {
            Layer::Add => &mut self.add,
            Layer::Blend => &mut self.blend,
        }
    }

    /// A soft ribbon from `a` to `b` facing the eye: `half` tiles to each side at `a` and
    /// `half_b` at `b`, the colour `ca` at `a` and `cb` at `b` along its middle, fading to
    /// nothing at its edges.
    pub fn ribbon(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        half: f32,
        half_b: f32,
        ca: [u8; 4],
        cb: [u8; 4],
    ) {
        let d = sub(b, a);
        if length(d) < 1e-5 || (half <= 0.0 && half_b <= 0.0) || (ca[3] == 0 && cb[3] == 0) {
            return;
        }
        let mid = lerp(a, b, 0.5);
        let side = across(d, sub(self.eye, mid));
        let at = |p: [f32; 3], h: f32, sign: f32| add(p, scale(side, h * sign));
        let clear = |c: [u8; 4]| [c[0], c[1], c[2], 0];
        let (a0, a1, a2) = (at(a, half, -1.0), a, at(a, half, 1.0));
        let (b0, b1, b2) = (at(b, half_b, -1.0), b, at(b, half_b, 1.0));
        let out = &mut self.add;
        for (edge_a, edge_b) in [(a0, b0), (a2, b2)] {
            push_tri(out, [edge_a, a1, b1], [clear(ca), ca, cb]);
            push_tri(out, [edge_a, b1, edge_b], [clear(ca), cb, clear(cb)]);
        }
    }

    /// A soft disc of `radius` tiles round `at` facing the eye: `centre` in the middle, fading
    /// to nothing at the rim.
    pub fn disc(&mut self, layer: Layer, at: [f32; 3], radius: f32, centre: [u8; 4]) {
        if radius <= 0.0 || centre[3] == 0 {
            return;
        }
        let view = sub(at, self.eye);
        let right = across(view, self.up);
        let up = normalize(cross(right, view));
        self.fan(layer, at, right, up, radius, centre, None);
    }

    /// A soft disc as [`Mesh::disc`] but of six triangles, for the many small points of the
    /// winter lights (a few pixels across, where more sides do not show).
    pub fn point(&mut self, at: [f32; 3], radius: f32, centre: [u8; 4]) {
        if radius <= 0.0 || centre[3] == 0 {
            return;
        }
        let view = sub(at, self.eye);
        let right = across(view, self.up);
        let up = normalize(cross(right, view));
        self.fan_sides(Layer::Add, at, right, up, radius, centre, None, 6);
    }

    /// A ragged disc of `radius` tiles lying on the ground at `at` with normal `normal`:
    /// `centre` in the middle, fading at a rim that varies with `seed`.
    pub fn ground_disc(
        &mut self,
        layer: Layer,
        at: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        centre: [u8; 4],
        seed: u32,
    ) {
        if radius <= 0.0 || centre[3] == 0 {
            return;
        }
        let n = normalize(normal);
        let u = across(n, [0.0, 0.0, 1.0]);
        let v = normalize(cross(n, u));
        self.fan(layer, at, u, v, radius, centre, Some(seed));
    }

    #[allow(clippy::too_many_arguments)]
    fn fan(
        &mut self,
        layer: Layer,
        at: [f32; 3],
        u: [f32; 3],
        v: [f32; 3],
        radius: f32,
        centre: [u8; 4],
        ragged: Option<u32>,
    ) {
        self.fan_sides(layer, at, u, v, radius, centre, ragged, 10);
    }

    #[allow(clippy::too_many_arguments)]
    fn fan_sides(
        &mut self,
        layer: Layer,
        at: [f32; 3],
        u: [f32; 3],
        v: [f32; 3],
        radius: f32,
        centre: [u8; 4],
        ragged: Option<u32>,
        sides: u32,
    ) {
        let sides = sides.max(3);
        let rim_colour = [centre[0], centre[1], centre[2], 0];
        let rim = |k: u32| -> [f32; 3] {
            let k = k % sides;
            let a = k as f32 / sides as f32 * std::f32::consts::TAU;
            let r = match ragged {
                Some(seed) => radius * (0.7 + 0.5 * noise(seed, k)),
                None => radius,
            };
            add(at, add(scale(u, a.cos() * r), scale(v, a.sin() * r)))
        };
        let out = self.list(layer);
        for k in 0..sides {
            push_tri(
                out,
                [at, rim(k), rim(k + 1)],
                [centre, rim_colour, rim_colour],
            );
        }
    }
}

fn push_tri(out: &mut Vec<Vtx>, p: [[f32; 3]; 3], c: [[u8; 4]; 3]) {
    for k in 0..3 {
        out.push(Vtx { p: p[k], c: c[k] });
    }
}

/// Draws `mesh` into a 3D pass (the world's, or the view model's of direct control): the
/// scorches blended, then the glows added, both tested against the depth but not writing it, so
/// the game's projectiles and smoke drawn after them are not hidden behind a glow. Leaves
/// raylib's state as it found it.
pub fn draw<D: RaylibDraw>(world: &mut D, mesh: &Mesh) {
    if mesh.is_empty() {
        return;
    }
    // SAFETY: on the render thread with raylib's GL context current (the shots hook); the batch
    // is flushed first so only these vertices see the depth mask turned off.
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::rlDisableDepthMask();
    }
    world.rl_disable_backface_culling();
    if !mesh.blend.is_empty() {
        stream(world, &mesh.blend);
    }
    if !mesh.add.is_empty() {
        let mut additive = world.begin_blend_mode(BlendMode::BLEND_ADDITIVE);
        stream(&mut additive, &mesh.add);
    }
    // SAFETY: as above; the batch is flushed before the depth mask is turned back on.
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::rlEnableDepthMask();
    }
    world.rl_enable_backface_culling();
}

/// Sends the triangles of `vertices` through raylib's immediate mode.
fn stream<D: RaylibRlgl>(d: &mut D, vertices: &[Vtx]) {
    d.rl_draw(DrawMode::Triangles, |v| {
        for vertex in vertices {
            let [r, g, b, a] = vertex.c;
            v.color4ub(Color::new(r, g, b, a));
            let [x, y, z] = vertex.p;
            v.vertex3f(x, y, z);
        }
    });
}

/// A unit vector square to `d`, also square to `hint` when it can be.
pub fn across(d: [f32; 3], hint: [f32; 3]) -> [f32; 3] {
    let mut s = cross(d, hint);
    if length(s) < 1e-6 {
        s = cross(d, [0.0, 0.0, 1.0]);
        if length(s) < 1e-6 {
            s = cross(d, [1.0, 0.0, 0.0]);
        }
    }
    normalize(s)
}

/// `a + b`.
pub fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

/// `a - b`.
pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

/// `a * k`.
pub fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|v| v * k)
}

/// The point `t` of the way from `a` to `b`.
pub fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The dot product.
pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product.
pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The length.
pub fn length(v: [f32; 3]) -> f32 {
    dot(v, v).sqrt()
}

/// `v` made one tile long; up the y axis when it has no length.
pub fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = length(v);
    if l < 1e-9 {
        [0.0, 1.0, 0.0]
    } else {
        v.map(|c| c / l)
    }
}

/// A number in [0, 1) from a seed and an index, the same every frame.
pub fn noise(seed: u32, index: u32) -> f32 {
    let mut x = seed
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(index.wrapping_mul(0x85EB_CA77));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh() -> Mesh {
        let mut mesh = Mesh::default();
        mesh.begin([0.0, 0.0, 10.0], [0.0, 1.0, 0.0]);
        mesh
    }

    #[test]
    fn a_ribbon_is_bright_along_its_middle_and_clear_at_its_edges() {
        let mut m = mesh();
        m.ribbon(
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            0.2,
            0.2,
            [255, 0, 0, 0],
            [255, 0, 0, 200],
        );
        assert_eq!(m.add.len(), 12);
        for v in &m.add {
            let off_axis = v.p[1].abs() > 1e-4 || v.p[2].abs() > 1e-4;
            if off_axis {
                assert_eq!(v.c[3], 0, "an edge vertex is clear: {v:?}");
                // It faces the eye on +z: the edges are offset along y.
                assert!((v.p[1].abs() - 0.2).abs() < 1e-4, "{v:?}");
            }
        }
        assert!(m.add.iter().any(|v| v.c[3] == 200));
    }

    #[test]
    fn nothing_is_built_for_an_empty_or_clear_shape() {
        let mut m = mesh();
        m.ribbon([0.0; 3], [0.0; 3], 0.2, 0.2, [255; 4], [255; 4]);
        m.ribbon(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            0.2,
            0.2,
            [255, 255, 255, 0],
            [9, 9, 9, 0],
        );
        m.disc(Layer::Add, [0.0; 3], 0.0, [255; 4]);
        assert!(m.is_empty());
    }

    #[test]
    fn a_disc_faces_the_eye_and_a_ground_disc_lies_on_the_ground() {
        let mut m = mesh();
        m.disc(Layer::Add, [0.0; 3], 1.0, [255; 4]);
        assert!(
            m.add.iter().all(|v| v.p[2].abs() < 1e-4),
            "square to the view"
        );
        m.ground_disc(
            Layer::Blend,
            [0.0, 2.0, 0.0],
            [0.0, 1.0, 0.0],
            1.0,
            [0, 0, 0, 200],
            7,
        );
        assert_eq!(m.blend.len(), 30);
        assert!(
            m.blend.iter().all(|v| (v.p[1] - 2.0).abs() < 1e-4),
            "on the plane"
        );
        assert!(
            m.blend
                .iter()
                .all(|v| length(sub(v.p, [0.0, 2.0, 0.0])) <= 1.21)
        );
    }

    #[test]
    fn begin_keeps_the_memory_of_the_last_frame() {
        let mut m = mesh();
        for _ in 0..50 {
            m.disc(Layer::Add, [0.0; 3], 1.0, [255; 4]);
        }
        let capacity = m.add.capacity();
        m.begin([0.0, 0.0, 10.0], [0.0, 1.0, 0.0]);
        assert!(m.is_empty());
        assert_eq!(m.add.capacity(), capacity);
    }
}
