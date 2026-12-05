// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Which reverb each terrain gets (HD-5), from the terrain's data in the rules, never its key:
//!
//! - a ground terrain that blocks sight and that ground units can enter is dense cover (a
//!   forest): a dark, diffuse reverb;
//! - one that blocks sight and that no ground unit enters is rock (mountains): a longer reverb
//!   with an echo;
//! - every other ground or water terrain is open land;
//! - space has no reverb;
//! - among buildings the room is a city's ([`Room::City`]), from how built up the place looked
//!   at is (the game's `Surroundings::built_up`), whatever the terrain under it.
//!
//! The rules are built on a thread of their own when the sound device first opens; until they
//! are, and for a terrain they do not know, the reverb is open land's.

use std::collections::BTreeMap;
use std::sync::{Once, OnceLock};

use rom_rules::{Layer, Rules};

/// The acoustic surroundings a terrain gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    /// Open land or water: a short, light reverb.
    #[default]
    Open,
    /// Dense cover such as a forest: a dark, diffuse reverb.
    Forest,
    /// Rock and cliffs: a longer reverb with an echo.
    Rock,
    /// Among buildings: bright, close reflections off hard walls and a short slap back. No
    /// terrain gives it; the stage blends it in as the place is built up.
    City,
    /// Space: no reverb.
    Space,
}

/// The room of each terrain, by definition id: the rules' (learned once a process, see
/// [`learn_terrains`]) or a given table. Read from the audio thread without locking.
#[derive(Default)]
pub struct Rooms {
    given: Option<BTreeMap<u32, Room>>,
}

impl Rooms {
    /// Rooms from a table already made, in place of the rules' (tests).
    pub fn from_table(table: BTreeMap<u32, Room>) -> Rooms {
        Rooms { given: Some(table) }
    }

    /// The room of a terrain; `None` is space. Open land while the rules are not yet known.
    pub fn room(&self, terrain: Option<u32>) -> Room {
        let Some(terrain) = terrain else {
            return Room::Space;
        };
        self.given
            .as_ref()
            .or_else(|| LEARNED.get())
            .and_then(|rooms| rooms.get(&terrain).copied())
            .unwrap_or_default()
    }
}

/// The rooms of the rules' terrains, once [`learn_terrains`] has run.
static LEARNED: OnceLock<BTreeMap<u32, Room>> = OnceLock::new();

/// Builds the rules on a thread of its own and learns the room of every terrain; only the first
/// call does anything.
pub fn learn_terrains() {
    static START: Once = Once::new();
    START.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("hd-sound-rooms".to_owned())
            .spawn(|| match rom_match::content::load_rules() {
                Ok(rules) => {
                    let _ = LEARNED.set(classify(&rules));
                }
                Err(e) => eprintln!("ascension-hd: no reverb by terrain ({e})"),
            });
        if let Err(e) = spawned {
            eprintln!("ascension-hd: no reverb by terrain ({e})");
        }
    });
}

/// The room of every terrain of `rules`, from its layer, whether it blocks sight and whether a
/// ground movement class can enter it.
pub fn classify(rules: &Rules) -> BTreeMap<u32, Room> {
    let ground_classes: Vec<u32> = rules
        .movement_classes
        .values()
        .filter(|class| !class.flies)
        .map(|class| class.id)
        .collect();
    let enterable = |terrain: u32| {
        rules.movement_class_terrain.values().flatten().any(|row| {
            row.terrain_id.0 == terrain && ground_classes.contains(&row.movement_class_id)
        })
    };
    rules
        .terrains
        .values()
        .map(|terrain| {
            let id = terrain.id.0;
            let room = match terrain.layer {
                Layer::Space | Layer::Orbit => Room::Space,
                Layer::Ground if terrain.blocks_los && enterable(id) => Room::Forest,
                Layer::Ground if terrain.blocks_los => Room::Rock,
                _ => Room::Open,
            };
            (id, room)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terrains_of_the_rules_get_their_rooms() {
        let started = std::time::Instant::now();
        let rules = rom_match::content::load_rules().expect("the game's rules");
        println!("rules built in {:?}", started.elapsed());
        let rooms = classify(&rules);
        assert_eq!(rooms.len(), rules.terrains.len());
        let room_of = |key: &str| rules.id_of(key).and_then(|id| rooms.get(&id.0).copied());
        // The keys name the expectation only; the classification reads the data.
        assert_eq!(room_of("ter.forest"), Some(Room::Forest));
        assert_eq!(room_of("ter.mountain"), Some(Room::Rock));
        assert_eq!(room_of("ter.plain"), Some(Room::Open));
        assert_eq!(room_of("ter.coast"), Some(Room::Open));
        assert_eq!(room_of("ter.deep"), Some(Room::Open));
        assert_eq!(room_of("ter.space"), Some(Room::Space));
        for (id, room) in &rooms {
            println!("{:<14} {room:?}", rules.key(rom_rules::DefId(*id)));
        }
    }

    #[test]
    fn unknown_terrain_is_open_land_and_none_is_space() {
        let rooms = Rooms::from_table(BTreeMap::from([(7, Room::Forest)]));
        assert_eq!(rooms.room(Some(7)), Room::Forest);
        assert_eq!(rooms.room(Some(8)), Room::Open);
        assert_eq!(rooms.room(None), Room::Space);
    }
}
