// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Ascension HD: the edition the HD program passes to `rom_app::run`. Its name, its render
//! extension ([`hd`]) and its sounds ([`sound`]). The simulation, rules, saves and network are
//! the public game's, so HD and community players play in one match.

pub mod hd;
pub mod sound;

use std::sync::Arc;

use rom_app::Edition;

/// The edition's name: the window titles, the in-match menu and the launcher's version line.
pub const NAME: &str = "Ascension HD";

/// The HD edition: its name, the HD render extension and the HD sounds.
pub fn edition() -> Edition {
    Edition {
        name: NAME.to_owned(),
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
    }

    #[test]
    fn the_sounds_keep_the_community_defaults() {
        let sound = edition().sound;
        assert!(
            sound.overrides.is_empty(),
            "no recorded sound replaces a generated one yet"
        );
        assert!(sound.stage.is_none(), "no mixer stage yet");
    }
}
