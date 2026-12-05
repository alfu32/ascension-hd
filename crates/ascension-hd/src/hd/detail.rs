// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Secondary detail of the HD models (HD-4): frames round the windows and doors of the kit's
//! blocks and courses on its roofs (for every part of a replaced model, includes too), and the
//! extra pieces of single models: straps, pouches, rims, rivets, hatches, the clock's marks.

use std::f32::consts::{FRAC_PI_2, TAU};

use rom_app::rom_render::kit::{Painter, Surface};
use rom_app::rom_render::models::{PartSpec, Shape};

use super::shapes::{self, Ring, cross, dot, len, sub, unit};

/// Program ids of the material library.
const PLAIN: u8 = 0;
const STONE: u8 = 3;
const PLASTER: u8 = 10;
const BRICK: u8 = 11;
const TIMBER: u8 = 12;

fn of(program: u8, colour: [f32; 3], scale: f32) -> Surface {
    Surface {
        colour,
        alt: colour.map(|c| c * 0.62),
        program,
        team: false,
        scale,
    }
}

fn knob(part: &PartSpec, key: &str, default: f32) -> f32 {
    part.knobs
        .get(key)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn size(part: &PartSpec, key: &str, default: f32) -> f32 {
    Some(knob(part, key, default))
        .filter(|v| *v > 0.0)
        .unwrap_or(default)
}

/// Adds the generic detail of `part`'s shape after the kit painted it: frames on a block's
/// openings, courses and ridge caps on a roof. Owner-coloured parts keep their plain look.
pub fn adorn(part: &PartSpec, p: &mut Painter<'_>) {
    if part.team {
        return;
    }
    match part.shape {
        Shape::Box => frames(part, p),
        Shape::GableRoof => gable_courses(part, p),
        Shape::HipRoof => hip_courses(part, p),
        _ => {}
    }
}

/// Frames round the windows (jambs, head, a cross of glazing bars on tall ones, a lintel) and
/// the door of a block, laid out as the kit lays out its openings.
fn frames(part: &PartSpec, p: &mut Painter<'_>) {
    let (w, d, h) = (
        size(part, "w", 1.0),
        size(part, "d", 1.0),
        size(part, "h", 1.0),
    );
    let windows = knob(part, "windows", 0.0).round().clamp(0.0, 16.0) as usize;
    let side_windows = knob(part, "side_windows", 0.0).round().clamp(0.0, 16.0) as usize;
    let door = knob(part, "door", 0.0).clamp(0.0, w * 0.9);
    if windows == 0 && side_windows == 0 && door <= 0.0 {
        return;
    }
    let wall = p.surface;
    let masonry = matches!(wall.program, BRICK | STONE);
    let frame = if masonry {
        of(PLASTER, [0.86, 0.83, 0.76], 0.3)
    } else {
        of(TIMBER, [0.36, 0.25, 0.15], 0.08)
    };
    let lintel = if masonry {
        of(STONE, [0.74, 0.71, 0.65], 0.5)
    } else {
        of(TIMBER, [0.3, 0.2, 0.12], 0.08)
    };
    let faces = [
        ([0.0, 0.0, d / 2.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], w),
        ([0.0, 0.0, -d / 2.0], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], w),
        ([w / 2.0, 0.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], d),
        ([-w / 2.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], d),
    ];
    let door_h = size(part, "door_h", (h * 0.6).min(0.8)).min(h * 0.95);
    let door_x = knob(part, "door_x", 0.0);
    let (ww, wh) = (size(part, "window_w", 0.22), size(part, "window_h", 0.28));
    let window_y = knob(part, "window_y", h * 0.5);
    let rows = knob(part, "window_rows", 1.0).round().clamp(1.0, 8.0) as usize;
    let row_gap = size(part, "row_gap", wh + 0.3);
    let t = (ww.min(wh) * 0.14).clamp(0.018, 0.04);
    for (index, &(o, r, n, span)) in faces.iter().enumerate() {
        let at = |u: f32, y: f32, out: f32| {
            [
                o[0] + r[0] * u + n[0] * out,
                y,
                o[2] + r[2] * u + n[2] * out,
            ]
        };
        // An opening `pw` by `ph` at `u`, its foot at `y0`.
        let surround = |p: &mut Painter<'_>, u: f32, y0: f32, pw: f32, ph: f32, cross: bool| {
            let (l, rr) = (u - pw / 2.0 - t / 2.0, u + pw / 2.0 + t / 2.0);
            let out = 0.012 + t / 2.0;
            p.surface = frame;
            shapes::bar(p, at(l, y0, out), at(l, y0 + ph + t / 2.0, out), t);
            shapes::bar(p, at(rr, y0, out), at(rr, y0 + ph + t / 2.0, out), t);
            shapes::bar(
                p,
                at(l, y0 + ph + t / 2.0, out),
                at(rr, y0 + ph + t / 2.0, out),
                t,
            );
            if cross {
                let thin = t * 0.55;
                shapes::bar(p, at(u, y0, out), at(u, y0 + ph, out), thin);
                shapes::bar(
                    p,
                    at(u - pw / 2.0, y0 + ph * 0.55, out),
                    at(u + pw / 2.0, y0 + ph * 0.55, out),
                    thin,
                );
            }
            p.surface = lintel;
            let top = y0 + ph + t;
            shapes::bar(
                p,
                at(l - t, top + t * 0.6, out + t * 0.3),
                at(rr + t, top + t * 0.6, out + t * 0.3),
                t * 1.6,
            );
        };
        if index == 0 && door > 0.0 {
            surround(p, door_x, 0.0, door, door_h, false);
        }
        let count = if index < 2 { windows } else { side_windows };
        for row in 0..rows {
            let y = window_y + row as f32 * row_gap;
            if y + wh > h {
                break;
            }
            for i in 0..count {
                let u = ((i as f32 + 0.5) / count as f32 - 0.5) * span;
                if index == 0
                    && door > 0.0
                    && y < door_h
                    && (u - door_x).abs() < (door + ww) / 2.0 + 0.05
                {
                    continue;
                }
                surround(p, u, y, ww, wh, wh >= 0.24);
            }
        }
    }
    p.surface = wall;
}

/// A raised course along a roof slope from `a` to `b`, standing off the slope (normal `n`).
fn course(p: &mut Painter<'_>, a: [f32; 3], b: [f32; 3], n: [f32; 3], t: f32) {
    let off = n.map(|c| c * t * 0.45);
    shapes::bar(
        p,
        std::array::from_fn(|k| a[k] + off[k]),
        std::array::from_fn(|k| b[k] + off[k]),
        t,
    );
}

/// The unit normal of the slope through `a`, `b`, `c`, turned up.
fn up_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let n = unit(cross(sub(b, a), sub(c, a)));
    if n[1] < 0.0 { n.map(|v| -v) } else { n }
}

fn lerp(a: [f32; 3], b: [f32; 3], f: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
}

/// Courses of a slope whose eave runs `e0`–`e1` and whose top runs `r0`–`r1` (equal for a
/// triangle), about `spacing` apart.
fn slope_courses(p: &mut Painter<'_>, e: [[f32; 3]; 2], r: [[f32; 3]; 2], spacing: f32, t: f32) {
    let n = up_normal(e[0], e[1], r[1]);
    let n = if dot(n, n) < 0.5 {
        up_normal(e[0], r[0], r[1])
    } else {
        n
    };
    let rise = len(sub(lerp(r[0], r[1], 0.5), lerp(e[0], e[1], 0.5)));
    let count = (rise / spacing).floor().clamp(1.0, 24.0) as usize;
    for i in 0..count {
        // The top course stops short of the ridge, where the game often puts the owner's colour.
        let f = (0.15 + i as f32 * 0.88) / count as f32;
        let (a, b) = (lerp(e[0], r[0], f), lerp(e[1], r[1], f));
        if len(sub(b, a)) > t * 2.0 {
            course(p, a, b, n, t);
        }
    }
}

/// Courses on a gable roof (the kit's `gable_roof` geometry).
fn gable_courses(part: &PartSpec, p: &mut Painter<'_>) {
    let (w, d) = (size(part, "w", 2.0), size(part, "d", 2.0));
    let pitch = knob(part, "pitch", 35.0).clamp(5.0, 75.0).to_radians();
    let over = knob(part, "overhang", 0.15).max(0.0);
    let thick = size(part, "t", 0.08);
    let tan = pitch.tan();
    let ridge = d / 2.0 * tan;
    let lift = thick / pitch.cos();
    let ex = w / 2.0 + over;
    let eave_y = -over * tan;
    let spacing = (part.material.scale * 0.9).clamp(0.1, 0.3);
    let t = (spacing * 0.16).clamp(0.014, 0.03);
    for s in [1.0_f32, -1.0] {
        let eave_z = s * (d / 2.0 + over);
        let e = [[-ex, eave_y + lift, eave_z], [ex, eave_y + lift, eave_z]];
        let r = [[-ex, ridge + lift, 0.0], [ex, ridge + lift, 0.0]];
        slope_courses(p, e, r, spacing, t);
    }
}

/// Courses on the four slopes of a hip roof and caps along its hips (the kit's `hip_roof`
/// geometry); the ridge keeps the game's look.
fn hip_courses(part: &PartSpec, p: &mut Painter<'_>) {
    let (w, d) = (size(part, "w", 2.0), size(part, "d", 2.0));
    let pitch = knob(part, "pitch", 30.0).clamp(5.0, 75.0).to_radians();
    let over = knob(part, "overhang", 0.15).max(0.0);
    let tan = pitch.tan();
    let (hw, hd) = (w / 2.0 + over, d / 2.0 + over);
    let eave = -over * tan;
    let top = eave + hw.min(hd) * tan;
    let [a, b, c, dd] = [
        [-hw, eave, -hd],
        [hw, eave, -hd],
        [hw, eave, hd],
        [-hw, eave, hd],
    ];
    let spacing = (part.material.scale * 0.9).clamp(0.1, 0.3);
    let t = (spacing * 0.16).clamp(0.014, 0.03);
    let (r1, r2) = if hw >= hd {
        let rx = hw - hd;
        ([-rx, top, 0.0], [rx, top, 0.0])
    } else {
        let rz = hd - hw;
        ([0.0, top, -rz], [0.0, top, rz])
    };
    if hw >= hd {
        slope_courses(p, [dd, c], [r1, r2], spacing, t);
        slope_courses(p, [b, a], [r2, r1], spacing, t);
        slope_courses(p, [c, b], [r2, r2], spacing, t);
        slope_courses(p, [a, dd], [r1, r1], spacing, t);
    } else {
        slope_courses(p, [c, b], [r2, r1], spacing, t);
        slope_courses(p, [a, dd], [r1, r2], spacing, t);
        slope_courses(p, [dd, c], [r2, r2], spacing, t);
        slope_courses(p, [b, a], [r1, r1], spacing, t);
    }
    let cap = t * 1.6;
    let lift = |v: [f32; 3]| [v[0], v[1] + cap * 0.3, v[2]];
    for (from, to) in [(a, r1), (dd, r1), (b, r2), (c, r2)] {
        if len(sub(to, from)) > 1e-3 {
            shapes::bar(p, lift(from), lift(to), cap);
        }
    }
}

// ── Extra pieces of single models ──────────────────────────────────────────────────────────

/// A strap over the chest from the right shoulder to the left hip and down the back, with
/// powder charges hanging from it (a musketeer's bandolier). Figure units.
pub fn bandolier(_: &PartSpec, p: &mut Painter<'_>) {
    let front = [
        [-0.13, 0.742, 0.06],
        [-0.1, 0.71, 0.094],
        [-0.03, 0.635, 0.117],
        [0.06, 0.55, 0.112],
        [0.13, 0.47, 0.108],
    ];
    let back = [
        [-0.13, 0.742, 0.06],
        [-0.12, 0.745, -0.04],
        [-0.08, 0.68, -0.1],
        [0.04, 0.57, -0.108],
        [0.13, 0.47, -0.104],
    ];
    for path in [front, back] {
        for pair in path.windows(2) {
            shapes::bar(p, pair[0], pair[1], 0.022);
        }
    }
    let wood = of(TIMBER, [0.42, 0.3, 0.18], 0.05);
    let cap = of(PLAIN, [0.12, 0.1, 0.08], 1.0);
    for f in [0.2_f32, 0.42, 0.64, 0.86] {
        let i = (f * 4.0).floor() as usize;
        let local = f * 4.0 - i as f32;
        let at = lerp(front[i.min(3)], front[(i + 1).min(4)], local);
        let top = [at[0], at[1] - 0.008, at[2] + 0.018];
        p.surface = cap;
        shapes::rod(p, top, [top[0], top[1] - 0.012, top[2]], 0.011, 8);
        p.surface = wood;
        shapes::rod(
            p,
            [top[0], top[1] - 0.012, top[2]],
            [top[0], top[1] - 0.05, top[2]],
            0.012,
            8,
        );
    }
}

/// Two pack straps over the shoulders, front and back (a rifleman's webbing). Figure units.
pub fn webbing(_: &PartSpec, p: &mut Painter<'_>) {
    for s in [-1.0_f32, 1.0] {
        let path = [
            [s * 0.085, 0.47, 0.112],
            [s * 0.09, 0.56, 0.11],
            [s * 0.088, 0.66, 0.112],
            [s * 0.085, 0.735, 0.08],
            [s * 0.085, 0.752, 0.0],
            [s * 0.085, 0.735, -0.075],
            [s * 0.088, 0.66, -0.106],
        ];
        for pair in path.windows(2) {
            shapes::bar(p, pair[0], pair[1], 0.02);
        }
    }
}

/// A well's head: a stone rim, two posts, the windlass with its rope and a bucket. In the
/// part's frame, the well's foot at the origin.
pub fn well_head(part: &PartSpec, p: &mut Painter<'_>) {
    let r = size(part, "w", 0.55) / 2.0;
    let h = size(part, "h", 0.32);
    let stone = p.surface;
    shapes::loft(
        p,
        &[
            Ring::new(h - 0.01, r + 0.015, r + 0.015),
            Ring::new(h + 0.04, r + 0.02, r + 0.02),
            Ring::new(h + 0.05, r - 0.035, r - 0.035),
        ],
        24,
        (false, false),
    );
    p.surface = of(TIMBER, [0.38, 0.27, 0.16], 0.08);
    for s in [-1.0_f32, 1.0] {
        shapes::bevel_box(
            p,
            [s * (r - 0.02), h, 0.0],
            [0.06, 0.5, 0.06],
            0.008,
            0.9,
            false,
        );
    }
    shapes::rod(
        p,
        [-(r - 0.02), h + 0.44, 0.0],
        [r - 0.02, h + 0.44, 0.0],
        0.03,
        10,
    );
    shapes::bar(
        p,
        [r + 0.01, h + 0.44, 0.0],
        [r + 0.01, h + 0.36, 0.05],
        0.018,
    );
    p.surface = of(PLAIN, [0.55, 0.48, 0.36], 1.0);
    shapes::rod(p, [0.0, h + 0.41, 0.0], [0.0, h + 0.2, 0.0], 0.006, 5);
    p.surface = of(TIMBER, [0.3, 0.21, 0.13], 0.06);
    shapes::loft(
        p,
        &[
            Ring::new(h + 0.1, 0.045, 0.045),
            Ring::new(h + 0.2, 0.055, 0.055),
        ],
        12,
        (true, false),
    );
    p.surface = stone;
}

/// Beam ends under the eaves along the front and back of a block (`w`, `d`, `h` knobs): the
/// ends of the roof's joists.
pub fn beam_ends(part: &PartSpec, p: &mut Painter<'_>) {
    let (w, d, h) = (
        size(part, "w", 1.0),
        size(part, "d", 1.0),
        size(part, "h", 1.0),
    );
    let count = (w / 0.32).floor().max(2.0) as usize;
    for s in [1.0_f32, -1.0] {
        for i in 0..count {
            let x = ((i as f32 + 0.5) / count as f32 - 0.5) * (w - 0.2);
            shapes::bevel_box(
                p,
                [x, h - 0.16, s * (d / 2.0 + 0.035)],
                [0.075, 0.075, 0.1],
                0.01,
                1.0,
                true,
            );
        }
    }
}

/// A ring of `count` rivets of radius `size` round the axis at radius `r`, height 0 of the
/// part's frame (an extra part placed at the ring's height).
pub fn rivet_ring(part: &PartSpec, p: &mut Painter<'_>) {
    let r = knob(part, "r", 0.4);
    let count = knob(part, "count", 24.0).round().clamp(3.0, 64.0) as usize;
    let s = knob(part, "size", 0.018);
    for i in 0..count {
        let a = (i as f32 + 0.5) / count as f32 * TAU;
        shapes::ellipsoid(
            p,
            [r * a.cos(), 0.0, r * a.sin()],
            [s, s, s],
            (0.0, FRAC_PI_2),
            1,
            4,
        );
    }
}

/// Rows of rivets on a plate: along x at the heights `y0` and `y1`, `count` each, on its front
/// face at `z`, within `w` (an extra part attached to the plate, in the plate's frame).
pub fn rivet_rows(part: &PartSpec, p: &mut Painter<'_>) {
    let w = size(part, "w", 0.8);
    let z = knob(part, "front", 0.0);
    let count = knob(part, "count", 10.0).round().clamp(1.0, 48.0) as usize;
    let s = knob(part, "size", 0.016);
    for y in [knob(part, "y0", 0.05), knob(part, "y1", 0.5)] {
        for i in 0..count {
            let x = ((i as f32 + 0.5) / count as f32 - 0.5) * w;
            shapes::ellipsoid(p, [x, y, z], [s, s, s * 0.8], (0.0, FRAC_PI_2), 1, 4);
        }
    }
}

/// Rows of rivets along both long edges of a deck, `count` each, `x` out, from `z0` to `z1`
/// (in the deck's frame, `y` its top).
pub fn rivet_edges(part: &PartSpec, p: &mut Painter<'_>) {
    let (x, top) = (knob(part, "edge", 0.45), knob(part, "top", 0.1));
    let (z0, z1) = (knob(part, "z0", -0.8), knob(part, "z1", 0.8));
    let count = knob(part, "count", 16.0).round().clamp(2.0, 48.0) as usize;
    let s = knob(part, "size", 0.016);
    for side in [-1.0_f32, 1.0] {
        for i in 0..count {
            let z = z0 + (z1 - z0) * i as f32 / (count - 1) as f32;
            shapes::ellipsoid(
                p,
                [side * x, top, z],
                [s, s * 0.8, s],
                (0.0, FRAC_PI_2),
                1,
                4,
            );
        }
    }
}

/// A round hatch with its hinge and a periscope block before it, on a deck at height 0.
pub fn hatch(part: &PartSpec, p: &mut Painter<'_>) {
    let r = size(part, "w", 0.22) / 2.0;
    shapes::loft(
        p,
        &[
            Ring::new(0.0, r + 0.01, r + 0.01),
            Ring::new(0.02, r, r),
            Ring::new(0.03, r * 0.85, r * 0.85),
        ],
        20,
        (false, true),
    );
    shapes::bar(
        p,
        [-r * 0.6, 0.025, -r - 0.015],
        [r * 0.6, 0.025, -r - 0.015],
        0.03,
    );
    shapes::bar(p, [-r * 0.4, 0.035, 0.0], [r * 0.4, 0.035, 0.0], 0.015);
    shapes::bevel_box(
        p,
        [0.0, 0.0, r + 0.07],
        [0.12, 0.05, 0.05],
        0.008,
        0.85,
        false,
    );
    p.surface = of(PLAIN, [0.18, 0.24, 0.3], 1.0);
    shapes::bar(
        p,
        [-0.045, 0.03, r + 0.096],
        [0.045, 0.03, r + 0.096],
        0.022,
    );
}

/// Two headlights in their guards on the front of a deck (`spread`: half the spacing, `front`:
/// how far forward), standing on height 0.
pub fn headlights(part: &PartSpec, p: &mut Painter<'_>) {
    let (x, z) = (knob(part, "spread", 0.6), knob(part, "front", 1.0));
    let body = p.surface;
    for s in [-1.0_f32, 1.0] {
        let c = [s * x, 0.055, z];
        p.surface = body;
        shapes::rod(p, [c[0], c[1], c[2] - 0.06], [c[0], c[1], c[2]], 0.04, 12);
        p.surface = of(PLAIN, [0.92, 0.9, 0.78], 1.0);
        shapes::rod(p, [c[0], c[1], c[2]], [c[0], c[1], c[2] + 0.006], 0.032, 12);
        p.surface = body;
        shapes::bar(
            p,
            [c[0] - 0.05, 0.0, c[2] - 0.03],
            [c[0] - 0.05, 0.11, c[2] + 0.02],
            0.012,
        );
        shapes::bar(
            p,
            [c[0] + 0.05, 0.0, c[2] - 0.03],
            [c[0] + 0.05, 0.11, c[2] + 0.02],
            0.012,
        );
    }
}

/// Two tow hooks on the front of the hull (`spread`: half their spacing, `front`, `low`: their
/// height).
pub fn tow_hooks(part: &PartSpec, p: &mut Painter<'_>) {
    let (x, z, y) = (
        knob(part, "spread", 0.3),
        knob(part, "front", 0.9),
        knob(part, "low", 0.12),
    );
    for s in [-1.0_f32, 1.0] {
        let c = [s * x, y, z];
        shapes::bar(
            p,
            [c[0] - 0.035, c[1], c[2]],
            [c[0] - 0.035, c[1], c[2] + 0.05],
            0.02,
        );
        shapes::bar(
            p,
            [c[0] + 0.035, c[1], c[2]],
            [c[0] + 0.035, c[1], c[2] + 0.05],
            0.02,
        );
        shapes::bar(
            p,
            [c[0] - 0.045, c[1], c[2] + 0.05],
            [c[0] + 0.045, c[1], c[2] + 0.05],
            0.02,
        );
    }
}

/// Banks of three smoke dischargers on both cheeks of a turret (`side` out, `up`, `fore`),
/// angled up and out.
pub fn dischargers(part: &PartSpec, p: &mut Painter<'_>) {
    let (x, y, z) = (
        knob(part, "side", 0.4),
        knob(part, "up", 0.18),
        knob(part, "fore", 0.2),
    );
    for s in [-1.0_f32, 1.0] {
        shapes::bevel_box(
            p,
            [s * x, y - 0.03, z],
            [0.05, 0.03, 0.16],
            0.006,
            1.0,
            true,
        );
        for i in 0..3 {
            let base = [s * (x + 0.005), y, z - 0.05 + i as f32 * 0.05];
            let tip = [base[0] + s * 0.05, base[1] + 0.07, base[2] + 0.025];
            shapes::rod(p, base, tip, 0.019, 10);
        }
    }
}

/// Slats of an engine grille across a deck `w` wide and `d` deep, its top at `top`.
pub fn grille(part: &PartSpec, p: &mut Painter<'_>) {
    let (w, d, top) = (
        size(part, "w", 0.6),
        size(part, "d", 0.4),
        knob(part, "top", 0.03),
    );
    let count = (d / 0.06).floor().max(2.0) as usize;
    for i in 0..count {
        let z = ((i as f32 + 0.5) / count as f32 - 0.5) * d;
        shapes::bar(
            p,
            [-w / 2.0, top + 0.008, z],
            [w / 2.0, top + 0.008, z],
            0.018,
        );
    }
    shapes::bar(
        p,
        [-w / 2.0, top + 0.012, -d / 2.0],
        [-w / 2.0, top + 0.012, d / 2.0],
        0.024,
    );
    shapes::bar(
        p,
        [w / 2.0, top + 0.012, -d / 2.0],
        [w / 2.0, top + 0.012, d / 2.0],
        0.024,
    );
}

/// The marks and hands of a clock face of diameter `w` facing +z (a shield-shaped dial).
pub fn clock_marks(part: &PartSpec, p: &mut Painter<'_>) {
    let r = size(part, "w", 0.56) / 2.0;
    let z = size(part, "t", 0.03) / 2.0 + 0.006;
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let (s, c) = a.sin_cos();
        let (inner, outer) = (if i % 3 == 0 { 0.68 } else { 0.76 }, 0.86);
        shapes::bar(
            p,
            [s * r * inner, c * r * inner, z],
            [s * r * outer, c * r * outer, z],
            0.018,
        );
    }
    for (angle, length, t) in [(-60.0_f32, 0.48, 0.026), (60.0, 0.72, 0.018)] {
        let (s, c) = angle.to_radians().sin_cos();
        shapes::bar(
            p,
            [0.0, 0.0, z + 0.004],
            [s * r * length, c * r * length, z + 0.004],
            t,
        );
    }
}

/// A street lamp: an iron post `h` high with a lantern.
pub fn lamp_post(part: &PartSpec, p: &mut Painter<'_>) {
    let h = size(part, "h", 1.1);
    let iron = p.surface;
    shapes::loft(
        p,
        &[
            Ring::new(0.0, 0.05, 0.05),
            Ring::new(0.08, 0.045, 0.045),
            Ring::new(0.1, 0.025, 0.025),
            Ring::new(h - 0.12, 0.02, 0.02),
            Ring::new(h - 0.1, 0.035, 0.035),
        ],
        10,
        (false, true),
    );
    p.surface = of(PLAIN, [0.95, 0.86, 0.6], 1.0);
    shapes::loft(
        p,
        &[
            Ring::new(h - 0.1, 0.035, 0.035),
            Ring::new(h + 0.02, 0.055, 0.055),
        ],
        8,
        (false, false),
    );
    p.surface = iron;
    shapes::loft(
        p,
        &[
            Ring::new(h + 0.02, 0.07, 0.07),
            Ring::new(h + 0.09, 0.012, 0.012),
        ],
        8,
        (true, false),
    );
}
