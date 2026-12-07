// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The winter lights (HD-9), drawn through the game's `winter_lights` hook. The public game
//! chooses the buildings, places the strings along their eaves and hands each point over with its
//! colour, its phase in the flicker and how deep in winter its building is; HD never decides
//! which buildings carry them. Each point is drawn as a bright core and a soft halo, added to the
//! picture so the bloom (HD-2) takes them up, strongest at dusk and at night and faint by day,
//! with a richer flicker than the game's: two slow waves, a chase along the string and now and
//! then a twinkle, each point at its own phase.
//!
//! `ASCENSION_HD_LIGHTS=off` hands them back to the game's own points.

use rom_app::rom_render::raylib::prelude::RaylibDraw;
use rom_app::rom_render::{FrameContext, WinterLight};

use super::glow::{self, Mesh, normalize};
use super::weather::smoothstep;

/// The environment variable that turns the HD lights off (`off`, `0` or `false`): the game draws
/// its own points then.
pub const LIGHTS_SETTING: &str = "ASCENSION_HD_LIGHTS";

/// Whether the setting's value turns the lights off.
pub fn off_from_setting(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "false")
    )
}

/// The HD winter lights: the soft shapes built each frame.
#[derive(Debug, Default)]
pub struct Lights {
    off: bool,
    mesh: Mesh,
}

impl Lights {
    /// The lights as the environment sets them.
    pub fn load() -> Lights {
        Lights {
            off: off_from_setting(std::env::var(LIGHTS_SETTING).ok().as_deref()),
            mesh: Mesh::default(),
        }
    }

    /// Draws `lights` into the world pass; `true` when drawn (the game then draws none).
    pub fn draw<D: RaylibDraw>(
        &mut self,
        world: &mut D,
        lights: &[WinterLight],
        frame: &FrameContext,
    ) -> bool {
        if self.off {
            return false;
        }
        self.build(lights, frame);
        glow::draw(world, &self.mesh);
        true
    }

    /// Builds the shapes of `lights` as seen in `frame`.
    pub fn build(&mut self, lights: &[WinterLight], frame: &FrameContext) {
        self.mesh.begin(frame.eye, frame.eye);
        let sun = normalize(frame.toward_sun);
        let pixel = frame.fovy.to_radians() / frame.size.1.max(1) as f32;
        for light in lights {
            let sun_height = glow::dot(normalize(light.position), sun);
            let level = brightness(light, sun_height, frame.time);
            if level < 0.03 {
                continue;
            }
            let away = glow::length(glow::sub(light.position, frame.eye));
            // A few pixels across at any distance, never a speck.
            let px = (away * pixel).max(0.012);
            let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0) as u8;
            // One soft point: a bright, nearly white middle in the light's colour fading to
            // nothing at the rim. The bloom adds the halo.
            let core = light.colour.map(|c| channel(0.2 + 0.8 * c));
            let alpha = (1.5 * level).clamp(0.0, 1.0);
            self.mesh.point(
                light.position,
                px * 5.5,
                [core[0], core[1], core[2], (alpha * 255.0) as u8],
            );
        }
    }

    /// Vertices built for the last frame.
    pub fn vertices(&self) -> usize {
        self.mesh.len()
    }
}

/// How brightly a light shines, 0 to about 1: faint by day (`sun_height` the sun's height at the
/// light, -1 to 1), full at dusk and at night, gentle waves, a chase along the string and a twinkle,
/// each at the light's own phase; none in a building's mild winter.
pub fn brightness(light: &WinterLight, sun_height: f32, time: f32) -> f32 {
    let dark = 1.0 - smoothstep(-0.06, 0.28, sun_height);
    let winter = smoothstep(0.0, 0.35, light.strength);
    let p = light.phase;
    let chase = 0.5 + 0.5 * (time * 2.1 - p * 37.0).sin();
    let waves = 0.62 + 0.24 * (time * 7.3 + p * 91.0).sin() + 0.14 * (time * 12.7 + p * 53.0).sin();
    let twinkle = (time * 1.3 + p * 211.0).sin().max(0.0).powi(14) * 0.6;
    winter * (0.16 + 0.84 * dark) * (0.3 + 0.7 * chase) * (waves + twinkle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(phase: f32, strength: f32) -> WinterLight {
        WinterLight {
            position: [0.0, 50.0, 0.0],
            colour: [1.0, 0.2, 0.1],
            phase,
            strength,
            building: 1,
        }
    }

    #[test]
    fn the_setting_turns_the_lights_off() {
        assert!(!off_from_setting(None));
        assert!(!off_from_setting(Some("on")));
        assert!(off_from_setting(Some(" OFF ")));
        assert!(off_from_setting(Some("0")));
    }

    #[test]
    fn the_lights_shine_most_at_night_and_least_by_day() {
        let l = light(0.37, 1.0);
        let (mut day, mut night) = (0.0_f32, 0.0_f32);
        for k in 0..400 {
            let t = k as f32 * 0.1;
            day += brightness(&l, 0.8, t);
            night += brightness(&l, -0.4, t);
        }
        assert!(night > 4.0 * day, "night {night} against day {day}");
        assert!(day > 0.0, "faint by day, not gone");
    }

    #[test]
    fn the_lights_come_with_the_winter() {
        let (mild, deep) = (light(0.5, 0.0), light(0.5, 1.0));
        for k in 0..50 {
            let t = k as f32 * 0.2;
            assert_eq!(brightness(&mild, -0.5, t), 0.0);
            assert!(brightness(&deep, -0.5, t) >= 0.0);
        }
    }

    #[test]
    fn a_light_is_one_small_soft_point_and_dark_ones_are_skipped() {
        let lights: Vec<WinterLight> = (0..200).map(|k| light(k as f32 / 200.0, 1.0)).collect();
        let at = |sun: [f32; 3]| {
            let frame = FrameContext {
                eye: [0.0, 60.0, 0.0],
                toward_sun: sun,
                fovy: 45.0,
                size: (1280, 800),
                time: 3.0,
                ..FrameContext::default()
            };
            let mut l = Lights::default();
            l.build(&lights, &frame);
            l.vertices()
        };
        let night = at([0.0, -1.0, 0.0]);
        let day = at([0.0, 1.0, 0.0]);
        assert!(night > 0 && night <= 200 * 18, "six triangles at most each");
        assert!(day < night, "fewer by day: {day} against {night}");
    }

    #[test]
    fn each_light_flickers_at_its_own_phase() {
        let (a, b) = (light(0.1, 1.0), light(0.6, 1.0));
        let differs = (0..40).any(|k| {
            let t = k as f32 * 0.25;
            (brightness(&a, -0.5, t) - brightness(&b, -0.5, t)).abs() > 0.05
        });
        assert!(differs);
        let varies = (0..40)
            .map(|k| brightness(&a, -0.5, k as f32 * 0.25))
            .fold((f32::MAX, 0.0_f32), |(lo, hi), v| (lo.min(v), hi.max(v)));
        assert!(varies.1 - varies.0 > 0.2, "it flickers");
    }
}
