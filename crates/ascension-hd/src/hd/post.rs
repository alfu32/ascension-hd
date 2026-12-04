// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The finished picture (HD-2, HD-3): bloom, so the cores of the energy bolts, the tracers and
//! the flashes glow. Colour grading by weather comes with HD-3.
//!
//! The bloom keeps the bright parts of the picture at half its size, blurs them there and again
//! at a quarter, and adds both back over the picture: a tight glow and a wide one. It is subtle
//! by day and stronger at night (from the light on the point looked at). The environment
//! variable `ASCENSION_HD_BLOOM=off` turns it off.

use rom_app::rom_render::FrameContext;
use rom_app::rom_render::raylib::consts::{BlendMode, TextureFilter};
use rom_app::rom_render::raylib::prelude::{
    Color, RaylibBlendModeExt, RaylibDraw, RaylibHandle, RaylibRenderTexture2D, RaylibShader,
    RaylibShaderModeExt, RaylibTexture2D, RaylibTextureModeExt, RaylibThread, Rectangle,
    RenderTexture2D, Shader, Vector2, WeakTexture2D,
};

/// The environment variable that turns the bloom off (`off`, `0`, `no` or `false`).
pub const BLOOM_SETTING: &str = "ASCENSION_HD_BLOOM";

const BRIGHT_FS: &str = include_str!("../../../../assets/shaders/bloom_bright.fs");
const BLUR_FS: &str = include_str!("../../../../assets/shaders/bloom_blur.fs");

/// The HD post-process and its render targets.
#[derive(Default)]
pub struct Post {
    /// `None` when the bloom is off or its programs did not load.
    bloom: Option<Bloom>,
}

impl Post {
    /// Loads the bloom's programs unless the setting turns it off; its render targets are made
    /// at the first frame.
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Post {
        if !bloom_wanted(std::env::var(BLOOM_SETTING).ok().as_deref()) {
            return Post::default();
        }
        let bright = rl.load_shader_from_memory(thread, None, Some(BRIGHT_FS));
        let blur = rl.load_shader_from_memory(thread, None, Some(BLUR_FS));
        if !bright.is_shader_valid() || !blur.is_shader_valid() {
            eprintln!("ascension-hd: the bloom programs did not load; no bloom");
            return Post::default();
        }
        Post {
            bloom: Some(Bloom {
                texel: bright.get_shader_location("texel"),
                threshold: bright.get_shader_location("threshold"),
                knee: bright.get_shader_location("knee"),
                direction: blur.get_shader_location("direction"),
                bright,
                blur,
                targets: None,
            }),
        }
    }

    /// Each frame, once the world is drawn into `image`: adds the glow of its bright parts.
    pub fn apply(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        image: &mut RenderTexture2D,
        frame: &FrameContext,
    ) {
        if let Some(bloom) = &mut self.bloom
            && !bloom.apply(rl, thread, image, frame)
        {
            eprintln!("ascension-hd: the bloom's render targets could not be made; no bloom");
            self.bloom = None;
        }
    }
}

/// Whether the setting's value leaves the bloom on (it is on when unset).
pub fn bloom_wanted(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "no" | "false")
    )
}

/// How strongly the picture glows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    /// Brightest channel (0 to 1) from which a pixel glows, and the half-width of the soft start.
    pub threshold: f32,
    pub knee: f32,
    /// How much of the tight (half size) and the wide (quarter size) glow is added.
    pub tight: f32,
    pub wide: f32,
}

/// The strength of the bloom for `frame`: subtle where the point looked at is in daylight,
/// stronger at night; between the two in space.
pub fn strength(frame: &FrameContext) -> Strength {
    let day = if frame.planet {
        let up = normalize(frame.target);
        let sun = normalize(frame.toward_sun);
        let light = up[0] * sun[0] + up[1] * sun[1] + up[2] * sun[2];
        smoothstep(-0.15, 0.3, light)
    } else {
        0.5
    };
    let mix = |night: f32, day_value: f32| night + (day_value - night) * day;
    Strength {
        threshold: mix(0.62, 0.9),
        knee: mix(0.18, 0.07),
        tight: mix(0.9, 0.45),
        wide: mix(0.75, 0.3),
    }
}

/// The bloom's programs, their uniforms and its render targets.
struct Bloom {
    bright: Shader,
    blur: Shader,
    texel: i32,
    threshold: i32,
    knee: i32,
    direction: i32,
    targets: Option<Targets>,
}

/// Two targets at half the picture's size and two at a quarter, to blur back and forth.
struct Targets {
    size: (u32, u32),
    half: [RenderTexture2D; 2],
    quarter: [RenderTexture2D; 2],
}

impl Targets {
    fn make(rl: &mut RaylibHandle, thread: &RaylibThread, size: (u32, u32)) -> Option<Targets> {
        let mut target = |w: u32, h: u32| -> Option<RenderTexture2D> {
            let t = rl.load_render_texture(thread, w.max(1), h.max(1)).ok()?;
            t.texture()
                .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_BILINEAR);
            Some(t)
        };
        let (hw, hh) = (size.0 / 2, size.1 / 2);
        let (qw, qh) = (size.0 / 4, size.1 / 4);
        Some(Targets {
            size,
            half: [target(hw, hh)?, target(hw, hh)?],
            quarter: [target(qw, qh)?, target(qw, qh)?],
        })
    }
}

impl Bloom {
    /// Adds the glow to `image`; false when the render targets could not be made.
    fn apply(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        image: &mut RenderTexture2D,
        frame: &FrameContext,
    ) -> bool {
        let size = (image.texture.width as u32, image.texture.height as u32);
        if size.0 < 8 || size.1 < 8 {
            return true;
        }
        if self.targets.as_ref().map(|t| t.size) != Some(size) {
            // Made again when the picture changes size; the old ones are freed first.
            self.targets = None;
            self.targets = Targets::make(rl, thread, size);
        }
        let Some(mut targets) = self.targets.take() else {
            return false;
        };
        let strength = strength(frame);
        self.bright.set_shader_value(
            self.texel,
            Vector2::new(1.0 / size.0 as f32, 1.0 / size.1 as f32),
        );
        self.bright
            .set_shader_value(self.threshold, strength.threshold);
        self.bright.set_shader_value(self.knee, strength.knee);

        let [half_a, half_b] = &mut targets.half;
        let [quarter_a, quarter_b] = &mut targets.quarter;
        // The bright parts at half size, blurred across and down.
        pass(rl, thread, image.texture(), half_a, Some(&mut self.bright));
        self.blur_both_ways(rl, thread, half_a, half_b);
        // The same at a quarter, blurred again: the wide glow.
        pass(rl, thread, half_a.texture(), quarter_a, None);
        self.blur_both_ways(rl, thread, quarter_a, quarter_b);

        let (w, h) = (size.0 as f32, size.1 as f32);
        let mut d = rl.begin_texture_mode(thread, image);
        let mut add = d.begin_blend_mode(BlendMode::BLEND_ADDITIVE);
        for (glow, amount) in [(&*half_a, strength.tight), (&*quarter_a, strength.wide)] {
            let texture = glow.texture();
            let (gw, gh) = (texture.width as f32, texture.height as f32);
            add.draw_texture_pro(
                texture,
                Rectangle::new(0.0, 0.0, gw, -gh),
                Rectangle::new(0.0, 0.0, w, h),
                Vector2::zero(),
                0.0,
                Color::new(255, 255, 255, (amount.clamp(0.0, 1.0) * 255.0) as u8),
            );
        }
        drop(add);
        drop(d);
        self.targets = Some(targets);
        true
    }

    /// Blurs `a` across into `b`, then `b` down back into `a`.
    fn blur_both_ways(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        a: &mut RenderTexture2D,
        b: &mut RenderTexture2D,
    ) {
        let (w, h) = (a.texture.width as f32, a.texture.height as f32);
        self.blur
            .set_shader_value(self.direction, Vector2::new(1.0 / w, 0.0));
        pass(rl, thread, a.texture(), b, Some(&mut self.blur));
        self.blur
            .set_shader_value(self.direction, Vector2::new(0.0, 1.0 / h));
        pass(rl, thread, b.texture(), a, Some(&mut self.blur));
    }
}

/// Draws `source` over the whole of `target`, through `shader` when one is given. Render
/// targets are stored upside down, so the source is read flipped and the picture keeps its way
/// up from target to target.
fn pass(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    source: &WeakTexture2D,
    target: &mut RenderTexture2D,
    shader: Option<&mut Shader>,
) {
    let (sw, sh) = (source.width as f32, source.height as f32);
    let (tw, th) = (target.texture.width as f32, target.texture.height as f32);
    let from = Rectangle::new(0.0, 0.0, sw, -sh);
    let to = Rectangle::new(0.0, 0.0, tw, th);
    let mut d = rl.begin_texture_mode(thread, target);
    d.clear_background(Color::BLACK);
    match shader {
        Some(shader) => {
            let mut s = d.begin_shader_mode(shader);
            s.draw_texture_pro(source, from, to, Vector2::zero(), 0.0, Color::WHITE);
        }
        None => d.draw_texture_pro(source, from, to, Vector2::zero(), 0.0, Color::WHITE),
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-9 {
        [0.0, 1.0, 0.0]
    } else {
        v.map(|c| c / l)
    }
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_turns_the_bloom_off() {
        assert!(bloom_wanted(None));
        assert!(bloom_wanted(Some("on")));
        assert!(bloom_wanted(Some("1")));
        for off in ["off", "0", "no", "false", " OFF "] {
            assert!(!bloom_wanted(Some(off)), "{off}");
        }
    }

    fn planet(target: [f32; 3], toward_sun: [f32; 3]) -> FrameContext {
        FrameContext {
            planet: true,
            target,
            toward_sun,
            ..FrameContext::default()
        }
    }

    #[test]
    fn the_glow_is_subtle_by_day_and_stronger_at_night() {
        let day = strength(&planet([0.0, 100.0, 0.0], [0.0, 1.0, 0.0]));
        let night = strength(&planet([0.0, 100.0, 0.0], [0.0, -1.0, 0.0]));
        let space = strength(&FrameContext::default());
        assert!(day.threshold > night.threshold);
        assert!(day.tight < night.tight && day.wide < night.wide);
        assert!(space.tight > day.tight && space.tight < night.tight);
        assert!((day.threshold - 0.9).abs() < 1e-5 && (night.threshold - 0.62).abs() < 1e-5);
    }

    #[test]
    fn the_shaders_are_glsl_330_with_the_copyright_notice() {
        for source in [BRIGHT_FS, BLUR_FS] {
            assert!(source.starts_with("#version 330\n// Copyright (c) 2026 alfu32."));
            assert!(source.contains("uniform sampler2D texture0;"));
        }
        assert!(BRIGHT_FS.contains("uniform float threshold;"));
        assert!(BLUR_FS.contains("uniform vec2 direction;"));
    }
}
