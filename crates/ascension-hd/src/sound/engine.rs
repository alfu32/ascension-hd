// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The engine of the unit under direct control, heard up close (HD-6): the HD recording of its
//! moving sound (a jet, tracks, a ship's engine), looped by the mixer stage into the units'
//! sound, its level and pitch following the unit's speed and how close the camera sits.
//!
//! The render thread says each frame what should play ([`cue`]); the audio thread reads it
//! without locking ([`Engine::mix`]). A recording is decoded on a thread of its own the first
//! time it is cued, and plays once it is ready. The game's own moving sound of the unit plays as
//! before; this is the close layer over it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{LazyLock, OnceLock};

use rom_app::rom_audio::decode;

use super::recordings;

/// The recordings that play for some unit's moving sound (`<unit key>.moving`), sorted: what
/// an index of [`cue`] names.
pub fn stems() -> &'static [&'static str] {
    static STEMS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
        let mut stems: Vec<&'static str> = recordings::assignments()
            .filter(|(name, _)| name.ends_with(".moving"))
            .map(|(_, stem)| stem)
            .filter(|stem| recordings::recording(stem).is_some())
            .collect();
        stems.sort_unstable();
        stems.dedup();
        stems
    });
    &STEMS
}

/// The index in [`stems`] of the recording that plays for the game's sound `name`.
pub fn stem_for(name: &str) -> Option<u16> {
    let (_, stem) = recordings::assignments().find(|(n, _)| *n == name)?;
    let i = stems().binary_search(&stem).ok()?;
    u16::try_from(i).ok()
}

/// What the render thread asks to hear: a recording (or none), its level and its pitch.
struct Cue {
    /// Index into [`stems`], or `u32::MAX` for none.
    stem: AtomicU32,
    /// `f32` bits: the level, 0 to 1.
    gain: AtomicU32,
    /// `f32` bits: the playback speed, 1 as recorded.
    pitch: AtomicU32,
}

static CUE: Cue = Cue {
    stem: AtomicU32::new(u32::MAX),
    gain: AtomicU32::new(0),
    pitch: AtomicU32::new(0x3F80_0000),
};

/// One decoded engine loop, mono.
struct Loop {
    samples: Vec<f32>,
    start: usize,
    frames: usize,
    rate: u32,
}

/// The decoded loops, one slot a stem, filled the first time each is cued.
static LOOPS: LazyLock<Vec<OnceLock<Loop>>> =
    LazyLock::new(|| stems().iter().map(|_| OnceLock::new()).collect());
static ASKED: LazyLock<Vec<AtomicBool>> =
    LazyLock::new(|| stems().iter().map(|_| AtomicBool::new(false)).collect());

/// Asks for `stem` to play at `gain` (0 to 1) and `pitch` (1 as recorded), or for silence with
/// `None`. Called by the render thread each frame; never blocks.
pub fn cue(stem: Option<u16>, gain: f32, pitch: f32) {
    if let Some(stem) = stem {
        prepare(usize::from(stem));
    }
    CUE.stem
        .store(stem.map_or(u32::MAX, u32::from), Ordering::Relaxed);
    CUE.gain
        .store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    CUE.pitch
        .store(pitch.clamp(0.25, 4.0).to_bits(), Ordering::Relaxed);
}

/// What is cued now: the stem, its level and its pitch.
pub fn cued() -> (Option<u16>, f32, f32) {
    let stem = CUE.stem.load(Ordering::Relaxed);
    (
        u16::try_from(stem).ok(),
        f32::from_bits(CUE.gain.load(Ordering::Relaxed)),
        f32::from_bits(CUE.pitch.load(Ordering::Relaxed)),
    )
}

/// Starts decoding `stem` on a thread of its own, once.
fn prepare(stem: usize) {
    let Some(asked) = ASKED.get(stem) else {
        return;
    };
    if asked.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("hd-engine-decode".to_owned())
        .spawn(move || {
            if let Some(engine) = decode_loop(stem) {
                let _ = LOOPS[stem].set(engine);
            }
        });
    if let Err(e) = spawned {
        eprintln!("ascension-hd: no engine sound up close ({e})");
    }
}

/// Decodes the recording `stem` to a mono loop.
fn decode_loop(stem: usize) -> Option<Loop> {
    let name = stems().get(stem)?;
    let bytes = recordings::recording(name)?;
    let pcm = match decode(name, bytes) {
        Ok(pcm) => pcm,
        Err(e) => {
            eprintln!("ascension-hd: engine {name}: {e}");
            return None;
        }
    };
    let channels = usize::from(pcm.channels.max(1));
    let samples: Vec<f32> = pcm
        .samples
        .chunks(channels)
        .map(|frame| {
            frame.iter().map(|&s| f32::from(s)).sum::<f32>() / (channels as f32 * 32_768.0)
        })
        .collect();
    let frames = samples.len();
    let (start, length) = if pcm.loop_frames > 0 && pcm.loop_start + pcm.loop_frames <= frames {
        (pcm.loop_start, pcm.loop_frames)
    } else {
        (0, frames)
    };
    (length > 1).then_some(Loop {
        samples,
        start,
        frames: length,
        rate: pcm.rate,
    })
}

/// How fast the level follows the cue, seconds (time constant): no clicks when the throttle
/// opens or the camera moves.
const GLIDE_SECONDS: f32 = 0.12;
/// The level of the loop at a cue of 1, against the units' other sounds.
const LEVEL: f32 = 0.55;

/// The engine loop as the audio thread plays it.
#[derive(Debug, Default)]
pub struct Engine {
    /// The stem playing (it fades out before another starts).
    stem: Option<usize>,
    /// Where in the loop, frames of the recording.
    at: f64,
    /// The level now.
    gain: f32,
}

impl Engine {
    /// The engine player, made where allocation is allowed (the stage's factory): its tables
    /// are set up here, never on the audio callback.
    pub fn new() -> Engine {
        LazyLock::force(&LOOPS);
        LazyLock::force(&ASKED);
        Engine::default()
    }

    /// Adds the cued engine to one interleaved stereo block at `rate` frames a second. Never
    /// allocates, locks or blocks.
    pub fn mix(&mut self, block: &mut [f32], rate: u32) {
        let (cued, gain, pitch) = cued();
        let cued = cued.map(usize::from);
        let target = if cued == self.stem { gain } else { 0.0 };
        if self.stem.is_none() || (self.gain < 1e-4 && cued != self.stem) {
            // Silent: switch to what is cued, from the start of its loop.
            self.stem = cued;
            self.at = 0.0;
        }
        let Some(engine) = self.stem.and_then(|s| LOOPS.get(s)?.get()) else {
            self.gain = 0.0;
            return;
        };
        let frames = block.len() / 2;
        if frames == 0 || (target <= 0.0 && self.gain <= 1e-4) {
            self.gain = target.min(self.gain);
            return;
        }
        let rate = rate.max(1) as f32;
        let k = 1.0 - (-1.0 / (GLIDE_SECONDS * rate)).exp();
        let step = f64::from(pitch * engine.rate as f32 / rate);
        let length = engine.frames as f64;
        for frame in block.as_chunks_mut::<2>().0 {
            self.gain += (target - self.gain) * k;
            let i = self.at.floor();
            let t = (self.at - i) as f32;
            let a = engine.start + i as usize;
            let b = engine.start + ((i as usize + 1) % engine.frames);
            let s = engine.samples[a] + (engine.samples[b] - engine.samples[a]) * t;
            let out = s * self.gain * LEVEL;
            frame[0] += out;
            frame[1] += out;
            self.at += step;
            if self.at >= length {
                self.at -= length;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engines_are_the_moving_sounds_recordings() {
        let stems = stems();
        assert!(stems.contains(&"jet") && stems.contains(&"tracks.1"));
        assert!(stems.windows(2).all(|w| w[0] < w[1]), "sorted, each once");
        let jet = stem_for("unit.jet_fighter.moving").expect("a jet's engine");
        assert_eq!(stems[usize::from(jet)], "jet");
        assert_eq!(
            stem_for("unit.jet_fighter.fire.1"),
            None,
            "not a moving sound"
        );
        assert_eq!(stem_for("unit.nothing.moving"), None);
    }

    #[test]
    fn every_engine_decodes_to_a_loop() {
        for stem in 0..stems().len() {
            let engine = decode_loop(stem).expect("decodes");
            assert!(
                engine.frames > engine.rate as usize / 4,
                "{}",
                stems()[stem]
            );
            assert!(engine.start + engine.frames <= engine.samples.len());
            let peak = engine.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.05 && peak <= 1.0, "{}: {peak}", stems()[stem]);
        }
    }

    #[test]
    fn the_engine_plays_what_is_cued_and_fades_away() {
        let jet = stem_for("unit.jet_fighter.moving").unwrap();
        // Decode here rather than on the helper thread, so the test does not wait.
        let _ = LOOPS[usize::from(jet)].set(decode_loop(usize::from(jet)).unwrap());
        ASKED[usize::from(jet)].store(true, Ordering::Relaxed);
        let mut engine = Engine::default();
        let rms = |b: &[f32]| (b.iter().map(|s| s * s).sum::<f32>() / b.len() as f32).sqrt();
        cue(Some(jet), 1.0, 1.0);
        let mut loud = 0.0;
        for _ in 0..200 {
            let mut block = vec![0.0f32; 512];
            engine.mix(&mut block, 48_000);
            loud = rms(&block);
            assert!(block.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
        assert!(loud > 0.01, "the jet is heard: {loud}");
        cue(None, 0.0, 1.0);
        let mut quiet = 1.0;
        for _ in 0..200 {
            let mut block = vec![0.0f32; 512];
            engine.mix(&mut block, 48_000);
            quiet = rms(&block);
        }
        assert!(quiet < 1e-4, "silent once nothing is cued: {quiet}");
    }
}
