// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The weather's uniform block (HD-3): one small GL buffer at uniform binding point 0, read by
//! the game's programs as the HD program edited them (`weather.glsl`). A uniform block that names
//! no binding reads point 0, and nothing else of the game uses uniform buffers, so the values
//! reach every program without a uniform set on any of them.

use std::ffi::{CStr, c_void};

use rom_app::rom_render::raylib::ffi;

/// The block's contents, laid out as GLSL's `std140` lays out `HdWeather`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    /// rgb: fog colour.
    pub fog: [f32; 4],
    /// Fog density, mist density over the view's distance, mist height falloff, planet radius.
    pub fog_shape: [f32; 4],
    /// The eye, and the distance to the point looked at.
    pub eye: [f32; 4],
    /// Most fog near, most fog far, share of it on models, haze toward the sun.
    pub caps: [f32; 4],
    /// Colour of the haze toward the sun.
    pub sun_glow: [f32; 4],
    /// Wet ground, 0 (snow lying is [`Block::season`]'s), rain falling, seconds.
    pub ground: [f32; 4],
    /// Cloud cover, shadow strength, noise scale per tile, cloud height.
    pub cloud: [f32; 4],
    /// The clouds' drift in noise units.
    pub drift: [f32; 4],
    /// Lightning's colour and strength.
    pub flash: [f32; 4],
    /// Saturation, brightness, warmth, top of the lowland where mist lies.
    pub grade: [f32; 4],
    /// How deep in winter the north (+y) and the south are, 1 to lay snow by the season, 0
    /// (HD-3b).
    pub season: [f32; 4],
    /// The cloud layer's turn (cosine, sine), how far its map has faded in, 1 to read the map
    /// (HD-3b).
    pub layer: [f32; 4],
    /// Up at the point looked at, and the map's threshold moved there for shown weather (HD-3b).
    pub layer_at: [f32; 4],
    /// Seed of the cloud noise, octaves of the clouds, 1 to apply the weather (0 to draw as the
    /// community does), and 0: the base of the programs' index into the values.
    pub seed: [u32; 4],
}

impl Block {
    /// The block that changes nothing: every program draws as the community edition does.
    pub fn off() -> Block {
        Block {
            grade: [1.0, 1.0, 0.0, 0.0],
            ..Block::default()
        }
    }

    /// Whether the programs apply it.
    pub fn is_on(&self) -> bool {
        self.seed[2] != 0
    }
}

const UNIFORM_BUFFER: u32 = 0x8A11;
const DYNAMIC_DRAW: u32 = 0x88E8;
/// The binding point every unnamed uniform block reads.
const BINDING: u32 = 0;

/// The GL buffer holding the block, and the GL functions that fill it.
pub struct UniformBlock {
    name: u32,
    gl: Gl,
    last: Option<Block>,
}

type GenBuffers = unsafe extern "system" fn(i32, *mut u32);
type DeleteBuffers = unsafe extern "system" fn(i32, *const u32);
type BindBuffer = unsafe extern "system" fn(u32, u32);
type BufferData = unsafe extern "system" fn(u32, isize, *const c_void, u32);
type BindBufferBase = unsafe extern "system" fn(u32, u32, u32);

struct Gl {
    gen_buffers: GenBuffers,
    delete_buffers: DeleteBuffers,
    bind_buffer: BindBuffer,
    buffer_data: BufferData,
    bind_buffer_base: BindBufferBase,
}

/// Looks up one GL function through raylib's loader.
fn proc_address(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: raylib's GL context is current on this (the render) thread and `name` is
    // NUL-terminated.
    let address = unsafe { ffi::rlGetProcAddress(name.as_ptr()) };
    (!address.is_null()).then_some(address)
}

impl Gl {
    fn load() -> Option<Gl> {
        // SAFETY (each): the loader returned this GL function, whose C signature is the one
        // declared.
        unsafe {
            Some(Gl {
                gen_buffers: std::mem::transmute::<*mut c_void, GenBuffers>(proc_address(
                    c"glGenBuffers",
                )?),
                delete_buffers: std::mem::transmute::<*mut c_void, DeleteBuffers>(proc_address(
                    c"glDeleteBuffers",
                )?),
                bind_buffer: std::mem::transmute::<*mut c_void, BindBuffer>(proc_address(
                    c"glBindBuffer",
                )?),
                buffer_data: std::mem::transmute::<*mut c_void, BufferData>(proc_address(
                    c"glBufferData",
                )?),
                bind_buffer_base: std::mem::transmute::<*mut c_void, BindBufferBase>(proc_address(
                    c"glBindBufferBase",
                )?),
            })
        }
    }
}

impl UniformBlock {
    /// Makes the buffer and binds it, holding [`Block::off`]; `None` without the GL functions.
    /// Call on the render thread with raylib's GL context current.
    pub fn new() -> Option<UniformBlock> {
        let gl = Gl::load()?;
        let mut name = 0;
        // SAFETY: GL context current on this thread; `name` is a valid place for one name.
        unsafe { (gl.gen_buffers)(1, &mut name) };
        if name == 0 {
            return None;
        }
        let mut block = UniformBlock {
            name,
            gl,
            last: None,
        };
        block.upload(&Block::off());
        Some(block)
    }

    /// Puts `block` in the buffer (when it changed) and binds the buffer at point 0.
    pub fn upload(&mut self, block: &Block) {
        if self.last.as_ref() == Some(block) {
            return;
        }
        // SAFETY: GL context current on this thread; the buffer is ours, the data is a
        // `repr(C)` value of the size given, and the generic uniform-buffer binding is put back
        // to none (no other code of the game uses it).
        unsafe {
            ffi::rlDrawRenderBatchActive();
            (self.gl.bind_buffer)(UNIFORM_BUFFER, self.name);
            (self.gl.buffer_data)(
                UNIFORM_BUFFER,
                std::mem::size_of::<Block>() as isize,
                (block as *const Block).cast(),
                DYNAMIC_DRAW,
            );
            (self.gl.bind_buffer_base)(UNIFORM_BUFFER, BINDING, self.name);
            (self.gl.bind_buffer)(UNIFORM_BUFFER, 0);
        }
        self.last = Some(*block);
    }
}

impl Drop for UniformBlock {
    fn drop(&mut self) {
        // SAFETY: dropped with the extension on the render thread, whose GL context is current;
        // the buffer is ours.
        unsafe { (self.gl.delete_buffers)(1, &self.name) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_is_laid_out_as_std140() {
        // Thirteen vec4, then one uvec4, each 16 bytes, in the order of weather.glsl.
        assert_eq!(std::mem::size_of::<Block>(), 14 * 16);
        assert_eq!(std::mem::offset_of!(Block, grade), 9 * 16);
        assert_eq!(std::mem::offset_of!(Block, layer_at), 12 * 16);
        assert_eq!(std::mem::offset_of!(Block, seed), 13 * 16);
        let glsl = include_str!("../../../../assets/shaders/weather.glsl");
        assert!(glsl.contains("vec4 hdData[13];"));
        let names: Vec<&str> = glsl
            .lines()
            .filter_map(|l| l.strip_prefix("#define "))
            .collect();
        assert_eq!(
            names,
            [
                "hdFog hdValue(0u)",
                "hdFogShape hdValue(1u)",
                "hdEye hdValue(2u)",
                "hdCaps hdValue(3u)",
                "hdSunGlow hdValue(4u)",
                "hdGround hdValue(5u)",
                "hdCloud hdValue(6u)",
                "hdDrift hdValue(7u)",
                "hdFlash hdValue(8u)",
                "hdGrade hdValue(9u)",
                "hdSeason hdValue(10u)",
                "hdLayer hdValue(11u)",
                "hdLayerAt hdValue(12u)",
            ]
        );
    }

    #[test]
    fn the_off_block_changes_nothing() {
        let off = Block::off();
        assert!(!off.is_on());
        assert_eq!(off.grade[0], 1.0);
        assert_eq!(off.grade[1], 1.0);
    }
}
