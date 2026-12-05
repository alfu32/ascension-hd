// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The HD sounds (HD-5): recorded sounds in place of the generated ones, by the game's sound
//! names, and a mixer stage that gives the world's sounds the reverb of their surroundings.
//!
//! | Module | Hook | What |
//! | --- | --- | --- |
//! | [`recordings`] | `EditionSound::overrides` | CC0 recordings by sound name (`assets/sound/`) |
//! | [`stage`] | `EditionSound::stage` | reverb by surroundings and a distance low-pass |
//! | [`rooms`] | — | which reverb each terrain of the rules gets |
//! | [`engine`] | `EditionSound::stage` | the engine of the unit under direct control, up close (HD-6) |
//!
//! The environment variable `ASCENSION_HD_SOUND` chooses: `off` keeps the community's sound,
//! `dry` plays the recordings without the mixer stage, anything else (the default) both.

pub mod engine;
pub mod recordings;
pub mod rooms;
pub mod stage;

use std::sync::Arc;

use rom_app::rom_audio::{EditionSound, MixStage};

/// The environment variable that turns the HD sound down: `off` or `dry`.
pub const SOUND_SETTING: &str = "ASCENSION_HD_SOUND";

/// What the HD sound plays, from [`SOUND_SETTING`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundSetting {
    /// The community's sound: no recordings, no mixer stage.
    Off,
    /// The recordings without the mixer stage.
    Dry,
    /// The recordings and the reverb by surroundings.
    Full,
}

impl SoundSetting {
    /// The setting a value of [`SOUND_SETTING`] names; unset or unknown is [`SoundSetting::Full`].
    pub fn from_value(value: Option<&str>) -> SoundSetting {
        match value.map(str::trim) {
            Some(v)
                if ["off", "0", "no", "false"]
                    .iter()
                    .any(|o| v.eq_ignore_ascii_case(o)) =>
            {
                SoundSetting::Off
            }
            Some(v) if v.eq_ignore_ascii_case("dry") => SoundSetting::Dry,
            _ => SoundSetting::Full,
        }
    }
}

/// The HD edition's sounds, as [`SOUND_SETTING`] chooses.
pub fn edition_sound() -> EditionSound {
    sound_for(SoundSetting::from_value(
        std::env::var(SOUND_SETTING).ok().as_deref(),
    ))
}

/// The HD edition's sounds for one setting.
pub fn sound_for(setting: SoundSetting) -> EditionSound {
    match setting {
        SoundSetting::Off => EditionSound::default(),
        SoundSetting::Dry => EditionSound {
            overrides: recordings::overrides(),
            stage: None,
        },
        SoundSetting::Full => EditionSound {
            overrides: recordings::overrides(),
            stage: Some(Arc::new(|rate| {
                // The device is open, so the game has started: learn the terrains now.
                crate::rules::learn();
                Box::new(stage::HdMix::new(rate, rooms::Rooms::default())) as Box<dyn MixStage>
            })),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_reads_off_dry_and_full() {
        assert_eq!(SoundSetting::from_value(None), SoundSetting::Full);
        assert_eq!(SoundSetting::from_value(Some("OFF")), SoundSetting::Off);
        assert_eq!(SoundSetting::from_value(Some("0")), SoundSetting::Off);
        assert_eq!(SoundSetting::from_value(Some(" dry ")), SoundSetting::Dry);
        assert_eq!(SoundSetting::from_value(Some("on")), SoundSetting::Full);
    }

    #[test]
    fn off_is_the_community_sound() {
        let sound = sound_for(SoundSetting::Off);
        assert!(sound.overrides.is_empty());
        assert!(sound.stage.is_none());
        let dry = sound_for(SoundSetting::Dry);
        assert!(!dry.overrides.is_empty());
        assert!(dry.stage.is_none());
        let full = sound_for(SoundSetting::Full);
        assert_eq!(full.overrides.len(), dry.overrides.len());
        assert!(full.stage.is_some());
    }
}
