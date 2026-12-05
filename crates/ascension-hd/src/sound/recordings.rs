// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The recorded sounds (HD-5): CC0 recordings (`assets/sound/SOURCES.md`), trimmed, levelled to
//! the community mix and embedded, each played in place of the generated sounds that
//! `assets/sound/map.txt` names. A sound the map does not name keeps the generated one.

use std::collections::BTreeMap;
use std::sync::Arc;

use rom_app::rom_audio::SoundOverrides;

include!(concat!(env!("OUT_DIR"), "/recordings.rs"));

/// Which recording plays in place of which generated sound: one `<sound name> <recording>` a
/// line; `#` starts a comment.
pub const MAP: &str = include_str!("../../../../assets/sound/map.txt");

/// The pairs of [`MAP`]: (the game's sound name, the recording's name), in file order.
pub fn assignments() -> impl Iterator<Item = (&'static str, &'static str)> {
    MAP.lines().filter_map(|line| {
        let line = line.split('#').next().unwrap_or("").trim();
        let (name, recording) = line.split_once(char::is_whitespace)?;
        Some((name, recording.trim()))
    })
}

/// The embedded recording of this name (its file name without `.ogg`).
pub fn recording(name: &str) -> Option<&'static [u8]> {
    RECORDINGS
        .binary_search_by(|(n, _)| n.cmp(&name))
        .ok()
        .map(|i| RECORDINGS[i].1)
}

/// The game's sounds replaced by the recordings; each recording is held once, however many
/// names it plays for.
pub fn overrides() -> SoundOverrides {
    let mut held: BTreeMap<&str, Arc<[u8]>> = BTreeMap::new();
    let mut overrides = SoundOverrides::new();
    for (name, stem) in assignments() {
        let Some(bytes) = recording(stem) else {
            continue;
        };
        let file = held.entry(stem).or_insert_with(|| Arc::from(bytes));
        // A name the game does not play is refused; the map is checked against the pinned
        // release by the tests below.
        overrides.insert(name, Arc::clone(file));
    }
    overrides
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use rom_app::rom_audio::{Pcm, SoundBank, SoundId, decode};

    use super::*;

    /// The longest one-shot and the longest loop, seconds: a long file starts late the first
    /// time it plays (public docs/hd-seams.md).
    const LONGEST_SHOT: f32 = 4.5;
    const LONGEST_LOOP: f32 = 22.0;

    fn decoded() -> BTreeMap<&'static str, Pcm> {
        RECORDINGS
            .iter()
            .map(|(name, bytes)| (*name, decode(name, bytes).expect("decodes")))
            .collect()
    }

    #[test]
    fn every_recording_decodes_and_is_short() {
        assert!(!RECORDINGS.is_empty());
        for (name, pcm) in decoded() {
            assert_eq!(pcm.rate, 48_000, "{name}: 48 kHz");
            let longest = if pcm.loop_start > 0 {
                LONGEST_LOOP
            } else {
                LONGEST_SHOT
            };
            assert!(pcm.seconds() <= longest, "{name}: {} s", pcm.seconds());
            let peak = pcm
                .samples
                .iter()
                .map(|s| s.unsigned_abs())
                .max()
                .unwrap_or(0);
            // −3 dBFS is 23 197 of 32 767: the community files' ceiling.
            assert!(peak <= 23_197, "{name}: peak {peak}");
            assert!(peak > 2_000, "{name}: nearly silent");
        }
    }

    #[test]
    fn the_map_names_only_game_sounds_and_embedded_recordings() {
        let mut seen = BTreeSet::new();
        for (name, stem) in assignments() {
            assert!(
                SoundId::from_name(name).is_some(),
                "{name}: not a sound the game plays at the pinned tag"
            );
            assert!(recording(stem).is_some(), "{name}: no recording {stem}");
            assert!(seen.insert(name), "{name} is mapped twice");
        }
        let used: BTreeSet<&str> = assignments().map(|(_, stem)| stem).collect();
        for (stem, _) in RECORDINGS {
            assert!(
                used.contains(stem),
                "{stem}.ogg is embedded but plays for no sound"
            );
        }
        assert_eq!(overrides().len(), seen.len());
    }

    #[test]
    fn loops_replace_loops_and_shots_replace_shots() {
        let recordings = decoded();
        for (name, stem) in assignments() {
            let id = SoundId::from_name(name).expect("a game sound");
            let generated = decode(name, id.bytes()).expect("the game's sound decodes");
            let recorded = &recordings[stem];
            assert_eq!(
                generated.loop_start > 0,
                recorded.loop_start > 0,
                "{name} → {stem}: a loop must replace a loop (LOOPSTART, LOOPLENGTH)"
            );
        }
    }

    #[test]
    fn families_are_replaced_whole() {
        let mapped: BTreeSet<&str> = assignments().map(|(name, _)| name).collect();
        let families: BTreeSet<&str> = mapped
            .iter()
            .map(|name| SoundId::from_name(name).expect("a game sound").family())
            .collect();
        for family in families {
            for id in SoundId::variants(family) {
                assert!(
                    mapped.contains(id.name()),
                    "{}: its family {family} is replaced, so every variation is",
                    id.name()
                );
            }
        }
    }

    #[test]
    fn the_bank_plays_the_recordings_in_place_of_the_generated_sounds() {
        let (name, stem) = assignments().next().expect("a mapped sound");
        let id = SoundId::from_name(name).expect("a game sound");
        let bank = SoundBank::lazy_with(overrides());
        let played = bank.load(id).expect("decodes").samples.clone();
        assert_eq!(played, decoded()[stem].samples);
        let generated = decode(name, id.bytes()).expect("decodes").samples;
        assert_ne!(played, generated);
    }

    /// The list the card asks for: which of the game's sounds have a recording and which keep
    /// the generated sound, by kind (`cargo test -- --nocapture recorded_and_generated`).
    #[test]
    fn recorded_and_generated() {
        let mapped: BTreeMap<&str, &str> = assignments().collect();
        let mut by_kind: BTreeMap<String, (Vec<&str>, Vec<&str>)> = BTreeMap::new();
        for id in SoundId::all() {
            let name = id.name();
            let kind = kind_of(name);
            let entry = by_kind.entry(kind).or_default();
            if mapped.contains_key(name) {
                entry.0.push(name);
            } else {
                entry.1.push(name);
            }
        }
        let mut recorded = 0;
        println!("{:<22} {:>9} {:>10}", "kind", "recorded", "generated");
        for (kind, (yes, no)) in &by_kind {
            println!("{kind:<22} {:>9} {:>10}", yes.len(), no.len());
            recorded += yes.len();
        }
        println!("recorded {recorded} of {} sounds", SoundId::count());
        for (kind, (yes, no)) in &by_kind {
            if !yes.is_empty() && !no.is_empty() {
                println!("{kind}: keep the generated sound: {}", no.join(" "));
            }
        }
        assert_eq!(recorded, mapped.len());
        // Voices, interface cues and building motifs stay generated (spoken lines and music).
        for kind in ["voice", "ui", "bld.select", "bld.train_done"] {
            assert_eq!(by_kind[kind].0.len(), 0, "{kind} keeps the generated sound");
        }
    }

    /// `unit.rifleman.fire.2` → `unit.fire`; `act.hammer_wood.1` → `act.hammer_wood`;
    /// `voice.…` → `voice`.
    fn kind_of(name: &str) -> String {
        let parts: Vec<&str> = name.split('.').collect();
        match parts[0] {
            "unit" | "bld" if parts.len() > 2 => {
                let event = parts[2].trim_end_matches(|c: char| c.is_ascii_digit());
                let event = event.strip_suffix("_slot").unwrap_or(event);
                format!("{}.{event}", parts[0])
            }
            "act" | "ambient" if parts.len() > 1 => format!("{}.{}", parts[0], parts[1]),
            first => first.to_owned(),
        }
    }
}
