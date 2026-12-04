// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Weather and fog (HD-3): distance and height fog, rain, snow, sandstorms, clouds and
//! lightning, from the match seed and time only. For now the community's clear air.

use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread};
use rom_app::rom_render::{Atmosphere, FrameContext, WorldPass};

use super::ShaderEdit;

/// The HD weather and what it draws with.
#[derive(Debug, Default)]
pub struct Weather;

impl Weather {
    /// Loads the GPU objects the weather draws with (none yet).
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread) -> Weather {
        Weather
    }

    /// Each frame of a planet, before and after the world: draws nothing yet.
    pub fn draw(
        &mut self,
        _stage: Atmosphere,
        _world: &mut WorldPass<'_, '_, '_>,
        _frame: &FrameContext,
    ) {
    }
}

/// Fog read in the game's own programs (terrain, sea, objects) goes here; none yet.
impl ShaderEdit for Weather {}
