//! Native preparation orchestration. Python is used only by Blender's embedded
//! interpreter for the unchanged, qualified authoring algorithms.
#![forbid(unsafe_code)]
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
/// The preview reader of decompiled and prepared meshes, for the pipeline's
/// color ranges that change one part (`deadlock-pipeline hero_meshes`), which
/// must read meshes exactly as the Colors page's 3D view does.
pub use deadlock_preview;
pub mod ability_object;
pub mod algorithms;
pub mod automap;
pub mod arm_helpers;
pub mod leg_chains;
pub mod blender;
pub mod blender_answer;
pub mod stance;
pub mod choices;
pub mod clip_decode;
pub mod clip_encode;
pub mod clip_author;
pub mod clip_making;
pub mod blink;
pub mod face;
pub mod face_track;
pub mod following;
pub mod fitting;
pub mod leg_way;
pub mod mapping_presets;
pub mod material_recovery;
pub mod page_names;
pub mod provenance;
pub mod service;
pub mod source;
pub mod fbx_images;
pub mod row_state;
pub mod texture_names;
pub mod secondary_bones;
pub mod cloak_rules;
pub mod wider_detection;
pub mod sheets;
pub mod structure;
pub mod weapon;
pub mod hero_bones;
pub mod own_arms;
pub mod own_arms_pose;
pub mod own_file;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "No Blender path has been saved on this PC. If a path is already shown in Settings, click Save settings to apply it. Otherwise open Settings → Folders and tools, choose blender.exe as Blender executable (or click Detect tools) and click Save settings. Blender is required for model preparation and Blender/FBX previews; an already prepared DMX does not need it."
    )]
    BlenderNotConfigured,
    #[error(
        "The saved Blender path does not point to a file on this PC: {0}\nOpen Settings → Folders and tools, choose the installed blender.exe as Blender executable, then click Save settings."
    )]
    BlenderNotFound(String),
    #[error("{0}")]
    Validation(String),
    /// A path that Blender could not open, refused before it is asked to.
    #[error("{0}")]
    TooLong(source::TooLong),
    #[error(
        "Blender {}.{}.{} was found, but this bridge supports {}. Newer minor versions require bridge validation.",
        .0[0], .0[1], .0[2], deadlock_core::blender_version::SUPPORTED_DESCRIPTION
    )]
    UnsupportedBlender([u32; 3]),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Project(#[from] deadlock_project::Error),
    #[error(transparent)]
    Core(#[from] deadlock_core::CoreError),
}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) fn invalid(message: impl Into<String>) -> Error {
    Error::Validation(message.into())
}
pub fn digest(path: &Path) -> Result<String> {
    let mut input = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(format!("{:x}", digest.finalize()))
}
pub(crate) fn path_text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid("Path cannot be represented losslessly as Unicode."))
}
pub(crate) fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<()> {
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    deadlock_core::safety::atomic_write(path, &data).map_err(Error::from)
}
