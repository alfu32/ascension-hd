// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Ascension HD: the edition the HD program passes to `rom_app::run`. Its name, its render
//! extension ([`hd`]) and its sounds ([`sound`]). The simulation, rules, saves and network are
//! the public game's, so HD and community players play in one match.

pub mod hd;
pub mod rules;
pub mod sound;
pub mod units;

use std::sync::Arc;

use rom_app::Edition;

/// The edition's name: the window titles, the in-match menu, the launcher's version line, and
/// the name `--version`, the usage and the error messages begin with.
pub const NAME: &str = "Ascension HD";

/// The application id: the X11 window class of the game's window (`ascension-hd`), and of the
/// launcher, lobby and server windows with `-launcher`, `-lobby` and `-server`.
pub const APP_ID: &str = "ascension-hd";

/// The HD edition: its name, the HD render extension and the HD sounds.
pub fn edition() -> Edition {
    Edition {
        name: NAME.to_owned(),
        app_id: APP_ID.to_owned(),
        render: Arc::new(|rl, thread| Box::new(hd::HdLook::load(rl, thread))),
        sound: sound::edition_sound(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edition_is_named_ascension_hd() {
        let edition = edition();
        assert_eq!(edition.name, "Ascension HD");
        assert!(!edition.is_community());
        assert!(edition.version_line().starts_with("Ascension HD "));
        assert_ne!(edition.version_line(), Edition::community().version_line());
        assert_eq!(edition.program(), "Ascension HD");
        assert_eq!(edition.app_id, "ascension-hd");
        assert_eq!(edition.window_id("launcher"), "ascension-hd-launcher");
    }

    #[test]
    fn the_sounds_are_the_recordings_with_the_reverb() {
        // As the HD program starts them, unless `ASCENSION_HD_SOUND` turns them down.
        let sound = sound::sound_for(sound::SoundSetting::Full);
        assert!(
            sound.overrides.len() > 300,
            "recorded sounds replace generated ones"
        );
        assert!(sound.stage.is_some(), "the reverb by surroundings");
    }
}
