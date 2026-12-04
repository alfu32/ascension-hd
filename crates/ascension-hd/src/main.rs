// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD program: the game as `rom_app::run` plays it, with the HD edition's looks and sounds.

// Release builds on Windows open no console window beside the game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // First thing in `main`, before any thread starts (`rom_app::run` adjusts the environment).
    rom_app::run(ascension_hd::edition())
}
