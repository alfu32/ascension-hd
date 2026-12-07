// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD render extension: one module for each part of the look, each filled in by its own
//! task. Until a module is filled in it keeps the community's picture.
//!
//! | Module | Hook | Task |
//! | --- | --- | --- |
//! | [`shots`] | `shots`: tracers and energy bolts | HD-2 |
//! | [`atmosphere`] | `atmosphere` and `shader`: fog and weather | HD-3 |
//! | [`weather`] | the weather schedule: what the weather is, where and when | HD-3 |
//! | [`precip`] | rain, snow, sand, lightning and the sky's veil drawn into the world | HD-3 |
//! | [`cloudmap`] | each planet's weather map: the clouds, and where rain and snow fall | HD-3b |
//! | [`clouds`] | `body_in_space` and `samplers`: the cloud layer from orbit, the system view and the ground | HD-3b |
//! | [`block`] | the uniform block the weather reaches the game's programs through | HD-3 |
//! | [`post`] | `post_process`: bloom and grading | HD-2, HD-3 |
//! | [`glow`] | soft light drawn into the world (used by [`shots`]) | HD-2 |
//! | [`models`] | `model` and `shader`: meshes, materials and the ground | HD-4 |
//! | [`bake`], [`figure`], [`detail`], [`shapes`] | the HD geometry of the replaced models | HD-4 |
//! | [`direct`] | `shots` and `post_process`: view model, flash, recoil, shake, blur, engine cue | HD-6 |
//! | [`lights`] | `winter_lights`: the winter lights, glowing through the bloom | HD-9 |
//! | [`viewmodel`] | the weapons and the cockpit of direct control | HD-6 |
//!
//! Shader replacements (`shader`) are chained: each module sees the sources as the modules
//! before it left them, so the terrain can take HD-4's materials and HD-3's fog.

pub mod atmosphere;
pub mod bake;
pub mod block;
pub mod cloudmap;
pub mod clouds;
pub mod detail;
pub mod direct;
pub mod figure;
pub mod glow;
pub mod lights;
pub mod models;
pub mod post;
pub mod precip;
pub mod shapes;
pub mod shots;
pub mod viewmodel;
pub mod weather;

use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread, RenderTexture2D};
use rom_app::rom_render::{
    Atmosphere, BodyInView, FrameContext, ModelLook, ModelOverride, ProjectileGeometry,
    RenderExtension, SamplerTexture, ShaderSource, Shots, WinterLight, WorldPass,
};

/// The HD look, made once on the render thread; it owns every GPU object of its modules.
pub struct HdLook {
    shots: shots::Tracers,
    atmosphere: atmosphere::Weather,
    clouds: clouds::Clouds,
    post: post::Post,
    models: models::Models,
    direct: direct::Direct,
    lights: lights::Lights,
}

impl HdLook {
    /// Loads every module's shaders, textures and meshes, with raylib's GL context current.
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> HdLook {
        let clouds = clouds::Clouds::load(rl, thread);
        HdLook {
            shots: shots::Tracers::load(rl, thread),
            atmosphere: atmosphere::Weather::load(rl, thread, clouds.ground_texture().is_some()),
            clouds,
            post: post::Post::load(rl, thread),
            models: models::Models::load(rl, thread),
            direct: direct::Direct::load(rl, thread),
            lights: lights::Lights::load(),
        }
    }
}

impl RenderExtension for HdLook {
    fn shader(&mut self, name: &str, vertex: &str, fragment: &str) -> Option<ShaderSource> {
        let mut changed: Option<ShaderSource> = None;
        let edits: [&mut dyn ShaderEdit; 2] = [&mut self.models, &mut self.atmosphere];
        for edit in edits {
            let (v, f) = match &changed {
                Some(source) => (source.vertex.as_str(), source.fragment.as_str()),
                None => (vertex, fragment),
            };
            if let Some(source) = edit.shader(name, v, f) {
                changed = Some(source);
            }
        }
        changed
    }

    fn samplers(&mut self, name: &str) -> Vec<SamplerTexture> {
        self.clouds.samplers(self.atmosphere.takes_map(name))
    }

    fn model(&mut self, look: &ModelLook) -> Option<ModelOverride> {
        self.models.model(look)
    }

    fn shots(
        &mut self,
        world: &mut WorldPass<'_, '_, '_>,
        shots: &Shots<'_>,
        geometry: &mut ProjectileGeometry,
    ) {
        self.shots.draw(world, shots, geometry);
        self.direct.shots(shots);
    }

    fn atmosphere(
        &mut self,
        stage: Atmosphere,
        world: &mut WorldPass<'_, '_, '_>,
        frame: &FrameContext,
    ) {
        self.atmosphere.draw(stage, world, frame, &mut self.clouds);
    }

    fn body_in_space(
        &mut self,
        world: &mut WorldPass<'_, '_, '_>,
        body: &BodyInView,
        frame: &FrameContext,
    ) {
        self.clouds.body(world, body, frame);
    }

    fn winter_lights(
        &mut self,
        world: &mut WorldPass<'_, '_, '_>,
        lights: &[WinterLight],
        frame: &FrameContext,
    ) -> bool {
        self.lights.draw(world, lights, frame)
    }

    fn post_process(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        image: &mut RenderTexture2D,
        frame: &FrameContext,
    ) {
        // Direct control first, so the bloom takes in the muzzle flash and the instruments.
        self.direct.post_process(rl, thread, image, frame);
        self.post.apply(rl, thread, image, frame);
        // The frame is finished: the game's programs draw as the community's until the next
        // planet's world.
        self.atmosphere.end_frame();
        // Some of a wanted weather map, within the frame's budget.
        self.clouds.end_frame();
    }
}

/// A module that may change the game's shader programs: `Some` replaces the sources it is given
/// (the game's, or as an earlier module left them); `None` passes them on.
pub trait ShaderEdit {
    /// The program `name`'s sources, or `None` to keep them.
    fn shader(&mut self, name: &str, vertex: &str, fragment: &str) -> Option<ShaderSource> {
        let _ = (name, vertex, fragment);
        None
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rom_app::rom_render::ModelSpec;

    use super::*;

    /// Every program the game loads (public docs/hd-seams.md).
    const PROGRAMS: [&str; 16] = [
        "box",
        "ground",
        "terrain",
        "entity",
        "star",
        "sea",
        "object",
        "object_solid",
        "model",
        "stains",
        "grass",
        "sky",
        "halo",
        "shadow_depth",
        "shadow_depth_instanced",
        "body",
    ];

    /// An HD look without GPU objects (no bloom programs loaded).
    fn look() -> HdLook {
        HdLook {
            shots: shots::Tracers::default(),
            atmosphere: atmosphere::Weather::default(),
            clouds: clouds::Clouds::default(),
            post: post::Post::default(),
            models: models::Models::default(),
            direct: direct::Direct::default(),
            lights: lights::Lights::default(),
        }
    }

    /// The programs the weather draws in (HD-3); every other keeps the community's sources.
    const WEATHER_PROGRAMS: [&str; 7] = [
        "terrain",
        "sea",
        "object",
        "object_solid",
        "model",
        "grass",
        "stains",
    ];

    #[test]
    fn only_the_weather_changes_the_shaders() {
        let mut look = look();
        for name in PROGRAMS {
            assert_eq!(
                look.shader(name, "void main() {}", "void main() {}"),
                None,
                "{name}: sources not as the game's are kept"
            );
            if !WEATHER_PROGRAMS.contains(&name) {
                assert!(atmosphere::edit_fragment(name, "void main() {}", true).is_none());
                assert!(look.samplers(name).is_empty());
            }
        }
    }

    #[test]
    fn models_keep_the_community_geometry_until_the_model_program_is_edited() {
        let mut look = look();
        for id in [
            "unit.citizen@any",
            "bld.city@ancient",
            "projectile.arrow",
            "kit.lift_engine",
            "kit.drop_pod_open",
        ] {
            let model = ModelLook {
                id: id.to_owned(),
                spec: Arc::new(ModelSpec { parts: Vec::new() }),
                scale: 1.0,
            };
            assert!(look.model(&model).is_none(), "{id}");
        }
    }
}
