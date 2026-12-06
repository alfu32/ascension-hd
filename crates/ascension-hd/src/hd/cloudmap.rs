// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The weather map (HD-3b): one picture of a planet's clouds, made before the planet is first
//! drawn from the match's seed and the body's id only, so every player of a match sees the same
//! clouds. It is drawn as the cloud layer (from orbit, in the star-system view, and as shadows and
//! a thin layer over the ground), and the weather on the ground follows it: rain and snow fall
//! deep inside its clouds ([`weather::conditions`]), so every zoom shows one picture. Pure maths,
//! no GPU.
//!
//! - **Texels** run over longitude (u, −180° to 180°) and colatitude (v, from +y to −y), one
//!   channel. The pattern is a noise over the unit sphere, so it joins at the date line without a
//!   seam: a few octaves of value noise, warped once and squeezed north to south so that the
//!   clouds stretch along the latitudes.
//! - **Coverage** follows the weather schedule (HD-3, [`weather`]): the share of the time the
//!   schedule clouds a place over at each latitude, averaged over the year (both hemispheres,
//!   every season, land and sea), times [`COVER_SHARE`] (the owner found HD-3's skies too
//!   cloudy). A texel holds its rank in the pattern measured from the cover's
//!   threshold, `v = ½ + rank − (1 − cover)`: a texel is cloud where `v ≥ ½`, and the share of
//!   cloud at each latitude is the schedule's.
//! - **Shown weather** (`ASCENSION_HD_WEATHER_SHOW`, for pictures) moves the threshold near the
//!   place looked at ([`local_shift`]), so the layer agrees with the weather shown there.
//! - **Turning:** the layer turns slowly about the planet's axis with the wind ([`TurnClock`]),
//!   from the match's seed and tick only.

use std::f32::consts::{PI, TAU};

use rom_app::rom_render::Wind;

use super::weather::{self, Place, smoothstep};

/// Width of a cloud map, texels: about ¾ of a tile at the equator of a planet of median size.
pub const MAP_WIDTH: usize = 1024;
/// Height of a cloud map, texels.
pub const MAP_HEIGHT: usize = 512;

/// The share of the schedule's cloud cover the map keeps: clouds about a third of the time in the
/// middle latitudes, rain about a tenth (owner, 2026-12-06: weather now and then).
pub const COVER_SHARE: f32 = 0.6;

/// Bands of the coverage table, by latitude north or south of the equator.
pub const BANDS: usize = 46;
/// Degrees of latitude a band spans.
const BAND_DEG: f32 = 2.0;
/// Ticks of the game's year: 12 days of 6,000 ticks (public `YEAR_DAYS`, the default day).
const YEAR_TICKS: f32 = 72_000.0;

/// Lattice cells of the pattern's first octave across the planet's radius.
const BASE: f32 = 2.2;
/// How much the pattern is squeezed north to south.
const ZONAL: f32 = 1.8;
/// How far the warp moves the pattern, lattice cells.
const WARP: f32 = 0.8;
/// Octaves of the pattern: the finest about three tiles across on a planet of median size.
const OCTAVES: u32 = 5;
/// Degrees of latitude of the bands the texels are ranked in: each band has the cloud the
/// schedule gives its latitude, whatever the pattern's large features.
const RANK_DEG: f32 = 4.0;
/// Bins of each band's histogram.
const RANK_BINS: usize = 512;

/// The cloud's soft edge below the threshold and its body above it, in units of `v`: the
/// density rises from nothing at `½ − EDGE` to full at `½ + BODY` (the GLSL `hdCloudDensity`).
pub const EDGE: f32 = 0.03;
/// See [`EDGE`].
pub const BODY: f32 = 0.25;

/// The density of cloud for a map value `v`, the threshold moved by `shift` ([`local_shift`]).
pub fn density(v: f32, shift: f32) -> f32 {
    smoothstep(0.5 + shift - EDGE, 0.5 + shift + BODY, v)
}

/// The seed of a body's map, from the weather's seed of the match and the body's universe id.
pub fn map_seed(schedule_seed: u32, body: u32) -> u32 {
    let mut h = schedule_seed ^ body.wrapping_mul(0x9E37_79B9) ^ 0xC10D_5EED;
    h = (h ^ (h >> 16)).wrapping_mul(0x7FEB_352D);
    h = (h ^ (h >> 15)).wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

/// A number in [0, 1) for a body: how its layer turns ([`body_turn`]).
fn body_share(body: u32, salt: u32) -> f32 {
    weather::hash(salt, [body as i32, 17, 5])
}

/// The unit direction through the centre of texel (`i`, `j`) of a map `width` by `height`, in
/// the frame of the map.
pub fn texel_dir(i: usize, j: usize, width: usize, height: usize) -> [f32; 3] {
    let lon = ((i as f32 + 0.5) / width as f32 - 0.5) * TAU;
    let colat = (j as f32 + 0.5) / height as f32 * PI;
    [
        colat.sin() * lon.cos(),
        colat.cos(),
        colat.sin() * lon.sin(),
    ]
}

/// The map coordinates (u, v in [0, 1]) of a unit direction in the frame of the map (the GLSL
/// `hdCloudUv` after the turn).
pub fn uv(dir: [f32; 3]) -> [f32; 2] {
    [
        dir[2].atan2(dir[0]) / TAU + 0.5,
        dir[1].clamp(-1.0, 1.0).acos() / PI,
    ]
}

/// A direction of the planet's frame in the frame of its map, the layer turned by `turn`
/// (cosine and sine of the angle) about the axis (the GLSL `hdCloudUv`).
pub fn turned(d: [f32; 3], turn: [f32; 2]) -> [f32; 3] {
    [
        turn[0] * d[0] + turn[1] * d[2],
        d[1],
        -turn[1] * d[0] + turn[0] * d[2],
    ]
}

/// The pattern in [0, 1] at a unit direction, for the map's `seed`.
pub fn pattern(seed: u32, d: [f32; 3]) -> f32 {
    let p = [d[0] * BASE, d[1] * BASE * ZONAL, d[2] * BASE];
    let low = p.map(|c| c * 0.6);
    let warp = [0x51ED_27A3_u32, 0x2C9E_5F11, 0x7A4B_C2D5]
        .map(|salt| 2.0 * weather::noise(seed ^ salt, low) - 1.0);
    let mut q = std::array::from_fn(|k| p[k] + WARP * warp[k]);
    let (mut sum, mut amp, mut total) = (0.0, 1.0, 0.0);
    for octave in 0..OCTAVES {
        sum += amp * weather::noise(seed.wrapping_add(octave.wrapping_mul(0x9E37_79B9)), q);
        total += amp;
        amp *= 0.5;
        q = [q[0] * 2.03 + 7.1, q[1] * 2.03 + 3.7, q[2] * 2.03 + 5.3];
    }
    sum / total
}

/// The map's cloud cover by latitude: the schedule's, averaged over the year, times
/// [`COVER_SHARE`]. Band `b` holds latitude
/// `2b` degrees north and south, each season, land and sea, at many longitudes and moments.
pub fn year_cover(schedule_seed: u32) -> [f32; BANDS] {
    const SEASONS: u32 = 6;
    const LONGITUDES: u32 = 12;
    let mut raw = [0.0_f32; BANDS];
    for (b, slot) in raw.iter_mut().enumerate() {
        let (sin_lat, cos_lat) = (b as f32 * BAND_DEG).min(89.0).to_radians().sin_cos();
        let (mut sum, mut n) = (0.0, 0.0);
        for season in 0..SEASONS {
            let year = (season as f32 + 0.5) / SEASONS as f32;
            for south in [false, true] {
                let local = if south { (year + 0.5).fract() } else { year };
                let winter = weather::winter(local);
                let y = if south { -sin_lat } else { sin_lat };
                for k in 0..LONGITUDES {
                    let lon = (k as f32 + 0.37 * season as f32) / LONGITUDES as f32 * TAU;
                    let dir = [cos_lat * lon.cos(), y, cos_lat * lon.sin()];
                    let tick = f64::from(year * YEAR_TICKS) + f64::from(k) * 977.0;
                    for land in [false, true] {
                        let place = Place {
                            dir,
                            land,
                            height: if land { 0.6 } else { 0.0 },
                            winter,
                        };
                        sum += weather::cloud_cover(schedule_seed, tick, &place);
                        n += 1.0;
                    }
                }
            }
        }
        *slot = COVER_SHARE * sum / n;
    }
    // A light smoothing across bands: the averages of neighbouring bands are samples of one
    // climate.
    std::array::from_fn(|b| {
        let at = |k: isize| raw[k.clamp(0, BANDS as isize - 1) as usize];
        let b = b as isize;
        0.25 * at(b - 1) + 0.5 * at(b) + 0.25 * at(b + 1)
    })
}

/// The cover of `table` ([`year_cover`]) at a latitude, degrees north or south.
pub fn cover_at(table: &[f32; BANDS], lat_deg: f32) -> f32 {
    let x = (lat_deg.abs() / BAND_DEG).clamp(0.0, (BANDS - 1) as f32);
    let i = (x.floor() as usize).min(BANDS - 2);
    let t = x - i as f32;
    table[i] + (table[i + 1] - table[i]) * t
}

/// Degrees of latitude of a unit direction of the planet's frame, north or south.
pub fn latitude_deg(d: [f32; 3]) -> f32 {
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    (d[1] / l).clamp(-1.0, 1.0).asin().to_degrees()
}

/// How far the local weather moves the threshold where its cover is `local_cover` and the map's
/// is `map_cover` ([`cover_at`]): with this shift the share of cloud there is `local_cover`.
pub fn local_shift(map_cover: f32, local_cover: f32) -> f32 {
    map_cover - local_cover.clamp(0.0, 1.0)
}

/// One planet's cloud map.
#[derive(Clone, Debug, PartialEq)]
pub struct CloudMap {
    /// Texels across.
    pub width: usize,
    /// Texels down.
    pub height: usize,
    /// One byte per texel, rows from +y to −y: `v` (above) times 255.
    pub texels: Vec<u8>,
    /// The cover the map was made with ([`year_cover`]).
    pub cover: [f32; BANDS],
}

impl CloudMap {
    /// The map of `body` in the match whose weather seed is `schedule_seed`, all at once.
    pub fn generate(schedule_seed: u32, body: u32, width: usize, height: usize) -> CloudMap {
        let mut job = Generator::new(schedule_seed, body, width, height);
        while !job.step(height) {}
        job.finish()
    }

    /// The map's value at texel (`i`, `j`), 0 to 1.
    pub fn value(&self, i: usize, j: usize) -> f32 {
        f32::from(self.texels[j * self.width + i]) / 255.0
    }

    /// The value at the unit direction `d` of the map's frame, between the four nearest texels
    /// as the graphics card filters it (wrapping round in longitude, held at the poles).
    pub fn sample(&self, d: [f32; 3]) -> f32 {
        let [u, v] = uv(d);
        let x = u * self.width as f32 - 0.5;
        let y = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let w = self.width as i64;
        let i0 = (x0 as i64).rem_euclid(w) as usize;
        let i1 = (x0 as i64 + 1).rem_euclid(w) as usize;
        let j0 = y0 as usize;
        let j1 = (j0 + 1).min(self.height - 1);
        let row = |j: usize| self.value(i0, j) + (self.value(i1, j) - self.value(i0, j)) * tx;
        row(j0) + (row(j1) - row(j0)) * ty
    }

    /// The value round the unit direction `d`: the mean of five samples a few tiles apart, so
    /// that the weather of a place follows the clouds over it rather than their finest grain.
    pub fn sample_wide(&self, d: [f32; 3]) -> f32 {
        const REACH: f32 = 0.015;
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let unit = |v: [f32; 3]| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if l < 1e-6 {
                [1.0, 0.0, 0.0]
            } else {
                v.map(|c| c / l)
            }
        };
        let east = unit(cross([0.0, 1.0, 0.0], d));
        let north = cross(d, east);
        let mut sum = self.sample(d);
        for (axis, sign) in [(east, 1.0), (east, -1.0), (north, 1.0), (north, -1.0)] {
            sum += self.sample(unit(std::array::from_fn(|k| d[k] + sign * REACH * axis[k])));
        }
        sum / 5.0
    }

    /// A checksum of the texels (FNV-1a), to compare maps made on two machines.
    pub fn checksum(&self) -> u64 {
        self.texels.iter().fold(0xCBF2_9CE4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
        })
    }
}

/// A cloud map made a few rows at a time, so that making one never holds up a frame.
#[derive(Clone, Debug)]
pub struct Generator {
    seed: u32,
    width: usize,
    height: usize,
    row: usize,
    field: Vec<f32>,
    cover: [f32; BANDS],
}

impl Generator {
    /// Starts the map of `body` for the weather seed `schedule_seed` (works out its coverage).
    pub fn new(schedule_seed: u32, body: u32, width: usize, height: usize) -> Generator {
        Generator {
            seed: map_seed(schedule_seed, body),
            width: width.max(2),
            height: height.max(2),
            row: 0,
            field: Vec::with_capacity(width.max(2) * height.max(2)),
            cover: year_cover(schedule_seed),
        }
    }

    /// Makes up to `rows` more rows of the pattern; `true` once every row is made.
    pub fn step(&mut self, rows: usize) -> bool {
        let end = (self.row + rows.max(1)).min(self.height);
        for j in self.row..end {
            for i in 0..self.width {
                let d = texel_dir(i, j, self.width, self.height);
                self.field.push(pattern(self.seed, d));
            }
        }
        self.row = end;
        self.done()
    }

    /// Whether every row is made.
    pub fn done(&self) -> bool {
        self.row >= self.height
    }

    /// The map: each texel ranked within its band of latitude (between the two nearest bands'
    /// rankings, so the threshold moves smoothly) and set against its latitude's cover. Makes
    /// the rows not made yet first.
    pub fn finish(mut self) -> CloudMap {
        while !self.step(self.height) {}
        let (w, h) = (self.width, self.height);
        let lat_of = |j: usize| 90.0 - (j as f32 + 0.5) / h as f32 * 180.0;
        // Bands of latitude from north to south, centred at `RANK_DEG * (b + ½)` south of 90°.
        let bands = (180.0 / RANK_DEG) as usize;
        let band_of = |lat: f32| ((90.0 - lat) / RANK_DEG - 0.5).clamp(0.0, (bands - 1) as f32);
        let bin = |f: f32| ((f * RANK_BINS as f32) as usize).min(RANK_BINS - 1);
        let mut counts = vec![0.0_f32; bands * RANK_BINS];
        for (j, row) in self.field.chunks(w).enumerate() {
            let b = band_of(lat_of(j)).round() as usize;
            for &f in row {
                counts[b * RANK_BINS + bin(f)] += 1.0;
            }
        }
        // Each band's share below each bin, and in it.
        let mut below = vec![0.0_f32; bands * RANK_BINS];
        for b in 0..bands {
            let band = &counts[b * RANK_BINS..(b + 1) * RANK_BINS];
            let total = band.iter().sum::<f32>().max(1.0);
            let mut sum = 0.0;
            for (k, c) in band.iter().enumerate() {
                below[b * RANK_BINS + k] = sum / total;
                sum += c;
            }
            for k in 0..RANK_BINS {
                counts[b * RANK_BINS + k] /= total;
            }
        }
        let rank_in = |b: usize, f: f32| {
            let k = bin(f);
            let within = (f * RANK_BINS as f32 - k as f32).clamp(0.0, 1.0);
            below[b * RANK_BINS + k] + within * counts[b * RANK_BINS + k]
        };
        let mut texels = Vec::with_capacity(w * h);
        for (j, row) in self.field.chunks(w).enumerate() {
            let lat = lat_of(j);
            let cover = cover_at(&self.cover, lat);
            let x = band_of(lat);
            let b0 = x.floor() as usize;
            let b1 = (b0 + 1).min(bands - 1);
            let t = x - b0 as f32;
            for &f in row {
                let rank = rank_in(b0, f) + (rank_in(b1, f) - rank_in(b0, f)) * t;
                let v = (0.5 + rank - (1.0 - cover)).clamp(0.0, 1.0);
                texels.push((v * 255.0).round() as u8);
            }
        }
        CloudMap {
            width: w,
            height: h,
            texels,
            cover: self.cover,
        }
    }
}

/// Ticks between the samples of the wind the turn of the layer adds up.
pub const TURN_STEP: f64 = 80.0;
/// The layer's fastest turn, radians a tick: one turn in 6,000 ticks (five game minutes) in a
/// gale blowing east. A breeze turns it in about a quarter of an hour.
const TURN_RATE: f64 = std::f64::consts::TAU / 6_000.0;

/// How much of the wind blows east, −1 (west) to 1 (east), from its bearing (degrees clockwise
/// from north): a triangle wave, additions and comparisons only.
pub fn east(bearing_deg: f32) -> f64 {
    let b = f64::from(bearing_deg).rem_euclid(360.0);
    let off = (b - 90.0).abs();
    1.0 - off.min(360.0 - off) / 90.0
}

/// How fast the layer turns in `wind`, radians a tick: always eastward (the planet's prevailing
/// flow), faster in a strong wind and when it blows east.
pub fn turn_rate(wind: &Wind) -> f64 {
    let strength = f64::from(wind.strength.clamp(0.0, 1.0));
    TURN_RATE * (0.3 + 0.7 * strength) * (0.55 + 0.45 * east(wind.bearing_deg))
}

/// The turn of the cloud layer: the wind's turning rate added up from the start of the match,
/// a sample every [`TURN_STEP`] ticks, kept so that each frame adds only its own part.
#[derive(Clone, Debug, Default)]
pub struct TurnClock {
    seed: u64,
    sums: Vec<f64>,
}

impl TurnClock {
    /// The layer's turn in the match of `seed` at `tick`, radians in [0, 2π).
    pub fn turn(&mut self, seed: u64, tick: f64) -> f64 {
        if self.sums.is_empty() || self.seed != seed {
            self.seed = seed;
            self.sums.clear();
            self.sums.push(0.0);
        }
        let tick = tick.max(0.0);
        let rate = |t: f64| turn_rate(&Wind::at(seed, t));
        let n = (tick / TURN_STEP).floor() as usize;
        while self.sums.len() <= n {
            let k = self.sums.len() - 1;
            let (a, b) = (k as f64 * TURN_STEP, (k + 1) as f64 * TURN_STEP);
            let next = self.sums[k] + 0.5 * (rate(a) + rate(b)) * TURN_STEP;
            self.sums.push(next);
        }
        let start = n as f64 * TURN_STEP;
        let partial = 0.5 * (rate(start) + rate(tick)) * (tick - start);
        (self.sums[n] + partial).rem_euclid(std::f64::consts::TAU)
    }
}

/// A body's own turn from the layer's `turn`: each body turns at its own pace from its own
/// starting angle.
pub fn body_turn(turn: f64, body: u32) -> f32 {
    let pace = 0.8 + 0.4 * f64::from(body_share(body, 0x7E11));
    let start = std::f64::consts::TAU * f64::from(body_share(body, 0x5A17));
    (turn * pace + start).rem_euclid(std::f64::consts::TAU) as f32
}

/// The weather map over the unit direction `dir` of the planet's frame (body `body` of the match
/// `match_seed`) at `tick`: the map turned by the layer's turn then, and at the moments the
/// ground remembers ([`weather::SKY_PAST_TICKS`]).
pub fn sky_over(
    map: &CloudMap,
    clock: &mut TurnClock,
    match_seed: u64,
    body: u32,
    dir: [f32; 3],
    tick: f64,
) -> weather::Sky {
    let mut at = |t: f64| {
        let a = body_turn(clock.turn(match_seed, t), body);
        map.sample_wide(turned(dir, [a.cos(), a.sin()]))
    };
    weather::Sky {
        now: at(tick),
        past: weather::SKY_PAST_TICKS.map(|ago| at(tick - ago)),
    }
}

/// The layer's height above sea level on the loaded planet, tiles, with the eye `altitude`
/// tiles above it: the weather's cloud height (`ground`) near the ground, sinking toward a thin
/// shell a fiftieth of the radius high as the camera rises toward orbit.
pub fn layer_height(ground: f32, altitude: f32, radius: f32) -> f32 {
    let shell = SHELL_HEIGHT * radius;
    ground + (shell - ground) * smoothstep(80.0, 320.0, altitude)
}

/// The shell's height above a body seen from far out, a share of its radius.
pub const SHELL_HEIGHT: f32 = 0.02;

/// How opaque the layer is drawn round the loaded planet with the eye `altitude` tiles up and
/// the layer `height` tiles up: none until the eye is well above it, a thin layer over the play
/// below orbit, nearly full clouds from orbit.
pub fn globe_opacity(altitude: f32, height: f32) -> f32 {
    smoothstep(height * 1.3, height * 2.2, altitude)
        * (0.6 + 0.32 * smoothstep(200.0, 700.0, altitude))
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 128;
    const H: usize = 64;

    #[test]
    fn the_same_seed_and_body_give_the_same_map() {
        let a = CloudMap::generate(42, 7, W, H);
        let b = CloudMap::generate(42, 7, W, H);
        assert_eq!(a, b);
        assert_eq!(a.checksum(), b.checksum());
        assert_eq!(a.texels.len(), W * H);
        // Made a few rows at a time, it is the same map.
        let mut job = Generator::new(42, 7, W, H);
        let mut steps = 0;
        while !job.step(3) {
            steps += 1;
        }
        assert!(steps > 10);
        assert_eq!(job.finish(), a);
    }

    #[test]
    fn bodies_and_matches_have_maps_of_their_own() {
        let a = CloudMap::generate(42, 7, W, H);
        let other_body = CloudMap::generate(42, 8, W, H);
        let other_match = CloudMap::generate(43, 7, W, H);
        for other in [&other_body, &other_match] {
            assert_ne!(a.checksum(), other.checksum());
            let differ = a
                .texels
                .iter()
                .zip(&other.texels)
                .filter(|(x, y)| (i32::from(**x) - i32::from(**y)).abs() > 40)
                .count();
            assert!(differ > W * H / 5, "a different pattern: {differ}");
        }
        assert_eq!(a.cover, other_body.cover, "one climate in the match");
        assert_ne!(map_seed(1, 0), map_seed(1, 1));
        assert_ne!(map_seed(1, 0), map_seed(2, 0));
    }

    #[test]
    fn the_pattern_joins_at_the_date_line_and_the_map_round_trips() {
        let seed = map_seed(5, 1);
        for lat in [-60.0_f32, -10.0, 0.0, 33.0, 71.0] {
            let (s, c) = lat.to_radians().sin_cos();
            let west = [-c, s, -1e-4];
            let east = [-c, s, 1e-4];
            assert!((pattern(seed, west) - pattern(seed, east)).abs() < 0.01);
        }
        for (i, j) in [(0, 0), (5, 9), (W - 1, H - 1), (W / 2, H / 2)] {
            let [u, v] = uv(texel_dir(i, j, W, H));
            assert!((u * W as f32 - (i as f32 + 0.5)).abs() < 1e-2, "u {u}");
            assert!((v * H as f32 - (j as f32 + 0.5)).abs() < 1e-2, "v {v}");
        }
        // Turning by an angle and back is the identity; a quarter turn moves x to −z.
        let d = [0.6, 0.0, 0.8];
        let a = 0.7_f32;
        let back = turned(turned(d, [a.cos(), a.sin()]), [a.cos(), -a.sin()]);
        assert!((0..3).all(|k| (back[k] - d[k]).abs() < 1e-6));
        let q = turned([1.0, 0.0, 0.0], [0.0, 1.0]);
        assert!((q[2] + 1.0).abs() < 1e-6);
    }

    /// The share of the area of latitudes `lo` to `hi` (degrees, either hemisphere) where the
    /// map is cloud with the threshold moved by `shift`.
    fn cloud_share(map: &CloudMap, lo: f32, hi: f32, shift: f32) -> f32 {
        let (mut cloud, mut all) = (0.0, 0.0);
        for j in 0..map.height {
            let lat = 90.0 - (j as f32 + 0.5) / map.height as f32 * 180.0;
            if !(lo..hi).contains(&lat.abs()) {
                continue;
            }
            let area = lat.to_radians().cos();
            for i in 0..map.width {
                all += area;
                if map.value(i, j) >= 0.5 + shift {
                    cloud += area;
                }
            }
        }
        cloud / all
    }

    #[test]
    fn coverage_follows_the_weather_schedule() {
        let seed = 11;
        let table = year_cover(seed);
        // The table is the schedule's own cover averaged over the year, a share of it kept.
        let lat = 44.0_f32;
        let (s, c) = lat.to_radians().sin_cos();
        let mut sum = 0.0;
        let n = 400;
        for k in 0..n {
            let lon = k as f32 * 0.731;
            let tick = f64::from(k) * 181.0;
            let year = (tick as f32 / YEAR_TICKS).fract();
            let place = Place {
                dir: [c * lon.cos(), s, c * lon.sin()],
                land: k % 2 == 0,
                height: if k % 2 == 0 { 0.6 } else { 0.0 },
                winter: weather::winter(year),
            };
            sum += weather::cloud_cover(seed, tick, &place);
        }
        let schedule = COVER_SHARE * sum / n as f32;
        let mapped = cover_at(&table, lat);
        assert!(
            (schedule - mapped).abs() < 0.12,
            "schedule {schedule} against the table {mapped}"
        );
        // The wet tropics are cloudier than the dry belt, as the schedule's climate has it.
        assert!(cover_at(&table, 3.0) > cover_at(&table, 25.0) + 0.03);
        assert!(
            table.iter().all(|c| *c < 0.45),
            "less cloud than HD-3: {table:?}"
        );
        // The map's share of cloud at each latitude is the table's.
        let map = CloudMap::generate(seed, 3, 256, 128);
        for (lo, hi) in [(0.0, 10.0), (20.0, 30.0), (40.0, 50.0), (60.0, 70.0)] {
            let want = cover_at(&table, 0.5 * (lo + hi));
            let got = cloud_share(&map, lo, hi, 0.0);
            assert!(
                (got - want).abs() < 0.1,
                "{lo}-{hi}: cloud {got}, schedule {want}"
            );
        }
        assert!(cloud_share(&map, 0.0, 10.0, 0.0) > cloud_share(&map, 20.0, 30.0, 0.0));
        // Under the local weather's shift, the share of cloud there is the local cover.
        let here = cover_at(&table, 45.0);
        for local in [0.1, 0.5, 0.9] {
            let got = cloud_share(&map, 40.0, 50.0, local_shift(here, local));
            assert!((got - local).abs() < 0.12, "local {local}: cloud {got}");
        }
    }

    #[test]
    fn density_is_soft_at_the_edge_and_full_inside() {
        assert_eq!(density(0.0, 0.0), 0.0);
        assert_eq!(density(1.0, 0.0), 1.0);
        assert!(density(0.5, 0.0) > 0.0 && density(0.5, 0.0) < 0.2);
        assert!(density(0.6, -0.2) > density(0.6, 0.0));
    }

    #[test]
    fn the_layer_turns_slowly_with_the_wind_the_same_everywhere() {
        let mut a = TurnClock::default();
        let mut b = TurnClock::default();
        let ticks = [0.0, 79.5, 80.0, 1234.25, 48_000.0];
        for t in ticks {
            assert_eq!(a.turn(9, t), b.turn(9, t));
        }
        // Asked in another order (a late joiner, a reloaded match), the same angles.
        let mut c = TurnClock::default();
        for t in ticks.iter().rev() {
            assert_eq!(c.turn(9, *t), a.turn(9, *t));
        }
        assert_eq!(a.turn(9, 0.0), 0.0);
        assert_ne!(a.turn(9, 5_000.0), a.turn(10, 5_000.0));
        // Smooth and always eastward, a turn in five to thirty game minutes.
        let mut last = 0.0;
        let mut total = 0.0;
        for k in 1..2_000 {
            let now = a.turn(9, f64::from(k) * 7.0);
            let step = (now - last).rem_euclid(std::f64::consts::TAU);
            assert!(step > 0.0 && step < 0.01, "step {step} at {k}");
            total += step;
            last = now;
        }
        let per_turn = 14_000.0 / (total / std::f64::consts::TAU);
        assert!((6_000.0..36_000.0).contains(&per_turn), "{per_turn}");
        assert_eq!(east(90.0), 1.0);
        assert_eq!(east(270.0), -1.0);
        assert_eq!(east(0.0), 0.0);
        assert_eq!(east(-90.0), -1.0);
        assert_ne!(body_turn(1.0, 1), body_turn(1.0, 2));
    }

    #[test]
    fn the_layer_rises_from_the_ground_to_a_thin_shell() {
        assert_eq!(layer_height(34.0, 40.0, 122.0), 34.0);
        let far = layer_height(34.0, 5_000.0, 122.0);
        assert!((far - 122.0 * SHELL_HEIGHT).abs() < 1e-4);
        assert_eq!(globe_opacity(30.0, 34.0), 0.0, "not from under it");
        assert!(globe_opacity(120.0, 34.0) > 0.5 && globe_opacity(120.0, 34.0) < 0.65);
        assert!(globe_opacity(2_000.0, 2.4) > 0.9);
    }
}
