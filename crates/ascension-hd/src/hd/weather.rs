// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The weather schedule (HD-3): what the weather is at a place of a planet at a moment of the
//! match. Pure maths, no GPU.
//!
//! Everything comes from a seed, the match time in ticks, the place and the planet's weather map
//! over it: the same arguments give the same weather on every machine, so every HD player in a
//! match sees the same skies. There is no clock and no random source of its own. Weather is
//! presentation only and never reaches the simulation.
//!
//! - **Climate** from the latitude, the height of the ground, whether it is land and the season:
//!   wet tropics, a dry belt either side of them (sandstorms over land), temperate middle
//!   latitudes, cold high latitudes and high ground (snow), the cold reaching farther toward the
//!   equator in winter and drawing back in summer (the game's season, [`winter`]).
//! - **The weather map** (HD-3b, [`super::cloudmap`]) turns over the planet; where its clouds
//!   pass over a place the sky clouds over, deep inside them rain or snow falls, and in the
//!   deepest, in wet climates, storms bring lightning now and then. The map is drawn as the cloud
//!   layer, so the weather on the ground is the one seen from above at every zoom. A separate
//!   gust field raises sandstorms now and then; the map's coverage comes from the fronts of the
//!   schedule ([`cloud_cover`]).
//! - **Ground**: wetness dries a while after the rain. Snow lies by the season: the snow line
//!   comes down toward the equator in winter and goes back in summer ([`snow_line`]); the
//!   programs draw it per pixel, the same at every zoom.
//! - **Mist** gathers on some mornings and evenings over water and low ground, and burns off by
//!   noon.

/// Ticks in a game second (the simulation's fixed rate).
pub const TICKS_PER_SECOND: f64 = 20.0;

/// The environment variable that turns the weather down or off: `off` (no weather and no fog:
/// the community's clear air), `light` (thinner fog, fewer drops and flakes), anything else or
/// unset is the full weather.
pub const WEATHER_SETTING: &str = "ASCENSION_HD_WEATHER";

/// The environment variable that shows one kind of weather everywhere, for screenshots and
/// benches: `clear`, `clouds`, `mist`, `rain`, `snow`, `sand` or `storm`. It changes only what
/// this player sees; unset, the schedule decides.
pub const SHOW_SETTING: &str = "ASCENSION_HD_WEATHER_SHOW";

/// The environment variable that shows one season everywhere, for screenshots: `spring`,
/// `summer`, `autumn` or `winter` (in the north; the south has the opposite), or the share of
/// the year gone, 0 to 1. It changes only what this player sees; unset, the game's season.
pub const SEASON_SETTING: &str = "ASCENSION_HD_SEASON";

/// The northern share of the year the season setting's value asks for, or `None` to follow the
/// game's season.
pub fn season_from_setting(value: Option<&str>) -> Option<f32> {
    let value = value?.trim().to_ascii_lowercase();
    match value.as_str() {
        "spring" => Some(0.0),
        "summer" => Some(0.25),
        "autumn" | "fall" => Some(0.5),
        "winter" => Some(0.75),
        other => other
            .parse::<f32>()
            .ok()
            .filter(|y| y.is_finite())
            .map(|y| y.rem_euclid(1.0)),
    }
}

/// The value of the public game's `ROM_SEASON` that `ASCENSION_HD_SEASON` stands for, or `None`
/// when it asks for none or `ROM_SEASON` is set already. The season has one source of truth, the
/// public `ClimateSettings::fixed_season`; the HD program only sets its environment variable.
pub fn public_season_variable(setting: Option<&str>, public: Option<&str>) -> Option<String> {
    if public.is_some() {
        return None;
    }
    season_from_setting(setting).map(|year| year.to_string())
}

/// How much weather is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// None: the community's clear air.
    Off,
    /// Thinner fog, half the drops and flakes.
    Light,
    /// Everything.
    Full,
}

impl Level {
    /// The level the setting's value asks for.
    pub fn from_setting(value: Option<&str>) -> Level {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("off" | "0" | "no" | "false" | "none") => Level::Off,
            Some("full" | "heavy" | "high" | "all") => Level::Full,
            // Light by default: full weather is over the frame budget on small cards (HD-3).
            _ => Level::Light,
        }
    }

    /// How much of each effect is drawn: 0 off, ½ light, 1 full.
    pub fn amount(self) -> f32 {
        match self {
            Level::Off => 0.0,
            Level::Light => 0.5,
            Level::Full => 1.0,
        }
    }
}

/// One kind of weather shown everywhere instead of the schedule ([`SHOW_SETTING`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// No clouds, no rain, no mist.
    Clear,
    /// Broken clouds and their shadows.
    Clouds,
    /// Thick mist in the low ground.
    Mist,
    /// Steady rain under an overcast sky.
    Rain,
    /// Heavy snow, the cover already lying.
    Snow,
    /// A sandstorm.
    Sand,
    /// A thunderstorm: heavy rain and lightning.
    Storm,
}

impl Show {
    /// The kind the setting's value names, or `None` to follow the schedule.
    pub fn from_setting(value: Option<&str>) -> Option<Show> {
        Some(
            match value.map(|v| v.trim().to_ascii_lowercase()).as_deref()? {
                "clear" => Show::Clear,
                "clouds" | "cloud" => Show::Clouds,
                "mist" | "fog" => Show::Mist,
                "rain" => Show::Rain,
                "snow" => Show::Snow,
                "sand" | "sandstorm" => Show::Sand,
                "storm" | "thunder" => Show::Storm,
                _ => return None,
            },
        )
    }

    /// The conditions this kind shows (`mist_time` as the time of day gives it).
    fn conditions(self, mist_time: f32) -> Conditions {
        let mut c = Conditions {
            mist: 0.15 * mist_time,
            ..Conditions::default()
        };
        match self {
            Show::Clear => {}
            Show::Clouds => c.cloud = 0.55,
            Show::Mist => c.mist = 1.0,
            Show::Rain => {
                c.cloud = 0.9;
                c.rain = 0.8;
                c.wet = 1.0;
            }
            Show::Snow => {
                c.cloud = 0.85;
                c.snow = 0.9;
                c.snow_cover = 0.8;
            }
            Show::Sand => {
                c.cloud = 0.15;
                c.sand = 1.0;
            }
            Show::Storm => {
                c.cloud = 1.0;
                c.rain = 1.0;
                c.storm = 1.0;
                c.wet = 1.0;
            }
        }
        c
    }
}

/// Where the weather is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Unit direction from the planet's centre (the renderer's frame: y is the axis).
    pub dir: [f32; 3],
    /// Whether it is land (else sea).
    pub land: bool,
    /// Height of the ground above sea level, tiles (0 at sea).
    pub height: f32,
    /// How deep in winter the place is: 0 midsummer, ½ spring and autumn, 1 midwinter
    /// ([`winter`]).
    pub winter: f32,
}

/// How deep in winter a place is, from the game's season there (`Season::local`: the share of
/// its year gone, 0 spring, 0.25 summer, 0.5 autumn, 0.75 winter): 0 midsummer, 1 midwinter.
pub fn winter(local_year: f32) -> f32 {
    0.5 + 0.5 * (std::f32::consts::TAU * (local_year - 0.75)).cos()
}

/// The climate of a place: what kind of weather it gets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Climate {
    /// How often fronts bring rain or snow, 0 (desert) to 1 (rainforest).
    pub humidity: f32,
    /// 1 where rain falls as snow (high latitudes, high ground).
    pub cold: f32,
    /// 1 in the dry belt over land, where the wind raises sand.
    pub arid: f32,
}

/// The weather at a place and a moment, each part from 0 (none) to 1 (the most).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    /// Cloud cover.
    pub cloud: f32,
    /// Rain falling.
    pub rain: f32,
    /// Snow falling.
    pub snow: f32,
    /// A sandstorm.
    pub sand: f32,
    /// A thunderstorm (lightning).
    pub storm: f32,
    /// Mist in the low ground.
    pub mist: f32,
    /// How wet the ground is.
    pub wet: f32,
    /// How much snow lies on the ground and the roofs.
    pub snow_cover: f32,
}

/// A lightning strike in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Where it strikes: a unit direction from the planet's centre.
    pub dir: [f32; 3],
    /// Ticks since it began.
    pub age: f32,
    /// A number that shapes the bolt.
    pub shape: u32,
}

/// The ticks a strike lasts: the sky flashes first, the bolt follows.
pub const STRIKE_TICKS: f32 = 14.0;

/// Seconds over which a weather front's shape changes completely.
const FRONT_SECONDS: f64 = 150.0;
/// Fronts' size: lattice cells across a unit direction (about a third of the planet's radius).
const FRONT_SCALE: f32 = 2.6;
/// How fast fronts drift, lattice cells a second.
const FRONT_DRIFT: f32 = 0.0035;
/// Slots in which a strike may fall, ticks, and lattice cells of strike places, in units of the
/// direction (about 12 tiles on a planet of radius 100).
const STRIKE_SLOT: u64 = 60;
/// The chance a cell under a full storm has a strike in a slot: about three strikes a minute
/// round the place looked at (HD-3 had 0.22, some forty a minute).
const STRIKE_CHANCE: f32 = 0.016;
const STRIKE_CELL: f32 = 0.12;

/// Where the weather map stands over a place: its value ([`super::cloudmap`]) now, and 30, 60
/// and 90 game seconds ago as the map has turned since ([`SKY_PAST_TICKS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sky {
    /// The map's value over the place now: cloud from ½ up, rain and snow deeper.
    pub now: f32,
    /// The map's value over the place [`SKY_PAST_TICKS`] ago, for the ground's memory of rain.
    pub past: [f32; 3],
}

/// How long ago the ground's memory of rain looks, ticks.
pub const SKY_PAST_TICKS: [f64; 3] = [600.0, 1200.0, 1800.0];
/// How deep inside the map's clouds rain or snow begins (in the map's units past its threshold:
/// the share of the time with rain is the cover less this).
pub const RAIN_DEPTH: f32 = 0.2;
/// How deep inside the clouds storms begin, in wet climates only.
pub const STORM_DEPTH: f32 = 0.31;

/// The weather at `place` at `tick` (match ticks, fractional between two) for the match `seed`,
/// with the sun `sun_height` above the horizon there (the sine of its elevation) and the weather
/// map `sky` over it (`None` while the map is being made: a clear sky).
pub fn conditions(
    seed: u32,
    tick: f64,
    place: &Place,
    sun_height: f32,
    sky: Option<&Sky>,
) -> Conditions {
    let climate = climate(place);
    let seconds = tick / TICKS_PER_SECOND;
    let sky = sky.copied().unwrap_or_default();
    let now = under(sky.now, seed, seconds, place, &climate);
    // The ground keeps the rain of the last minute and a half, drying as it goes.
    let mut wet = now.rain;
    for (v, keep) in sky.past.iter().zip([0.85, 0.65, 0.45]) {
        wet = wet.max(keep * under(*v, seed, seconds, place, &climate).rain);
    }
    let water = if place.land {
        1.0 - smoothstep(0.2, 1.2, place.height)
    } else {
        1.0
    };
    let mist_place = 0.35 + 0.4 * climate.humidity + 0.25 * water;
    // Mist on some days only: a slow field over the planet decides which.
    let mist_days = smoothstep(0.58, 0.78, field(seed, 3, place.dir, seconds, 1.2));
    Conditions {
        mist: (mist_time(sun_height) * mist_place * mist_days + 0.3 * now.rain).clamp(0.0, 1.0),
        wet,
        snow_cover: snow_lying(place),
        ..now
    }
}

/// The sky part of the weather under the map's value `v`, without the ground's memory.
fn under(v: f32, seed: u32, seconds: f64, place: &Place, climate: &Climate) -> Conditions {
    let depth = v - 0.5;
    let cloud = super::cloudmap::density(v, 0.0);
    let precip = smoothstep(RAIN_DEPTH, RAIN_DEPTH + 0.12, depth) * (1.0 - climate.arid * 0.85);
    let storm = smoothstep(STORM_DEPTH, STORM_DEPTH + 0.1, depth)
        * (1.0 - climate.cold)
        * smoothstep(0.4, 0.7, climate.humidity);
    let gust = field(seed, 2, place.dir, seconds, 1.6);
    let sand = climate.arid * smoothstep(0.76, 0.86, gust) * (1.0 - precip) * (1.0 - cloud);
    Conditions {
        cloud,
        rain: precip * (1.0 - climate.cold),
        snow: precip * climate.cold,
        sand,
        storm,
        ..Conditions::default()
    }
}

/// The latitude of the snow line (degrees north or south) at a place `winter` deep in winter
/// ([`winter`]): 70° in midsummer, 48° in spring and autumn, 26° in midwinter. The GLSL
/// `hdSnowLying` draws the same line.
pub fn snow_line(winter: f32) -> f32 {
    SNOW_LINE_SUMMER - SNOW_LINE_SWING * winter.clamp(0.0, 1.0)
}

/// The snow line in midsummer, degrees.
pub const SNOW_LINE_SUMMER: f32 = 70.0;
/// How far the snow line comes toward the equator by midwinter, degrees.
pub const SNOW_LINE_SWING: f32 = 44.0;

/// How much snow lies at `place` by the season (0 to 1), without the noise that breaks its edge
/// on the ground: past the snow line, or on high ground.
pub fn snow_lying(place: &Place) -> f32 {
    let lat = latitude_deg(place.dir).abs();
    smoothstep(-3.0, 3.0, lat - snow_line(place.winter)).max(smoothstep(3.0, 4.5, place.height))
}

/// The cloud cover the schedule gives `place` at `tick`, as the ground sees it (cloud or storm,
/// whichever is more): the sky part of [`conditions`] alone, which the cloud layer's map
/// averages over the year (HD-3b).
pub fn cloud_cover(seed: u32, tick: f64, place: &Place) -> f32 {
    let c = sky(seed, tick / TICKS_PER_SECOND, place, &climate(place));
    c.cloud.max(c.storm)
}

/// [`conditions`], or what `show` shows when it is set.
pub fn conditions_or(
    show: Option<Show>,
    seed: u32,
    tick: f64,
    place: &Place,
    sun_height: f32,
    sky: Option<&Sky>,
) -> Conditions {
    match show {
        Some(show) => show.conditions(mist_time(sun_height)),
        None => conditions(seed, tick, place, sun_height, sky),
    }
}

/// The climate of `place`.
pub fn climate(place: &Place) -> Climate {
    let lat = latitude_deg(place.dir).abs();
    let land = if place.land { 1.0 } else { 0.0 };
    let belt = smoothstep(13.0, 19.0, lat) * (1.0 - smoothstep(31.0, 37.0, lat));
    let tropics = 1.0 - smoothstep(8.0, 16.0, lat);
    let polar = smoothstep(55.0, 75.0, lat);
    // Rain turns to snow a little before the snow line, where the snow lies ([`snow_line`]).
    let snow_lat = snow_line(place.winter);
    let cold =
        smoothstep(snow_lat - 4.0, snow_lat + 6.0, lat).max(smoothstep(3.0, 4.5, place.height));
    Climate {
        humidity: (0.55 + 0.35 * tropics - belt * (0.25 + 0.3 * land) - 0.12 * polar)
            .clamp(0.0, 1.0),
        cold,
        arid: belt * land * (1.0 - cold),
    }
}

/// The geographic latitude of a unit direction, degrees (positive toward −y: the renderer's
/// frame mirrors y).
pub fn latitude_deg(dir: [f32; 3]) -> f32 {
    let l = length(dir).max(1e-9);
    -(dir[1] / l).clamp(-1.0, 1.0).asin().to_degrees()
}

/// How strongly mist gathers at this time of day: most just before sunrise and after sunset,
/// some through the night, little by day.
pub fn mist_time(sun_height: f32) -> f32 {
    let twilight = (-((sun_height - 0.03) / 0.16).powi(2)).exp();
    let night = 0.45 * (1.0 - smoothstep(-0.25, 0.0, sun_height));
    let day = 0.08;
    twilight.max(night).max(day)
}

/// The fronts of the schedule (HD-3) at a place: how cloudy the climate makes its sky over
/// time. Only [`cloud_cover`] reads it now, for the weather map's coverage.
fn sky(seed: u32, seconds: f64, place: &Place, climate: &Climate) -> Conditions {
    let front = field(seed, 1, place.dir, seconds, 1.0);
    // The wetter the climate, the lower the front must rise for clouds and rain.
    let start = 0.68 - 0.24 * climate.humidity;
    let cloud = smoothstep(start - 0.16, start + 0.02, front);
    let precip = smoothstep(start + 0.02, start + 0.14, front) * (1.0 - climate.arid * 0.85);
    let storm = smoothstep(start + 0.12, start + 0.2, front) * (1.0 - climate.cold);
    let gust = field(seed, 2, place.dir, seconds, 1.6);
    let sand = climate.arid * smoothstep(0.58, 0.7, gust) * (1.0 - precip);
    Conditions {
        cloud: (cloud * 0.95 + 0.05 * precip).clamp(0.0, 1.0),
        rain: precip * (1.0 - climate.cold),
        snow: precip * climate.cold,
        sand,
        storm,
        ..Conditions::default()
    }
}

/// A smooth field in [0, 1] over the planet and time: two octaves of value noise over the
/// direction, drifting with the wind and changing shape over [`FRONT_SECONDS`]; `channel` gives
/// independent fields, `scale` multiplies the size of its features' inverse.
pub fn field(seed: u32, channel: u32, dir: [f32; 3], seconds: f64, scale: f32) -> f32 {
    let s = seed ^ channel.wrapping_mul(0x632B_E5AB);
    // Before the match began, the weather it began with.
    let seconds = seconds.max(0.0);
    let slice = (seconds / FRONT_SECONDS).floor();
    let blend = smoothstep(0.0, 1.0, (seconds / FRONT_SECONDS - slice) as f32);
    let k = slice as i64 as u32;
    let drift = (seconds % 1.0e6) as f32 * FRONT_DRIFT;
    let p = [
        dir[0] * FRONT_SCALE * scale + drift,
        dir[1] * FRONT_SCALE * scale,
        dir[2] * FRONT_SCALE * scale + 0.6 * drift,
    ];
    let at = |k: u32| {
        let seed = s ^ k.wrapping_mul(0x9E37_79B9);
        0.65 * noise(seed, p) + 0.35 * noise(seed, scale3(p, 2.3))
    };
    let n = at(k) + (at(k.wrapping_add(1)) - at(k)) * blend;
    // Two octaves of value noise gather round ½; spread them over [0, 1].
    smoothstep(0.18, 0.82, n)
}

/// The lightning strikes under way near `centre` (a unit direction) at `tick`, where storms of
/// `storm` (0 to 1) are passing: at most a few, each in its own place, world-anchored, so every
/// player looking there sees the same ones.
pub fn strikes(seed: u32, tick: f64, centre: [f32; 3], storm: f32, out: &mut Vec<Strike>) {
    out.clear();
    if storm <= 0.0 || tick < 0.0 {
        return;
    }
    let c = scale3(normalize(centre), 1.0 / STRIKE_CELL);
    let base = [
        c[0].floor() as i32,
        c[1].floor() as i32,
        c[2].floor() as i32,
    ];
    let now = tick.floor() as u64;
    let slot_now = now / STRIKE_SLOT;
    for slot in [Some(slot_now), slot_now.checked_sub(1)]
        .into_iter()
        .flatten()
    {
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let cell = [base[0] + dx, base[1] + dy, base[2] + dz];
                    let s = seed ^ (slot as u32).wrapping_mul(0x85EB_CA77);
                    if hash(s, cell) >= STRIKE_CHANCE * storm {
                        continue;
                    }
                    let offset = hash(s ^ 0x1111, cell) * (STRIKE_SLOT as f32 - STRIKE_TICKS);
                    let age = (tick - (slot * STRIKE_SLOT) as f64) as f32 - offset;
                    if !(0.0..STRIKE_TICKS).contains(&age) {
                        continue;
                    }
                    let at = [
                        (cell[0] as f32 + hash(s ^ 0x2222, cell)) * STRIKE_CELL,
                        (cell[1] as f32 + hash(s ^ 0x3333, cell)) * STRIKE_CELL,
                        (cell[2] as f32 + hash(s ^ 0x4444, cell)) * STRIKE_CELL,
                    ];
                    // Only cells the sphere passes through, each strike once.
                    let dir = normalize(at);
                    if length(sub(
                        scale3(dir, 1.0 / STRIKE_CELL),
                        scale3(at, 1.0 / STRIKE_CELL),
                    )) > 0.5
                    {
                        continue;
                    }
                    out.push(Strike {
                        dir,
                        age,
                        shape: (hash(s ^ 0x5555, cell) * 16_777_216.0) as u32,
                    });
                }
            }
        }
    }
}

/// How bright the sky's flash of a strike is at `age` ticks: it flickers for half a second.
pub fn flash(age: f32) -> f32 {
    const FLICKER: [f32; 15] = [
        0.0, 0.9, 1.0, 0.35, 0.8, 0.95, 0.4, 0.2, 0.55, 0.3, 0.15, 0.1, 0.05, 0.02, 0.0,
    ];
    if !(0.0..STRIKE_TICKS).contains(&age) {
        return 0.0;
    }
    let i = age.floor() as usize;
    let t = age - age.floor();
    FLICKER[i] + (FLICKER[(i + 1).min(FLICKER.len() - 1)] - FLICKER[i]) * t
}

/// How bright the bolt of a strike is at `age` ticks: it shows once the sky has flashed.
pub fn bolt(age: f32) -> f32 {
    if !(1.5..STRIKE_TICKS - 3.0).contains(&age) {
        return 0.0;
    }
    flash(age).max(0.3) * (1.0 - smoothstep(STRIKE_TICKS - 6.0, STRIKE_TICKS - 3.0, age))
}

/// Value noise in [0, 1] at `p`: trilinear between hashed lattice values, smoothed. The weather's
/// schedule; the drawing uses the cheaper [`pixel_noise`].
pub fn noise(seed: u32, p: [f32; 3]) -> f32 {
    let i = p.map(f32::floor);
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let u = f.map(|t| t * t * (3.0 - 2.0 * t));
    let c = [i[0] as i32, i[1] as i32, i[2] as i32];
    let h = |dx: i32, dy: i32, dz: i32| hash(seed, [c[0] + dx, c[1] + dy, c[2] + dz]);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(h(0, 0, 0), h(1, 0, 0), u[0]);
    let x10 = lerp(h(0, 1, 0), h(1, 1, 0), u[0]);
    let x01 = lerp(h(0, 0, 1), h(1, 0, 1), u[0]);
    let x11 = lerp(h(0, 1, 1), h(1, 1, 1), u[0]);
    lerp(lerp(x00, x10, u[1]), lerp(x01, x11, u[1]), u[2])
}

/// Value noise in [0, 1] at `p`, as the GLSL `hdNoise` in `weather.glsl` draws it: the lattice
/// shifted by the seed, its corners from [`corner`]. Float arithmetic, which costs the graphics
/// card less than integer mixing; the schedule keeps [`noise`].
pub fn pixel_noise(seed: u32, p: [f32; 3]) -> f32 {
    let i = p.map(f32::floor);
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let u = f.map(|t| t * t * (3.0 - 2.0 * t));
    let i = [
        i[0] + (seed & 1023) as f32,
        i[1] + ((seed >> 10) & 1023) as f32,
        i[2],
    ];
    let h = |dx: f32, dy: f32, dz: f32| corner([i[0] + dx, i[1] + dy, i[2] + dz]);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(h(0.0, 0.0, 0.0), h(1.0, 0.0, 0.0), u[0]);
    let x10 = lerp(h(0.0, 1.0, 0.0), h(1.0, 1.0, 0.0), u[0]);
    let x01 = lerp(h(0.0, 0.0, 1.0), h(1.0, 0.0, 1.0), u[0]);
    let x11 = lerp(h(0.0, 1.0, 1.0), h(1.0, 1.0, 1.0), u[0]);
    lerp(lerp(x00, x10, u[1]), lerp(x01, x11, u[1]), u[2])
}

/// A number in [0, 1) for a lattice corner (the GLSL `hdCorner`).
fn corner(c: [f32; 3]) -> f32 {
    let fract = |x: f32| x - x.floor();
    let mut p = c.map(|v| fract(v * 0.1031));
    let d = p[0] * (p[2] + 31.32) + p[1] * (p[1] + 31.32) + p[2] * (p[0] + 31.32);
    p = p.map(|v| v + d);
    fract((p[0] + p[1]) * p[2])
}

/// A number in [0, 1) for a lattice cell: integer mixing only, so it is the same everywhere.
pub fn hash(seed: u32, c: [i32; 3]) -> f32 {
    let mut h = seed;
    h ^= (c[0] as u32).wrapping_mul(0x8DA6_B343);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^= (c[1] as u32).wrapping_mul(0xD816_3841);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= (c[2] as u32).wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// Cloud density in [0, 1] at a point `q` of the cloud layer (tiles), for a `cover` from 0
/// (clear) to 1 (overcast), the noise moved by `drift` and scaled by `scale` (per tile), summed
/// over `octaves`. The GLSL `hdClouds` in `weather.glsl` is the same function.
pub fn cloud_density(
    seed: u32,
    q: [f32; 3],
    cover: f32,
    scale: f32,
    drift: [f32; 3],
    octaves: u32,
) -> f32 {
    if cover <= 0.0 {
        return 0.0;
    }
    let mut p = [
        q[0] * scale + drift[0],
        q[1] * scale + drift[1],
        q[2] * scale + drift[2],
    ];
    let mut n = 0.0;
    let mut amp = 0.55;
    for _ in 0..octaves {
        n += amp * pixel_noise(seed, p);
        amp *= 0.5;
        p = [p[0] * 2.13 + 17.0, p[1] * 2.13 + 5.0, p[2] * 2.13 + 11.0];
    }
    let field = n * (1.0 / 0.9625);
    let start = 0.74 - 0.5 * cover.clamp(0.0, 1.0);
    smoothstep(start, start + 0.16, field)
}

/// Smooth Hermite step from `lo` to `hi`.
pub fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|v| v * k)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = length(v);
    if l < 1e-9 {
        [0.0, 1.0, 0.0]
    } else {
        v.map(|c| c / l)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cloudmap::{CloudMap, TurnClock, sky_over};
    use super::*;

    /// A direction at `lat` degrees (geographic) and `lon` degrees.
    fn at(lat: f32, lon: f32) -> [f32; 3] {
        let (lat, lon) = (lat.to_radians(), lon.to_radians());
        [lat.cos() * lon.sin(), -lat.sin(), lat.cos() * lon.cos()]
    }

    fn land(lat: f32, lon: f32) -> Place {
        Place {
            dir: at(lat, lon),
            land: true,
            height: 1.0,
            winter: 0.5,
        }
    }

    /// A planet of the match `seed` with a small weather map, asked for its weather as the HD
    /// look asks (the map turned by the layer's turn at each tick).
    struct Planet {
        seed: u32,
        map: CloudMap,
        clock: TurnClock,
    }

    impl Planet {
        fn new(seed: u32) -> Planet {
            Planet {
                seed,
                map: CloudMap::generate(seed, 0, 256, 128),
                clock: TurnClock::default(),
            }
        }

        fn at(&mut self, tick: f64, place: &Place, sun: f32) -> Conditions {
            let sky = sky_over(
                &self.map,
                &mut self.clock,
                u64::from(self.seed),
                0,
                place.dir,
                tick,
            );
            conditions(self.seed, tick, place, sun, Some(&sky))
        }
    }

    #[test]
    fn the_same_seed_and_tick_give_the_same_weather() {
        for seed in [0, 1, 0xDEAD_BEEF] {
            let mut a = Planet::new(seed);
            let mut b = Planet::new(seed);
            for tick in [0.0, 1234.5, 98_765.0, 3.0e6] {
                for (lat, lon) in [(0.0, 0.0), (25.0, 40.0), (-61.0, 170.0), (45.0, -80.0)] {
                    let p = land(lat, lon);
                    assert_eq!(a.at(tick, &p, 0.3), b.at(tick, &p, 0.3));
                    let (mut sa, mut sb) = (Vec::new(), Vec::new());
                    strikes(seed, tick, p.dir, 1.0, &mut sa);
                    strikes(seed, tick, p.dir, 1.0, &mut sb);
                    assert_eq!(sa, sb);
                }
            }
        }
    }

    #[test]
    fn another_seed_gives_other_weather() {
        let p = land(40.0, 10.0);
        let (mut one, mut two) = (Planet::new(1), Planet::new(2));
        let differs = (0..200).any(|k| {
            let tick = f64::from(k) * 600.0;
            one.at(tick, &p, 0.5) != two.at(tick, &p, 0.5)
        });
        assert!(differs);
    }

    #[test]
    fn the_weather_follows_the_map_and_has_none_before_it() {
        let p = land(45.0, 30.0);
        let clear = conditions(1, 100.0, &p, 0.5, None);
        assert_eq!((clear.cloud, clear.rain, clear.storm), (0.0, 0.0, 0.0));
        let deep = Sky {
            now: 0.95,
            past: [0.95; 3],
        };
        let shower = conditions(1, 100.0, &p, 0.5, Some(&deep));
        assert_eq!(shower.cloud, 1.0);
        assert!(shower.rain > 0.9 && shower.wet > 0.9);
        let edge = Sky {
            now: 0.6,
            past: [0.95, 0.4, 0.4],
        };
        let after = conditions(1, 100.0, &p, 0.5, Some(&edge));
        assert!(
            after.cloud > 0.2 && after.rain == 0.0,
            "cloud without rain at the edge"
        );
        assert!(after.wet > 0.7, "still wet from the rain half a minute ago");
    }

    #[test]
    fn the_weather_changes_smoothly_from_tick_to_tick() {
        let p = land(42.0, -20.0);
        let mut planet = Planet::new(7);
        let mut last = planet.at(0.0, &p, 0.5);
        for k in 1..4000 {
            let now = planet.at(f64::from(k) * 5.0, &p, 0.5);
            for (a, b) in [
                (last.cloud, now.cloud),
                (last.rain, now.rain),
                (last.snow, now.snow),
                (last.sand, now.sand),
                (last.wet, now.wet),
            ] {
                assert!(
                    (a - b).abs() < 0.2,
                    "a jump at tick {}: {last:?} -> {now:?}",
                    k * 5
                );
            }
            last = now;
        }
    }

    /// Shares of the game time with each kind of weather at a place over twenty game hours,
    /// the sun going round with the day (6,000 ticks) and the seasons with the year:
    /// (cloud, rain, snow, sand, storm, mist).
    fn shares(planet: &mut Planet, place: &Place, seasons: bool) -> [f32; 6] {
        let n = 6000;
        let mut counts = [0u32; 6];
        for k in 0..n {
            let tick = f64::from(k) * 239.0;
            let sun = (std::f32::consts::TAU * (tick as f32 / 6000.0)).sin();
            let mut p = *place;
            if seasons {
                p.winter = winter((tick as f32 / YEAR_TICKS_F).fract());
            }
            let c = planet.at(tick, &p, sun);
            // Cloud counts above ½, the rest above 0.3, as HD-3's shares did.
            let values = [c.cloud, c.rain, c.snow, c.sand, c.storm, c.mist];
            for ((count, v), limit) in counts
                .iter_mut()
                .zip(values)
                .zip([0.5, 0.3, 0.3, 0.3, 0.3, 0.3])
            {
                *count += u32::from(v > limit);
            }
        }
        counts.map(|v| v as f32 / n as f32)
    }

    const YEAR_TICKS_F: f32 = 72_000.0;

    #[test]
    fn each_climate_gets_its_own_weather_now_and_then() {
        let mut planet = Planet::new(1);
        let mut report = String::new();
        let mut row = |name: &str, place: &Place, planet: &mut Planet| {
            let s = shares(planet, place, true);
            report.push_str(&format!(
                "{name:18} cloud {:.2} rain {:.2} snow {:.2} sand {:.2} storm {:.2} mist {:.2}\n",
                s[0], s[1], s[2], s[3], s[4], s[5]
            ));
            s
        };
        let tropics = row("tropics 5", &land(5.0, 30.0), &mut planet);
        let belt = row("dry belt 24", &land(24.0, 30.0), &mut planet);
        let temperate = row("temperate 45 land", &land(45.0, 30.0), &mut planet);
        let sea = Place {
            land: false,
            height: 0.0,
            ..land(45.0, 30.0)
        };
        let temperate_sea = row("temperate 45 sea", &sea, &mut planet);
        let high = row("high 62", &land(62.0, 30.0), &mut planet);
        println!("{report}");
        // Temperate: clouds a third of the time or less, rain and mist now and then.
        assert!(
            (0.12..0.4).contains(&temperate[0]),
            "cloud {}",
            temperate[0]
        );
        assert!(
            (0.02..0.15).contains(&temperate[1]),
            "rain {}",
            temperate[1]
        );
        assert!(temperate[4] < 0.05, "storms {}", temperate[4]);
        assert!(temperate[5] < 0.15 && temperate_sea[5] < 0.18, "mist");
        assert!(temperate_sea[5] > 0.0, "some mist over the water");
        // The tropics are wetter and get the storms; the dry belt gets sand now and then.
        assert!(tropics[1] > temperate[1], "the tropics are wetter");
        assert!(
            tropics[4] > 0.0 && tropics[4] < 0.1,
            "storms {}",
            tropics[4]
        );
        assert!((0.02..0.15).contains(&belt[3]), "sand {}", belt[3]);
        assert!(belt[1] < 0.05, "little rain in the dry belt");
        // High latitudes snow in winter.
        assert!(high[2] > 0.0, "snow at 62°");
        let polar = shares(&mut planet, &land(-75.0, 0.0), true);
        assert_eq!(polar[1], 0.0, "no rain over the ice");
        assert_eq!(polar[4], 0.0, "no thunderstorms over the ice");
        let belt_sea = Place {
            land: false,
            height: 0.0,
            ..land(24.0, -60.0)
        };
        assert_eq!(
            shares(&mut planet, &belt_sea, true)[3],
            0.0,
            "no sandstorms at sea"
        );
    }

    #[test]
    fn winter_brings_the_snow_line_toward_the_equator() {
        assert!((winter(0.75) - 1.0).abs() < 1e-6, "midwinter");
        assert!(winter(0.25).abs() < 1e-6, "midsummer");
        assert!((winter(0.0) - 0.5).abs() < 1e-6 && (winter(0.5) - 0.5).abs() < 1e-6);
        assert_eq!(snow_line(0.0), 70.0);
        assert_eq!(snow_line(1.0), 26.0);
        let at_winter = |w: f32| Place {
            winter: w,
            height: 0.3,
            ..land(52.0, 10.0)
        };
        let summer = climate(&at_winter(0.0)).cold;
        let spring = climate(&at_winter(0.5)).cold;
        let deep = climate(&at_winter(1.0)).cold;
        assert!(summer < spring && spring < deep, "{summer} {spring} {deep}");
        assert_eq!(summer, 0.0, "no snow at 52° in summer");
        // Snow lies at 52° in winter and not in summer; never near the equator.
        assert_eq!(snow_lying(&at_winter(1.0)), 1.0);
        assert_eq!(snow_lying(&at_winter(0.0)), 0.0);
        let equator = |w: f32| Place {
            winter: w,
            height: 0.3,
            ..land(8.0, 0.0)
        };
        assert_eq!(snow_lying(&equator(1.0)), 0.0);
        assert_eq!(climate(&equator(0.0)), climate(&equator(1.0)));
        // At 62° four seasons: snow in winter, none in summer, and it comes and goes smoothly.
        let high = |w: f32| Place {
            winter: w,
            height: 0.3,
            ..land(62.0, 0.0)
        };
        assert_eq!(snow_lying(&high(1.0)), 1.0);
        assert_eq!(snow_lying(&high(0.0)), 0.0);
        let mut last = snow_lying(&high(0.0));
        for k in 1..=100 {
            let now = snow_lying(&high(k as f32 / 100.0));
            assert!(now >= last && now - last < 0.15);
            last = now;
        }
        // High ground keeps its snow all year.
        let peak = Place {
            height: 4.8,
            ..at_winter(0.0)
        };
        assert_eq!(snow_lying(&peak), 1.0);
    }

    #[test]
    fn mist_is_thick_at_dawn_and_thin_at_noon() {
        assert!(mist_time(0.03) > 0.95);
        assert!(mist_time(-0.4) > 0.4);
        assert!(mist_time(0.9) < 0.1);
        let low = Place {
            dir: at(40.0, 0.0),
            land: true,
            height: 0.1,
            winter: 0.5,
        };
        let dawn = (0..400)
            .map(|k| conditions(3, f64::from(k) * 1000.0, &low, 0.03, None).mist)
            .sum::<f32>();
        let noon = (0..400)
            .map(|k| conditions(3, f64::from(k) * 1000.0, &low, 0.95, None).mist)
            .sum::<f32>();
        assert!(dawn > 3.0 * noon, "dawn {dawn}, noon {noon}");
        assert!(dawn > 0.0);
    }

    #[test]
    fn lightning_strikes_now_and_then_in_a_storm() {
        // Counted at their first tick, over half an hour under a full storm: about three a
        // minute round the place looked at (HD-3 had some forty).
        let mut out = Vec::new();
        let minutes = 30;
        let mut count = 0;
        for t in 0..minutes * 1200 {
            strikes(1, f64::from(t), at(10.0, 20.0), 1.0, &mut out);
            count += out.iter().filter(|s| (0.0..1.0).contains(&s.age)).count();
        }
        let per_minute = count as f32 / minutes as f32;
        assert!((1.5..6.0).contains(&per_minute), "{per_minute} a minute");
    }

    #[test]
    fn strikes_come_only_with_storms_and_flash_before_the_bolt() {
        let mut out = Vec::new();
        let centre = at(10.0, 10.0);
        strikes(9, 5000.0, centre, 0.0, &mut out);
        assert!(out.is_empty());
        let mut any = 0;
        for k in 0..2000 {
            strikes(9, f64::from(k) * 7.0, centre, 1.0, &mut out);
            any += out.len();
            for s in &out {
                assert!((0.0..STRIKE_TICKS).contains(&s.age));
                assert!((length(s.dir) - 1.0).abs() < 1e-4);
                let angle = (s.dir[0] * centre[0] + s.dir[1] * centre[1] + s.dir[2] * centre[2])
                    .clamp(-1.0, 1.0)
                    .acos();
                assert!(angle < 4.0 * STRIKE_CELL, "near the centre: {angle}");
            }
        }
        assert!(any > 20, "storms strike: {any}");
        assert!(
            flash(1.0) > 0.5 && bolt(1.0) == 0.0,
            "the sky flashes first"
        );
        assert!(bolt(4.0) > 0.0);
        assert_eq!(flash(STRIKE_TICKS), 0.0);
    }

    #[test]
    fn the_settings_parse() {
        assert_eq!(Level::from_setting(None), Level::Light);
        assert_eq!(Level::from_setting(Some("full")), Level::Full);
        assert_eq!(Level::from_setting(Some(" OFF ")), Level::Off);
        assert_eq!(Level::from_setting(Some("light")), Level::Light);
        assert_eq!(Level::from_setting(Some("heavy")), Level::Full);
        assert_eq!(Show::from_setting(None), None);
        assert_eq!(Show::from_setting(Some("Storm")), Some(Show::Storm));
        assert_eq!(Show::from_setting(Some("sandstorm")), Some(Show::Sand));
        assert_eq!(Show::from_setting(Some("tornado")), None);
        assert_eq!(season_from_setting(None), None);
        assert_eq!(season_from_setting(Some("Winter")), Some(0.75));
        assert_eq!(season_from_setting(Some("1.25")), Some(0.25));
        assert_eq!(season_from_setting(Some("monsoon")), None);
        assert_eq!(
            public_season_variable(Some("winter"), None).as_deref(),
            Some("0.75")
        );
        assert_eq!(public_season_variable(Some("winter"), Some("0.1")), None);
        assert_eq!(public_season_variable(Some("monsoon"), None), None);
        assert_eq!(public_season_variable(None, None), None);
    }

    #[test]
    fn the_noise_is_smooth_and_in_range() {
        let mut last = noise(3, [0.0, 0.3, 0.7]);
        for k in 1..1000 {
            let p = [k as f32 * 0.01, 0.3, 0.7];
            let n = noise(3, p);
            assert!((0.0..=1.0).contains(&n));
            assert!((n - last).abs() < 0.05);
            last = n;
        }
        assert_eq!(
            cloud_density(1, [1.0, 2.0, 3.0], 0.0, 0.1, [0.0; 3], 3),
            0.0
        );
        let covered = (0..400)
            .filter(|k| {
                let q = [*k as f32 * 1.7, 50.0, 3.0];
                cloud_density(1, q, 1.0, 0.08, [0.0; 3], 3) > 0.5
            })
            .count();
        assert!(covered > 300, "an overcast sky is mostly cloud: {covered}");
    }

    #[test]
    fn latitude_follows_the_mirrored_axis() {
        assert!((latitude_deg(at(30.0, 50.0)) - 30.0).abs() < 1e-3);
        assert!((latitude_deg([0.0, -1.0, 0.0]) - 90.0).abs() < 1e-3);
    }
}
