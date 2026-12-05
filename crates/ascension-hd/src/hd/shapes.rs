// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Geometry for the HD models (HD-4): lofted round shapes, ellipsoids, bevelled blocks and thin
//! bars painted through the public part kit's painter, then smooth normals and shared vertices
//! for what is round. Plain Rust: the same inputs always give the same vertices.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::ops::Range;

use rom_app::rom_render::kit::{Painter, Place};
use rom_app::rom_render::models::ModelMesh;

/// One cross-section of a loft: a horizontal ellipse at height `y`, centred at `(x, z)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Height of the section.
    pub y: f32,
    /// Centre across.
    pub x: f32,
    /// Centre front to back.
    pub z: f32,
    /// Half width across.
    pub rx: f32,
    /// Half depth front to back.
    pub rz: f32,
}

impl Ring {
    /// A section at height `y` centred on the axis.
    pub fn new(y: f32, rx: f32, rz: f32) -> Ring {
        Ring {
            y,
            x: 0.0,
            z: 0.0,
            rx,
            rz,
        }
    }

    /// The same section moved by `(x, z)`.
    pub fn at(self, x: f32, z: f32) -> Ring {
        Ring {
            x: self.x + x,
            z: self.z + z,
            ..self
        }
    }
}

/// Paints the surface through `rings` (bottom first), `segments` sides round, closing the
/// bottom and top with flat caps when asked.
pub fn loft(p: &mut Painter<'_>, rings: &[Ring], segments: usize, caps: (bool, bool)) {
    let n = segments.max(3);
    let point = |r: &Ring, i: usize| {
        let a = i as f32 / n as f32 * TAU;
        [r.x + r.rx * a.cos(), r.y, r.z + r.rz * a.sin()]
    };
    for pair in rings.windows(2) {
        let (lo, hi) = (&pair[0], &pair[1]);
        for i in 0..n {
            let j = (i + 1) % n;
            let mid = (i as f32 + 0.5) / n as f32 * TAU;
            // Outward: away from the axis, tipped by how the loft narrows or widens.
            let widen = (lo.rx + lo.rz) - (hi.rx + hi.rz);
            let rise = (hi.y - lo.y).abs().max(1e-4);
            let out = [mid.cos(), widen / rise * 0.5, mid.sin()];
            p.face(
                &[point(lo, i), point(lo, j), point(hi, j), point(hi, i)],
                out,
            );
        }
    }
    if caps.0
        && let Some(r) = rings.first()
    {
        let ring: Vec<[f32; 3]> = (0..n).map(|i| point(r, i)).collect();
        p.face(&ring, [0.0, -1.0, 0.0]);
    }
    if caps.1
        && let Some(r) = rings.last()
    {
        let ring: Vec<[f32; 3]> = (0..n).map(|i| point(r, i)).collect();
        p.face(&ring, [0.0, 1.0, 0.0]);
    }
}

/// Paints the part of an ellipsoid round `centre` with half axes `radii` between latitudes
/// `from` and `to` (radians, −π/2 the bottom), in `rings` bands of `segments` sides.
pub fn ellipsoid(
    p: &mut Painter<'_>,
    centre: [f32; 3],
    radii: [f32; 3],
    (from, to): (f32, f32),
    rings: usize,
    segments: usize,
) {
    let point = |lat: f32, lon: f32| {
        [
            centre[0] + radii[0] * lat.cos() * lon.cos(),
            centre[1] + radii[1] * lat.sin(),
            centre[2] + radii[2] * lat.cos() * lon.sin(),
        ]
    };
    let (rings, segments) = (rings.max(1), segments.max(3));
    for k in 0..rings {
        let a = from + (to - from) * k as f32 / rings as f32;
        let b = from + (to - from) * (k + 1) as f32 / rings as f32;
        for i in 0..segments {
            let l0 = i as f32 / segments as f32 * TAU;
            let l1 = (i + 1) as f32 / segments as f32 * TAU;
            let (mid, lm) = ((a + b) / 2.0, (l0 + l1) / 2.0);
            let out = [mid.cos() * lm.cos(), mid.sin(), mid.cos() * lm.sin()];
            p.face(
                &[point(a, l0), point(a, l1), point(b, l1), point(b, l0)],
                out,
            );
        }
    }
}

/// The outline of a rectangle of half sizes `hx`, `hz` with corners rounded to `r` in `k` steps
/// each, counter-clockwise seen from above, starting on the +x side.
fn rounded_rect(hx: f32, hz: f32, r: f32, k: usize) -> Vec<[f32; 2]> {
    let r = r.clamp(0.0, hx.min(hz));
    let corners = [
        (hx - r, hz - r),
        (-(hx - r), hz - r),
        (-(hx - r), -(hz - r)),
        (hx - r, -(hz - r)),
    ];
    let mut out = Vec::with_capacity(4 * (k + 1));
    for (c, &(cx, cz)) in corners.iter().enumerate() {
        for s in 0..=k {
            let a = (c as f32 + s as f32 / k.max(1) as f32) * PI / 2.0;
            out.push([cx + r * a.cos(), cz + r * a.sin()]);
        }
    }
    out
}

/// A block standing on `base` (bottom centre) of `size` `[w, h, d]` whose edges are bevelled by
/// `bevel`, its top `top` times as wide and deep; the bottom is left out unless `bottom`.
pub fn bevel_box(
    p: &mut Painter<'_>,
    base: [f32; 3],
    size: [f32; 3],
    bevel: f32,
    top: f32,
    bottom: bool,
) {
    let [w, h, d] = size;
    let b = bevel.clamp(0.0, 0.45 * w.min(d).min(h));
    let (hx, hz) = (w / 2.0, d / 2.0);
    let scale_at = |y: f32| 1.0 + (top - 1.0) * (y / h.max(1e-6));
    // Sections: the bottom (inset), the foot of the sides, their head and the top (inset).
    let sections = [(0.0, -b, 0.0), (b, 0.0, b), (h - b, 0.0, b), (h, -b, 0.0)];
    let outline = |y: f32, inset: f32, round: f32| -> Vec<[f32; 3]> {
        let s = scale_at(y);
        rounded_rect(
            (hx * s + inset).max(1e-4),
            (hz * s + inset).max(1e-4),
            round,
            1,
        )
        .into_iter()
        .map(|[x, z]| [base[0] + x, base[1] + y, base[2] + z])
        .collect()
    };
    let rings: Vec<Vec<[f32; 3]>> = sections
        .iter()
        .map(|&(y, inset, round)| outline(y, inset, round))
        .collect();
    let n = rings[0].len();
    // The block is convex: every face looks away from its middle.
    let centre = [base[0], base[1] + h / 2.0, base[2]];
    for pair in rings.windows(2) {
        let (lo, hi) = (&pair[0], &pair[1]);
        for i in 0..n {
            let j = (i + 1) % n;
            let quad = [lo[i], lo[j], hi[j], hi[i]];
            let m: [f32; 3] = std::array::from_fn(|k| quad.iter().map(|q| q[k]).sum::<f32>() / 4.0);
            p.face(&quad, sub(m, centre));
        }
    }
    p.face(&rings[3], [0.0, 1.0, 0.0]);
    if bottom {
        p.face(&rings[0], [0.0, -1.0, 0.0]);
    }
}

/// A straight bar of square section `t` from `a` to `b` (local frame).
pub fn bar(p: &mut Painter<'_>, a: [f32; 3], b: [f32; 3], t: f32) {
    let d = sub(b, a);
    let length = len(d);
    if length < 1e-6 {
        return;
    }
    let axis = d.map(|c| c / length);
    let helper = if axis[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = unit(cross(axis, helper));
    let v = cross(axis, u);
    let h = t / 2.0;
    let corner = |p0: [f32; 3], su: f32, sv: f32| {
        [
            p0[0] + (u[0] * su + v[0] * sv) * h,
            p0[1] + (u[1] * su + v[1] * sv) * h,
            p0[2] + (u[2] * su + v[2] * sv) * h,
        ]
    };
    let signs = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for i in 0..4 {
        let j = (i + 1) % 4;
        let (s0, s1) = (signs[i], signs[j]);
        let out = [
            u[0] * (s0.0 + s1.0) + v[0] * (s0.1 + s1.1),
            u[1] * (s0.0 + s1.0) + v[1] * (s0.1 + s1.1),
            u[2] * (s0.0 + s1.0) + v[2] * (s0.1 + s1.1),
        ];
        p.face(
            &[
                corner(a, s0.0, s0.1),
                corner(a, s1.0, s1.1),
                corner(b, s1.0, s1.1),
                corner(b, s0.0, s0.1),
            ],
            out,
        );
    }
    let cap = |p0: [f32; 3]| signs.map(|(su, sv)| corner(p0, su, sv));
    p.face(&cap(a), axis.map(|c| -c));
    p.face(&cap(b), axis);
}

/// A round rod of radius `r` and `segments` sides from `a` to `b` (local frame), its ends capped.
pub fn rod(p: &mut Painter<'_>, a: [f32; 3], b: [f32; 3], r: f32, segments: usize) {
    let d = sub(b, a);
    let length = len(d);
    if length < 1e-6 {
        return;
    }
    let axis = d.map(|c| c / length);
    let helper = if axis[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = unit(cross(axis, helper));
    let v = cross(axis, u);
    let n = segments.max(3);
    let ring = |c: [f32; 3]| -> Vec<[f32; 3]> {
        (0..n)
            .map(|i| {
                let t = i as f32 / n as f32 * TAU;
                let (s, co) = t.sin_cos();
                std::array::from_fn(|k| c[k] + (u[k] * co + v[k] * s) * r)
            })
            .collect()
    };
    let (ra, rb) = (ring(a), ring(b));
    for i in 0..n {
        let j = (i + 1) % n;
        let t = (i as f32 + 0.5) / n as f32 * TAU;
        let (s, co) = t.sin_cos();
        let out = std::array::from_fn(|k| u[k] * co + v[k] * s);
        p.face(&[ra[i], ra[j], rb[j], rb[i]], out);
    }
    p.face(&ra, axis.map(|c| -c));
    p.face(&rb, axis);
}

/// Paints with the painter moved into `local` (inside its place) for the duration of `f`.
pub fn within(p: &mut Painter<'_>, local: Place, f: impl FnOnce(&mut Painter<'_>)) {
    let outer = p.place;
    p.place = outer.then(&local);
    f(p);
    p.place = outer;
}

/// A point of a mesh, quantised, and the joint it moves with.
type Corner = (i32, i32, i32, u8);

/// Smooths the normals of the vertices in `range` of `mesh`: each takes the area-weighted mean of
/// the faces meeting at its point (with the same joint) that turn from its own face by less than
/// `crease` degrees, so round surfaces look round and edges stay sharp.
pub fn smooth(mesh: &mut ModelMesh, range: Range<usize>, crease: f32) {
    if range.is_empty() {
        return;
    }
    let cos = crease.to_radians().cos();
    let key = |i: usize| {
        let p = mesh.positions[i];
        (
            (p[0] * 4096.0).round() as i32,
            (p[1] * 4096.0).round() as i32,
            (p[2] * 4096.0).round() as i32,
            mesh.joints[i],
        )
    };
    // Faces (normal, area) meeting at each point.
    let mut at: BTreeMap<Corner, Vec<([f32; 3], f32)>> = BTreeMap::new();
    for tri in mesh.indices.chunks(3) {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(usize::from);
        if !(range.contains(&a) && range.contains(&b) && range.contains(&c)) {
            continue;
        }
        let (pa, pb, pc) = (mesh.positions[a], mesh.positions[b], mesh.positions[c]);
        let n = cross(sub(pb, pa), sub(pc, pa));
        let area = len(n) / 2.0;
        if area < 1e-12 {
            continue;
        }
        let normal = n.map(|v| v / (2.0 * area));
        for v in [a, b, c] {
            at.entry(key(v)).or_default().push((normal, area));
        }
    }
    let mut out = Vec::with_capacity(range.len());
    for i in range.clone() {
        let own = mesh.normals[i];
        let mut sum = [0.0_f32; 3];
        if let Some(faces) = at.get(&key(i)) {
            for (n, area) in faces {
                if dot(*n, own) >= cos {
                    for k in 0..3 {
                        sum[k] += n[k] * area;
                    }
                }
            }
        }
        out.push(if dot(sum, sum) > 1e-20 {
            unit(sum)
        } else {
            own
        });
    }
    for (i, n) in range.zip(out) {
        mesh.normals[i] = n;
    }
}

/// Merges the vertices from `start` on that are the same in every attribute, so the mesh keeps
/// each once.
pub fn weld(mesh: &mut ModelMesh, start: usize) {
    let total = mesh.positions.len();
    if start >= total {
        return;
    }
    let q = |v: f32| (v * 65536.0).round() as i64;
    let mut seen: BTreeMap<Vec<i64>, u16> = BTreeMap::new();
    let mut remap: Vec<u16> = Vec::with_capacity(total - start);
    let mut kept = ModelMesh::default();
    for i in start..total {
        let p = mesh.positions[i];
        let n = mesh.normals[i];
        let c = mesh.colors[i];
        let a = mesh.alts[i];
        let key = vec![
            q(p[0]),
            q(p[1]),
            q(p[2]),
            (n[0] * 1024.0).round() as i64,
            (n[1] * 1024.0).round() as i64,
            (n[2] * 1024.0).round() as i64,
            i64::from(u32::from_le_bytes(c)),
            i64::from(u32::from_le_bytes(a)),
            q(mesh.scales[i]),
            i64::from(mesh.joints[i]),
        ];
        let index = *seen.entry(key).or_insert_with(|| {
            let index = (start + kept.positions.len()) as u16;
            kept.positions.push(p);
            kept.normals.push(n);
            kept.colors.push(c);
            kept.alts.push(a);
            kept.scales.push(mesh.scales[i]);
            kept.joints.push(mesh.joints[i]);
            index
        });
        remap.push(index);
    }
    mesh.positions.truncate(start);
    mesh.normals.truncate(start);
    mesh.colors.truncate(start);
    mesh.alts.truncate(start);
    mesh.scales.truncate(start);
    mesh.joints.truncate(start);
    mesh.positions.extend(kept.positions);
    mesh.normals.extend(kept.normals);
    mesh.colors.extend(kept.colors);
    mesh.alts.extend(kept.alts);
    mesh.scales.extend(kept.scales);
    mesh.joints.extend(kept.joints);
    for i in &mut mesh.indices {
        let v = usize::from(*i);
        if v >= start {
            *i = remap[v - start];
        }
    }
}

pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn len(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

pub(crate) fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = len(a);
    if l < 1e-12 {
        [0.0, 1.0, 0.0]
    } else {
        a.map(|c| c / l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rom_app::rom_render::kit::Surface;

    fn painted(f: impl FnOnce(&mut Painter<'_>)) -> ModelMesh {
        let mut mesh = ModelMesh::default();
        let mut p = Painter::new(&mut mesh, Place::IDENTITY, Surface::plain([0.5; 3]));
        f(&mut p);
        mesh
    }

    fn bounds(mesh: &ModelMesh) -> [[f32; 3]; 2] {
        mesh.bounds()
    }

    #[test]
    fn a_bevelled_box_fills_its_size() {
        let mesh = painted(|p| bevel_box(p, [0.0; 3], [1.0, 0.5, 0.8], 0.05, 1.0, true));
        let [lo, hi] = bounds(&mesh);
        for (k, half) in [(0, 0.5), (2, 0.4)] {
            assert!((lo[k] + half).abs() < 1e-5 && (hi[k] - half).abs() < 1e-5);
        }
        assert!(lo[1].abs() < 1e-6 && (hi[1] - 0.5).abs() < 1e-6);
        // Every face faces outward.
        for tri in mesh.indices.chunks(3) {
            let i = usize::from(tri[0]);
            let c = [0.0, 0.25, 0.0];
            assert!(dot(mesh.normals[i], sub(mesh.positions[i], c)) > 0.0);
        }
    }

    #[test]
    fn a_loft_is_closed_and_smoothing_rounds_it() {
        let rings = [
            Ring::new(0.0, 0.2, 0.1),
            Ring::new(0.5, 0.25, 0.12),
            Ring::new(1.0, 0.1, 0.1),
        ];
        let mut mesh = painted(|p| loft(p, &rings, 12, (true, true)));
        let [lo, hi] = bounds(&mesh);
        assert!((hi[0] - 0.25).abs() < 1e-4 && (lo[1]).abs() < 1e-6 && (hi[1] - 1.0).abs() < 1e-6);
        let before = mesh.normals.clone();
        let all = 0..mesh.positions.len();
        smooth(&mut mesh, all, 50.0);
        assert_ne!(before, mesh.normals);
        // The caps stay flat: their normals still point straight down and up.
        let flat = mesh.normals.iter().filter(|n| n[1].abs() > 0.999).count();
        assert!(flat >= 24);
        let count = mesh.positions.len();
        weld(&mut mesh, 0);
        assert!(mesh.positions.len() < count);
        assert!(
            mesh.indices
                .iter()
                .all(|&i| usize::from(i) < mesh.positions.len())
        );
    }

    #[test]
    fn bars_and_ellipsoids_stay_where_they_are_put() {
        let mesh = painted(|p| bar(p, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.1));
        let [lo, hi] = bounds(&mesh);
        assert!((hi[1] - 1.0).abs() < 1e-5 && (lo[0] + 0.05).abs() < 1e-5);
        let mesh = painted(|p| {
            ellipsoid(
                p,
                [0.0, 1.0, 0.0],
                [0.1, 0.2, 0.3],
                (-PI / 2.0, PI / 2.0),
                6,
                12,
            )
        });
        let [lo, hi] = bounds(&mesh);
        assert!((hi[1] - 1.2).abs() < 1e-5 && (lo[1] - 0.8).abs() < 1e-5);
        assert!((hi[2] - 0.3).abs() < 1e-3);
    }
}
