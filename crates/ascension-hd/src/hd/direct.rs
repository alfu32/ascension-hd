// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Direct control in HD (HD-6): better looks for the public direct control (public tasks
//! 200–202), from the frame's `controlled` unit only. Nothing here gives an order or reaches the
//! simulation: the steering stays the public layer.
//!
//! - **View model.** In first person, the soldier's weapon of its era ([`super::viewmodel`]);
//!   flying an aircraft or a spaceship, the frame of a cockpit with a head-up display. The
//!   public flight and space cameras sit behind the craft, so the cockpit frames that view; a
//!   chased vehicle keeps its model as the community draws it.
//! - **Muzzle flash and recoil** when the unit fires: the weapon kicks back and up, and the
//!   muzzle glows as the HD shots' muzzles do ([`super::shots::muzzle_glow`]).
//! - **Camera shake** when the unit is hit and when a shell, a rocket or a bomb lands near it:
//!   small and short, the picture shaken as a whole. `ASCENSION_HD_SHAKE=off` turns it off.
//! - **Motion blur** at speed for aircraft and spaceships, light, streaking away from where the
//!   craft heads. `ASCENSION_HD_BLUR=off` turns it off.
//! - **Engine up close**: the cue for the mixer stage's engine loop ([`crate::sound::engine`]),
//!   louder as the camera comes close and with the throttle.
//!
//! `ASCENSION_HD_DIRECT_SHOW=fire,hit` holds the flash, the recoil and the shake at their peak,
//! for screenshots; it changes only what this player sees.

use rom_app::rom_render::raylib::consts::{BlendMode, TextureFilter};
use rom_app::rom_render::raylib::ffi;
use rom_app::rom_render::raylib::prelude::{
    Camera3D, Color, RaylibBlendModeExt, RaylibDraw, RaylibHandle, RaylibMode3DExt,
    RaylibRenderTexture2D, RaylibShader, RaylibShaderModeExt, RaylibTexture2D,
    RaylibTextureModeExt, RaylibThread, Rectangle, RenderTexture2D, Shader, Vector2, Vector3,
};
use rom_app::rom_render::raylib::rlgl::{DrawMode, RaylibRlgl};
use rom_app::rom_render::{ControlledUnit, DriveView, FrameContext, ProjectileKind, Shots};

use super::glow::{self, Layer, Mesh, cross, dot, length, normalize, scale, sub};
use super::shots;
use super::viewmodel::{self, FOVY, Glow, Instruments, Light, ViewModel};
use crate::sound::engine;
use crate::units::{self, Arms, UnitLook};

/// The environment variable that turns the camera shake off (`off`, `0`, `no` or `false`).
pub const SHAKE_SETTING: &str = "ASCENSION_HD_SHAKE";
/// The environment variable that turns the motion blur off.
pub const BLUR_SETTING: &str = "ASCENSION_HD_BLUR";
/// The environment variable that holds the flash and recoil (`fire`) and the shake (`hit`) at
/// their peak, for screenshots: `fire`, `hit` or `fire,hit`.
pub const SHOW_SETTING: &str = "ASCENSION_HD_DIRECT_SHOW";

const DIRECT_FS: &str = include_str!("../../../../assets/shaders/direct.fs");

/// Render ticks the weapon takes to come back after a shot.
const RECOIL_TICKS: f64 = 8.0;
/// Render ticks a shake lasts.
const SHAKE_TICKS: f64 = 10.0;
/// The largest shake, as a share of the picture's height.
const SHAKE_REACH: f32 = 0.009;
/// The longest blur, as a share of the way from a pixel to where the motion comes from.
const BLUR_REACH: f32 = 0.025;
/// Tiles from the unit within which a blast shakes the camera (it fades with distance).
const BLAST_REACH: f32 = 6.0;

/// Whether a setting's value leaves its effect on (it is on when unset).
pub fn wanted(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "no" | "false")
    )
}

/// What [`SHOW_SETTING`] holds at its peak: (fire, hit).
pub fn show(value: Option<&str>) -> (bool, bool) {
    let value = value.unwrap_or("").to_ascii_lowercase();
    let has = |word: &str| value.split([',', ' ']).any(|w| w.trim() == word);
    (has("fire"), has("hit"))
}

/// How far the weapon is kicked back `since` render ticks after a shot: 0 at rest, 1 at the
/// height of the kick, a fiftieth of a second after it fired.
pub fn recoil(since: Option<f64>) -> f32 {
    let Some(t) = since else {
        return 0.0;
    };
    if !(0.0..RECOIL_TICKS).contains(&t) {
        return 0.0;
    }
    let t = t as f32;
    if t < 0.4 {
        t / 0.4
    } else {
        (-(t - 0.4) / 1.8).exp()
    }
}

/// How bright the muzzle is `since` render ticks after a shot: 1 at the shot, 0 after the HD
/// shots' muzzle glow is gone.
pub fn flash(since: Option<f64>) -> f32 {
    match since {
        Some(t) if (0.0..shots::MUZZLE_TICKS).contains(&t) => {
            1.0 - (t / shots::MUZZLE_TICKS) as f32
        }
        _ => 0.0,
    }
}

/// How strongly a hit shakes the camera `since` render ticks after it.
pub fn hit_shake(since: Option<f64>) -> f32 {
    match since {
        Some(t) if (0.0..SHAKE_TICKS).contains(&t) => 0.8 * (-(t as f32) / 3.0).exp(),
        _ => 0.0,
    }
}

/// How strongly a blast of `kind` shakes the camera `since` render ticks after it landed,
/// `distance` tiles from the unit; 0 for what does not explode.
pub fn blast_shake(kind: ProjectileKind, since: f64, distance: f32) -> f32 {
    let strength = match kind {
        ProjectileKind::Shell => 1.0,
        ProjectileKind::Rocket | ProjectileKind::Missile => 0.8,
        ProjectileKind::Torpedo => 0.6,
        ProjectileKind::Drone => 0.5,
        ProjectileKind::Plasma | ProjectileKind::Railgun => 0.3,
        _ => return 0.0,
    };
    if !(0.0..SHAKE_TICKS).contains(&since) || distance > BLAST_REACH {
        return 0.0;
    }
    let near = 1.0 / (1.0 + (distance / 2.0).powi(2));
    strength * near * (-(since as f32) / 3.0).exp()
}

/// The shake's offset of the picture for an `amount` (0 to 1) at the render tick `tick`, as a
/// share of the picture's height: a quick jitter, the same on every frame of one tick.
pub fn shake_offset(amount: f32, tick: f64) -> [f32; 2] {
    if amount <= 0.0 {
        return [0.0, 0.0];
    }
    let t = (tick % 10_000.0) as f32;
    let x = (t * 2.9).sin() + 0.5 * (t * 5.3 + 1.3).sin();
    let y = (t * 3.7 + 0.7).sin() + 0.5 * (t * 6.1 + 2.1).sin();
    let reach = SHAKE_REACH * amount.min(1.0) / 1.5;
    [x * reach, y * reach]
}

/// How long the motion blur is for a craft seen as `view` moving at `ratio` of its top speed:
/// none on foot or for a vehicle, growing from half speed to full.
pub fn blur(view: DriveView, ratio: f32) -> f32 {
    match view {
        DriveView::Flight | DriveView::Space => {
            BLUR_REACH * smoothstep(0.45, 1.0, ratio.clamp(0.0, 1.5))
        }
        DriveView::FirstPerson | DriveView::Chase => 0.0,
    }
}

/// The engine's level and pitch for the unit under control: (gain, pitch). Silent on foot
/// (nothing to hear but the game's own footsteps) and when the steering camera is not drawing;
/// louder the closer the camera, and with the throttle.
pub fn engine_level(unit: &ControlledUnit, camera_distance: Option<f32>, ratio: f32) -> (f32, f32) {
    if !unit.camera || unit.view == DriveView::FirstPerson {
        return (0.0, 1.0);
    }
    let base = match unit.view {
        DriveView::Chase => 0.8,
        DriveView::Flight => 0.7,
        DriveView::Space => 0.5,
        DriveView::FirstPerson => 0.0,
    };
    let close = camera_distance.map_or(0.8, |d| 1.0 / (1.0 + (d / 8.0).powi(2)).sqrt());
    let ratio = ratio.clamp(0.0, 1.2);
    (base * close * (0.5 + 0.5 * ratio), 0.85 + 0.3 * ratio)
}

/// The HD touches of direct control, made on the render thread.
#[derive(Default)]
pub struct Direct {
    shake_on: bool,
    blur_on: bool,
    /// Held at their peak for screenshots: (fire, hit).
    show: (bool, bool),
    /// The strongest blast near the unit this frame (from the shots hook).
    blast: f32,
    /// The highest speed seen in this session, for spaceships (whose frame has no tiles).
    peak_speed: (u32, f32),
    model: ViewModel,
    glows: Mesh,
    gpu: Option<Gpu>,
}

/// The program of the shake and blur pass and the render targets.
struct Gpu {
    shader: Shader,
    shift: i32,
    zoom: i32,
    centre: i32,
    blur: i32,
    /// The picture passed through the shake and blur, and the view model drawn on its own.
    targets: Option<(u32, u32, RenderTexture2D, RenderTexture2D)>,
}

impl Direct {
    /// Reads the settings and loads the shake and blur program.
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Direct {
        crate::rules::learn();
        let shader = rl.load_shader_from_memory(thread, None, Some(DIRECT_FS));
        let gpu = if shader.is_shader_valid() {
            Some(Gpu {
                shift: shader.get_shader_location("shift"),
                zoom: shader.get_shader_location("zoom"),
                centre: shader.get_shader_location("centre"),
                blur: shader.get_shader_location("blur"),
                shader,
                targets: None,
            })
        } else {
            eprintln!("ascension-hd: the direct-control program did not load; no shake or blur");
            None
        };
        Direct {
            shake_on: wanted(std::env::var(SHAKE_SETTING).ok().as_deref()),
            blur_on: wanted(std::env::var(BLUR_SETTING).ok().as_deref()),
            show: show(std::env::var(SHOW_SETTING).ok().as_deref()),
            gpu,
            ..Direct::default()
        }
    }

    /// Each frame of a planet, from the shots hook: the strongest blast near the unit.
    pub fn shots(&mut self, shots: &Shots<'_>) {
        self.blast = 0.0;
        let Some(unit) = shots.frame().controlled else {
            return;
        };
        let now = shots.now();
        for f in shots.flights() {
            if !f.landed || f.intercepted {
                continue;
            }
            let distance = length(sub(f.to, unit.position));
            self.blast = self.blast.max(blast_shake(f.kind, now - f.end, distance));
        }
    }

    /// Each frame, before the bloom: shakes and blurs the picture, draws the view model and its
    /// flash, and cues the engine.
    pub fn post_process(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        image: &mut RenderTexture2D,
        frame: &FrameContext,
    ) {
        let Some(unit) = frame.controlled else {
            engine::cue(None, 0.0, 1.0);
            self.blast = 0.0;
            self.peak_speed = (0, 0.0);
            return;
        };
        let look = units::look(unit.type_id);
        let ratio = self.speed_ratio(&unit, &look);
        let on_planet = frame.planet && unit.view != DriveView::Space;
        let camera_distance = on_planet.then(|| length(sub(frame.eye, unit.position)));
        let (gain, pitch) = engine_level(&unit, camera_distance, ratio);
        engine::cue(look.engine.filter(|_| gain > 0.0), gain, pitch);
        if !unit.camera {
            return;
        }
        let (show_fire, show_hit) = self.show;
        let since_fired = if show_fire {
            Some(0.4)
        } else {
            unit.since_fired
        };
        let since_hit = if show_hit { Some(1.0) } else { unit.since_hit };
        let size = (image.texture.width as u32, image.texture.height as u32);
        if size.0 < 8 || size.1 < 8 {
            return;
        }
        let shake = if self.shake_on {
            hit_shake(since_hit).max(self.blast).min(1.0)
        } else {
            0.0
        };
        self.blast = 0.0;
        let blur_len = if self.blur_on {
            blur(unit.view, ratio)
        } else {
            0.0
        };
        let centre = if on_planet {
            heading_on_picture(frame, unit.heading)
        } else {
            [0.5, 0.5]
        };
        let aspect = size.0 as f32 / size.1 as f32;
        let light = light_of(frame, on_planet, flash(since_fired));
        match unit.view {
            DriveView::FirstPerson => {
                viewmodel::weapon(&mut self.model, look.arms, recoil(since_fired), light)
            }
            DriveView::Flight | DriveView::Space => {
                let instruments = Instruments {
                    speed: ratio,
                    altitude: on_planet
                        .then_some(frame.ground.map(|g| g.altitude))
                        .flatten(),
                    bearing: on_planet.then(|| bearing(unit.position, unit.heading)),
                };
                viewmodel::cockpit(&mut self.model, aspect, instruments, light)
            }
            DriveView::Chase => self.model.clear(),
        }
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if gpu.targets.as_ref().map(|t| (t.0, t.1)) != Some(size) {
            gpu.targets = None;
            gpu.targets = make_targets(rl, thread, size);
        }
        let Some((_, _, mut moved, mut model)) = gpu.targets.take() else {
            return;
        };
        if shake > 0.0 || blur_len > 0.0 {
            let offset = shake_offset(shake, frame.render_tick);
            let zoom = 1.0 + 2.2 * SHAKE_REACH * shake.min(1.0);
            gpu.shader
                .set_shader_value(gpu.shift, Vector2::new(offset[0] / aspect, offset[1]));
            gpu.shader.set_shader_value(gpu.zoom, zoom);
            gpu.shader
                .set_shader_value(gpu.centre, Vector2::new(centre[0], centre[1]));
            gpu.shader.set_shader_value(gpu.blur, blur_len);
            pass(
                rl,
                thread,
                image.texture(),
                &mut moved,
                Some(&mut gpu.shader),
            );
            pass(rl, thread, moved.texture(), image, None);
        }
        let drawn = !self.model.is_empty();
        if drawn {
            draw_view_model(rl, thread, image, &mut model, &self.model);
        }
        gpu.targets = Some((size.0, size.1, moved, model));
        if drawn {
            self.draw_glows(rl, thread, image, &look, unit.view, since_fired);
        }
    }

    /// The unit's speed as a share of its top speed: from the rules on a planet; in space, of
    /// the highest speed seen while under control.
    fn speed_ratio(&mut self, unit: &ControlledUnit, look: &UnitLook) -> f32 {
        if unit.view == DriveView::Space || look.top_speed <= 0.0 {
            if self.peak_speed.0 != unit.entity {
                self.peak_speed = (unit.entity, 0.0);
            }
            self.peak_speed.1 = self.peak_speed.1.max(unit.speed);
            let peak = self.peak_speed.1;
            return if peak > 1e-3 { unit.speed / peak } else { 0.0 };
        }
        unit.speed / look.top_speed
    }

    /// The view model's glows and the muzzle flash, added over the picture.
    fn draw_glows(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        image: &mut RenderTexture2D,
        look: &UnitLook,
        view: DriveView,
        since_fired: Option<f64>,
    ) {
        self.glows.begin([0.0; 3], [0.0, 1.0, 0.0]);
        for g in &self.model.glows {
            match *g {
                Glow::Spot(at, radius, colour) => self.glows.disc(Layer::Add, at, radius, colour),
                Glow::Line(a, b, half, colour) => {
                    self.glows.ribbon(a, b, half, half, colour, colour)
                }
            }
        }
        let glow = flash(since_fired);
        if view == DriveView::FirstPerson
            && glow > 0.0
            && let Some(muzzle) = self.model.muzzle
            && let Some((radius, colour)) = look.shot.and_then(shots::muzzle_of)
        {
            // The HD shots' muzzle glow, at the size of a weapon held at arm's length.
            let radius = radius
                * if look.arms == Arms::Launcher {
                    0.5
                } else {
                    0.32
                };
            shots::muzzle_glow(&mut self.glows, muzzle, radius, colour, glow);
            let ahead = normalize(muzzle);
            self.glows.ribbon(
                muzzle,
                glow::add(muzzle, scale(ahead, 0.12 * glow)),
                radius * 0.3,
                0.0,
                [255, 230, 180, (220.0 * glow) as u8],
                [255, 160, 60, 0],
            );
        }
        if self.glows.is_empty() {
            return;
        }
        let mut d = rl.begin_texture_mode(thread, image);
        let mut m = d.begin_mode3D(view_camera());
        m.rl_disable_depth_test();
        glow::draw(&mut m, &self.glows);
    }
}

/// The camera the view model is drawn with: at the eye, looking down −z.
fn view_camera() -> Camera3D {
    Camera3D::perspective(
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, -1.0),
        Vector3::new(0.0, 1.0, 0.0),
        FOVY,
    )
}

/// Draws the view model on its own target (with a depth buffer of its own, so the world never
/// hides it) and lays it over `image`.
fn draw_view_model(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    image: &mut RenderTexture2D,
    target: &mut RenderTexture2D,
    model: &ViewModel,
) {
    {
        let mut d = rl.begin_texture_mode(thread, target);
        d.clear_background(Color::BLANK);
        // SAFETY: on the render thread with raylib's GL context current; the planes are read
        // and set back before the 3D mode ends, so the game's own passes keep theirs.
        let planes = unsafe { (ffi::rlGetCullDistanceNear(), ffi::rlGetCullDistanceFar()) };
        // SAFETY: as above; a close near plane gives the depth buffer its precision up close.
        unsafe { ffi::rlSetClipPlanes(0.02, 20.0) };
        {
            let mut m = d.begin_mode3D(view_camera());
            m.rl_disable_backface_culling();
            m.rl_draw(DrawMode::Triangles, |v| {
                for t in &model.tris {
                    let [r, g, b, a] = t.c;
                    v.color4ub(Color::new(r, g, b, a));
                    for p in t.p {
                        v.vertex3f(p[0], p[1], p[2]);
                    }
                }
            });
            m.rl_enable_backface_culling();
        }
        // SAFETY: as above.
        unsafe { ffi::rlSetClipPlanes(planes.0, planes.1) };
    }
    let (w, h) = (image.texture.width as f32, image.texture.height as f32);
    let texture = target.texture();
    let (tw, th) = (texture.width as f32, texture.height as f32);
    let mut d = rl.begin_texture_mode(thread, image);
    let mut blend = d.begin_blend_mode(BlendMode::BLEND_ALPHA);
    blend.draw_texture_pro(
        texture,
        Rectangle::new(0.0, 0.0, tw, -th),
        Rectangle::new(0.0, 0.0, w, h),
        Vector2::zero(),
        0.0,
        Color::WHITE,
    );
}

/// The two render targets at the picture's size; `None` when they could not be made.
fn make_targets(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (u32, u32),
) -> Option<(u32, u32, RenderTexture2D, RenderTexture2D)> {
    let mut target = || -> Option<RenderTexture2D> {
        let t = rl.load_render_texture(thread, size.0, size.1).ok()?;
        t.texture()
            .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_BILINEAR);
        Some(t)
    };
    let made = (|| Some((size.0, size.1, target()?, target()?)))();
    if made.is_none() {
        eprintln!("ascension-hd: the direct-control targets could not be made");
    }
    made
}

/// Draws `source` over the whole of `target`, through `shader` when one is given, keeping the
/// picture's way up (as the bloom's passes do).
fn pass(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    source: &rom_app::rom_render::raylib::prelude::WeakTexture2D,
    target: &mut RenderTexture2D,
    shader: Option<&mut Shader>,
) {
    let (sw, sh) = (source.width as f32, source.height as f32);
    let (tw, th) = (target.texture.width as f32, target.texture.height as f32);
    let from = Rectangle::new(0.0, 0.0, sw, -sh);
    let to = Rectangle::new(0.0, 0.0, tw, th);
    let mut d = rl.begin_texture_mode(thread, target);
    match shader {
        Some(shader) => {
            let mut s = d.begin_shader_mode(shader);
            s.draw_texture_pro(source, from, to, Vector2::zero(), 0.0, Color::WHITE);
        }
        None => d.draw_texture_pro(source, from, to, Vector2::zero(), 0.0, Color::WHITE),
    }
}

/// How the view model is lit this frame: by the sun over the place on a planet, by a plain
/// light in space; `flash` from the muzzle.
fn light_of(frame: &FrameContext, on_planet: bool, flash: f32) -> Light {
    if !on_planet {
        return Light {
            flash,
            ..Light::DAY
        };
    }
    let forward = normalize(sub(frame.target, frame.eye));
    let right = normalize(cross(forward, frame.up));
    let up = cross(right, forward);
    let sun = normalize(frame.toward_sun);
    let day = smoothstep(-0.12, 0.25, dot(normalize(frame.eye), sun));
    let night = [0.12, 0.13, 0.18];
    let ambient = std::array::from_fn(|i| night[i] + (Light::DAY.ambient[i] - night[i]) * day);
    Light {
        sun_dir: normalize([dot(sun, right), dot(sun, up), -dot(sun, forward)]),
        sun: day,
        ambient,
        flash,
    }
}

/// Where the unit's heading points on the picture (texture coordinates, y up), toward which
/// the motion blur's streaks run; the middle when it points away from the view.
pub fn heading_on_picture(frame: &FrameContext, heading: [f32; 3]) -> [f32; 2] {
    let forward = normalize(sub(frame.target, frame.eye));
    let right = normalize(cross(forward, frame.up));
    let up = cross(right, forward);
    let ahead = dot(heading, forward);
    if ahead < 0.2 || length(heading) < 1e-6 {
        return [0.5, 0.5];
    }
    let half_h = (frame.fovy.max(1.0).to_radians() * 0.5).tan();
    let aspect = frame.size.0.max(1) as f32 / frame.size.1.max(1) as f32;
    let x = dot(heading, right) / ahead / (half_h * aspect);
    let y = dot(heading, up) / ahead / half_h;
    [
        (0.5 + 0.5 * x).clamp(0.2, 0.8),
        (0.5 + 0.5 * y).clamp(0.2, 0.8),
    ]
}

/// The bearing of `heading` at `position` (planet frame), degrees clockwise from north, with
/// north along the planet's axis (+y).
pub fn bearing(position: [f32; 3], heading: [f32; 3]) -> f32 {
    let up = normalize(position);
    let pole = [0.0, 1.0, 0.0];
    let north = sub(pole, scale(up, dot(pole, up)));
    if length(north) < 1e-5 {
        return 0.0;
    }
    let north = normalize(north);
    let east = cross(north, up);
    dot(heading, east)
        .atan2(dot(heading, north))
        .to_degrees()
        .rem_euclid(360.0)
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(view: DriveView) -> ControlledUnit {
        ControlledUnit {
            entity: 7,
            type_id: 1,
            view,
            position: [0.0, 100.0, 0.0],
            heading: [1.0, 0.0, 0.0],
            speed: 2.0,
            since_fired: None,
            since_hit: None,
            camera: true,
            pilot: false,
            flight: None,
            height: 0.0,
        }
    }

    #[test]
    fn the_settings_parse() {
        assert!(wanted(None) && wanted(Some("on")));
        for off in ["off", "0", "no", "false", " OFF "] {
            assert!(!wanted(Some(off)), "{off}");
        }
        assert_eq!(show(None), (false, false));
        assert_eq!(show(Some("fire")), (true, false));
        assert_eq!(show(Some("Fire,hit")), (true, true));
        assert_eq!(show(Some("hit")), (false, true));
    }

    #[test]
    fn the_kick_comes_at_once_and_settles() {
        assert_eq!(recoil(None), 0.0);
        assert_eq!(recoil(Some(0.0)), 0.0);
        assert!(
            (recoil(Some(0.4)) - 1.0).abs() < 1e-6,
            "the height of the kick"
        );
        assert!(recoil(Some(2.0)) < recoil(Some(1.0)));
        assert_eq!(recoil(Some(RECOIL_TICKS)), 0.0, "back at rest");
        assert_eq!(flash(Some(0.0)), 1.0);
        assert!(flash(Some(1.0)) > 0.0 && flash(Some(1.0)) < 0.5);
        assert_eq!(flash(Some(2.0)), 0.0, "as short as the shots' muzzle glow");
        assert_eq!(flash(None), 0.0);
    }

    #[test]
    fn hits_and_blasts_nearby_shake_small_and_short() {
        assert!(hit_shake(Some(0.0)) > 0.5);
        assert_eq!(hit_shake(Some(SHAKE_TICKS)), 0.0, "short");
        assert_eq!(hit_shake(None), 0.0);
        let near = blast_shake(ProjectileKind::Shell, 0.5, 1.0);
        let far = blast_shake(ProjectileKind::Shell, 0.5, 5.0);
        assert!(near > far && far > 0.0);
        assert_eq!(blast_shake(ProjectileKind::Shell, 0.5, 20.0), 0.0);
        assert_eq!(
            blast_shake(ProjectileKind::Bullet, 0.0, 0.0),
            0.0,
            "bullets do not"
        );
        assert_eq!(blast_shake(ProjectileKind::Shell, 30.0, 0.0), 0.0);
        // Small: never more than about one percent of the picture.
        for tick in 0..400 {
            let [x, y] = shake_offset(1.0, f64::from(tick) * 0.37);
            assert!(x.abs() <= SHAKE_REACH && y.abs() <= SHAKE_REACH);
        }
        assert_eq!(shake_offset(0.0, 3.0), [0.0, 0.0]);
        assert_ne!(shake_offset(1.0, 3.0), shake_offset(1.0, 4.0), "it moves");
    }

    #[test]
    fn only_craft_at_speed_blur() {
        assert_eq!(blur(DriveView::FirstPerson, 1.0), 0.0);
        assert_eq!(blur(DriveView::Chase, 1.0), 0.0);
        assert_eq!(blur(DriveView::Flight, 0.3), 0.0, "none when slow");
        assert!(blur(DriveView::Flight, 1.0) > 0.0);
        assert!(blur(DriveView::Space, 1.0) <= BLUR_REACH, "light");
        assert!(blur(DriveView::Flight, 0.8) < blur(DriveView::Flight, 1.0));
    }

    #[test]
    fn the_engine_is_louder_close_and_with_the_throttle() {
        let jet = unit(DriveView::Flight);
        let (near, _) = engine_level(&jet, Some(3.0), 1.0);
        let (far, _) = engine_level(&jet, Some(30.0), 1.0);
        let (idle, idle_pitch) = engine_level(&jet, Some(3.0), 0.0);
        let (_, full_pitch) = engine_level(&jet, Some(3.0), 1.0);
        assert!(near > far && near > idle && full_pitch > idle_pitch);
        assert!(near <= 1.0);
        assert_eq!(
            engine_level(&unit(DriveView::FirstPerson), Some(0.5), 1.0).0,
            0.0
        );
        let away = ControlledUnit {
            camera: false,
            ..jet
        };
        assert_eq!(engine_level(&away, Some(3.0), 1.0).0, 0.0);
    }

    #[test]
    fn the_heading_and_the_bearing_are_found() {
        let frame = FrameContext {
            planet: true,
            eye: [0.0, 101.0, 5.0],
            target: [0.0, 100.0, -5.0],
            up: [0.0, 1.0, 0.0],
            fovy: 45.0,
            size: (1600, 900),
            ..FrameContext::default()
        };
        let ahead = heading_on_picture(&frame, normalize(sub(frame.target, frame.eye)));
        assert!((ahead[0] - 0.5).abs() < 1e-4 && (ahead[1] - 0.5).abs() < 1e-4);
        let right = heading_on_picture(&frame, normalize([0.3, -0.1, -1.0]));
        assert!(right[0] > 0.5);
        assert_eq!(
            heading_on_picture(&frame, [0.0, 0.0, 1.0]),
            [0.5, 0.5],
            "behind"
        );
        // On the equator facing +y is north, a quarter turn from it east or west.
        let at = [100.0, 0.0, 0.0];
        assert!(bearing(at, [0.0, 1.0, 0.0]).abs() < 1e-3);
        let side = bearing(at, [0.0, 0.0, 1.0]);
        assert!((side - 90.0).abs() < 1e-3 || (side - 270.0).abs() < 1e-3);
    }

    #[test]
    fn the_view_model_is_lit_by_the_sun_over_the_place() {
        let mut frame = FrameContext {
            planet: true,
            eye: [0.0, 101.0, 0.0],
            target: [0.0, 100.5, -5.0],
            up: [0.0, 1.0, 0.0],
            toward_sun: [0.0, 1.0, 0.0],
            ..FrameContext::default()
        };
        let day = light_of(&frame, true, 0.0);
        frame.toward_sun = [0.0, -1.0, 0.0];
        let night = light_of(&frame, true, 0.0);
        assert!(day.sun > 0.9 && night.sun < 0.01);
        assert!(
            day.sun_dir[1] > 0.5,
            "the sun is above, in the camera's space"
        );
        assert!(night.ambient[0] < day.ambient[0]);
    }
}
