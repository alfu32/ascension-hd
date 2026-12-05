// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD figure (HD-4): the kit's standing person with round limbs, a shaped torso and hips, a
//! belt with its buckle, hands, shoes or boots, and a head with a face, ears and hair. It keeps
//! the kit's proportions (the same height, width and reach, within the kit figure's box) and
//! moves with the kit's own joints: the body from the hips, both legs and both arms.

use std::f32::consts::FRAC_PI_2;

use rom_app::rom_render::kit::{Painter, Place, Surface};
use rom_app::rom_render::models::PartSpec;
use rom_app::rom_render::rig::{Motion, Rig};

use super::shapes::{self, Ring};

/// Program ids of the material library.
const TIMBER: u8 = 12;
const METAL: u8 = 15;
const CLOTH: u8 = 16;

/// What the HD figure wears beyond the kit's tunic, legs and shoes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigureLook {
    /// Boots to this height (figure units) in this colour; `None`: low shoes in the hair colour.
    pub boots: Option<([f32; 3], f32)>,
    /// Sleeves down to the wrist (in the tunic), else bare forearms.
    pub long_sleeves: bool,
    /// Knee pads in this colour.
    pub knee_pads: Option<[f32; 3]>,
    /// Gloves in this colour.
    pub gloves: Option<[f32; 3]>,
    /// Cloth wrapped round the shins (puttees) in this colour.
    pub wraps: Option<[f32; 3]>,
    /// The belt's colour (the kit's leather by default).
    pub belt: [f32; 3],
}

impl Default for FigureLook {
    fn default() -> Self {
        FigureLook {
            boots: None,
            long_sleeves: false,
            knee_pads: None,
            gloves: None,
            wraps: None,
            belt: [0.32, 0.22, 0.12],
        }
    }
}

/// The joints the kit gave one figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureJoints {
    /// The body (hips up).
    pub body: u8,
    /// The right and left legs.
    pub legs: [u8; 2],
    /// The right and left arms.
    pub arms: [u8; 2],
}

impl FigureJoints {
    /// The joints of the figure whose joints start at `first` in `rig`, its body `body`.
    pub fn find(rig: &Rig, first: usize, body: u8) -> FigureJoints {
        let mut out = FigureJoints {
            body,
            legs: [body; 2],
            arms: [body; 2],
        };
        for (i, joint) in rig.joints.iter().enumerate().skip(first) {
            let Ok(i) = u8::try_from(i) else { break };
            match joint.motion {
                Motion::Body(_) => out.body = i,
                Motion::Leg(_, side) if side < 2 => out.legs[side] = i,
                Motion::Arm(_, side) if side < 2 => out.arms[side] = i,
                _ => {}
            }
        }
        out
    }
}

/// Whether the HD figure can stand in for the kit's figure `part`: a standing figure in a short
/// tunic (robes and riders keep the kit's).
pub fn suits(part: &PartSpec) -> bool {
    let k = |key: &str| part.knobs.get(key).copied().unwrap_or(0.0);
    k("robe") <= 0.5 && k("seat") <= 0.5
}

fn plain(colour: [f32; 3]) -> Surface {
    Surface::plain(colour)
}

fn of(program: u8, colour: [f32; 3], scale: f32) -> Surface {
    Surface {
        colour,
        alt: colour.map(|c| c * 0.62),
        program,
        team: false,
        scale,
    }
}

/// Paints the HD figure of `part` with `p` at the part's place, its tunic `p.surface`, moving
/// with `joints`.
pub fn paint(part: &PartSpec, look: &FigureLook, joints: FigureJoints, p: &mut Painter<'_>) {
    let knob = |k: &str, d: f32| part.knobs.get(k).copied().filter(|v| *v > 0.0).unwrap_or(d);
    let colour = |k: &str, d: [f32; 3]| part.colours.get(k).copied().unwrap_or(d);
    let h = knob("h", 1.0);
    let b = knob("build", 1.0);
    let tunic = p.surface;
    let skin_c = colour("skin", [0.78, 0.58, 0.42]);
    let skin = plain(skin_c);
    let hair = plain(colour("hair", [0.18, 0.12, 0.08]));
    let legs = plain(colour("legs", skin_c));
    let belt = of(TIMBER, look.belt, 0.05);
    let shoes = match look.boots {
        Some((c, _)) => of(CLOTH, c, 0.08),
        None => hair,
    };
    let at = p.place;
    p.place = at.then(&Place {
        scale: h,
        ..Place::IDENTITY
    });

    // Legs and feet, right (−x) then left.
    for (side, s) in [(0, -1.0_f32), (1, 1.0)] {
        let x = s * 0.06 * b;
        p.joint = joints.legs[side];
        p.surface = legs;
        let leg = [
            Ring::new(0.42, 0.056 * b, 0.064),
            Ring::new(0.33, 0.053 * b, 0.06),
            Ring::new(0.235, 0.042 * b, 0.046).at(0.0, 0.005),
            Ring::new(0.165, 0.043 * b, 0.048).at(0.0, -0.005),
            Ring::new(0.09, 0.032 * b, 0.035),
            Ring::new(0.05, 0.03 * b, 0.033),
        ]
        .map(|r| r.at(x, 0.0));
        shapes::loft(p, &leg, 6, (false, false));
        if let Some(c) = look.wraps {
            p.surface = of(CLOTH, c, 0.04);
            let wrap: Vec<Ring> = (0..7)
                .map(|i| {
                    let y = 0.06 + i as f32 * 0.024;
                    let bulge = if i % 2 == 0 { 0.004 } else { 0.007 };
                    let t = (y - 0.05) / 0.12;
                    Ring::new(
                        y,
                        (0.031 + 0.012 * t.min(1.0)) * b + bulge,
                        0.034 + 0.014 * t.min(1.0) + bulge,
                    )
                    .at(x, -0.004 * t.min(1.0))
                })
                .collect();
            shapes::loft(p, &wrap, 6, (false, false));
        }
        if let Some(c) = look.knee_pads {
            p.surface = of(CLOTH, c, 0.05);
            shapes::ellipsoid(
                p,
                [x, 0.24, 0.036],
                [0.036 * b, 0.042, 0.024],
                (-FRAC_PI_2, FRAC_PI_2),
                3,
                6,
            );
        }
        p.surface = shoes;
        let mut shoe = vec![
            Ring::new(0.0, 0.05 * b, 0.08).at(x, 0.022),
            Ring::new(0.035, 0.052 * b, 0.082).at(x, 0.022),
            Ring::new(0.06, 0.042 * b, 0.058).at(x, 0.012),
        ];
        match look.boots {
            Some((_, top)) => {
                shoe.push(Ring::new(0.09, 0.037 * b, 0.041).at(x, 0.002));
                shoe.push(Ring::new(top - 0.02, 0.047 * b, 0.052).at(x, -0.004));
                shoe.push(Ring::new(top, 0.05 * b, 0.055).at(x, -0.004));
                shoe.push(Ring::new(top, 0.042 * b, 0.047).at(x, -0.004));
            }
            None => shoe.push(Ring::new(0.075, 0.033 * b, 0.037).at(x, 0.0)),
        }
        shapes::loft(p, &shoe, 6, (false, true));
    }

    // Hips and torso, the belt and its buckle.
    p.joint = joints.body;
    p.surface = tunic;
    let body = [
        Ring::new(0.30, 0.178 * b, 0.118),
        Ring::new(0.36, 0.168 * b, 0.114),
        Ring::new(0.44, 0.155 * b, 0.106),
        Ring::new(0.50, 0.148 * b, 0.1),
        Ring::new(0.56, 0.152 * b, 0.104),
        Ring::new(0.63, 0.162 * b, 0.109),
        Ring::new(0.70, 0.164 * b, 0.103),
        Ring::new(0.745, 0.138 * b, 0.084),
        Ring::new(0.772, 0.07 * b, 0.052),
    ];
    shapes::loft(p, &body, 10, (true, true));
    p.surface = belt;
    let girth = [
        Ring::new(0.462, 0.158 * b, 0.109),
        Ring::new(0.468, 0.161 * b, 0.112),
        Ring::new(0.508, 0.159 * b, 0.11),
        Ring::new(0.514, 0.153 * b, 0.105),
    ];
    shapes::loft(p, &girth, 8, (false, false));
    p.surface = of(METAL, [0.72, 0.6, 0.32], 0.1);
    shapes::bevel_box(
        p,
        [0.0, 0.47, 0.108],
        [0.042, 0.036, 0.012],
        0.004,
        1.0,
        false,
    );

    // Arms: shoulder, sleeve, forearm and hand.
    for (side, s) in [(0, -1.0_f32), (1, 1.0)] {
        let x = s * 0.205 * b;
        p.joint = joints.arms[side];
        p.surface = tunic;
        shapes::ellipsoid(
            p,
            [x, 0.725, 0.0],
            [0.042 * b, 0.046, 0.05],
            (-FRAC_PI_2, FRAC_PI_2),
            3,
            6,
        );
        let upper = [
            Ring::new(0.735, 0.04 * b, 0.047),
            Ring::new(0.66, 0.038 * b, 0.044),
            Ring::new(0.585, 0.034 * b, 0.04).at(0.0, 0.004),
        ]
        .map(|r| r.at(x, 0.0));
        shapes::loft(p, &upper, 6, (false, false));
        let fore = [
            Ring::new(0.585, 0.033 * b, 0.039).at(0.0, 0.004),
            Ring::new(0.505, 0.032 * b, 0.036).at(0.0, 0.01),
            Ring::new(0.458, 0.026 * b, 0.029).at(0.0, 0.015),
        ]
        .map(|r| r.at(x, 0.0));
        if look.long_sleeves {
            shapes::loft(p, &fore, 6, (false, false));
            let cuff = [
                Ring::new(0.456, 0.031 * b, 0.034).at(x, 0.015),
                Ring::new(0.482, 0.033 * b, 0.036).at(x, 0.014),
            ];
            shapes::loft(p, &cuff, 6, (true, false));
        } else {
            // A rolled sleeve over the elbow, then the bare forearm.
            let roll = [
                Ring::new(0.588, 0.037 * b, 0.043).at(x, 0.004),
                Ring::new(0.604, 0.039 * b, 0.045).at(x, 0.003),
                Ring::new(0.62, 0.037 * b, 0.043).at(x, 0.002),
            ];
            shapes::loft(p, &roll, 6, (true, false));
            p.surface = skin;
            shapes::loft(p, &fore, 6, (false, false));
        }
        p.surface = look.gloves.map_or(skin, plain);
        shapes::ellipsoid(
            p,
            [x, 0.428, 0.018],
            [0.026 * b, 0.04, 0.032],
            (-FRAC_PI_2, FRAC_PI_2),
            3,
            6,
        );
        shapes::ellipsoid(
            p,
            [x - s * 0.016 * b, 0.44, 0.038],
            [0.011, 0.02, 0.011],
            (-FRAC_PI_2, FRAC_PI_2),
            2,
            4,
        );
    }

    // Neck and head.
    p.joint = joints.body;
    p.surface = skin;
    let neck = [Ring::new(0.74, 0.037, 0.035), Ring::new(0.81, 0.033, 0.031)];
    shapes::loft(p, &neck, 6, (false, false));
    shapes::ellipsoid(
        p,
        [0.0, 0.87, 0.004],
        [0.088, 0.104, 0.096],
        (-FRAC_PI_2, FRAC_PI_2),
        5,
        10,
    );
    // The nose: a small wedge on the face.
    let (tip, bridge) = ([0.0, 0.856, 0.116], [0.0, 0.895, 0.098]);
    let (left, right) = ([0.017, 0.848, 0.095], [-0.017, 0.848, 0.095]);
    p.face(&[bridge, left, tip], [1.0, 0.0, 1.0]);
    p.face(&[bridge, tip, right], [-1.0, 0.0, 1.0]);
    p.face(&[left, right, tip], [0.0, -1.0, 0.3]);
    for s in [-1.0_f32, 1.0] {
        shapes::ellipsoid(
            p,
            [s * 0.087, 0.866, -0.004],
            [0.012, 0.024, 0.016],
            (-FRAC_PI_2, FRAC_PI_2),
            2,
            4,
        );
    }
    p.surface = plain([0.07, 0.06, 0.055]);
    for s in [-1.0_f32, 1.0] {
        shapes::ellipsoid(
            p,
            [s * 0.032, 0.889, 0.086],
            [0.012, 0.008, 0.007],
            (-FRAC_PI_2, FRAC_PI_2),
            2,
            4,
        );
    }
    p.surface = hair;
    shapes::ellipsoid(
        p,
        [0.0, 0.878, -0.012],
        [0.094, 0.107, 0.1],
        (0.12, FRAC_PI_2),
        2,
        10,
    );
    // Brows.
    for s in [-1.0_f32, 1.0] {
        shapes::bar(
            p,
            [s * 0.016, 0.904, 0.094],
            [s * 0.05, 0.902, 0.087],
            0.009,
        );
    }
    p.surface = tunic;
    p.joint = joints.body;
    p.place = at;
}

#[cfg(test)]
mod tests {
    use super::*;
    use rom_app::rom_render::models::{ModelMesh, Shape};
    use rom_app::rom_render::{MaterialLook, Program};

    fn cloth() -> MaterialLook {
        MaterialLook {
            program: Program::Cloth,
            colour: [0.6, 0.5, 0.4],
            colour_alt: [0.5, 0.4, 0.3],
            scale: 0.4,
        }
    }

    #[test]
    fn the_figure_stays_inside_the_kit_figure() {
        let part = PartSpec::new("body", Shape::Figure, cloth());
        let kit = rom_app::rom_render::bake_model(&rom_app::rom_render::ModelSpec {
            parts: vec![part.clone()],
        });
        let mut mesh = ModelMesh::default();
        let joints = FigureJoints::find(&kit.rig, 1, 1);
        assert_eq!(
            joints,
            FigureJoints {
                body: 1,
                legs: [2, 3],
                arms: [4, 5]
            }
        );
        let mut p = Painter::new(&mut mesh, Place::IDENTITY, Surface::plain([0.5; 3]));
        paint(&part, &FigureLook::default(), joints, &mut p);
        let [lo, hi] = mesh.bounds();
        let [klo, khi] = kit.bounds();
        for k in [0, 2] {
            assert!(
                lo[k] >= klo[k] - 1e-4 && hi[k] <= khi[k] + 1e-4,
                "{k}: {lo:?} {hi:?} {klo:?} {khi:?}"
            );
        }
        assert!((hi[1] - khi[1]).abs() < 0.02, "{} {}", hi[1], khi[1]);
        assert!(lo[1].abs() < 1e-5);
        assert!(mesh.triangles() > 3 * kit.near.triangles());
    }
}
