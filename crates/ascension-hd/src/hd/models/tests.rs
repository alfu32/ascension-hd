// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD models against the game's own (its rules and composed models at the pinned tag).

use std::sync::OnceLock;

use rom_app::rom_render::models::{BakedModel, ModelMesh, TEAM_BIT};
use rom_models::book::{ModelEntry, composed_models};

use super::*;

/// Every composed model of the game's rules, built once.
fn entries() -> &'static [ModelEntry] {
    static ENTRIES: OnceLock<Vec<ModelEntry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        let rules = rom_match::content::load_rules().expect("the game's rules");
        composed_models(&rules, rom_match::content::model_files())
    })
}

fn entry(id: &str) -> &'static ModelEntry {
    entries()
        .iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("the game has the model {id}"))
}

/// HD-4 on, as after the game loaded its model program.
fn on() -> Models {
    Models {
        off: false,
        model_program: true,
    }
}

fn replaced(id: &str) -> BakedModel {
    on().model(&entry(id).look)
        .and_then(|o| o.baked)
        .unwrap_or_else(|| panic!("{id} is replaced"))
}

/// Largest distance across (x) and deep (z) from the model's origin, and its top.
fn reach(mesh: &ModelMesh) -> [f32; 3] {
    let [lo, hi] = mesh.bounds();
    [
        lo[0].abs().max(hi[0].abs()),
        lo[2].abs().max(hi[2].abs()),
        hi[1],
    ]
}

#[test]
fn every_replaced_model_is_one_of_the_game() {
    for id in REPLACED {
        let _ = entry(id);
    }
}

#[test]
fn only_the_named_models_are_replaced() {
    let mut models = on();
    let mut count = 0;
    for e in entries() {
        let replacement = models.model(&e.look);
        assert_eq!(
            replacement.is_some(),
            REPLACED.contains(&e.id.as_str()),
            "{}",
            e.id
        );
        count += usize::from(replacement.is_some());
    }
    assert_eq!(count, REPLACED.len());
    // The renderer's own models are never replaced.
    assert!(
        models
            .model(&rom_app::rom_render::pods::drop_pod_hot())
            .is_none()
    );
    // Off, or before the model program took the edit, nothing is replaced.
    for mut models in [Models::off(), Models::default()] {
        assert!(models.model(&entry(REPLACED[0]).look).is_none());
    }
}

#[test]
fn replaced_models_keep_their_footprint_and_height_class() {
    for id in REPLACED {
        let game = &entry(id).baked;
        let hd = replaced(id);
        let own = reach(&bake::hd_only(&hd));
        let theirs = reach(&game.near);
        // The drawn size comes from the widest point across and deep: it is the game's.
        assert_eq!(reach(&hd.near)[..2], theirs[..2], "{id}: drawn extent");
        assert!(
            own[0] <= theirs[0] + 1e-5 && own[1] <= theirs[1] + 1e-5,
            "{id}: {own:?} {theirs:?}"
        );
        // Most of the footprint is filled: the same width and depth within a tenth.
        assert!(
            own[0] >= theirs[0] * 0.9 && own[1] >= theirs[1] * 0.9,
            "{id}: {own:?} {theirs:?}"
        );
        // The same height class: the top within 3 %.
        assert!(
            (own[2] - theirs[2]).abs() <= theirs[2] * 0.03,
            "{id}: top {} {}",
            own[2],
            theirs[2]
        );
        // The bounds the game sizes the unit by are the game's.
        assert_eq!(
            hd.bounds()[1][1].max(game.bounds()[1][1]),
            hd.bounds()[1][1],
            "{id}"
        );
    }
}

#[test]
fn replaced_models_move_with_the_game_joints_and_keep_its_far_version() {
    for id in REPLACED {
        let game = &entry(id).baked;
        let hd = replaced(id);
        assert_eq!(hd.rig, game.rig, "{id}");
        assert_eq!(hd.far, game.far, "{id}");
        let joints = hd.rig.joints.len();
        assert!(
            hd.near.joints.iter().all(|&j| usize::from(j) < joints),
            "{id}"
        );
        // The near version keeps the game's near geometry for the cross-fade, tagged.
        assert_eq!(
            bake::community_only(&hd).triangles(),
            game.near.triangles(),
            "{id}"
        );
    }
}

#[test]
fn replaced_models_are_more_detailed_and_keep_the_owner_colour() {
    for id in REPLACED {
        let game = &entry(id).baked;
        let hd = bake::hd_only(&replaced(id));
        assert!(
            hd.triangles() >= 2 * game.near.triangles(),
            "{id}: {} against {}",
            hd.triangles(),
            game.near.triangles()
        );
        let team = |m: &ModelMesh| m.colors.iter().filter(|c| c[3] & TEAM_BIT != 0).count();
        assert_eq!(team(&hd) > 0, team(&game.near) > 0, "{id}");
        // Every HD vertex is tagged as such, with a program id of the library.
        assert!(
            hd.colors
                .iter()
                .all(|c| c[3] & bake::HD_BIT != 0 && c[3] & 0x1f <= 18),
            "{id}"
        );
    }
}

#[test]
fn replaced_models_bake_the_same_every_time() {
    for id in REPLACED {
        assert_eq!(
            replaced(id).fingerprint(),
            replaced(id).fingerprint(),
            "{id}"
        );
    }
}

/// A stand-in of the game's model program: the lines the HD edit changes, as the game has them.
const MODEL_VS: &str = "#version 330\nin vec4 vertexColor;\nvoid main() {\n    mat4 transform = instanceTransform;\n    int tag = int(vertexColor.a * 255.0 + 0.5);\n    fragTeamFace = tag >= 128 ? 1 : 0;\n    fragProgram = tag - fragTeamFace * 128;\n    vec4 world = transform * vec4(position, 1.0);\n    gl_Position = mvp * world;\n}\n";
const MODEL_FS: &str = "#version 330\nout vec4 finalColor;\nuniform int starLight;\nvoid main() {\n    if (fragLocal.y > reveal) discard;\n    vec3 bumped = normal;\n    finalColor = vec4(m.rgb * fragShade * light, 1.0);\n}\n";
const TERRAIN_FS: &str = "#version 330\nout vec4 finalColor;\nvoid addSlot(int i, float w, float px, inout vec3 sum, inout float height) {\n    if (w > 0.004) {\n        vec4 m = landMaterial(slotProgram[i], fragWorld, slotColour[i], slotAlt[i], slotScale[i], px);\n        sum += m.rgb * w;\n        height += m.a * w;\n    }\n}\n\nvoid main() {\n    if (near > 0.002 && total > 0.002) {\n        albedo = mix(fragColor.rgb, sum / total * fragShade, amount);\n        height *= amount / total;\n    }\n    vec3 lit = normal;\n    finalColor = vec4(albedo, 1.0);\n}\n";

#[test]
fn the_model_program_takes_the_cross_fade_and_materials_once() {
    let edited = edit_model(MODEL_VS, MODEL_FS).expect("the game's model program");
    assert!(edited.vertex.contains("fragProgram = hdTag % 32;"));
    assert!(edited.vertex.contains("uniform mat4 matView;"));
    assert!(
        edited
            .vertex
            .contains("hdFade = smoothstep(hdSmall ? HD_NEAR_SMALL : HD_NEAR")
    );
    assert!(edited.vertex.contains("const float HD_FAR_SMALL = 28.0;"));
    assert!(edited.fragment.contains("hdHidden()) discard;"));
    assert!(edited.fragment.contains("hdSurface(m.rgb * fragShade"));
    // One `main`, so the weather (HD-3) can wrap it.
    assert_eq!(edited.fragment.matches("void main()").count(), 1);
    assert_eq!(
        edit_model(&edited.vertex, &edited.fragment),
        None,
        "not twice"
    );
    assert_eq!(edit_model("void main() {}", "void main() {}"), None);
    let mut models = Models::default();
    assert!(models.shader("model", MODEL_VS, MODEL_FS).is_some());
    assert!(models.model_program);
    assert_eq!(Models::off().shader("model", MODEL_VS, MODEL_FS), None);
}

#[test]
fn the_terrain_program_takes_the_hd_ground_once() {
    let edited = edit_terrain(TERRAIN_FS).expect("the game's terrain program");
    assert!(edited.contains("float bw = hdBlendWeight(w, m.a, i);"));
    assert!(edited.contains("hdWeightSum = 0.0;"));
    assert!(edited.contains("sum / hdSum * fragShade"));
    assert!(edited.contains("hdTerrain(albedo, height, normal, near, px);"));
    assert!(edited.find("float hdWeightSum;") < edited.find("void addSlot("));
    assert_eq!(edited.matches("void main()").count(), 1);
    assert_eq!(edit_terrain(&edited), None, "not twice");
    // With the weather after it, both edits hold.
    let both = crate::hd::atmosphere::edit_fragment(
        "terrain",
        &format!(
            "uniform vec3 toSun;\nuniform int planet;\nfloat daylight(vec3 w) {{ return 1.0; }}\n\
             vec3 terrainLight(vec3 w, vec3 n) {{ return vec3(1.0); }}\nin vec3 fragWorld;\n{edited}"
        ),
        false,
    )
    .expect("the weather after the ground");
    assert!(both.contains("hdTerrain(") && both.contains("hdWeather("));
}

#[test]
fn units_take_the_nearer_fade_and_the_cities_the_farther() {
    for id in REPLACED {
        let near = replaced(id).near;
        let small = id.starts_with("unit.");
        for n in &near.normals {
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let expected = if small { bake::SMALL_NORMAL } else { 1.0 };
            assert!(
                length < 1e-6 || (length - expected).abs() < 0.02,
                "{id}: {length}"
            );
        }
    }
}
