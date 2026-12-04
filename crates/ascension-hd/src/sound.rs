// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD sounds (HD-5): recorded sounds in place of the generated ones, by the game's sound
//! names, and a mixer stage for reverb by surroundings. For now neither: the community's sound.

use rom_app::rom_audio::EditionSound;

/// The HD edition's sounds: no overrides and no mixer stage yet, so the sound is the
/// community edition's.
pub fn edition_sound() -> EditionSound {
    EditionSound::default()
}
