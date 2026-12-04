// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Models and textures (HD-4): higher-detail meshes by model id, materials with albedo, normal
//! and roughness, terrain blended by biome. For now the game's part kit models.

use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread};
use rom_app::rom_render::{ModelLook, ModelOverride};

use super::ShaderEdit;

/// The HD models and materials, and the GPU objects they own.
#[derive(Debug, Default)]
pub struct Models;

impl Models {
    /// Loads the HD meshes, textures and materials (none yet).
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread) -> Models {
        Models
    }

    /// The HD replacement of the model `look.id`: none yet, the game's model is drawn.
    pub fn model(&mut self, _look: &ModelLook) -> Option<ModelOverride> {
        None
    }
}

/// HD materials in the game's own programs (terrain, objects, models) go here; none yet.
impl ShaderEdit for Models {}
