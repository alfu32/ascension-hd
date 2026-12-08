// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Weather and fog (HD-3), from the match's seed, time, wind and season and the place looked at
//! only ([`super::weather`]); none on a body without air.
//!
//! - **In the game's programs** (terrain, sea, features, models, grass, stains; the `shader`
//!   hook): per-pixel distance fog and mist in the low ground, coloured by the sky and the sun;
//!   the shadows of the planet's cloud layer drifting over everything (its weather map, bound
//!   through the `samplers` hook, HD-3b); wet ground with a sheen, puddles and rings where drops
//!   strike; lightning
//!   lighting the world (`assets/shaders/weather.glsl`). Snow lying is not drawn here: the
//!   game's own programs draw it from the public climate (HD-9), once. The values reach the programs
//!   through one uniform block ([`super::block`]), filled before the world of a planet is drawn
//!   and cleared after the frame, so every other picture is the community's.
//! - **After the world** (the `atmosphere` hook): a veil over the sky, grey under cloud, hazy in
//!   fog, brown in sand, flashing with lightning; rain streaks, snowflakes, blowing sand and
//!   dust, lightning bolts ([`super::precip`]).
//!
//! Units and buildings in view stay readable: fog is capped at playing distance, more so on them.
//! `ASCENSION_HD_WEATHER=off` turns all of it off; `light` turns it down and drops the fine
//! detail (puddles, rings) and an octave of cloud, for small graphics cards
//! ([`super::weather::WEATHER_SETTING`]).

use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread};
use rom_app::rom_render::{Atmosphere, FrameContext, ShaderSource, TileKind, Wind, WorldPass, sky};

use super::ShaderEdit;
use super::block::{Block, UniformBlock};
use super::cloudmap;
use super::clouds::Clouds;
use super::glow::{self, Mesh, dot, length, normalize, scale, sub};
use super::precip::{self, Volume};
use super::weather::{self, Conditions, Level, Place, Show, Sky, Strike, smoothstep};

/// The GLSL pieces inserted into the game's programs.
const WEATHER_GLSL: &str = include_str!("../../../../assets/shaders/weather.glsl");
/// The weather map's lookups, before the weather when the programs read the map (HD-3b).
pub const CLOUDS_GLSL: &str = include_str!("../../../../assets/shaders/clouds.glsl");
/// The sampler of the weather map in the game's programs (HD-3b).
pub const MAP_SAMPLER: &str = "hdCloudMap";

/// The constants the GLSL pieces read, written from the Rust ones they mirror; with `map`, the
/// weather map's sampler and lookups too.
pub fn glsl_prelude(map: bool) -> String {
    let mut out = format!(
        "const float HD_CLOUD_EDGE = {:.3};\nconst float HD_CLOUD_BODY = {:.3};\n",
        cloudmap::EDGE,
        cloudmap::BODY,
    );
    if map {
        out.push_str("#define HD_CLOUD_MAP 1\n");
        out.push_str(CLOUDS_GLSL);
    }
    out
}

/// The schedule's seed from the match's seed (the frame's, the same for every player of the
/// match): both halves folded together.
pub fn schedule_seed(match_seed: u64) -> u32 {
    (match_seed ^ (match_seed >> 32)) as u32
}

/// Height above sea level up to which mist lies thick, tiles (the land's relief is 5 tiles).
const LOWLAND: f32 = 1.0;
/// Height of the cloud layer above sea level, tiles.
pub const CLOUD_HEIGHT: f32 = 34.0;
/// Size of the clouds' features: noise lattice cells a tile.
const CLOUD_SCALE: f32 = 1.0 / 15.0;
/// How fast the clouds drift, tiles a game second. Which way is fixed to the planet for the
/// match ([`cloud_drift`]): the pattern of the clouds is one for the whole planet, so it cannot
/// turn with the wind of the place looked at.
const CLOUD_SPEED: f32 = 1.4;

/// The way the clouds drift over the planet in the match of `seed`: a unit direction, not
/// along the planet's axis.
pub fn cloud_drift(seed: u32) -> [f32; 3] {
    let angle = glow::noise(seed, 0xC10D) * std::f32::consts::TAU;
    normalize([angle.cos(), 0.15, angle.sin()])
}

/// The wind that drives what falls and blows at the place whose up is `up`: the frame's wind
/// along the ground there, tiles a game second (a breeze about 1, a gale about 4).
pub fn ground_wind(wind: &Wind, up: [f32; 3]) -> [f32; 3] {
    scale(wind.along(up), 0.6 + 4.0 * wind.strength.clamp(0.0, 1.0))
}

/// The HD weather: its setting, its uniform block and the meshes it draws each frame.
pub struct Weather {
    level: Level,
    show: Option<Show>,
    /// The programs read the weather map (the cloud layer is on, HD-3b).
    map: bool,
    block: Option<UniformBlock>,
    /// What the frame's weather is, from the stage before the world to the one after it.
    view: Option<View>,
    mesh: Mesh,
    strikes: Vec<Strike>,
}

impl Default for Weather {
    /// The full weather, following the schedule, without GPU objects (for tests).
    fn default() -> Weather {
        Weather {
            level: Level::Full,
            show: None,
            map: false,
            block: None,
            view: None,
            mesh: Mesh::default(),
            strikes: Vec::new(),
        }
    }
}

impl std::fmt::Debug for Weather {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Weather")
            .field("level", &self.level)
            .field("show", &self.show)
            .finish_non_exhaustive()
    }
}

impl Weather {
    /// Reads the settings and makes the uniform block (none when the weather is off). With `map`,
    /// the programs read the weather map ([`MAP_SAMPLER`]).
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread, map: bool) -> Weather {
        let level = Level::from_setting(std::env::var(weather::WEATHER_SETTING).ok().as_deref());
        let show = Show::from_setting(std::env::var(weather::SHOW_SETTING).ok().as_deref());
        let block = if level == Level::Off {
            None
        } else {
            let block = UniformBlock::new();
            if block.is_none() {
                eprintln!("ascension-hd: no GL uniform buffers; no weather");
            }
            block
        };
        Weather {
            level: if block.is_some() { level } else { Level::Off },
            show,
            map,
            block,
            ..Weather::default()
        }
    }

    /// Whether the program `name`, as the weather edits it, reads the weather map: the texture
    /// the `samplers` hook binds to [`MAP_SAMPLER`].
    pub fn takes_map(&self, name: &str) -> bool {
        self.map && self.level != Level::Off && hookup(name).is_some()
    }

    /// Each frame of a planet, before and after the world, under the planet's weather map
    /// (`clouds`).
    pub fn draw(
        &mut self,
        stage: Atmosphere,
        world: &mut WorldPass<'_, '_, '_>,
        frame: &FrameContext,
        clouds: &mut Clouds,
    ) {
        if self.level == Level::Off || self.block.is_none() {
            return;
        }
        let seed = schedule_seed(frame.seed);
        match stage {
            Atmosphere::BeforeWorld => {
                let sky = clouds.sky(frame);
                self.view = View::of(frame, self.level, self.show, seed, sky.as_ref());
                let storm = self.view.as_ref().map_or(0.0, |v| v.now.storm);
                weather::strikes(
                    seed,
                    frame.render_tick,
                    frame.target,
                    storm,
                    &mut self.strikes,
                );
                let block = match &mut self.view {
                    Some(view) => {
                        view.light_up(&self.strikes, frame);
                        let mut block = view.block(seed);
                        let shown = self.show.map(|_| view.now.cloud.max(view.now.storm));
                        clouds.ground(frame, view, shown, &mut block);
                        block
                    }
                    None => Block::off(),
                };
                if let Some(gpu) = &mut self.block {
                    gpu.upload(&block);
                }
            }
            Atmosphere::AfterWorld => {
                let Some(view) = &self.view else {
                    return;
                };
                self.mesh.begin(frame.eye, view.up);
                view.veil(&mut self.mesh, frame);
                view.fill(&mut self.mesh, frame, seed, &self.strikes);
                glow::draw(world, &self.mesh);
            }
        }
    }

    /// Once the frame is finished: the programs draw as the community's again until the next
    /// planet's world.
    pub fn end_frame(&mut self) {
        self.view = None;
        if let Some(gpu) = &mut self.block {
            gpu.upload(&Block::off());
        }
    }
}

impl ShaderEdit for Weather {
    fn shader(&mut self, name: &str, vertex: &str, fragment: &str) -> Option<ShaderSource> {
        if self.level == Level::Off {
            return None;
        }
        let edited = edit_fragment(name, fragment, self.map);
        if edited.is_none() && hookup(name).is_some() {
            eprintln!("ascension-hd: the {name} program is not as expected; no weather in it");
        }
        Some(ShaderSource {
            vertex: vertex.to_owned(),
            fragment: edited?,
        })
    }
}

/// How one of the game's programs takes the weather: its world position, its normal, what it
/// draws (`kind` in `weather.glsl`) and a condition of its own.
struct Hookup {
    world: &'static str,
    normal: &'static str,
    kind: u32,
    when: &'static str,
}

fn hookup(name: &str) -> Option<Hookup> {
    let h = |world, normal, kind, when| Hookup {
        world,
        normal,
        kind,
        when,
    };
    Some(match name {
        "terrain" => h("fragWorld", "fragNormal", 0, "true"),
        "sea" => h("fragPosition", "fragPosition", 1, "true"),
        "object" | "object_solid" => h("fragWorld", "fragNormal", 2, "true"),
        // Not the ships of the star-system view, lit by their star.
        "model" => h("fragWorld", "fragNormal", 3, "starLight == 0"),
        "grass" => h("worldPosition", "groundNormal", 4, "true"),
        "stains" => h("fragWorld", "fragNormal", 5, "true"),
        _ => return None,
    })
}

/// The program `name`'s fragment stage with the weather: its `main` renamed and run first, then
/// its colour passed through `hdWeather`; with `map`, reading the weather map. `None` for a
/// program the weather leaves, or one whose sources are not as expected (it then keeps the
/// game's).
pub fn edit_fragment(name: &str, fragment: &str, map: bool) -> Option<String> {
    let hook = hookup(name)?;
    let needs = [
        format!(" {};", hook.world),
        "uniform vec3 toSun;".to_owned(),
        "uniform int planet;".to_owned(),
        "float daylight(".to_owned(),
        "vec3 terrainLight(".to_owned(),
        "out vec4 finalColor;".to_owned(),
    ];
    if needs.iter().any(|n| !fragment.contains(n.as_str()))
        || fragment.matches("void main()").count() != 1
        || fragment.contains("hdWeather")
        || (hook.when != "true" && !fragment.contains("uniform int starLight;"))
    {
        return None;
    }
    let prelude = glsl_prelude(map);
    let mut out = fragment.replace(
        "void main()",
        &format!("{prelude}\n{WEATHER_GLSL}\nvoid hdMain()"),
    );
    out.push_str(&format!(
        "\nvoid main() {{\n    hdMain();\n    if (hdOn() && {when}) {{\n        \
         finalColor.rgb = hdWeather(finalColor.rgb, {world}, {normal}, {kind});\n    }}\n}}\n",
        when = hook.when,
        world = hook.world,
        normal = hook.normal,
        kind = hook.kind,
    ));
    Some(out)
}

/// The weather of one frame of a planet, and how it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The weather at the point looked at, scaled by the level.
    pub now: Conditions,
    /// The light there: 0 at night, 1 by day.
    pub day: f32,
    /// The sun's height there (the sine of its elevation).
    pub sun_height: f32,
    /// Up at the point looked at.
    pub up: [f32; 3],
    /// The eye.
    pub eye: [f32; 3],
    /// Ground height there, tiles above sea level.
    pub ground: f32,
    /// The eye's height above sea level.
    pub altitude: f32,
    /// Distance from the eye to the point looked at.
    pub distance: f32,
    /// How much of the weather shows at this camera height (none from far out in space).
    pub near: f32,
    /// How much is drawn: 1 full, ½ light.
    pub amount: f32,
    /// Fog colour.
    pub fog: [f32; 3],
    /// Lightning's strength on the world this frame.
    pub flash: f32,
    /// The render clock (seconds), for what falls.
    pub seconds: f32,
    /// The match time, game seconds, for the clouds.
    pub match_seconds: f32,
    /// The planet's radius.
    pub radius: f32,
    /// The wind along the ground at the point looked at, tiles a game second
    /// ([`ground_wind`]).
    pub wind: [f32; 3],
    /// The share of the year gone in the north (the frame's season).
    pub year: f32,
}

impl View {
    /// The weather of `frame` under the weather map's `sky` over the point looked at, or `None`
    /// where there is none: not a planet, a body without air, or space.
    pub fn of(
        frame: &FrameContext,
        level: Level,
        show: Option<Show>,
        seed: u32,
        sky: Option<&Sky>,
    ) -> Option<View> {
        if !frame.planet || !frame.air || level == Level::Off || frame.planet_radius <= 0.0 {
            return None;
        }
        let (land, ground) = match frame.ground {
            Some(g) => match g.kind {
                TileKind::Space => return None,
                TileKind::Land | TileKind::Feature(_) => (true, g.height.max(0.0)),
                TileKind::ShallowSea | TileKind::DeepSea => (false, 0.0),
            },
            None => (false, 0.0),
        };
        let up = normalize(frame.target);
        let sun_height = dot(up, normalize(frame.toward_sun));
        // One season for the whole program: the public climate's (which holds the settings'
        // fixed season), so snow and weather agree with the standard game in each hemisphere.
        let (year, local) = match &frame.climate {
            Some(c) => (
                c.year,
                if frame.season.southern {
                    (c.year + 0.5).fract()
                } else {
                    c.year
                },
            ),
            None => (frame.season.year, frame.season.local),
        };
        let place = Place {
            dir: up,
            land,
            height: ground,
            winter: match &frame.climate {
                Some(c) => c.baked.winter(up, year),
                None => weather::winter(local),
            },
        };
        let mut now =
            weather::conditions_or(show, seed, frame.render_tick, &place, sun_height, sky);
        if let (Some(c), None) = (&frame.climate, show) {
            // The snow lying is the public climate's, never the light's.
            now.snow_cover = c.baked.climate(up, Some(ground), year).snow_lying;
        }
        let amount = level.amount();
        for v in [
            &mut now.rain,
            &mut now.snow,
            &mut now.sand,
            &mut now.storm,
            &mut now.mist,
        ] {
            *v *= amount;
        }
        let radius = frame.planet_radius;
        let altitude = length(frame.eye) - radius;
        let distance = length(sub(frame.target, frame.eye)).max(1.0);
        let mut view = View {
            now,
            day: smoothstep(-0.12, 0.22, sun_height),
            sun_height,
            up,
            eye: frame.eye,
            ground,
            altitude,
            distance,
            near: 1.0 - smoothstep(70.0, 220.0, altitude),
            amount,
            fog: [0.0; 3],
            flash: 0.0,
            seconds: frame.time,
            match_seconds: (frame.render_tick / weather::TICKS_PER_SECOND) as f32,
            radius,
            wind: ground_wind(&frame.wind, up),
            year,
        };
        view.fog = view.fog_colour();
        Some(view)
    }

    /// The colour of the fog: the sky's horizon, greyed by cloud, whitened by mist and snow,
    /// browned by sand, and dimmed by night.
    fn fog_colour(&self) -> [f32; 3] {
        let horizon = sky::local_sky(self.sun_height).horizon;
        let light = 0.06 + 0.94 * self.day;
        // Mist catches the twilight before the ground does.
        let mist_light = 0.06 + 0.94 * smoothstep(-0.2, 0.12, self.sun_height);
        let c = &self.now;
        let mut colour = horizon;
        let dark = 1.0 - 0.3 * c.rain.max(c.snow * 0.5) - 0.35 * c.storm;
        for (target, weight) in [
            (
                [0.60, 0.63, 0.67].map(|v| v * dark),
                0.8 * c.cloud.max(c.storm),
            ),
            (
                [0.80, 0.82, 0.85].map(|v| v * mist_light / light),
                0.6 * c.mist,
            ),
            ([0.84, 0.87, 0.92], 0.8 * c.snow),
            ([0.71, 0.54, 0.35], 0.92 * c.sand),
        ] {
            let target = target.map(|v| v * light);
            colour = std::array::from_fn(|i| colour[i] + (target[i] - colour[i]) * weight);
        }
        colour
    }

    /// Sums the flashes of the strikes in view into [`View::flash`].
    fn light_up(&mut self, strikes: &[Strike], frame: &FrameContext) {
        self.flash = strikes
            .iter()
            .map(|s| {
                let at = scale(s.dir, self.radius);
                let d = length(sub(at, frame.target)) / self.distance;
                weather::flash(s.age) / (1.0 + d * d)
            })
            .sum::<f32>()
            .min(1.0)
            * 0.4
            * (1.0 - 0.65 * self.day);
    }

    /// The uniform block for the programs.
    pub fn block(&self, seed: u32) -> Block {
        let c = &self.now;
        let k = self.amount * self.near;
        let haze = 0.0010 + 0.0020 * c.cloud;
        let density = (haze
            + 0.0060 * c.rain
            + 0.0035 * c.storm
            + 0.0090 * c.snow
            + 0.0200 * c.sand
            + 0.0040 * c.mist)
            * k.max(0.35 * self.near);
        let mist = 0.9 * c.mist * self.near;
        let caps_near = 0.32 + 0.23 * self.amount;
        let sky = sky::local_sky(self.sun_height);
        let glow = sky.glow.map(|v| v * sky.glow_strength * 0.6);
        let sun_white = [1.0, 0.92, 0.75].map(|v| v * 0.3 * self.day);
        let drift = scale(
            cloud_drift(seed),
            self.match_seconds * CLOUD_SPEED * CLOUD_SCALE,
        );
        let cover = c.cloud.max(c.storm);
        // The full weather has the fine detail and banks of mist (two octaves of noise); the
        // light weather leaves them out, which costs small graphics cards the most. The clouds
        // and their shadows are the weather map's (HD-3b, [`Clouds::ground`]), not the noise's:
        // its cover here is 0.
        let full = self.amount >= 1.0;
        let octaves = if full { 2 } else { 0 };
        let flags = 1 | if full { 2 } else { 0 };
        Block {
            fog: [self.fog[0], self.fog[1], self.fog[2], 0.0],
            fog_shape: [density, mist, 0.7, self.radius],
            eye: [self.eye[0], self.eye[1], self.eye[2], self.distance],
            caps: [
                caps_near * self.near.max(0.2),
                0.85 * self.near.max(0.2),
                0.55,
                0.8 * (1.0 - 0.8 * cover),
            ],
            sun_glow: [
                glow[0] + sun_white[0],
                glow[1] + sun_white[1],
                glow[2] + sun_white[2],
                0.0,
            ],
            ground: [c.wet * (0.5 + 0.5 * self.amount), 0.0, c.rain, self.seconds],
            cloud: [0.0, 0.45, CLOUD_SCALE, CLOUD_HEIGHT],
            drift: [drift[0], drift[1], drift[2], 0.0],
            flash: [0.72, 0.78, 1.0, self.flash],
            grade: [
                1.0 - 0.22 * cover - 0.15 * c.snow - 0.12 * c.sand,
                1.0 - 0.06 * c.storm,
                c.sand,
                LOWLAND,
            ],
            // Snow lies by the standard game's climate in its own programs; none is laid here.
            season: [
                weather::winter(self.year),
                weather::winter(self.year + 0.5),
                0.0,
                0.0,
            ],
            layer: [1.0, 0.0, 0.0, 0.0],
            layer_at: [self.up[0], self.up[1], self.up[2], 0.0],
            seed: [seed, octaves, flags, 0],
        }
    }

    /// The veil over the sky: overcast, haze and sand; lightning flashes it.
    fn veil(&self, mesh: &mut Mesh, frame: &FrameContext) {
        let c = &self.now;
        let space = sky::space_share(self.altitude.max(0.0), self.radius);
        let cover = (0.75 * c.cloud.max(c.storm) + 0.5 * c.mist + 0.85 * c.sand + 0.5 * c.snow)
            .min(0.92)
            * (1.0 - space);
        let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let blend = [
            to_u8(self.fog[0]),
            to_u8(self.fog[1]),
            to_u8(self.fog[2]),
            to_u8(cover),
        ];
        let flash = 1.5 * self.flash * (1.0 - space) * (0.6 + 0.4 * c.cloud);
        let added = [
            to_u8(0.75 * flash),
            to_u8(0.8 * flash),
            to_u8(flash),
            to_u8(flash),
        ];
        let aspect = frame.size.0.max(1) as f32 / frame.size.1.max(1) as f32;
        // Just inside the far plane the game draws a planet with (its eye's distance from the
        // centre and the planet's diameter beyond), behind all of the world.
        let far = length(frame.eye) + self.radius + 1.0;
        precip::veil(
            mesh,
            frame.eye,
            frame.target,
            frame.up,
            frame.fovy,
            aspect,
            0.97 * far,
            blend,
            added,
        );
    }

    /// What falls and blows, the clouds seen from above and the bolts.
    fn fill(&self, mesh: &mut Mesh, frame: &FrameContext, seed: u32, strikes: &[Strike]) {
        let c = &self.now;
        let floor = self.radius + self.ground;
        let volume = Volume {
            centre: scale(self.up, floor),
            up: self.up,
            floor,
            reach: (self.distance * 1.15).clamp(6.0, 260.0),
            top: (self.altitude - self.ground)
                .clamp(2.0, CLOUD_HEIGHT)
                .min(self.distance * 0.8),
            eye: frame.eye,
            distance: self.distance,
        };
        let wind = precip::project(self.wind, self.up);
        let light = self.day.max(0.6 * self.flash);
        let falling = self.near;
        let t = self.seconds;
        precip::rain(mesh, &volume, seed, t, c.rain * falling, wind, light);
        precip::snow(mesh, &volume, seed, t, c.snow * falling, wind, light);
        let gust = scale(wind, 3.0);
        precip::sand(mesh, &volume, seed, t, c.sand * falling, gust, light);
        for s in strikes {
            let ground = scale(s.dir, floor);
            let height = (CLOUD_HEIGHT * 0.7).min(self.altitude.max(4.0) * 1.2);
            let brightness = weather::bolt(s.age);
            precip::bolt(
                mesh,
                ground,
                s.dir,
                height,
                s.shape,
                brightness,
                self.distance,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use rom_app::rom_render::GroundInView;

    use super::*;

    const PROGRAM: &str = "#version 330
in vec3 fragWorld;
in vec3 fragNormal;
out vec4 finalColor;
uniform vec3 toSun;
uniform int planet;
float daylight(vec3 w) { return 1.0; }
vec3 terrainLight(vec3 w, vec3 n) { return vec3(1.0); }
void main() {
    finalColor = vec4(1.0);
}
";

    #[test]
    fn the_programs_run_their_own_main_then_the_weather() {
        let edited = edit_fragment("terrain", PROGRAM, false).expect("terrain takes the weather");
        assert!(edited.starts_with("#version 330\n"));
        assert_eq!(edited.matches("void main()").count(), 1);
        assert_eq!(edited.matches("void hdMain()").count(), 1);
        assert!(edited.contains("uniform HdWeather"));
        assert!(edited.contains("hdWeather(finalColor.rgb, fragWorld, fragNormal, 0)"));
        // The weather comes after the game's lighting it uses.
        let lighting = edited.find("float daylight(").unwrap();
        assert!(lighting < edited.find("uniform HdWeather").unwrap());
        // Another program, or sources not as expected, keep the game's.
        assert_eq!(edit_fragment("sky", PROGRAM, false), None);
        assert_eq!(edit_fragment("halo", PROGRAM, false), None);
        assert_eq!(edit_fragment("shadow_depth", PROGRAM, false), None);
        assert_eq!(
            edit_fragment("sea", PROGRAM, false),
            None,
            "no fragPosition"
        );
        assert_eq!(edit_fragment("model", PROGRAM, false), None, "no starLight");
        assert_eq!(edit_fragment("terrain", "void main() {}", false), None);
        assert_eq!(edit_fragment("terrain", &edited, false), None, "not twice");
        assert!(!edited.contains("#define HD_CLOUD_MAP"));
        // With the weather map, the programs read it (HD-3b); the constants come first.
        let mapped = edit_fragment("terrain", PROGRAM, true).unwrap();
        assert!(mapped.contains("uniform sampler2D hdCloudMap;"));
        assert!(mapped.contains("#define HD_CLOUD_MAP 1"));
        assert!(mapped.contains("vec2 hdCloudUv("));
        let constants = mapped.find("const float HD_CLOUD_EDGE").unwrap();
        assert!(constants < mapped.find("uniform HdWeather").unwrap());
        assert!(constants < mapped.find("#ifdef HD_CLOUD_MAP").unwrap());
    }

    #[test]
    fn snow_lies_by_the_season_and_the_map_is_read_only_with_the_layer() {
        let mut frame = planet_frame(10.0);
        frame.season.year = 0.75;
        let view = View::of(&frame, Level::Full, None, 1, None).unwrap();
        let block = view.block(1);
        assert_eq!(block.season[0], 1.0, "midwinter in the north");
        assert!(block.season[1].abs() < 1e-6, "midsummer in the south");
        assert_eq!(
            block.season[2], 0.0,
            "the standard game's programs lay the snow"
        );
        assert_eq!(block.ground[1], 0.0);
        assert_eq!(block.cloud[0], 0.0, "no noise clouds: the map's only");
        assert_eq!(block.drift[3], 0.0);
        assert_eq!(block.layer[3], 0.0, "no map until the layer binds one");
        let off = Weather::default();
        assert!(!off.takes_map("terrain"));
        let on = Weather {
            map: true,
            ..Weather::default()
        };
        assert!(on.takes_map("terrain") && on.takes_map("grass"));
        assert!(!on.takes_map("sky") && !on.takes_map("body"));
    }

    #[test]
    fn the_weather_edits_only_the_world_programs_and_none_when_off() {
        let mut on = Weather::default();
        assert!(on.shader("terrain", "v", PROGRAM).is_some());
        assert!(on.shader("object_solid", "v", PROGRAM).is_some());
        assert!(on.shader("body", "v", PROGRAM).is_none());
        let mut off = Weather {
            level: Level::Off,
            ..Weather::default()
        };
        assert!(off.shader("terrain", "v", PROGRAM).is_none());
    }

    fn planet_frame(tick: f64) -> FrameContext {
        FrameContext {
            planet: true,
            eye: [0.0, 130.0, -40.0],
            target: [0.0, 100.0, 0.0],
            up: [0.0, 0.6, 0.8],
            planet_radius: 100.0,
            toward_sun: [0.0, 1.0, 0.0],
            render_tick: tick,
            tick: tick as u64,
            size: (1280, 800),
            ground: Some(GroundInView {
                kind: TileKind::Land,
                height: 1.0,
                altitude: 29.0,
            }),
            seed: 42,
            air: true,
            wind: Wind::at(42, tick),
            ..FrameContext::default()
        }
    }

    /// A planet frame looking at `lat` degrees, with the public climate of a uniform planet at
    /// the share `year` of its year and the light toward `sun`.
    fn climate_frame(lat: f32, year: f32, sun: [f32; 3]) -> FrameContext {
        use rom_app::rom_render::rom_climate::{self, Geography};
        use rom_app::rom_render::{ClimateFrame, ClimateSettings};
        let baked = std::sync::Arc::new(rom_climate::bake(
            &Geography::uniform(128, 64, 1.0, 100.0),
            7,
            0,
        ));
        let (s, c) = lat.to_radians().sin_cos();
        let mut frame = planet_frame(10.0);
        frame.target = [100.0 * c, 100.0 * s, 0.0];
        frame.toward_sun = sun;
        frame.season.southern = lat < 0.0;
        frame.climate = Some(ClimateFrame {
            body: 0,
            baked,
            from_surface: true,
            year,
            tick: 10.0,
            year_ticks: 72_000.0,
            fields: [0; 3],
            state: [0; 2],
            leaf: 0,
            cloud_radius: 110.0,
            settings: ClimateSettings::default(),
        });
        frame
    }

    #[test]
    fn the_snow_lying_is_the_climates_and_never_the_lights() {
        let high = |sun| {
            let frame = climate_frame(62.0, 0.75, sun);
            View::of(&frame, Level::Full, None, 1, None).unwrap()
        };
        let noon = high([0.0, 1.0, 0.0]);
        let night = high([0.0, -1.0, 0.0]);
        assert!(
            noon.now.snow_cover > 0.5,
            "snow lies at 62 degrees in winter"
        );
        assert_eq!(
            noon.now.snow_cover, night.now.snow_cover,
            "by day and by night"
        );
        // The same place in summer is bare, and the shader lays none of its own.
        let summer = View::of(
            &climate_frame(62.0, 0.25, [0.0, 1.0, 0.0]),
            Level::Full,
            None,
            1,
            None,
        )
        .unwrap();
        assert!(summer.now.snow_cover < 0.1);
        assert_eq!(noon.block(1).season[2], 0.0);
        assert!(!WEATHER_GLSL.contains("hdSnowLying"));
    }

    #[test]
    fn the_season_is_the_climates_in_each_hemisphere() {
        let year = 0.75;
        let north = View::of(
            &climate_frame(55.0, year, [0.0, 1.0, 0.0]),
            Level::Full,
            None,
            1,
            None,
        )
        .unwrap();
        let south = View::of(
            &climate_frame(-55.0, year, [0.0, 1.0, 0.0]),
            Level::Full,
            None,
            1,
            None,
        )
        .unwrap();
        assert_eq!(north.year, year);
        assert_eq!(south.year, year, "the northern share of the year in both");
        assert!(north.now.snow_cover > 0.5, "winter in the north");
        assert!(
            south.now.snow_cover < 0.1,
            "summer in the south at the same moment"
        );
    }

    #[test]
    fn there_is_no_weather_in_space() {
        let space = FrameContext::default();
        assert!(!space.planet);
        assert_eq!(View::of(&space, Level::Full, None, 1, None), None);
        assert_eq!(
            View::of(&space, Level::Full, Some(Show::Storm), 1, None),
            None
        );
        let mut airless = planet_frame(100.0);
        airless.ground = Some(GroundInView {
            kind: TileKind::Space,
            height: 0.0,
            altitude: 10.0,
        });
        assert_eq!(
            View::of(&airless, Level::Full, Some(Show::Rain), 1, None),
            None
        );
        let moon = FrameContext {
            air: false,
            ..planet_frame(100.0)
        };
        assert_eq!(
            View::of(&moon, Level::Full, Some(Show::Storm), 1, None),
            None
        );
        let rain = Some(Show::Rain);
        assert_eq!(
            View::of(&planet_frame(1.0), Level::Off, rain, 1, None),
            None
        );
        let mut weather = Weather::default();
        weather.end_frame();
        assert!(weather.view.is_none());
    }

    #[test]
    fn the_same_seed_and_tick_give_the_same_frame_weather() {
        for tick in [0.0, 777.5, 54_321.0] {
            let a = View::of(&planet_frame(tick), Level::Full, None, 42, None).unwrap();
            let b = View::of(&planet_frame(tick), Level::Full, None, 42, None).unwrap();
            assert_eq!(a, b);
            assert_eq!(a.block(42), b.block(42));
            assert!(a.block(42).is_on());
        }
    }

    #[test]
    fn the_seed_wind_and_season_come_from_the_frame() {
        assert_eq!(schedule_seed(7), 7);
        assert_ne!(schedule_seed(1 << 40), schedule_seed(0));
        assert_ne!(cloud_drift(1), cloud_drift(2));
        assert!((length(cloud_drift(9)) - 1.0).abs() < 1e-5);
        // The rain leans with the frame's wind, along the ground.
        let mut calm = planet_frame(10.0);
        calm.wind = Wind {
            bearing_deg: 0.0,
            strength: 0.0,
        };
        let mut gale = planet_frame(10.0);
        gale.wind = Wind {
            bearing_deg: 90.0,
            strength: 1.0,
        };
        let a = View::of(&calm, Level::Full, Some(Show::Rain), 1, None).unwrap();
        let b = View::of(&gale, Level::Full, Some(Show::Rain), 1, None).unwrap();
        assert!(length(b.wind) > 4.0 * length(a.wind));
        assert!(dot(b.wind, b.up).abs() < 1e-4, "along the ground");
        // Winter at the place looked at reaches the schedule.
        let mut deep_winter = planet_frame(10.0);
        deep_winter.season.local = 0.75;
        let mut summer = planet_frame(10.0);
        summer.season.local = 0.25;
        let w = View::of(&deep_winter, Level::Full, None, 1, None).unwrap();
        let s = View::of(&summer, Level::Full, None, 1, None).unwrap();
        assert!(w.now.snow_cover >= s.now.snow_cover);
    }

    #[test]
    fn fog_keeps_the_play_readable_and_light_is_lighter() {
        for show in [Show::Mist, Show::Sand, Show::Snow, Show::Storm] {
            let full = View::of(&planet_frame(10.0), Level::Full, Some(show), 1, None).unwrap();
            let light = View::of(&planet_frame(10.0), Level::Light, Some(show), 1, None).unwrap();
            let (bf, bl) = (full.block(1), light.block(1));
            assert!(bf.caps[0] <= 0.55, "{show:?}: near cap {}", bf.caps[0]);
            assert!(bf.caps[0] * bf.caps[2] <= 0.31, "units stay readable");
            assert!(bl.fog_shape[0] <= bf.fog_shape[0]);
            assert!(bl.caps[0] < bf.caps[0]);
        }
        let clear = View::of(&planet_frame(10.0), Level::Full, Some(Show::Clear), 1, None).unwrap();
        let sand = View::of(&planet_frame(10.0), Level::Full, Some(Show::Sand), 1, None).unwrap();
        assert!(sand.block(1).fog_shape[0] > 5.0 * clear.block(1).fog_shape[0]);
        assert!(sand.fog[0] > sand.fog[2], "a sandstorm is brown");
    }

    #[test]
    fn far_out_the_weather_fades() {
        let mut far = planet_frame(10.0);
        far.eye = [0.0, 500.0, 0.0];
        let view = View::of(&far, Level::Full, Some(Show::Rain), 1, None).unwrap();
        assert_eq!(view.near, 0.0);
        let mut mesh = Mesh::default();
        mesh.begin(far.eye, view.up);
        view.fill(&mut mesh, &far, 1, &[]);
        assert!(mesh.is_empty(), "no rain drawn from orbit");
    }

    #[test]
    fn rain_and_a_veil_over_the_sky_are_drawn() {
        let frame = planet_frame(10.0);
        let view = View::of(&frame, Level::Full, Some(Show::Storm), 1, None).unwrap();
        let mut mesh = Mesh::default();
        mesh.begin(frame.eye, view.up);
        view.fill(&mut mesh, &frame, 1, &[]);
        assert!(mesh.blend.len() > 1000);
        let mut sky_mesh = Mesh::default();
        view.veil(&mut sky_mesh, &frame);
        assert_eq!(sky_mesh.blend.len(), 6);
        // Behind the whole planet seen from the eye.
        let eye_to_veil = length(sub(sky_mesh.blend[0].p, frame.eye));
        assert!(eye_to_veil > length(frame.eye));
    }
}
