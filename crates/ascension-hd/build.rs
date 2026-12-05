// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
//! Writes the table of the HD recordings: every `.ogg` in `assets/sound/`, sorted by name and
//! embedded with `include_bytes!`, keyed by its file name without the extension (HD-5).

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("out dir"));
    let dir = manifest
        .join("../../assets/sound")
        .canonicalize()
        .expect("assets/sound exists");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut stems: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "ogg").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    stems.sort();
    let mut out = String::new();
    out.push_str("/// Every HD recording: (name, Ogg Vorbis bytes), sorted by name.\n");
    out.push_str("pub static RECORDINGS: &[(&str, &[u8])] = &[\n");
    for stem in stems {
        let path = dir.join(format!("{stem}.ogg"));
        println!("cargo:rerun-if-changed={}", path.display());
        writeln!(
            out,
            "    ({stem:?}, include_bytes!({:?})),",
            path.display().to_string()
        )
        .expect("write to a string");
    }
    out.push_str("];\n");
    std::fs::write(out_dir.join("recordings.rs"), out).expect("write the recording table");
}
