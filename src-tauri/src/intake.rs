//! Shared native file intake used by browse, manual entry and Explorer drops.
use crate::app::{AppError, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    TextureDirectory,
    Texture,
    Physics,
    Garment,
    Icon,
    /// The hero's name picture: an SVG file, or a PNG to trace into one.
    VectorPicture,
    Animation,
    Effect,
    Audio,
    Prop,
    VariantProject,
    Weapon,
}

/// The chosen file or folder as the page keeps and shows it: its real path, without the prefix of a long Windows
/// spelling (`plain_path`), as a check of the model and a project opened again have it.
pub fn validate_asset_path(path: &Path, kind: AssetKind) -> Result<String> {
    let path = path
        .canonicalize()
        .map_err(|error| AppError::io("Choose an existing local file or folder", error))?;
    let valid = match kind {
        AssetKind::TextureDirectory => path.is_dir(),
        _ => {
            let suffix = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let allowed: &[&str] = match kind {
                AssetKind::Physics => &["vmdl_c"],
                // A gun file may be an MMD weapon model (staged through MMD Tools).
                AssetKind::Weapon => &["blend", "glb", "gltf", "fbx", "pmx", "pmd"],
                AssetKind::Garment | AssetKind::Prop => &["blend", "glb", "gltf", "fbx"],
                AssetKind::Icon => &["png", "jpg", "jpeg"],
                // An SVG, or a PNG traced into one when it is chosen (`name_trace`).
                AssetKind::VectorPicture => &["svg", "png"],
                AssetKind::Texture => &["png", "tga", "jpg", "jpeg", "tif", "tiff", "exr"],
                // Only clips the build can take (no Blender or FBX animation import).
                AssetKind::Animation => &["vnmclip_c", "vnmclip"],
                AssetKind::Effect => &["vpcf_c"],
                AssetKind::Audio => &["wav", "mp3", "flac", "ogg", "vsnd_c"],
                AssetKind::VariantProject => &["json"],
                AssetKind::TextureDirectory => unreachable!(),
            };
            path.is_file() && allowed.contains(&suffix.as_str())
        }
    };
    if !valid {
        return Err(AppError::validation(
            "Unsupported file or folder",
            format!("{} is not supported for {kind:?}", deadlock_core::safety::plain_path(&path).display()),
        ));
    }
    deadlock_core::safety::plain_path(&path)
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| AppError::validation("Unsupported path", "Choose a Unicode filename."))
}

/// For each of `paths`, whether nothing is there now. A file that is there is never called gone, whatever
/// its ending, and neither is one that cannot be read at the moment (`clip_making::source_missing`).
pub fn files_gone(paths: &[PathBuf]) -> Vec<bool> {
    paths.iter().map(|path| deadlock_preparation::clip_making::source_missing(path)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_that_is_not_there_is_called_gone() {
        let temp = tempfile::tempdir().unwrap();
        let there = temp.path().join("icon.webp");
        std::fs::write(&there, b"an ending no icon may have").unwrap();
        assert!(validate_asset_path(&there, AssetKind::Icon).is_err(), "the check for a chosen file refuses its ending");
        let paths = [there.clone(), temp.path().join("icon.png"), temp.path().join("no folder").join("a.wav"), temp.path().to_path_buf()];
        assert_eq!(files_gone(&paths), [false, true, true, false]);
        std::fs::rename(&there, temp.path().join("moved.webp")).unwrap();
        assert_eq!(files_gone(&paths[..1]), [true]);
        assert!(files_gone(&[]).is_empty());
    }

    /// The path as the user knows it, for every kind of file that is chosen.
    #[test]
    fn a_refused_file_is_named_without_the_long_path_prefix() {
        let temp = tempfile::tempdir().unwrap();
        let picture = temp.path().join("coat.webp");
        std::fs::write(&picture, b"a picture").unwrap();
        let shown = deadlock_core::safety::plain_path(&picture.canonicalize().unwrap()).display().to_string();
        for kind in [AssetKind::Weapon, AssetKind::Garment, AssetKind::Prop, AssetKind::Texture, AssetKind::TextureDirectory] {
            let error = validate_asset_path(&picture, kind).unwrap_err();
            assert_eq!(error.details, format!("{shown} is not supported for {kind:?}"));
        }
    }

    /// The checks that come after a file was chosen name it the same way, also by the long spelling a project of an earlier version can hold.
    #[cfg(windows)]
    #[test]
    fn later_checks_name_a_chosen_file_without_the_long_path_prefix() {
        let temp = tempfile::tempdir().unwrap();
        let folder = deadlock_core::safety::plain_path(&temp.path().canonicalize().unwrap());
        let long = |name: &str| PathBuf::from(format!(r"\\?\{}", folder.join(name).display()));
        let large = long("large.png");
        std::fs::File::create(&large).unwrap().set_len(deadlock_components::MAX_RESOURCE_BYTES as u64 + 1).unwrap();
        std::fs::write(long("shape.pmx"), b"x").unwrap();
        std::fs::write(long("shape.glb"), b"x").unwrap();
        std::fs::write(long("broken.dmx"), b"x").unwrap();
        let cancel = deadlock_core::CancellationToken::new();
        let app = crate::app::Application::new(folder.join("state")).unwrap();
        use deadlock_preparation::ability_object;
        let said = [
            ("large.png", crate::catalogs::preview_file(&large).unwrap_err().details),
            ("gone.blend", crate::made_clips::missing_source(&long("gone.blend")).unwrap_err().details),
            ("shape.pmx", ability_object::check_source(&long("shape.pmx")).unwrap_err().to_string()),
            ("shape.glb", ability_object::load(&folder.join("prepared"), &long("shape.glb"), "models/x", &cancel).unwrap_err().to_string()),
            ("gone.dmx", app.analyze_dmx(&long("gone.dmx")).unwrap_err().details),
            ("broken.dmx", app.analyze_dmx(&long("broken.dmx")).unwrap_err().details),
            ("gone.png", deadlock_core::safety::digest(&long("gone.png")).unwrap_err().to_string()),
            ("gone.vpk", deadlock_vpk::check_unlinked_path(&long("gone.vpk"), false).unwrap_err().to_string()),
            ("gone.fbx", deadlock_preparation::source::resolve_source(&long("gone.fbx").display().to_string()).unwrap_err().to_string()),
            ("shape.pmx", deadlock_preparation::clip_making::check_source(&long("shape.pmx")).unwrap_err().to_string()),
            ("gone.dmx", deadlock_dmx::Dmx::load(&long("gone.dmx")).unwrap_err().to_string()),
        ];
        for (name, text) in said {
            assert!(text.contains(&folder.join(name).display().to_string()) && !text.contains(r"\\?\"), "{text}");
        }
    }

    /// Every file the lists of Extras can name (128 icons, 128 sounds, 128 effects, 512 item icons), half of them gone.
    #[test]
    fn as_many_files_as_a_project_can_name_are_asked_about_at_once() {
        let temp = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = (0..896).map(|i| temp.path().join(format!("{i}.wav"))).collect();
        for path in paths.iter().step_by(2) {
            std::fs::write(path, b"wav").unwrap();
        }
        let started = std::time::Instant::now();
        let gone = files_gone(&paths);
        println!("896 files asked about in {:?}", started.elapsed());
        assert!(gone.iter().enumerate().all(|(i, gone)| *gone == (i % 2 == 1)));
    }
}
