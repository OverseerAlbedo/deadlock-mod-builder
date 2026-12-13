//! The two reference presets need cloth proxy files that are optional data, read
//! from `private-assets/` at the repository root, or wherever
//! `DMB_PRIVATE_ASSETS` points (see docs/DEVELOPMENT.md). When the files are
//! present the crate compiles them in (`cfg(reference_assets)`, paths through
//! `DMB_REFERENCE_ASSETS`); otherwise the presets report themselves as not
//! included and everything else builds the same. After adding the folder to
//! an existing checkout run `cargo clean -p deadlock-cloth-authoring`: a
//! folder that did not exist at the previous build could not be watched.
use std::path::{Path, PathBuf};

const FILES: [&str; 3] = ["tangtang-r2-groups.json", "tangtang-r2-proxy.dmx", "tangtang-hinged-streamers-proxy.dmx"];

fn main() {
    println!("cargo:rustc-check-cfg=cfg(reference_assets)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=DMB_PRIVATE_ASSETS");
    let root = match std::env::var_os("DMB_PRIVATE_ASSETS") {
        Some(dir) => PathBuf::from(dir),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../private-assets"),
    };
    let dir = root.join("cloth-authoring");
    if dir.is_dir() {
        // A directory is scanned recursively. A missing path must not be
        // watched: Cargo would treat it as changed and rebuild every time.
        println!("cargo:rerun-if-changed={}", dir.display());
    }
    if FILES.iter().all(|name| dir.join(name).is_file()) {
        println!("cargo:rustc-env=DMB_REFERENCE_ASSETS={}", dir.display());
        println!("cargo:rustc-cfg=reference_assets");
    }
}
