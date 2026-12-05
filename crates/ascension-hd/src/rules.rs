// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! What HD reads from the game's rules, built once a process on a thread of its own: the room of
//! every terrain (the reverb, HD-5) and how every unit looks under direct control (its weapon,
//! its top speed, its engine; HD-6). The rules themselves are dropped once read.
//!
//! The sound starts it when its device opens and the HD look when the render thread starts;
//! only the first call does anything. Until the tables are learned, and for a terrain or unit
//! they do not know, each reader falls back to the community's look and sound.

use std::sync::Once;

use crate::sound::rooms;
use crate::units;

/// Builds the rules on a thread of its own and learns the tables; only the first call does
/// anything, and it never blocks.
pub fn learn() {
    static START: Once = Once::new();
    START.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("hd-rules".to_owned())
            .spawn(|| match rom_match::content::load_rules() {
                Ok(rules) => {
                    rooms::set_learned(rooms::classify(&rules));
                    units::set_learned(units::learn(&rules));
                }
                Err(e) => eprintln!("ascension-hd: the rules did not load ({e}); community look"),
            });
        if let Err(e) = spawned {
            eprintln!("ascension-hd: the rules did not load ({e}); community look");
        }
    });
}
