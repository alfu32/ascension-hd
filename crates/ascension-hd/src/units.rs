// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! How each unit looks and sounds under direct control in HD (HD-6), read from its data in the
//! rules, never its key's meaning:
//!
//! - its weapon in first person ([`Arms`]), from what its main weapon throws and the age it
//!   comes in;
//! - the kind of shot it fires (for the muzzle flash's colour);
//! - its top speed, for the motion blur;
//! - its engine: the HD recording that plays for its moving sound (`<key>.moving` in the game's
//!   sound names, as `assets/sound/map.txt` assigns it).
//!
//! The table is learned once a process by [`crate::rules::learn`]; until then every unit is
//! [`UnitLook::UNKNOWN`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use rom_app::rom_render::ProjectileKind;
use rom_rules::{Projectile, Rules};

use crate::sound::engine;

/// What a soldier holds in first person: one simple procedural weapon for each kind of arms of
/// its era.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arms {
    /// Nothing in hand (no weapon).
    #[default]
    None,
    /// A spear: melee in the first two ages.
    Spear,
    /// A sword: melee from the third age on.
    Sword,
    /// A sling and its stone.
    Sling,
    /// A bow with an arrow nocked.
    Bow,
    /// A crossbow.
    Crossbow,
    /// A muzzle-loading musket: bullets up to the fifth age.
    Musket,
    /// A bolt-action rifle: bullets in the sixth age.
    Rifle,
    /// An automatic rifle with a magazine: bullets from the seventh age on.
    AutoRifle,
    /// A shoulder-fired launcher: rockets and missiles.
    Launcher,
    /// An energy rifle with glowing coils: plasma, beams and rail shots.
    Energy,
}

impl Arms {
    /// The arms of a soldier whose main weapon throws `projectile` (`None` without a weapon),
    /// in the age of ordinal `age` (0 the first).
    pub fn of(projectile: Option<Projectile>, age: i64) -> Arms {
        match projectile {
            None => Arms::None,
            Some(Projectile::None) if age <= 1 => Arms::Spear,
            Some(Projectile::None) => Arms::Sword,
            Some(Projectile::Stone) => Arms::Sling,
            Some(Projectile::Arrow) => Arms::Bow,
            Some(Projectile::Bolt) => Arms::Crossbow,
            Some(Projectile::Rocket | Projectile::Missile) => Arms::Launcher,
            Some(Projectile::Plasma | Projectile::Beam | Projectile::Railgun) => Arms::Energy,
            Some(
                Projectile::Bullet | Projectile::Shell | Projectile::Torpedo | Projectile::Drone,
            ) => match age {
                ..=4 => Arms::Musket,
                5 => Arms::Rifle,
                _ => Arms::AutoRifle,
            },
        }
    }
}

/// What HD knows of one unit type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitLook {
    /// Its weapon in first person.
    pub arms: Arms,
    /// What its main weapon throws, as drawn in flight; `None` for a blow or no weapon.
    pub shot: Option<ProjectileKind>,
    /// Its top speed, tiles a game second (0 when it does not move).
    pub top_speed: f32,
    /// The recording of its moving sound ([`engine::stems`]), if HD has one: its engine for a
    /// vehicle, an aircraft or a ship (a soldier's footsteps are not played up close).
    pub engine: Option<u16>,
}

impl UnitLook {
    /// A unit HD knows nothing of yet: no weapon, no engine.
    pub const UNKNOWN: UnitLook = UnitLook {
        arms: Arms::None,
        shot: None,
        top_speed: 0.0,
        engine: None,
    };
}

/// The look of every unit type, by definition id, once learned.
static LEARNED: OnceLock<BTreeMap<u32, UnitLook>> = OnceLock::new();

/// Keeps the table read from the rules; the first set stays.
pub fn set_learned(table: BTreeMap<u32, UnitLook>) {
    let _ = LEARNED.set(table);
}

/// The look of the unit type `type_id` (its definition id in the rules); [`UnitLook::UNKNOWN`]
/// until the rules are read or for a type they do not have.
pub fn look(type_id: u32) -> UnitLook {
    LEARNED
        .get()
        .and_then(|table| table.get(&type_id).copied())
        .unwrap_or(UnitLook::UNKNOWN)
}

/// The look of every unit type that moves in `rules`.
pub fn learn(rules: &Rules) -> BTreeMap<u32, UnitLook> {
    rules
        .entity_types
        .values()
        .filter_map(|et| {
            let movement = et.movement.as_ref()?;
            // The main weapon, as the game's direct-control panel picks it.
            let main = et.weapons.iter().max_by_key(|w| (w.damage, w.id));
            let age = et
                .first_age_id
                .and_then(|id| rules.ages.get(&id))
                .map_or(0, |a| a.ordinal);
            let projectile = main.map(|w| w.projectile);
            let moving = format!("{}.moving", rules.key(et.id));
            Some((
                et.id.0,
                UnitLook {
                    arms: Arms::of(projectile, age),
                    shot: projectile.and_then(shot_kind),
                    top_speed: movement.speed as f32 / 1000.0,
                    engine: engine::stem_for(&moving),
                },
            ))
        })
        .collect()
}

/// How a projectile is drawn in flight (as the game maps it); `None` for a blow.
pub fn shot_kind(projectile: Projectile) -> Option<ProjectileKind> {
    use ProjectileKind as Kind;
    Some(match projectile {
        Projectile::None => return None,
        Projectile::Arrow => Kind::Arrow,
        Projectile::Bolt => Kind::Bolt,
        Projectile::Stone => Kind::Stone,
        Projectile::Bullet => Kind::Bullet,
        Projectile::Shell => Kind::Shell,
        Projectile::Rocket => Kind::Rocket,
        Projectile::Missile => Kind::Missile,
        Projectile::Torpedo => Kind::Torpedo,
        Projectile::Beam => Kind::Beam,
        Projectile::Plasma => Kind::Plasma,
        Projectile::Railgun => Kind::Railgun,
        Projectile::Drone => Kind::Drone,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arms_follow_the_weapon_and_the_age() {
        assert_eq!(Arms::of(None, 6), Arms::None);
        assert_eq!(Arms::of(Some(Projectile::None), 0), Arms::Spear);
        assert_eq!(Arms::of(Some(Projectile::None), 2), Arms::Sword);
        assert_eq!(Arms::of(Some(Projectile::Arrow), 0), Arms::Bow);
        assert_eq!(Arms::of(Some(Projectile::Bolt), 2), Arms::Crossbow);
        assert_eq!(Arms::of(Some(Projectile::Bullet), 3), Arms::Musket);
        assert_eq!(Arms::of(Some(Projectile::Bullet), 5), Arms::Rifle);
        assert_eq!(Arms::of(Some(Projectile::Bullet), 7), Arms::AutoRifle);
        assert_eq!(Arms::of(Some(Projectile::Rocket), 7), Arms::Launcher);
        assert_eq!(Arms::of(Some(Projectile::Plasma), 11), Arms::Energy);
    }

    #[test]
    fn the_units_of_the_rules_get_their_looks() {
        let rules = rom_match::content::load_rules().expect("the game's rules");
        let table = learn(&rules);
        let of = |key: &str| {
            let id = rules.id_of(key).expect(key);
            *table.get(&id.0).expect(key)
        };
        // The keys name the expectation only; the looks are read from the data.
        let rifleman = of("unit.rifleman");
        assert_eq!(rifleman.arms, Arms::Rifle);
        assert_eq!(rifleman.shot, Some(ProjectileKind::Bullet));
        assert_eq!(of("unit.spearman").arms, Arms::Spear);
        assert_eq!(of("unit.musketeer").arms, Arms::Musket);
        let jet = of("unit.jet_fighter");
        assert!((jet.top_speed - 4.0).abs() < 1e-6);
        assert_eq!(
            jet.engine.map(|s| engine::stems()[usize::from(s)]),
            Some("jet")
        );
        let tank = of("unit.tank");
        assert!(tank.engine.is_some(), "a tank's tracks");
        assert!(table.len() > 50, "every unit that moves");
    }
}
