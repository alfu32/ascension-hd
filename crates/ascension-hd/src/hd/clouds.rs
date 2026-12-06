// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The cloud layer (HD-3b): each planet's weather map ([`super::cloudmap`]) as one picture at
//! every zoom.
//!
//! - **Maps** are made on the CPU from the match's seed and the body's id, a few rows each frame
//!   so no frame waits ([`Generator`]), then put in a one-channel texture each. Nothing is made
//!   again while it is kept; at most [`MAX_MAPS`] are kept.
//! - **On the ground** the loaded planet's map is a texture of its own, bound to the weather's
//!   programs through the `samplers` hook (`hdCloudMap`): cloud shadows drift over the land,
//!   sea, trees and buildings as the layer turns ([`Clouds::ground`]). HD-3's rain, snow, mist
//!   and fog follow the same map over the point looked at ([`Clouds::sky`]).
//! - **From above** (the `body_in_space` hook) the map is a shell round each body with air: a thin
//!   layer over the play once the camera is well above the clouds, the full layer from orbit, and
//!   round each planet with air in the star-system view, lit by its star (white by day, dark at
//!   night, warm along the terminator) and faded with the system's detail. One draw a body.
//! - `ASCENSION_HD_CLOUDS=off` draws no layer and no shadows; the weather still follows the map.

use std::time::{Duration, Instant};

use rom_app::rom_render::raylib::consts::MaterialMapIndex;
use rom_app::rom_render::raylib::ffi;
use rom_app::rom_render::raylib::prelude::{
    Matrix, Mesh, RaylibDraw3D, RaylibHandle, RaylibMaterial, RaylibMesh, RaylibShader,
    RaylibTexture2D, RaylibThread, Shader, Texture2D, Vector2, Vector3, Vector4, WeakMaterial,
    WeakTexture2D,
};
use rom_app::rom_render::{BodyInView, FrameContext, SamplerTexture, WorldPass};

use super::atmosphere::{self, CLOUD_HEIGHT, MAP_SAMPLER, View, schedule_seed};
use super::block::Block;
use super::cloudmap::{
    self, CloudMap, Generator, MAP_HEIGHT, MAP_WIDTH, SHELL_HEIGHT, TurnClock, body_turn,
};
use super::glow::{dot, length, normalize};
use super::weather::Sky;

/// The environment variable that turns the cloud layer off: `off` draws neither the layer nor
/// its shadows (the weather still follows the map); anything else or unset draws them.
pub const CLOUDS_SETTING: &str = "ASCENSION_HD_CLOUDS";
/// With this environment variable set, each map made prints one line (its body, seed and
/// checksum) on standard error, to compare two players' clouds.
pub const CLOUDS_LOG: &str = "ASCENSION_HD_CLOUDS_LOG";

/// Maps kept at once (each half a megabyte): the loaded planet's and the bodies in view.
pub const MAX_MAPS: usize = 6;
/// CPU time a frame may spend making a map.
const BUDGET: Duration = Duration::from_millis(2);
/// Frames over which a new map fades in.
const FADE_FRAMES: u32 = 40;

const SHELL_VS: &str = include_str!("../../../../assets/shaders/cloud_shell.vs");
const SHELL_FS: &str = include_str!("../../../../assets/shaders/cloud_shell.fs");

/// Whether the setting's value asks for the layer.
pub fn wanted(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "no" | "false" | "none")
    )
}

/// A map's key: the match's seed and the body's universe id.
pub type Key = (u64, u32);

/// How the shell is drawn round one body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellDraw {
    /// The shell's radius, in the units of the body's frame.
    pub radius: f32,
    /// How opaque it is.
    pub opacity: f32,
    /// The point looked at, in the body's frame, and the threshold moved round it.
    pub looked: [f32; 3],
    /// See `looked`.
    pub shift: f32,
}

/// How the shell round `body` is drawn, or `None` for no shell: a body without air, or the
/// loaded planet with the eye under the clouds. `shift` is the threshold moved round the point
/// looked at on the loaded planet (shown weather only).
pub fn shell_for(body: &BodyInView, frame: &FrameContext, shift: f32) -> Option<ShellDraw> {
    if !body.air || body.radius <= 0.0 || body.opacity <= 0.0 {
        return None;
    }
    let draw = if body.globe {
        let altitude = length(frame.eye) - body.radius;
        let height = cloudmap::layer_height(CLOUD_HEIGHT, altitude, body.radius);
        ShellDraw {
            radius: body.radius + height,
            opacity: cloudmap::globe_opacity(altitude, height),
            looked: normalize(frame.target),
            shift,
        }
    } else {
        ShellDraw {
            radius: body.radius * (1.0 + SHELL_HEIGHT),
            opacity: body.opacity,
            looked: [0.0, 1.0, 0.0],
            shift: 0.0,
        }
    };
    (draw.opacity > 0.003).then_some(draw)
}

/// A finished map.
struct Map {
    key: Key,
    map: CloudMap,
    /// Its texture, for a body other than the loaded planet (that one is in the ground texture).
    texture: Option<Texture2D>,
    /// Frames since it was finished, for its fade.
    age: u32,
    /// The last frame it was asked for.
    used: u64,
}

impl Map {
    fn fade(&self) -> f32 {
        (self.age as f32 / FADE_FRAMES as f32).min(1.0)
    }
}

/// The GPU side: the shell's program, material and sphere, and the ground's map texture.
struct Gpu {
    shader: Shader,
    material: WeakMaterial,
    sphere: Mesh,
    ground: Texture2D,
    centre: i32,
    toward: i32,
    star_local: i32,
    turn: i32,
    shape: i32,
    looked: i32,
}

/// The cloud layer: its maps, its GPU objects and the layer's turn.
#[derive(Default)]
pub struct Clouds {
    /// The layer and its shadows are drawn ([`CLOUDS_SETTING`]).
    draw: bool,
    gpu: Option<Gpu>,
    maps: Vec<Map>,
    /// The map the ground texture holds.
    ground: Option<Key>,
    /// The loaded planet, from its last globe.
    globe: Option<Key>,
    /// The map being made.
    job: Option<(Key, Generator)>,
    /// Maps asked for this frame and not made yet.
    wanted: Vec<Key>,
    clock: TurnClock,
    frame: u64,
    /// The threshold moved round the point looked at this frame (shown weather), for the globe's
    /// shell.
    shift: f32,
    log: bool,
    /// The maps' size, texels; (0, 0) for [`MAP_WIDTH`] by [`MAP_HEIGHT`] (tests make smaller).
    size: (usize, usize),
}

impl std::fmt::Debug for Clouds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clouds")
            .field("draw", &self.draw)
            .field("maps", &self.maps.len())
            .field("ground", &self.ground)
            .finish_non_exhaustive()
    }
}

/// Texture parameters (the GL values rlgl passes on).
const TEXTURE_MAG_FILTER: i32 = 0x2800;
const TEXTURE_MIN_FILTER: i32 = 0x2801;
const TEXTURE_WRAP_S: i32 = 0x2802;
const TEXTURE_WRAP_T: i32 = 0x2803;
const LINEAR: i32 = 0x2601;
const REPEAT: i32 = 0x2901;
const CLAMP_TO_EDGE: i32 = 0x812F;

/// A one-channel texture of `texels` (`width` by `height`), filtered, wrapping round in
/// longitude and held at the poles; `None` if the GL refused it.
fn map_texture(texels: &[u8], width: usize, height: usize) -> Option<Texture2D> {
    debug_assert_eq!(texels.len(), width * height);
    let format = ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_GRAYSCALE as i32;
    // SAFETY: on the render thread with raylib's GL context current; `texels` holds
    // `width * height` bytes, one per texel of the grayscale format.
    let id = unsafe {
        ffi::rlLoadTexture(
            texels.as_ptr().cast(),
            width as i32,
            height as i32,
            format,
            1,
        )
    };
    if id == 0 {
        return None;
    }
    // SAFETY: as above; the texture is ours and these are plain parameter sets.
    unsafe {
        ffi::rlTextureParameters(id, TEXTURE_MAG_FILTER, LINEAR);
        ffi::rlTextureParameters(id, TEXTURE_MIN_FILTER, LINEAR);
        ffi::rlTextureParameters(id, TEXTURE_WRAP_S, REPEAT);
        ffi::rlTextureParameters(id, TEXTURE_WRAP_T, CLAMP_TO_EDGE);
    }
    // SAFETY: the texture was just made by rlgl with these sizes and format, and nothing else
    // owns it: the wrapper unloads it when dropped (on the render thread, with the extension).
    Some(unsafe {
        Texture2D::from_raw(ffi::Texture2D {
            id,
            width: width as i32,
            height: height as i32,
            mipmaps: 1,
            format,
        })
    })
}

impl Clouds {
    /// Reads the setting and loads the shell's program and the ground's map texture (none when
    /// the layer is off).
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Clouds {
        let draw = wanted(std::env::var(CLOUDS_SETTING).ok().as_deref());
        let log = std::env::var_os(CLOUDS_LOG).is_some();
        let gpu = if draw { Gpu::load(rl, thread) } else { None };
        if draw && gpu.is_none() {
            eprintln!("ascension-hd: the cloud layer did not load; no clouds drawn");
        }
        Clouds {
            draw: gpu.is_some(),
            gpu,
            log,
            ..Clouds::default()
        }
    }

    /// The ground texture's GL id, for the weather's programs; `None` without the layer.
    pub fn ground_texture(&self) -> Option<u32> {
        self.gpu.as_ref().map(|g| g.ground.id)
    }

    /// The textures of the program `name`, if the weather made it read the map.
    pub fn samplers(&self, takes_map: bool) -> Vec<SamplerTexture> {
        match self.ground_texture() {
            Some(texture) if takes_map => vec![SamplerTexture {
                sampler: MAP_SAMPLER.to_owned(),
                texture,
            }],
            _ => Vec::new(),
        }
    }

    fn want(&mut self, key: Key) {
        if let Some(map) = self.maps.iter_mut().find(|m| m.key == key) {
            map.used = self.frame;
        } else if !self.wanted.contains(&key) {
            self.wanted.push(key);
        }
    }

    fn map(&self, key: Key) -> Option<&Map> {
        self.maps.iter().find(|m| m.key == key)
    }

    /// The loaded planet of `frame`'s match, once its globe has been drawn.
    fn loaded(&self, frame: &FrameContext) -> Option<Key> {
        self.globe.filter(|k| k.0 == frame.seed)
    }

    /// The weather map over the point looked at on the loaded planet (asks for the map; `None`
    /// until it is made).
    pub fn sky(&mut self, frame: &FrameContext) -> Option<Sky> {
        let key = self.loaded(frame)?;
        self.want(key);
        let map = &self.maps.iter().find(|m| m.key == key)?.map;
        Some(cloudmap::sky_over(
            map,
            &mut self.clock,
            frame.seed,
            key.1,
            normalize(frame.target),
            frame.render_tick,
        ))
    }

    /// Fills the cloud layer's part of the weather's block for a frame of the loaded planet:
    /// the map's turn and fade (when its map is in the ground texture), the layer's height for
    /// the shadows, and round the point looked at, for shown weather of cover `shown`, the
    /// threshold moved so the layer agrees.
    pub fn ground(
        &mut self,
        frame: &FrameContext,
        view: &View,
        shown: Option<f32>,
        block: &mut Block,
    ) {
        self.shift = 0.0;
        let Some(key) = self.loaded(frame) else {
            return;
        };
        if !self.draw || self.ground != Some(key) {
            return;
        }
        let Some(map) = self.map(key) else {
            return;
        };
        let fade = map.fade();
        if let Some(cover) = shown {
            let here = cloudmap::cover_at(&map.map.cover, cloudmap::latitude_deg(view.up));
            self.shift = cloudmap::local_shift(here, cover) * view.near;
        }
        let a = body_turn(self.clock.turn(frame.seed, frame.render_tick), key.1);
        block.layer = [a.cos(), a.sin(), fade, 1.0];
        block.layer_at = [view.up[0], view.up[1], view.up[2], self.shift];
        block.cloud[3] = cloudmap::layer_height(CLOUD_HEIGHT, view.altitude, view.radius);
    }

    /// Draws the shell round `body` (the loaded planet's globe, or a body of the star-system
    /// view), asking for its map.
    pub fn body(
        &mut self,
        world: &mut WorldPass<'_, '_, '_>,
        body: &BodyInView,
        frame: &FrameContext,
    ) {
        if !body.air {
            return;
        }
        let key = (frame.seed, body.id);
        if body.globe {
            self.globe = Some(key);
        }
        self.want(key);
        if !self.draw {
            return;
        }
        let Some(shell) = shell_for(body, frame, self.shift) else {
            return;
        };
        let in_ground = self.ground == Some(key);
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        let Some(map) = self.maps.iter().find(|m| m.key == key) else {
            return;
        };
        let texture = if in_ground {
            *gpu.ground.as_ref()
        } else {
            match &map.texture {
                Some(t) => *t.as_ref(),
                None => return,
            }
        };
        let fade = map.fade();
        let turn = body_turn(self.clock.turn(frame.seed, frame.render_tick), body.id);
        gpu.draw(world, body, &shell, texture, turn, fade);
    }

    /// Once a frame, after the picture: makes some of a wanted map within the frame's budget,
    /// puts finished maps in textures, and drops maps no longer asked for.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        for map in &mut self.maps {
            map.age = map.age.saturating_add(1);
        }
        if self.job.is_none() {
            // The loaded planet's map first.
            let first = self
                .wanted
                .iter()
                .position(|k| Some(*k) == self.globe)
                .unwrap_or(0);
            if first < self.wanted.len() {
                let key = self.wanted.swap_remove(first);
                if self.map(key).is_none() {
                    let (w, h) = match self.size {
                        (0, _) | (_, 0) => (MAP_WIDTH, MAP_HEIGHT),
                        size => size,
                    };
                    let job = Generator::new(schedule_seed(key.0), key.1, w, h);
                    self.job = Some((key, job));
                }
            }
        }
        if let Some((_, job)) = &mut self.job {
            let start = Instant::now();
            while !job.step(4) && start.elapsed() < BUDGET {}
        }
        if self.job.as_ref().is_some_and(|(_, j)| j.done()) {
            let (key, job) = self.job.take().expect("a finished job");
            self.finish(key, job.finish());
        }
        self.fill_ground();
    }

    /// Keeps a finished map, in a texture of its own for a body other than the loaded planet.
    fn finish(&mut self, key: Key, map: CloudMap) {
        if self.log {
            eprintln!(
                "ascension-hd: clouds body={} seed={} checksum={:016x}",
                key.1,
                key.0,
                map.checksum()
            );
        }
        let texture = if self.draw && Some(key) != self.globe {
            map_texture(&map.texels, map.width, map.height)
        } else {
            None
        };
        self.maps.push(Map {
            key,
            map,
            texture,
            age: 0,
            used: self.frame,
        });
        while self.maps.len() > MAX_MAPS {
            let keep = [self.globe, self.ground];
            let Some(oldest) = self
                .maps
                .iter()
                .enumerate()
                .filter(|(_, m)| !keep.contains(&Some(m.key)))
                .min_by_key(|(_, m)| m.used)
                .map(|(i, _)| i)
            else {
                break;
            };
            self.maps.remove(oldest);
        }
    }

    /// Puts the loaded planet's map in the ground texture once it is made.
    fn fill_ground(&mut self) {
        let Some(key) = self.globe else {
            return;
        };
        if self.ground == Some(key) {
            return;
        }
        let Some(index) = self.maps.iter().position(|m| m.key == key) else {
            return;
        };
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if gpu
            .ground
            .update_texture(&self.maps[index].map.texels)
            .is_err()
        {
            return;
        }
        // The planet the ground showed before keeps its clouds in a texture of its own, for the
        // star-system view; the loaded planet's own texture is no longer needed.
        let before = self.ground.replace(key);
        for map in &mut self.maps {
            if map.key == key {
                map.texture = None;
            } else if Some(map.key) == before && map.texture.is_none() {
                map.texture = map_texture(&map.map.texels, map.map.width, map.map.height);
            }
        }
    }
}

impl Gpu {
    fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Option<Gpu> {
        let prelude = atmosphere::glsl_prelude(false);
        let fragment = format!(
            "#version 330\n{prelude}\n{}\n{SHELL_FS}",
            atmosphere::CLOUDS_GLSL
        );
        let shader = rl.load_shader_from_memory(thread, Some(SHELL_VS), Some(&fragment));
        if !shader.is_shader_valid() {
            return None;
        }
        let ground = map_texture(&vec![0; MAP_WIDTH * MAP_HEIGHT], MAP_WIDTH, MAP_HEIGHT)?;
        let mut material = rl.load_material_default(thread);
        material.set_shader(&shader);
        let sphere = Mesh::gen_mesh_sphere(thread, 1.0, 48, 96);
        Some(Gpu {
            centre: shader.get_shader_location("centre"),
            toward: shader.get_shader_location("towardStar"),
            star_local: shader.get_shader_location("starLocal"),
            turn: shader.get_shader_location("turn"),
            shape: shader.get_shader_location("shape"),
            looked: shader.get_shader_location("looked"),
            shader,
            material,
            sphere,
            ground,
        })
    }

    fn draw(
        &mut self,
        world: &mut WorldPass<'_, '_, '_>,
        body: &BodyInView,
        shell: &ShellDraw,
        texture: ffi::Texture2D,
        turn: f32,
        fade: f32,
    ) {
        let v3 = |v: [f32; 3]| Vector3::new(v[0], v[1], v[2]);
        let toward = normalize(body.toward_star);
        let local = body.rotation.map(|axis| dot(axis, toward));
        let tiles = if body.globe { body.radius } else { 0.0 };
        self.shader.set_shader_value(self.centre, v3(body.centre));
        self.shader.set_shader_value(self.toward, v3(toward));
        self.shader.set_shader_value(self.star_local, v3(local));
        self.shader
            .set_shader_value(self.turn, Vector2::new(turn.cos(), turn.sin()));
        self.shader.set_shader_value(
            self.shape,
            Vector4::new(shell.opacity * fade, shell.shift, tiles, 0.0),
        );
        self.shader.set_shader_value(self.looked, v3(shell.looked));
        // SAFETY: a handle to a texture the cloud layer owns and keeps for as long as the render
        // thread runs; the weak handle never unloads it.
        let weak = unsafe { WeakTexture2D::from_raw(texture) };
        *self.material.maps_mut()[MaterialMapIndex::MATERIAL_MAP_ALBEDO as usize].texture_mut() =
            weak;
        let [x, y, z] = body.rotation.map(|axis| axis.map(|c| c * shell.radius));
        let c = body.centre;
        let transform = Matrix {
            m0: x[0],
            m1: x[1],
            m2: x[2],
            m3: 0.0,
            m4: y[0],
            m5: y[1],
            m6: y[2],
            m7: 0.0,
            m8: z[0],
            m9: z[1],
            m10: z[2],
            m11: 0.0,
            m12: c[0],
            m13: c[1],
            m14: c[2],
            m15: 1.0,
        };
        // SAFETY: on the render thread with raylib's GL context current (the body hook); the
        // batch is drawn first so only the shell sees the depth mask off, and it is put back.
        unsafe {
            ffi::rlDrawRenderBatchActive();
            ffi::rlDisableDepthMask();
        }
        world.draw_mesh(&self.sphere, self.material.clone(), transform);
        // SAFETY: as above.
        unsafe {
            ffi::rlDrawRenderBatchActive();
            ffi::rlEnableDepthMask();
        }
    }
}

#[cfg(test)]
mod tests {
    use rom_app::rom_render::universe::BodyViewKind;

    use super::*;

    fn body(air: bool, globe: bool) -> BodyInView {
        BodyInView {
            id: 4,
            kind: if air {
                BodyViewKind::Habitable
            } else {
                BodyViewKind::Resource
            },
            air,
            centre: [10.0, 0.0, 0.0],
            radius: 122.0,
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            toward_star: [0.0, 0.0, 1.0],
            opacity: 1.0,
            globe,
        }
    }

    fn frame_at(altitude: f32) -> FrameContext {
        FrameContext {
            planet: true,
            eye: [0.0, 122.0 + altitude, 0.0],
            target: [0.0, 122.0, 0.0],
            planet_radius: 122.0,
            air: true,
            ..FrameContext::default()
        }
    }

    #[test]
    fn no_clouds_on_an_airless_body() {
        assert_eq!(shell_for(&body(false, false), &frame_at(900.0), 0.0), None);
        assert_eq!(shell_for(&body(false, true), &frame_at(900.0), 0.0), None);
        let system = shell_for(&body(true, false), &frame_at(900.0), 0.0).unwrap();
        assert!((system.radius - 122.0 * (1.0 + SHELL_HEIGHT)).abs() < 1e-3);
        let faded = BodyInView {
            opacity: 0.0,
            ..body(true, false)
        };
        assert_eq!(shell_for(&faded, &frame_at(900.0), 0.0), None);
        // An airless body asks for no map and draws nothing.
        let mut clouds = Clouds::default();
        let moon = body(false, false);
        assert!(shell_for(&moon, &frame_at(900.0), 0.0).is_none());
        clouds.end_frame();
        assert!(clouds.maps.is_empty() && clouds.job.is_none());
    }

    #[test]
    fn the_globe_wears_a_thin_layer_above_the_clouds_and_none_below() {
        let globe = body(true, true);
        assert_eq!(shell_for(&globe, &frame_at(20.0), 0.0), None, "under it");
        let mid = shell_for(&globe, &frame_at(70.0), 0.0).unwrap();
        assert!((mid.radius - (122.0 + CLOUD_HEIGHT)).abs() < 1e-3);
        assert!(mid.opacity < 0.7);
        let orbit = shell_for(&globe, &frame_at(3_000.0), 0.0).unwrap();
        assert!(orbit.radius < 122.0 * 1.03 && orbit.opacity > 0.9);
    }

    #[test]
    fn maps_are_made_a_little_each_frame_the_loaded_planet_first() {
        let mut clouds = Clouds {
            size: (96, 48),
            ..Clouds::default()
        };
        clouds.globe = Some((5, 1));
        clouds.want((5, 2));
        clouds.want((5, 1));
        clouds.want((5, 1));
        assert_eq!(clouds.wanted.len(), 2);
        clouds.end_frame();
        assert_eq!(clouds.job.as_ref().map(|j| j.0), Some((5, 1)));
        let mut frames = 1;
        while clouds.map((5, 1)).is_none() {
            clouds.end_frame();
            frames += 1;
            assert!(frames < 100_000);
        }
        assert!(frames > 1, "spread over frames");
        let made = &clouds.map((5, 1)).unwrap().map;
        assert_eq!(made, &CloudMap::generate(5, 1, 96, 48));
        assert_eq!(clouds.map((5, 1)).unwrap().fade(), 0.0);
        clouds.end_frame();
        assert!(clouds.map((5, 1)).unwrap().fade() > 0.0);
        assert_eq!(
            clouds.job.as_ref().map(|j| j.0),
            Some((5, 2)),
            "then the next"
        );
    }

    #[test]
    fn the_setting_turns_the_layer_off() {
        assert!(wanted(None));
        assert!(wanted(Some("on")));
        assert!(!wanted(Some("off")));
        assert!(!wanted(Some(" OFF ")));
        let clouds = Clouds::default();
        assert!(
            clouds.samplers(true).is_empty(),
            "no texture without the layer"
        );
    }
}
