// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD program: the game as `rom_app::run` plays it, with the HD edition's looks and sounds.

// Release builds on Windows open no console window beside the game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // `ASCENSION_HD_SEASON` pins the public climate's season (`ROM_SEASON`), the one source of
    // truth for the season, for the game's snow and HD's weather alike.
    if let Some(year) = ascension_hd::hd::weather::public_season_variable(
        std::env::var(ascension_hd::hd::weather::SEASON_SETTING)
            .ok()
            .as_deref(),
        std::env::var("ROM_SEASON").ok().as_deref(),
    ) {
        // SAFETY: first thing in `main`, before any thread starts.
        unsafe { std::env::set_var("ROM_SEASON", year) };
    }
    // First thing in `main`, before any thread starts (`rom_app::run` adjusts the environment).
    rom_app::run(ascension_hd::edition())
}
