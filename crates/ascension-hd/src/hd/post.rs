// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! The finished picture (HD-2, HD-3): bloom for the bolts and glows, colour grading by weather
//! and time of day. For now the picture as the game draws it.

use rom_app::rom_render::FrameContext;
use rom_app::rom_render::raylib::prelude::{RaylibHandle, RaylibThread, RenderTexture2D};

/// The HD post-process and its render targets.
#[derive(Debug, Default)]
pub struct Post;

impl Post {
    /// Loads the post-process shaders (none yet); render targets are made at the first frame.
    pub fn load(_rl: &mut RaylibHandle, _thread: &RaylibThread) -> Post {
        Post
    }

    /// Each frame, once the world is drawn into `image`: leaves the picture as it is.
    pub fn apply(
        &mut self,
        _rl: &mut RaylibHandle,
        _thread: &RaylibThread,
        _image: &mut RenderTexture2D,
        _frame: &FrameContext,
    ) {
    }
}
