// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Tracers and energy bolts (HD-2): moving tracers along the real flight paths, energy bolts
//! with a glowing core, beams with a moving shimmer. For now the game's own projectiles.

use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread};
use rom_app::rom_render::{ProjectileGeometry, Shots, WorldPass};

/// The HD projectiles and what they draw with.
#[derive(Debug, Default)]
pub struct Tracers;

impl Tracers {
    /// Loads the GPU objects the projectiles draw with (none yet).
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread) -> Tracers {
        Tracers
    }

    /// Each frame of a planet, before the game draws its projectiles: leaves them as they are.
    pub fn draw(
        &mut self,
        _world: &mut WorldPass<'_, '_, '_>,
        _shots: &Shots<'_>,
        _geometry: &mut ProjectileGeometry,
    ) {
    }
}
