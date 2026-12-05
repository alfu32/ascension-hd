// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The mixer stage (HD-5): the world's sounds take the reverb of the place the camera looks at,
//! and a gentle low-pass as the camera rises away from the ground.
//!
//! - **What it changes:** the background part of the Units and Buildings categories: shots,
//!   blows, engines, footsteps, hammering. Voices, alerts and the person's own cues (the
//!   foreground), the ambience beds and the announcements stay dry.
//! - **City:** among buildings the room's acoustics blend toward a city's ([`Room::City`]) as
//!   the place looked at is built up ([`city_share`]).
//! - **Reverb:** four damped combs and two all-passes a channel (a small Schroeder reverb), with
//!   the room's length, darkness and level ([`Acoustics::of`]); off rock, also an echo.
//! - **Distance:** a one-pole low-pass whose corner falls from open (near the ground) to 3 kHz
//!   (far above it); the reverb grows a little with the distance.
//! - **Engine:** the unit under direct control's engine up close joins the units' sound, dry
//!   ([`super::engine`], HD-6).
//! - Changes of surroundings glide over about a third of a second. The callback never
//!   allocates, locks or blocks: every buffer is made in [`HdMix::new`].

use rom_app::rom_audio::{Category, MixStage, Surroundings};

use super::engine::Engine;
use super::rooms::{Room, Rooms};

/// The low-pass corner near the ground, Hz: at or above it the low-pass is off.
pub const OPEN_HZ: f32 = 18_000.0;
/// The low-pass corner far above the ground, Hz.
pub const FAR_HZ: f32 = 3_000.0;
/// How long a change of surroundings takes, seconds (time constant).
pub const GLIDE_SECONDS: f32 = 0.35;

/// Comb delays at 44.1 kHz, left channel; the right adds [`SPREAD`] (as in the classic
/// Schroeder–Moorer reverbs, mutually prime).
const COMBS: [usize; 4] = [1116, 1188, 1277, 1356];
/// All-pass delays at 44.1 kHz, left channel.
const ALLPASSES: [usize; 2] = [556, 441];
/// Extra delay of the right channel's combs and all-passes, at 44.1 kHz: the stereo width.
const SPREAD: usize = 23;
/// The echo off rock: its delay, seconds, and how much of it returns.
const ECHO_SECONDS: f32 = 0.24;
const ECHO_FEEDBACK: f32 = 0.28;
/// The level into the combs: the reverb of white noise at `wet` 1 is about as loud as the noise.
const INPUT_GAIN: f32 = 0.07;
/// A tiny offset that keeps the feedback loops out of denormal numbers when the sound stops.
const ANTI_DENORMAL: f32 = 1e-20;

/// How a place sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Acoustics {
    /// Level of the reverb added to the sound (0: none).
    pub wet: f32,
    /// Feedback of the combs: the reverb's length.
    pub decay: f32,
    /// How much of the highs each pass through the combs loses (0 none, 1 all).
    pub damp: f32,
    /// Level of the echo.
    pub echo: f32,
    /// The low-pass corner, Hz.
    pub cutoff: f32,
}

impl Acoustics {
    /// The acoustics of a room heard with `surface` of the ground (1 near it, 0 far above).
    pub fn of(room: Room, surface: f32) -> Acoustics {
        let far = 1.0 - surface.clamp(0.0, 1.0);
        let (wet, decay, damp, echo) = match room {
            Room::Open => (0.07, 0.70, 0.45, 0.0),
            Room::Forest => (0.16, 0.80, 0.70, 0.0),
            Room::Rock => (0.12, 0.78, 0.30, 0.20),
            Room::City => (0.15, 0.74, 0.22, 0.10),
            Room::Space => {
                return Acoustics {
                    wet: 0.0,
                    decay: 0.5,
                    damp: 0.5,
                    echo: 0.0,
                    cutoff: OPEN_HZ,
                };
            }
        };
        Acoustics {
            wet: wet * (1.0 + 0.5 * far),
            decay,
            damp,
            echo,
            cutoff: OPEN_HZ * (FAR_HZ / OPEN_HZ).powf(far),
        }
    }

    /// `self` blended `t` (0…1) of the way toward `to`.
    pub fn blend(&self, to: &Acoustics, t: f32) -> Acoustics {
        let mut out = *self;
        out.glide(to, t.clamp(0.0, 1.0));
        out
    }

    /// Moves `self` by `t` (0…1) toward `to`.
    fn glide(&mut self, to: &Acoustics, t: f32) {
        self.wet += (to.wet - self.wet) * t;
        self.decay += (to.decay - self.decay) * t;
        self.damp += (to.damp - self.damp) * t;
        self.echo += (to.echo - self.echo) * t;
        // The corner glides on a log scale, as it is heard.
        self.cutoff *= (to.cutoff / self.cutoff).powf(t);
        // Arrive exactly, so space ends up with no reverb at all and the ground with no filter.
        if (self.wet - to.wet).abs() < 1e-4 && (self.echo - to.echo).abs() < 1e-4 {
            self.wet = to.wet;
            self.echo = to.echo;
        }
        if (self.cutoff / to.cutoff - 1.0).abs() < 1e-3 {
            self.cutoff = to.cutoff;
        }
    }
}

/// The HD mixer stage: one lane each for the units' and the buildings' world sounds.
pub struct HdMix {
    rooms: Rooms,
    target: Acoustics,
    lanes: [Lane; 2],
    /// The engine of the unit under direct control, up close (HD-6).
    engine: Engine,
}

impl HdMix {
    /// The stage for an output of `rate` frames a second; `rooms` names the room of a terrain.
    pub fn new(rate: u32, rooms: Rooms) -> HdMix {
        let open = Acoustics::of(Room::Open, 1.0);
        HdMix {
            rooms,
            target: open,
            lanes: [Lane::new(rate, open), Lane::new(rate, open)],
            engine: Engine::new(),
        }
    }

    /// The acoustics the stage is moving toward.
    pub fn target(&self) -> Acoustics {
        self.target
    }
}

impl MixStage for HdMix {
    fn process(&mut self, category: Category, foreground: bool, block: &mut [f32], rate: u32) {
        if foreground {
            return;
        }
        let lane = match category {
            Category::Units => &mut self.lanes[0],
            Category::Buildings => &mut self.lanes[1],
            Category::Environment | Category::Announcements => return,
        };
        lane.process(block, &self.target, rate);
        if category == Category::Units {
            // Close and dry, after the reverb; the units' volume and ducking still apply.
            self.engine.mix(block, rate);
        }
    }

    fn surroundings(&mut self, surroundings: &Surroundings) {
        if surroundings.in_space {
            self.target = Acoustics::of(Room::Space, surroundings.surface);
            return;
        }
        let room = self.rooms.room(surroundings.terrain);
        let ground = Acoustics::of(room, surroundings.surface);
        let city = Acoustics::of(Room::City, surroundings.surface);
        self.target = ground.blend(&city, city_share(surroundings.built_up));
    }
}

/// How much of a city's acoustics a place has when `built_up` of the ground about it is
/// covered by buildings: none in open land or by a lone house, all of it in a town's streets.
pub fn city_share(built_up: f32) -> f32 {
    let t = ((built_up - 0.06) / (0.35 - 0.06)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One stream's low-pass, reverb and echo, with their state from block to block.
struct Lane {
    now: Acoustics,
    low: [f32; 2],
    combs: [[Comb; 4]; 2],
    allpasses: [[Allpass; 2]; 2],
    echo: Delay,
}

impl Lane {
    fn new(rate: u32, start: Acoustics) -> Lane {
        let scale = |samples: usize| (samples as f32 * rate as f32 / 44_100.0).round() as usize;
        let combs = |spread: usize| COMBS.map(|d| Comb::new(scale(d + spread)));
        let allpasses = |spread: usize| ALLPASSES.map(|d| Allpass::new(scale(d + spread)));
        Lane {
            now: start,
            low: [0.0; 2],
            combs: [combs(0), combs(SPREAD)],
            allpasses: [allpasses(0), allpasses(SPREAD)],
            echo: Delay::new((ECHO_SECONDS * rate as f32) as usize),
        }
    }

    /// Changes one interleaved stereo block in place.
    fn process(&mut self, block: &mut [f32], target: &Acoustics, rate: u32) {
        let frames = block.len() / 2;
        if frames == 0 {
            return;
        }
        let rate = rate.max(1) as f32;
        self.now.glide(
            target,
            1.0 - (-(frames as f32) / (GLIDE_SECONDS * rate)).exp(),
        );
        let a = &self.now;
        // One-pole low-pass coefficient; 1 passes everything.
        let pass = if a.cutoff >= OPEN_HZ - 1.0 {
            1.0
        } else {
            1.0 - (-std::f32::consts::TAU * a.cutoff / rate).exp()
        };
        let (wet, decay, damp, echo) = (a.wet, a.decay, a.damp, a.echo);
        for frame in block.as_chunks_mut::<2>().0 {
            self.low[0] += pass * (frame[0] - self.low[0]);
            self.low[1] += pass * (frame[1] - self.low[1]);
            let (left, right) = (self.low[0], self.low[1]);
            let input = (left + right) * 0.5 * INPUT_GAIN + ANTI_DENORMAL;
            let mut out = [0.0f32; 2];
            for (side, out) in out.iter_mut().enumerate() {
                let mut sum = 0.0;
                for comb in &mut self.combs[side] {
                    sum += comb.run(input, decay, damp);
                }
                for allpass in &mut self.allpasses[side] {
                    sum = allpass.run(sum);
                }
                *out = sum;
            }
            let echoed = self.echo.run((left + right) * 0.5, ECHO_FEEDBACK, damp) * echo;
            frame[0] = left + out[0] * wet + echoed;
            frame[1] = right + out[1] * wet + echoed;
        }
    }
}

/// A feedback comb with a low-pass in its loop.
struct Comb {
    buffer: Vec<f32>,
    at: usize,
    store: f32,
}

impl Comb {
    fn new(length: usize) -> Comb {
        Comb {
            buffer: vec![0.0; length.max(1)],
            at: 0,
            store: 0.0,
        }
    }

    fn run(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buffer[self.at];
        self.store = out * (1.0 - damp) + self.store * damp;
        self.buffer[self.at] = input + self.store * feedback;
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        out
    }
}

/// A Schroeder all-pass (gain ½): diffuses without colouring.
struct Allpass {
    buffer: Vec<f32>,
    at: usize,
}

impl Allpass {
    fn new(length: usize) -> Allpass {
        Allpass {
            buffer: vec![0.0; length.max(1)],
            at: 0,
        }
    }

    fn run(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.at];
        let out = delayed - input;
        self.buffer[self.at] = input + delayed * 0.5;
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        out
    }
}

/// A delay with damped feedback: the echo.
struct Delay {
    comb: Comb,
}

impl Delay {
    fn new(length: usize) -> Delay {
        Delay {
            comb: Comb::new(length),
        }
    }

    fn run(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        self.comb.run(input + ANTI_DENORMAL, feedback, damp)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    const RATE: u32 = 48_000;

    fn on(room: Room, surface: f32) -> Surroundings {
        Surroundings {
            terrain: (room != Room::Space).then_some(room as u32),
            surface,
            in_space: room == Room::Space,
            daylight: 1.0,
            buildings: 0,
            built_up: 0.0,
        }
    }

    fn stage() -> HdMix {
        let table = [Room::Open, Room::Forest, Room::Rock]
            .map(|room| (room as u32, room))
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        HdMix::new(RATE, Rooms::from_table(table))
    }

    /// White noise from a fixed linear congruential sequence, interleaved stereo.
    fn noise(frames: usize, seed: u32) -> Vec<f32> {
        let mut x = seed;
        (0..frames * 2)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
            })
            .collect()
    }

    fn rms(block: &[f32]) -> f32 {
        (block.iter().map(|s| s * s).sum::<f32>() / block.len().max(1) as f32).sqrt()
    }

    /// Feeds `seconds` of `input` repeated through the units lane, in blocks of 256 frames, then
    /// as long again of silence; the output of the silent part (the tail).
    fn tail(stage: &mut HdMix, seconds: f32) -> Vec<f32> {
        let blocks = (seconds * RATE as f32 / 256.0) as usize;
        for i in 0..blocks {
            let mut block = noise(256, i as u32 + 1);
            stage.process(Category::Units, false, &mut block, RATE);
        }
        let mut out = Vec::new();
        for _ in 0..blocks {
            let mut block = vec![0.0; 512];
            stage.process(Category::Units, false, &mut block, RATE);
            out.extend_from_slice(&block);
        }
        out
    }

    #[test]
    fn voices_alerts_ambience_and_announcements_stay_dry() {
        let mut stage = stage();
        stage.surroundings(&on(Room::Forest, 0.0));
        let dry = noise(256, 7);
        for (category, foreground) in [
            (Category::Units, true),
            (Category::Buildings, true),
            (Category::Environment, false),
            (Category::Announcements, false),
        ] {
            let mut block = dry.clone();
            stage.process(category, foreground, &mut block, RATE);
            assert_eq!(block, dry, "{category:?} foreground {foreground}");
        }
    }

    #[test]
    fn space_has_no_reverb_and_the_ground_does() {
        let mut space = stage();
        space.surroundings(&on(Room::Space, 1.0));
        // Let the stage glide from open land to space first.
        tail(&mut space, 2.0);
        assert!(rms(&tail(&mut space, 0.5)) < 1e-6, "no tail in space");

        let mut open = stage();
        open.surroundings(&on(Room::Open, 1.0));
        let mut forest = stage();
        forest.surroundings(&on(Room::Forest, 1.0));
        tail(&mut forest, 2.0);
        let open_tail = rms(&tail(&mut open, 0.5));
        let forest_tail = rms(&tail(&mut forest, 0.5));
        assert!(
            open_tail > 1e-4,
            "open land has a short reverb: {open_tail}"
        );
        assert!(
            forest_tail > open_tail,
            "a forest rings longer: {forest_tail} > {open_tail}"
        );
    }

    #[test]
    fn a_built_up_place_sounds_like_a_city() {
        assert_eq!(city_share(0.0), 0.0);
        assert_eq!(city_share(0.05), 0.0, "a lone house is still open land");
        assert_eq!(city_share(0.5), 1.0);
        let city = Acoustics::of(Room::City, 1.0);
        let open = Acoustics::of(Room::Open, 1.0);
        assert!(city.wet > open.wet && city.damp < open.damp && city.echo > 0.0);

        let mut town = stage();
        town.surroundings(&Surroundings {
            buildings: 12,
            built_up: 0.6,
            ..on(Room::Forest, 1.0)
        });
        let t = town.target();
        for (a, b) in [
            (t.wet, city.wet),
            (t.decay, city.decay),
            (t.damp, city.damp),
        ] {
            assert!((a - b).abs() < 1e-5, "the streets, whatever the terrain");
        }
        assert!((t.echo - city.echo).abs() < 1e-5 && (t.cutoff - city.cutoff).abs() < 1.0);
        let mut edge = stage();
        edge.surroundings(&Surroundings {
            buildings: 3,
            built_up: 0.2,
            ..on(Room::Open, 1.0)
        });
        let between = edge.target();
        assert!(between.wet > open.wet && between.wet < city.wet);
        let mut space = stage();
        space.surroundings(&Surroundings {
            built_up: 1.0,
            ..on(Room::Space, 1.0)
        });
        assert_eq!(space.target().wet, 0.0, "no city in space");
    }

    #[test]
    fn the_reverb_is_quieter_than_the_sound_and_never_runs_away() {
        let mut stage = stage();
        stage.surroundings(&on(Room::Rock, 0.0));
        let mut loudest = 0.0f32;
        for i in 0..2_000 {
            let mut block = noise(256, i + 1);
            let dry = rms(&block);
            stage.process(Category::Buildings, false, &mut block, RATE);
            let peak = block.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            loudest = loudest.max(peak);
            assert!(
                rms(&block) < dry * 1.6,
                "block {i}: the stage adds too much"
            );
        }
        assert!(loudest < 2.0, "{loudest}");
        let after = tail(&mut stage, 3.0);
        let end = &after[after.len() - 4096..];
        assert!(rms(end) < 1e-4, "the tail dies away: {}", rms(end));
    }

    #[test]
    fn rising_from_the_ground_darkens_the_sound() {
        assert_eq!(Acoustics::of(Room::Open, 1.0).cutoff, OPEN_HZ);
        let far = Acoustics::of(Room::Open, 0.0);
        assert!((far.cutoff - FAR_HZ).abs() < 1.0);
        assert!(far.wet > Acoustics::of(Room::Open, 1.0).wet);
        assert_eq!(Acoustics::of(Room::Space, 0.0).cutoff, OPEN_HZ);
        // A high tone loses more than half its level far above the ground.
        let mut stage = stage();
        stage.surroundings(&on(Room::Open, 0.0));
        let tone = |i: usize| (i as f32 * std::f32::consts::TAU * 9_000.0 / RATE as f32).sin();
        let mut level = 0.0;
        for b in 0..400 {
            let mut block: Vec<f32> = (0..256).flat_map(|i| [tone(b * 256 + i); 2]).collect();
            stage.process(Category::Units, false, &mut block, RATE);
            level = rms(&block);
        }
        assert!(level < 0.707 * 0.5, "{level}");
    }

    #[test]
    fn the_stage_is_cheap() {
        let mut stage = stage();
        stage.surroundings(&on(Room::Rock, 0.5));
        let mut block = noise(256, 3);
        let started = std::time::Instant::now();
        // Ten seconds of sound: eight calls a block (two lanes processed, six passed).
        let blocks = 10 * RATE as usize / 256;
        for _ in 0..blocks {
            for category in Category::ALL {
                stage.process(category, false, &mut block, RATE);
                stage.process(category, true, &mut block, RATE);
            }
        }
        let spent = started.elapsed();
        println!("10 s of sound through the stage: {spent:?}");
        // Generous for a debug build on a busy machine; a release build is far below.
        assert!(spent.as_secs_f32() < 5.0, "{spent:?}");
    }
}
