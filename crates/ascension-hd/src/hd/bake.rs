// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD near version of a composed model (HD-4). Parts are placed and rigged exactly as the
//! public part kit places and rigs them (`rom_kit::models::bake_model`), so the HD geometry moves
//! with the game's own joints and pose texture; what each part paints is the kit's shape with
//! more segments, an HD shape in its place, or extra detail.
//!
//! [`compose`] then makes the model the renderer is given: its near version holds the HD
//! geometry (tag bit [`HD_BIT`]) and the community's near geometry (tag bit [`COMMUNITY_BIT`]),
//! and the edited model program cross-fades from one to the other with the camera's distance
//! before the renderer switches to the far version, which stays the community's.

use std::collections::BTreeMap;
use std::ops::Range;

use rom_app::rom_render::kit::{self, Painter, Place, Socket, Surface};
use rom_app::rom_render::models::{BakedModel, ModelLook, ModelMesh, PartSpec, Shape, bake_model};
use rom_app::rom_render::rig::{Activity, FLIGHT_PERIOD, MAX_BURST, Motion, Rig};

use super::shapes;

/// Tag bit of the HD geometry in the vertex colour's alpha (the kit's program ids fit in 5 bits).
pub const HD_BIT: u8 = 0x40;
/// Tag bit of the community geometry kept in the near version for the cross-fade.
pub const COMMUNITY_BIT: u8 = 0x20;
/// Height (tiles) below which a model is small (units, not buildings): its HD geometry shows
/// only from nearer (a figure is a few dozen pixels high at the opening view, where
/// more triangles cost time and show nothing).
pub const SMALL_SIZE: f32 = 3.0;
/// Length of the normals of a small model's near version: the model program reads its size class
/// from it (it normalises every normal before use).
pub const SMALL_NORMAL: f32 = 0.5;
/// Deepest nesting of includes followed (as the kit).
const MAX_INCLUDE_DEPTH: usize = 8;
/// Contact shade constants, as the kit's.
const GROUND_SHADE_HEIGHT: f32 = 0.45;
const GROUND_SHADE: f32 = 0.62;
const MEET_SHADE_HEIGHT: f32 = 0.25;
const MEET_SHADE: f32 = 0.8;

/// A painter of HD geometry for one part: the part's spec and a painter at its place, with its
/// surface and joint.
pub type Draw = fn(&PartSpec, &mut Painter<'_>);

/// How one part is painted in the HD version.
#[derive(Clone)]
pub enum Paint {
    /// The kit's shape with more segments, and the generic detail of its shape (frames round
    /// windows and doors, courses on roofs).
    Kit,
    /// A bevelled block in place of the kit's plain box (`w`, `d`, `h`, `taper`), edges `bevel`.
    Bevel(f32),
    /// The HD figure ([`super::figure`]) in place of the kit's, on the kit's joints.
    Figure(super::figure::FigureLook),
    /// Extra geometry painted by a function, in the part's place.
    Draw(Draw),
}

/// One part of an HD model: where and how the kit places it (its spec) and how it is painted.
#[derive(Clone)]
pub struct HdPart {
    /// The part as the kit reads it: name, shape, material, team, attach and knobs.
    pub spec: PartSpec,
    /// What it paints.
    pub paint: Paint,
}

impl HdPart {
    /// The part painted as the kit paints it, refined.
    pub fn kit(spec: PartSpec) -> HdPart {
        HdPart {
            spec,
            paint: Paint::Kit,
        }
    }
}

/// The knobs a part takes for its HD version: round shapes get more segments.
pub fn refine(part: &PartSpec) -> PartSpec {
    let mut part = part.clone();
    let knob = |k: &str, d: f32| part.knobs.get(k).copied().unwrap_or(d);
    let w = knob("w", 1.0);
    // The muzzle flashes show for a moment: they keep their shape.
    let flash = knob("flash", 0.0) > 0.0 || part.attach == "spark";
    let (default, at_least) = match part.shape {
        Shape::Cylinder | Shape::Cone => (
            10.0,
            if w > 0.3 {
                28.0
            } else if w > 0.1 {
                12.0
            } else {
                8.0
            },
        ),
        Shape::Dome => (12.0, if w > 0.3 { 28.0 } else { 12.0 }),
        Shape::Shield => (10.0, 28.0),
        Shape::Wheel | Shape::Torus | Shape::Arch => (12.0, 20.0),
        Shape::ColumnRow => (8.0, 12.0),
        Shape::Track => (4.0, 10.0),
        _ => return part,
    };
    if flash {
        return part;
    }
    let max = if part.shape == Shape::Track {
        12.0
    } else {
        48.0
    };
    let n = knob("segments", default);
    // Small parts are a few pixels across at playing distance: they gain less.
    let n = if w > 0.3 { n * 2.0 } else { n * 1.25 };
    part.knobs
        .insert("segments".into(), n.max(at_least).min(max));
    part
}

/// The HD parts of a model spec painted as the kit paints it, refined, includes followed.
pub fn kit_parts(spec: &rom_app::rom_render::models::ModelSpec) -> Vec<HdPart> {
    spec.parts.iter().map(|p| HdPart::kit(p.clone())).collect()
}

/// Where parts can attach, as the kit keeps them.
#[derive(Default)]
struct Anchors {
    parts: BTreeMap<String, (Place, u8)>,
    sockets: Vec<(String, Socket)>,
    grips: BTreeMap<String, u8>,
}

type Anchor = (Place, u8, Option<Motion>);

impl Anchors {
    fn find(&self, attach: &str) -> Option<Anchor> {
        if let Some((place, joint)) = self.parts.get(attach) {
            return Some((*place, *joint, None));
        }
        let socket = |part: Option<&str>, name: &str| {
            self.sockets
                .iter()
                .find(|(p, s)| part.is_none_or(|part| p == part) && s.name == name)
                .map(|(_, s)| (s.place, s.joint, s.grip))
        };
        match attach.split_once('.') {
            Some((part, name)) => socket(Some(part), name),
            None => socket(None, attach),
        }
    }
}

/// The HD near version being painted.
pub struct Bake {
    /// The vertices.
    pub mesh: ModelMesh,
    /// The joints, recorded as the kit records them.
    pub rig: Rig,
    /// Problems met (unknown attach targets).
    pub warnings: Vec<String>,
    /// Ranges of vertices to smooth, with their crease angle (degrees).
    smooth: Vec<(Range<usize>, f32)>,
}

impl Bake {
    fn new() -> Bake {
        Bake {
            mesh: ModelMesh::default(),
            rig: Rig::default(),
            warnings: Vec::new(),
            smooth: Vec::new(),
        }
    }

    fn joint(&mut self, parent: u8, place: &Place, motion: Motion) -> u8 {
        let mut scratch = ModelMesh::default();
        let mut painter = Painter::rigged(
            &mut scratch,
            *place,
            Surface::plain([1.0; 3]),
            &mut self.rig,
            parent,
        );
        painter.add_joint([0.0; 3], motion)
    }

    /// Bakes `parts` at `place`, moving with `joint` (the kit's `emit`, near version only).
    fn emit(&mut self, parts: &[HdPart], place: Place, depth: usize, joint: u8) {
        let mut anchors = Anchors::default();
        for hd in parts {
            let part = &hd.spec;
            let (parent, mut parent_joint, grip) = if part.attach.is_empty() {
                (place, joint, None)
            } else {
                match anchors.find(&part.attach) {
                    Some(anchor) => anchor,
                    None => {
                        self.warnings.push(format!(
                            "{}: attaches to {:?}, which is not an earlier part or socket",
                            part.name, part.attach
                        ));
                        (place, joint, None)
                    }
                }
            };
            if let Some(motion) = grip {
                parent_joint = match anchors.grips.get(&part.attach) {
                    Some(&held) => held,
                    None => {
                        let held = self.joint(parent_joint, &parent, motion);
                        anchors.grips.insert(part.attach.clone(), held);
                        held
                    }
                };
            }
            let knob = |k: &str, default: f32| part.knobs.get(k).copied().unwrap_or(default);
            let copies = knob("repeat", 1.0).round().clamp(1.0, 64.0) as usize;
            let (dx, dz) = (knob("dx", 0.0), knob("dz", 0.0));
            let lean_pitch = if part.shape.knobs().contains(&"pitch") {
                0.0
            } else {
                knob("pitch", 0.0)
            };
            let strike = knob("strike", 0.0);
            let recoil = knob("recoil", 0.0);
            let flash = knob("flash", 0.0).round().clamp(0.0, f32::from(MAX_BURST)) as u8;
            let traverse = knob("traverse", 0.0);
            let bank = knob("bank", 0.0);
            let place_of = |copy: usize| {
                parent.then(&Place {
                    yaw: knob("yaw", 0.0).to_radians(),
                    scale: if part.shape == Shape::Include {
                        knob("scale", 1.0).max(0.01)
                    } else {
                        1.0
                    },
                    at: [
                        knob("x", 0.0) + dx * copy as f32,
                        knob("y", 0.0),
                        knob("z", 0.0) + dz * copy as f32,
                    ],
                    tilt: kit::tilt(lean_pitch, knob("roll", 0.0)),
                })
            };
            let mut first_joint = parent_joint;
            for copy in 0..copies {
                let at = place_of(copy);
                let mut own = parent_joint;
                if bank != 0.0 {
                    self.rig.suggest_period(Activity::Move, FLIGHT_PERIOD);
                    self.rig.suggest_period(Activity::Attack, FLIGHT_PERIOD);
                    own = self.joint(own, &at, Motion::Fly(bank.to_radians()));
                }
                if traverse != 0.0 {
                    own = self.joint(own, &at, Motion::Traverse(traverse.to_radians()));
                }
                if strike != 0.0 {
                    self.rig.suggest_period(Activity::Attack, 2.4);
                    own = self.joint(own, &at, Motion::Strike(strike.to_radians()));
                }
                if recoil != 0.0 {
                    self.rig.suggest_period(Activity::Attack, 3.0);
                    own = self.joint(own, &at, Motion::Recoil(recoil));
                }
                if flash == 1 {
                    own = self.joint(own, &at, Motion::Flash);
                } else if flash > 1 {
                    own = self.joint(own, &at, Motion::Burst(flash));
                }
                if part.shape == Shape::Include {
                    if copy == 0 {
                        first_joint = own;
                    }
                    if let Some(inner) = &part.include
                        && depth < MAX_INCLUDE_DEPTH
                    {
                        self.emit(&kit_parts(inner), at, depth + 1, own);
                    }
                    continue;
                }
                let tint = part.colours.get("tint").copied().unwrap_or([1.0; 3]);
                let surface = Surface {
                    colour: std::array::from_fn(|k| part.material.colour[k] * tint[k]),
                    alt: std::array::from_fn(|k| part.material.colour_alt[k] * tint[k]),
                    program: part.material.program.id() as u8,
                    team: part.team,
                    scale: part.material.scale,
                };
                let start = self.mesh.positions.len();
                let (sockets, main, crease, meet) = self.paint(hd, at, surface, own);
                if copy == 0 {
                    first_joint = main;
                }
                for socket in sockets {
                    anchors.sockets.push((
                        part.name.clone(),
                        Socket {
                            place: at.then(&socket.place),
                            ..socket
                        },
                    ));
                }
                let end = self.mesh.positions.len();
                shade_contact(&mut self.mesh, start, meet);
                if crease > 0.0 {
                    self.smooth.push((start..end, crease));
                }
            }
            anchors
                .parts
                .insert(part.name.clone(), (place_of(0), first_joint));
        }
    }

    /// Paints one copy of `hd` at `at`: its sockets, the joint attached parts follow, the crease
    /// angle its normals are smoothed with (0: none) and whether it is shaded where it meets
    /// another part.
    fn paint(
        &mut self,
        hd: &HdPart,
        at: Place,
        surface: Surface,
        own: u8,
    ) -> (Vec<Socket>, u8, f32, bool) {
        let part = &hd.spec;
        match &hd.paint {
            Paint::Kit => {
                let refined = refine(part);
                let mut p = Painter::rigged(&mut self.mesh, at, surface, &mut self.rig, own);
                let sockets = kit::paint(&refined, &mut p, true);
                let main = p.joint;
                p.joint = own;
                super::detail::adorn(&refined, &mut p);
                let crease = match part.shape {
                    Shape::Cylinder
                    | Shape::Cone
                    | Shape::Dome
                    | Shape::Shield
                    | Shape::Wheel
                    | Shape::Torus
                    | Shape::ColumnRow
                    | Shape::Track
                    | Shape::Hull
                    | Shape::Bow => 50.0,
                    _ => 0.0,
                };
                (sockets, main, crease, true)
            }
            Paint::Bevel(bevel) => {
                let k = |key: &str, d: f32| part.knobs.get(key).copied().unwrap_or(d);
                let top = 1.0 - k("taper", 0.0).clamp(-0.95, 0.95);
                let mut p = Painter::rigged(&mut self.mesh, at, surface, &mut self.rig, own);
                shapes::bevel_box(
                    &mut p,
                    [0.0; 3],
                    [k("w", 1.0), k("h", 1.0), k("d", 1.0)],
                    *bevel,
                    top,
                    false,
                );
                (Vec::new(), own, 0.0, true)
            }
            Paint::Figure(_) if !super::figure::suits(part) => {
                let mut p = Painter::rigged(&mut self.mesh, at, surface, &mut self.rig, own);
                let sockets = kit::paint(part, &mut p, true);
                (sockets, p.joint, 0.0, true)
            }
            Paint::Figure(look) => {
                // The kit's figure records the joints and sockets; its geometry is dropped.
                let mut scratch = ModelMesh::default();
                let first = self.rig.joints.len();
                let mut p = Painter::rigged(&mut scratch, at, surface, &mut self.rig, own);
                let sockets = kit::paint(part, &mut p, true);
                let main = p.joint;
                let joints = super::figure::FigureJoints::find(&self.rig, first, main);
                let mut p = Painter::new(&mut self.mesh, at, surface);
                super::figure::paint(part, look, joints, &mut p);
                (sockets, main, 60.0, false)
            }
            Paint::Draw(draw) => {
                let mut p = Painter::rigged(&mut self.mesh, at, surface, &mut self.rig, own);
                draw(part, &mut p);
                (Vec::new(), own, 55.0, false)
            }
        }
    }
}

/// Bakes the HD near version of `parts`: its vertices (smoothed, shared where they are the
/// same) and its rig.
pub fn bake_near(parts: &[HdPart]) -> Bake {
    let mut bake = Bake::new();
    bake.emit(parts, Place::IDENTITY, 0, 0);
    for (range, crease) in std::mem::take(&mut bake.smooth) {
        shapes::smooth(&mut bake.mesh, range, crease);
    }
    shapes::weld(&mut bake.mesh, 0);
    bake
}

/// Darkens the vertices from `start` on near the ground and, when `meet`, near the base of
/// their part where it stands on another (the kit's contact shade).
fn shade_contact(mesh: &mut ModelMesh, start: usize, meet: bool) {
    let positions = &mesh.positions[start..];
    let Some(base) = positions.iter().map(|p| p[1]).reduce(f32::min) else {
        return;
    };
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for (i, p) in positions.iter().enumerate() {
        let ground = GROUND_SHADE + (1.0 - GROUND_SHADE) * smooth(p[1] / GROUND_SHADE_HEIGHT);
        let on = if meet && base > 0.03 {
            MEET_SHADE + (1.0 - MEET_SHADE) * smooth((p[1] - base) / MEET_SHADE_HEIGHT)
        } else {
            1.0
        };
        let shade = ground.min(on);
        let alpha = &mut mesh.alts[start + i][3];
        *alpha = (f32::from(*alpha) * shade).round().clamp(0.0, 255.0) as u8;
    }
}

/// Why a model keeps the community's look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// The HD parts move with joints other than the game's.
    Joints,
    /// The HD geometry reaches farther across or deep than the game's, which would resize the
    /// drawn model.
    Footprint,
    /// The near version would hold more vertices than one mesh can index.
    Size,
}

/// The model the renderer draws for `look` with the HD `parts`: near, the HD geometry and the
/// community's (cross-faded by the model program; a small model's normals are
/// [`SMALL_NORMAL`] long); far, the community's.
pub fn compose(look: &ModelLook, parts: &[HdPart]) -> Result<BakedModel, Kept> {
    let community = bake_model(&look.spec);
    let hd = bake_near(parts);
    if hd.rig != community.rig {
        return Err(Kept::Joints);
    }
    let reach = |m: &ModelMesh| {
        let [lo, hi] = m.bounds();
        [0, 2].map(|k| lo[k].abs().max(hi[k].abs()))
    };
    let (own, theirs) = (reach(&hd.mesh), reach(&community.near));
    if own[0] > theirs[0] + 1e-5 || own[1] > theirs[1] + 1e-5 {
        return Err(Kept::Footprint);
    }
    let mut near = hd.mesh;
    if near.positions.len() + community.near.positions.len() > usize::from(u16::MAX) {
        return Err(Kept::Size);
    }
    for c in &mut near.colors {
        c[3] |= HD_BIT;
    }
    let offset = near.positions.len();
    let shift = near.indices.len();
    let theirs = &community.near;
    let top = theirs.bounds()[1][1];
    let small = top < SMALL_SIZE;
    near.positions.extend(&theirs.positions);
    near.normals.extend(&theirs.normals);
    near.colors.extend(
        theirs
            .colors
            .iter()
            .map(|c| [c[0], c[1], c[2], c[3] | COMMUNITY_BIT]),
    );
    near.alts.extend(&theirs.alts);
    near.scales.extend(&theirs.scales);
    near.joints.extend(&theirs.joints);
    near.indices
        .extend(theirs.indices.iter().map(|&i| i + offset as u16));
    if small {
        for n in &mut near.normals {
            *n = n.map(|v| v * SMALL_NORMAL);
        }
    }
    let placements = community
        .placements
        .iter()
        .cloned()
        .map(|mut p| {
            p.near = p.near.start + shift..p.near.end + shift;
            p
        })
        .collect();
    Ok(BakedModel {
        near,
        far: community.far,
        parts: community.parts,
        warnings: community.warnings,
        rig: community.rig,
        placements,
    })
}

/// The HD geometry of a composed model alone (tests and pictures): the vertices tagged
/// [`HD_BIT`] of its near version.
pub fn hd_only(baked: &BakedModel) -> ModelMesh {
    select(&baked.near, HD_BIT)
}

/// The community geometry kept in a composed model's near version.
pub fn community_only(baked: &BakedModel) -> ModelMesh {
    select(&baked.near, COMMUNITY_BIT)
}

fn select(mesh: &ModelMesh, bit: u8) -> ModelMesh {
    let mut out = ModelMesh::default();
    let mut map: BTreeMap<u16, u16> = BTreeMap::new();
    for tri in mesh.indices.chunks(3) {
        if tri
            .iter()
            .any(|&i| mesh.colors[usize::from(i)][3] & bit == 0)
        {
            continue;
        }
        for &i in tri {
            let j = *map.entry(i).or_insert_with(|| {
                let v = usize::from(i);
                out.positions.push(mesh.positions[v]);
                out.normals.push(mesh.normals[v]);
                out.colors.push(mesh.colors[v]);
                out.alts.push(mesh.alts[v]);
                out.scales.push(mesh.scales[v]);
                out.joints.push(mesh.joints[v]);
                (out.positions.len() - 1) as u16
            });
            out.indices.push(j);
        }
    }
    out
}
