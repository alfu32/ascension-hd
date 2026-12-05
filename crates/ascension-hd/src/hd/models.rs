// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Models and materials (HD-4), first pass.
//!
//! - **Meshes** (the `model` hook): higher-detail versions of the most visible models, by
//!   model id ([`REPLACED`]): the citizen, the main soldier of four age groups (spearman,
//!   musketeer, rifleman, assault infantry), the main tank and the city centre of the ancient and
//!   industrial ages. Each is built on the public part kit ([`super::bake`]): the same parts,
//!   placed and rigged as the game places them, with more segments, smooth round surfaces, an HD
//!   figure ([`super::figure`]) and secondary detail ([`super::detail`]). It keeps the game's
//!   footprint, height and silhouette, so players of both editions read the battlefield alike.
//! - **Levels of detail:** the near version holds the HD geometry and the community's; the
//!   model program cross-dissolves from one to the other between [`HD_NEAR`] and [`HD_FAR`]
//!   tiles from the camera ([`HD_NEAR_SMALL`] and [`HD_FAR_SMALL`] for units), before the
//!   renderer switches to the far version (the community's) at 70 tiles. No pop.
//! - **Materials** (the `shader` hook on the model program): roughness, metalness and a sun
//!   highlight by material program, for every model (`assets/shaders/model_hd.glsl`).
//! - **Terrain** (the `shader` hook on the terrain program): height-blended transitions, rock on
//!   steep ground, colour variation and fine relief (`assets/shaders/terrain_hd.glsl`).
//!
//! The hook's `WeakMaterial` is not used: a material of the extension's own is drawn without
//! the light, shadow map and eye the game sets on its model program each frame, so the HD
//! materials are an edit of that program instead, and the program keeps every uniform.
//!
//! `ASCENSION_HD_MODELS=off` keeps the community's models, materials and terrain.

use rom_app::rom_render::models::{ModelLook, ModelSpec, PartSpec, Shape};
use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread};
use rom_app::rom_render::{MaterialLook, ModelOverride, Program, ShaderSource};

use super::ShaderEdit;
use super::bake::{self, HdPart, Paint};
use super::detail;
use super::figure::FigureLook;

/// The environment variable that turns HD-4 off (`off`); anything else keeps it on.
pub const MODELS_SETTING: &str = "ASCENSION_HD_MODELS";

/// Camera distance (tiles) up to which a replaced model shows only its HD geometry (the game
/// opens a planet at 48).
pub const HD_NEAR: f32 = 52.0;
/// Camera distance (tiles) from which it shows only the community's (the renderer takes the far
/// version from 70 tiles).
pub const HD_FAR: f32 = 68.0;
/// [`HD_NEAR`] of a small model ([`bake::SMALL_SIZE`]: units).
pub const HD_NEAR_SMALL: f32 = 18.0;
/// [`HD_FAR`] of a small model.
pub const HD_FAR_SMALL: f32 = 28.0;

/// The model ids replaced by HD geometry.
pub const REPLACED: [&str; 8] = [
    "unit.citizen@any",
    "unit.spearman@ancient",
    "unit.musketeer@gunpowder",
    "unit.rifleman@industrial",
    "unit.assault_infantry@information",
    "unit.tank@modern",
    "bld.city@ancient",
    "bld.city@industrial",
];

const MODEL_GLSL: &str = include_str!("../../../../assets/shaders/model_hd.glsl");
const TERRAIN_GLSL: &str = include_str!("../../../../assets/shaders/terrain_hd.glsl");

/// The HD models and materials.
#[derive(Debug, Default)]
pub struct Models {
    /// HD-4 is off: the community's look.
    off: bool,
    /// The model program took the HD edit, so two-version models are drawn right.
    model_program: bool,
}

impl Models {
    /// Reads the setting (no GPU objects: the HD geometry goes through the game's uploads).
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread) -> Models {
        let off = std::env::var(MODELS_SETTING).is_ok_and(|v| v.eq_ignore_ascii_case("off"));
        Models {
            off,
            model_program: false,
        }
    }

    /// Models turned off (the community's look), for tests.
    pub fn off() -> Models {
        Models {
            off: true,
            model_program: false,
        }
    }

    /// The HD replacement of the model `look`: the HD geometry for the models of [`REPLACED`],
    /// none for every other (and none until the model program has taken the HD edit).
    pub fn model(&mut self, look: &ModelLook) -> Option<ModelOverride> {
        if self.off || !self.model_program {
            return None;
        }
        let parts = recipe(&look.id, &look.spec)?;
        match bake::compose(look, &parts) {
            Ok(baked) => Some(ModelOverride {
                baked: Some(baked),
                material: None,
            }),
            Err(kept) => {
                eprintln!(
                    "ascension-hd: model {} keeps the game's look ({kept:?})",
                    look.id
                );
                None
            }
        }
    }
}

impl ShaderEdit for Models {
    fn shader(&mut self, name: &str, vertex: &str, fragment: &str) -> Option<ShaderSource> {
        if self.off {
            return None;
        }
        let edited = match name {
            "model" => edit_model(vertex, fragment),
            "terrain" => edit_terrain(fragment).map(|f| ShaderSource {
                vertex: vertex.to_owned(),
                fragment: f,
            }),
            _ => return None,
        };
        if name == "model" {
            self.model_program = edited.is_some();
        }
        if edited.is_none() && fragment.contains("out vec4 finalColor;") {
            eprintln!("ascension-hd: the {name} program is not as expected; no HD look in it");
        }
        edited
    }
}

/// Replaces the one occurrence of `needle` in `text`; `None` when it is not there exactly once.
fn replace_once(text: &str, needle: &str, with: &str) -> Option<String> {
    (text.matches(needle).count() == 1).then(|| text.replacen(needle, with, 1))
}

/// The model program with the HD cross-fade and materials; `None` when its sources are not as
/// expected.
pub fn edit_model(vertex: &str, fragment: &str) -> Option<ShaderSource> {
    if fragment.contains("hdSurface") || vertex.contains("hdFade") {
        return None;
    }
    let vertex = replace_once(
        vertex,
        "    fragProgram = tag - fragTeamFace * 128;\n",
        "    int hdTag = tag - fragTeamFace * 128;\n    fragProgram = hdTag % 32;\n    \
         int hdSet = hdTag / 32;\n    hdLayer = hdSet;\n    \
         bool hdSmall = dot(vertexNormal, vertexNormal) < 0.5;\n    \
         hdFade = smoothstep(hdSmall ? HD_NEAR_SMALL : HD_NEAR, hdSmall ? HD_FAR_SMALL : HD_FAR, \
         length((matView * vec4(transform[3].xyz, 1.0)).xyz));\n    \
         // The version hidden at this distance is not drawn at all (nor posed).\n    \
         if ((hdSet == 2 && hdFade >= 1.0) || (hdSet == 1 && hdFade <= 0.0)) {\n        \
         gl_Position = vec4(0.0, 0.0, 2.0, 1.0);\n        return;\n    }\n",
    )?;
    let vertex = replace_once(
        &vertex,
        "void main() {",
        &format!(
            "uniform mat4 matView;\nflat out float hdFade;\nflat out int hdLayer;\n\
             const float HD_NEAR = {HD_NEAR:.1};\nconst float HD_FAR = {HD_FAR:.1};\n\
             const float HD_NEAR_SMALL = {HD_NEAR_SMALL:.1};\nconst float HD_FAR_SMALL = {HD_FAR_SMALL:.1};\n\
             void main() {{"
        ),
    )?;
    let fragment = replace_once(
        fragment,
        "void main()",
        &format!("{MODEL_GLSL}\nvoid main()"),
    )?;
    let fragment = replace_once(
        &fragment,
        "    if (fragLocal.y > reveal) discard;\n",
        "    if (fragLocal.y > reveal || hdHidden()) discard;\n",
    )?;
    let fragment = replace_once(
        &fragment,
        "    finalColor = vec4(m.rgb * fragShade * light, 1.0);\n",
        "    finalColor = vec4(starLight == 1 ? m.rgb * fragShade * light \
         : hdSurface(m.rgb * fragShade, light, bumped, fragWorld, fragProgram, fragTeamFace), 1.0);\n",
    )?;
    Some(ShaderSource { vertex, fragment })
}

/// The terrain program with the HD ground; `None` when its source is not as expected.
pub fn edit_terrain(fragment: &str) -> Option<String> {
    if fragment.contains("hdTerrain") {
        return None;
    }
    let f = replace_once(
        fragment,
        "void addSlot(",
        &format!("{TERRAIN_GLSL}void addSlot("),
    )?;
    let f = replace_once(
        &f,
        "        sum += m.rgb * w;\n        height += m.a * w;\n",
        "        float bw = hdBlendWeight(w, m.a, i);\n        sum += m.rgb * bw;\n        \
         height += m.a * bw;\n        hdWeightSum += bw;\n",
    )?;
    let f = replace_once(
        &f,
        "    if (near > 0.002 && total > 0.002) {\n",
        "    hdWeightSum = 0.0;\n    if (near > 0.002 && total > 0.002) {\n        \
         hdBreak = valueNoise(fragWorld * 1.9);\n",
    )?;
    let f = replace_once(
        &f,
        "        albedo = mix(fragColor.rgb, sum / total * fragShade, amount);\n        \
         height *= amount / total;\n",
        "        float hdSum = max(hdWeightSum, 1e-9);\n        \
         albedo = mix(fragColor.rgb, sum / hdSum * fragShade, amount);\n        \
         height *= amount / hdSum;\n",
    )?;
    replace_once(
        &f,
        "    vec3 lit = normal;\n",
        "    hdTerrain(albedo, height, normal, near, px);\n    vec3 lit = normal;\n",
    )
}

// ── Recipes ─────────────────────────────────────────────────────────────────────────────────

fn look(program: Program, colour: [f32; 3], scale: f32) -> MaterialLook {
    MaterialLook {
        program,
        colour,
        colour_alt: colour.map(|c| c * 0.62),
        scale,
    }
}

const LEATHER: [f32; 3] = [0.34, 0.23, 0.14];
const DARK_LEATHER: [f32; 3] = [0.2, 0.14, 0.09];
const BRONZE: [f32; 3] = [0.62, 0.45, 0.24];
const STEEL: [f32; 3] = [0.38, 0.39, 0.38];

/// An extra part named `name`: `shape` in `material`, attached to `attach`, with `knobs`,
/// painted by `paint`.
fn extra(
    name: &str,
    shape: Shape,
    material: MaterialLook,
    attach: &str,
    knobs: &[(&str, f32)],
    paint: Paint,
) -> HdPart {
    let mut spec = PartSpec::new(name, shape, material);
    spec.attach = attach.to_owned();
    for (k, v) in knobs {
        spec.knobs.insert((*k).to_owned(), *v);
    }
    HdPart { spec, paint }
}

/// An extra part placed where the part `name` of `spec` is (its knobs and attach), named
/// `as_name`, in `material`, painted by `paint`.
fn beside(
    spec: &ModelSpec,
    name: &str,
    as_name: &str,
    material: Option<MaterialLook>,
    paint: Paint,
) -> Option<HdPart> {
    let mut part = spec.parts.iter().find(|p| p.name == name)?.clone();
    part.name = as_name.to_owned();
    if let Some(m) = material {
        part.material = m;
        part.team = false;
    }
    Some(HdPart { spec: part, paint })
}

/// Whether a box part is a plain block (no openings, no gable): it may be bevelled.
fn plain_box(part: &PartSpec) -> bool {
    let k = |key: &str| part.knobs.get(key).copied().unwrap_or(0.0);
    part.shape == Shape::Box
        && k("gable") <= 0.0
        && k("door") <= 0.0
        && k("windows") <= 0.0
        && k("side_windows") <= 0.0
}

/// The parts of `spec` as HD parts: figures as the HD figure `figure`, the plain blocks named in
/// `bevels` bevelled, every other painted as the kit paints it, refined.
fn hd_parts(spec: &ModelSpec, figure: FigureLook, bevels: &[(&str, f32)]) -> Vec<HdPart> {
    spec.parts
        .iter()
        .map(|p| {
            let bevel = bevels.iter().find(|(n, _)| *n == p.name);
            let paint = match bevel {
                _ if p.shape == Shape::Figure => Paint::Figure(figure),
                Some((_, b)) if plain_box(p) => Paint::Bevel(*b),
                _ => Paint::Kit,
            };
            HdPart {
                spec: p.clone(),
                paint,
            }
        })
        .collect()
}

/// The HD parts of the model `id` (`None`: the model is not replaced). Parts are matched by
/// name; a part the recipe does not know is painted as the kit paints it, refined.
pub fn recipe(id: &str, spec: &ModelSpec) -> Option<Vec<HdPart>> {
    let leather = look(Program::Timber, LEATHER, 0.05);
    let pouch = |name: &str, x: f32, y: f32, z: f32| {
        extra(
            name,
            Shape::Box,
            leather,
            "body",
            &[
                ("x", x),
                ("y", y),
                ("z", z),
                ("w", 0.06),
                ("d", 0.035),
                ("h", 0.07),
            ],
            Paint::Bevel(0.008),
        )
    };
    let parts = match id {
        "unit.citizen@any" => {
            let mut parts = hd_parts(spec, FigureLook::default(), &[("blade", 0.008)]);
            parts.push(pouch("hd_pouch", -0.118, 0.395, 0.06));
            parts
        }
        "unit.spearman@ancient" => {
            let mut parts = hd_parts(spec, FigureLook::default(), &[]);
            parts.push(extra(
                "hd_cap_rim",
                Shape::Cylinder,
                look(Program::Timber, DARK_LEATHER, 0.05),
                "head",
                &[
                    ("y", -0.118),
                    ("w", 0.245),
                    ("h", 0.024),
                    ("segments", 14.0),
                ],
                Paint::Kit,
            ));
            parts.push(extra(
                "hd_ferrule",
                Shape::Cylinder,
                look(Program::Metal, BRONZE, 0.2),
                "spear",
                &[("y", 1.69), ("w", 0.046), ("h", 0.06), ("segments", 10.0)],
                Paint::Kit,
            ));
            parts.push(pouch("hd_pouch", -0.118, 0.395, 0.06));
            parts
        }
        "unit.musketeer@gunpowder" => {
            let figure = FigureLook {
                boots: Some(([0.2, 0.14, 0.09], 0.21)),
                long_sleeves: true,
                ..FigureLook::default()
            };
            let mut parts = hd_parts(spec, figure, &[("stock", 0.01), ("plume", 0.012)]);
            parts.push(extra(
                "hd_hat_band",
                Shape::Cylinder,
                look(Program::Cloth, [0.16, 0.12, 0.1], 0.1),
                "head",
                &[
                    ("y", -0.07),
                    ("w", 0.22),
                    ("h", 0.03),
                    ("taper", 0.02),
                    ("segments", 14.0),
                ],
                Paint::Kit,
            ));
            parts.push(extra(
                "hd_bandolier",
                Shape::Box,
                leather,
                "body",
                &[],
                Paint::Draw(detail::bandolier),
            ));
            parts
        }
        "unit.rifleman@industrial" => {
            let figure = FigureLook {
                boots: Some(([0.24, 0.17, 0.11], 0.075)),
                long_sleeves: true,
                wraps: Some([0.5, 0.47, 0.36]),
                ..FigureLook::default()
            };
            let bevels = [
                ("coat", 0.02),
                ("belt", 0.008),
                ("pack", 0.02),
                ("peak", 0.006),
                ("stock", 0.01),
            ];
            let mut parts = hd_parts(spec, figure, &bevels);
            parts.push(extra(
                "hd_cap_band",
                Shape::Cylinder,
                look(Program::Cloth, [0.24, 0.2, 0.14], 0.1),
                "head",
                &[
                    ("y", -0.045),
                    ("w", 0.236),
                    ("h", 0.028),
                    ("segments", 14.0),
                ],
                Paint::Kit,
            ));
            parts.push(extra(
                "hd_bedroll",
                Shape::Cylinder,
                look(Program::Cloth, [0.42, 0.38, 0.3], 0.1),
                "pack",
                &[
                    ("x", -0.11),
                    ("y", 0.24),
                    ("roll", 90.0),
                    ("w", 0.075),
                    ("h", 0.22),
                    ("segments", 14.0),
                ],
                Paint::Kit,
            ));
            parts.push(extra(
                "hd_webbing",
                Shape::Box,
                leather,
                "body",
                &[],
                Paint::Draw(detail::webbing),
            ));
            parts.push(pouch("hd_pouch_right", -0.075, 0.43, 0.128));
            parts.push(pouch("hd_pouch_left", 0.075, 0.43, 0.128));
            parts
        }
        "unit.assault_infantry@information" => {
            let figure = FigureLook {
                boots: Some(([0.17, 0.16, 0.13], 0.19)),
                long_sleeves: true,
                knee_pads: Some([0.24, 0.24, 0.2]),
                gloves: Some([0.14, 0.14, 0.13]),
                belt: [0.22, 0.21, 0.16],
                ..FigureLook::default()
            };
            let bevels = [
                ("helmet_goggles", 0.008),
                ("plate", 0.022),
                ("receiver", 0.008),
                ("magazine", 0.005),
            ];
            let mut parts = hd_parts(spec, figure, &bevels);
            let khaki = spec
                .parts
                .iter()
                .find(|p| p.name == "plate")
                .map_or(look(Program::Cloth, [0.5, 0.48, 0.36], 0.2), |p| p.material);
            parts.push(extra(
                "hd_helmet_rim",
                Shape::Cylinder,
                khaki,
                "head",
                &[("y", -0.118), ("w", 0.29), ("h", 0.018), ("segments", 14.0)],
                Paint::Kit,
            ));
            let pocket = look(khaki.program, khaki.colour.map(|c| c * 0.85), khaki.scale);
            for (i, x) in [-0.085_f32, 0.0, 0.085].into_iter().enumerate() {
                parts.push(extra(
                    &format!("hd_plate_pouch_{i}"),
                    Shape::Box,
                    pocket,
                    "body",
                    &[
                        ("x", x),
                        ("y", 0.52),
                        ("z", 0.13),
                        ("w", 0.07),
                        ("d", 0.03),
                        ("h", 0.08),
                    ],
                    Paint::Bevel(0.008),
                ));
            }
            parts
        }
        "unit.tank@modern" => tank(spec),
        "bld.city@ancient" => {
            let mut parts = hd_parts(spec, FigureLook::default(), &[]);
            parts.extend(beside(
                spec,
                "well",
                "hd_well_head",
                None,
                Paint::Draw(detail::well_head),
            ));
            parts.extend(beside(
                spec,
                "hall",
                "hd_beam_ends",
                Some(look(Program::Timber, [0.34, 0.24, 0.15], 0.08)),
                Paint::Draw(detail::beam_ends),
            ));
            if let Some(mut rims) = beside(spec, "jars", "hd_jar_rims", None, Paint::Kit) {
                let k = |key: &str, d: f32| rims.spec.knobs.get(key).copied().unwrap_or(d);
                let (h, w, taper) = (k("h", 0.26), k("w", 0.2), k("taper", 0.0));
                rims.spec.knobs.insert("y".into(), h - 0.005);
                rims.spec.knobs.insert("h".into(), 0.03);
                rims.spec.knobs.insert("w".into(), w * (1.0 - taper) * 0.9);
                rims.spec.knobs.insert("taper".into(), 0.0);
                parts.push(rims);
            }
            parts
        }
        "bld.city@industrial" => {
            let mut parts = hd_parts(spec, FigureLook::default(), &[]);
            parts.extend(beside(
                spec,
                "clock",
                "hd_clock_marks",
                Some(look(Program::Metal, [0.12, 0.11, 0.1], 0.2)),
                Paint::Draw(detail::clock_marks),
            ));
            if let Some(fountain) = spec.parts.iter().find(|p| p.name == "fountain") {
                let z = fountain.knobs.get("z").copied().unwrap_or(1.75);
                for (i, x) in [-0.95_f32, 0.95].into_iter().enumerate() {
                    parts.push(extra(
                        &format!("hd_lamp_{i}"),
                        Shape::Box,
                        look(Program::Metal, [0.16, 0.16, 0.17], 0.2),
                        "",
                        &[("x", x), ("z", z), ("h", 1.15)],
                        Paint::Draw(detail::lamp_post),
                    ));
                }
            }
            parts
        }
        _ => return None,
    };
    Some(parts)
}

/// The main tank: bevelled armour, a finer turret, tracks and gun, rivets, a hatch, lights, tow
/// hooks, smoke dischargers, an engine grille and a bore evacuator.
fn tank(spec: &ModelSpec) -> Vec<HdPart> {
    let bevels = [
        ("hull", 0.04),
        ("glacis", 0.02),
        ("fenders", 0.02),
        ("upper_hull", 0.03),
        ("engine_deck", 0.01),
        ("stowage", 0.02),
        ("mantlet", 0.03),
    ];
    let mut parts = hd_parts(spec, FigureLook::default(), &bevels);
    let part = |name: &str| spec.parts.iter().find(|p| p.name == name);
    let knob = |name: &str, key: &str, d: f32| {
        part(name)
            .and_then(|p| p.knobs.get(key).copied())
            .unwrap_or(d)
    };
    let steel = look(Program::Metal, STEEL, 0.3);
    let drab = part("hull").map_or(look(Program::Metal, [0.33, 0.35, 0.22], 0.4), |p| {
        p.material
    });
    let iron = part("gun").map_or(steel, |p| p.material);
    if part("turret").is_some() {
        let r = knob("turret", "w", 0.98) / 2.0;
        let h = knob("turret", "h", 0.32);
        let taper = knob("turret", "taper", 0.0);
        for (i, y) in [0.05_f32, h - 0.05].into_iter().enumerate() {
            let at = r * (1.0 - taper * y / h) - 0.004;
            parts.push(extra(
                &format!("hd_turret_rivets_{i}"),
                Shape::Box,
                drab,
                "turret",
                &[
                    ("y", y),
                    ("r", at),
                    ("count", if i == 0 { 30.0 } else { 24.0 }),
                    ("size", 0.017),
                ],
                Paint::Draw(detail::rivet_ring),
            ));
        }
        parts.push(extra(
            "hd_dischargers",
            Shape::Box,
            drab,
            "turret",
            &[
                ("side", r * (1.0 - taper * 0.55) - 0.02),
                ("up", 0.16),
                ("fore", -0.02),
            ],
            Paint::Draw(detail::dischargers),
        ));
    }
    if part("glacis").is_some() {
        let (w, d, h) = (
            knob("glacis", "w", 0.84),
            knob("glacis", "d", 0.05),
            knob("glacis", "h", 0.6),
        );
        parts.push(extra(
            "hd_glacis_rivets",
            Shape::Box,
            drab,
            "glacis",
            &[
                ("w", w - 0.1),
                ("front", d / 2.0),
                ("y0", 0.05),
                ("y1", h - 0.05),
                ("count", 11.0),
            ],
            Paint::Draw(detail::rivet_rows),
        ));
    }
    if part("upper_hull").is_some() {
        let (w, d, h) = (
            knob("upper_hull", "w", 1.0),
            knob("upper_hull", "d", 1.8),
            knob("upper_hull", "h", 0.1),
        );
        let taper = knob("upper_hull", "taper", 0.0);
        parts.push(extra(
            "hd_deck_rivets",
            Shape::Box,
            drab,
            "upper_hull",
            &[
                ("edge", w / 2.0 * (1.0 - taper) - 0.05),
                ("top", h),
                ("z0", -d / 2.0 + 0.1),
                ("z1", d / 2.0 - 0.1),
                ("count", 16.0),
            ],
            Paint::Draw(detail::rivet_edges),
        ));
        parts.push(extra(
            "hd_driver_hatch",
            Shape::Box,
            drab,
            "upper_hull",
            &[("x", w * 0.22), ("y", h), ("z", d / 2.0 - 0.28), ("w", 0.2)],
            Paint::Draw(detail::hatch),
        ));
    }
    if part("fenders").is_some() {
        let (w, d, h) = (
            knob("fenders", "w", 1.56),
            knob("fenders", "d", 2.26),
            knob("fenders", "h", 0.05),
        );
        parts.push(extra(
            "hd_headlights",
            Shape::Box,
            steel,
            "fenders",
            &[
                ("y", h),
                ("spread", w / 2.0 - 0.12),
                ("front", d / 2.0 - 0.08),
            ],
            Paint::Draw(detail::headlights),
        ));
    }
    if part("hull").is_some() {
        parts.push(extra(
            "hd_tow_hooks",
            Shape::Box,
            steel,
            "hull",
            &[
                ("spread", 0.28),
                ("front", knob("hull", "d", 1.84) / 2.0),
                ("low", 0.1),
            ],
            Paint::Draw(detail::tow_hooks),
        ));
    }
    if part("engine_deck").is_some() {
        let (w, d, h) = (
            knob("engine_deck", "w", 0.7),
            knob("engine_deck", "d", 0.5),
            knob("engine_deck", "h", 0.03),
        );
        parts.push(extra(
            "hd_grille",
            Shape::Box,
            iron,
            "engine_deck",
            &[("w", w - 0.08), ("d", d - 0.08), ("top", h)],
            Paint::Draw(detail::grille),
        ));
    }
    if part("gun").is_some() {
        let h = knob("gun", "h", 1.3);
        parts.push(extra(
            "hd_evacuator",
            Shape::Cylinder,
            iron,
            "gun",
            &[
                ("y", h * 0.55),
                ("w", knob("gun", "w", 0.09) * 1.5),
                ("h", 0.16),
                ("segments", 16.0),
            ],
            Paint::Kit,
        ));
    }
    parts
}

#[cfg(test)]
mod tests;
