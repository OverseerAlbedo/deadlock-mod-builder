//! A PNG chosen for the hero's name picture (Select screen → Name picture):
//! traced once, when it is chosen, into an SVG of plain shapes that the app
//! keeps in its own folder; the row then names that SVG, so from there the
//! name picture is the SVG path unchanged, and the row still builds after the
//! project is moved or the PNG is changed or removed. An SVG is never traced.
use crate::app::{Application, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The folder (in the app's state folder) the traced pictures are kept in.
pub use deadlock_project::name_pictures::TRACED_FOLDER;

/// A chosen file the app does not open: a link, or not a full path on a drive.
pub const NOT_OPENED: &str = "The chosen name picture cannot be opened: choose the PNG or SVG file itself, not a shortcut or link to it.";

/// The file a name picture row names for a chosen file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamePictureSource {
    /// The SVG file the row names: the chosen SVG itself, or the traced PNG.
    pub source: String,
    /// Whether the chosen file was a PNG, traced.
    pub traced: bool,
    /// The size the PNG was traced at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[u32; 2]>,
    /// The PNG's own size when it was made smaller before tracing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shrunk_from: Option<[u32; 2]>,
}

impl Application {
    /// The folder the traced name pictures are kept in.
    pub fn traced_name_pictures(&self) -> PathBuf {
        self.state_directory.join(TRACED_FOLDER)
    }
    /// The SVG a name picture row names for the chosen file `path`.
    /// A chosen SVG is returned as it is, without an operation; a chosen PNG
    /// is traced (`deadlock_components::name_trace`) as one operation that
    /// waits its turn behind a running one, like the previews, and kept as
    /// `<name>-<hash>.svg` in `traced_name_pictures` (an existing file of
    /// that name already holds the same text and is kept).
    pub fn name_picture_source(&self, path: &Path) -> Result<NamePictureSource> {
        use crate::intake::{validate_asset_path, AssetKind};
        deadlock_vpk::check_unlinked_path(path, false).map_err(|e| crate::app::AppError::validation(NOT_OPENED, e))?;
        let chosen = validate_asset_path(path, AssetKind::VectorPicture)?;
        let is_png = Path::new(&chosen).extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
        if !is_png {
            return Ok(NamePictureSource { source: chosen, traced: false, size: None, shrunk_from: None });
        }
        let (traced, _) = self.waiting_operation("Trace the name picture", |clock, cancel| {
            let traced = self.step(clock, "Trace the PNG into vector shapes", || {
                // A file over the size the tracer takes is refused before it is read.
                let size = std::fs::metadata(&chosen).map_err(|e| crate::app::AppError::io("Could not read the PNG", e))?.len();
                if size > deadlock_components::icons::MAX_PREVIEW_BYTES {
                    return Err(deadlock_components::CoreError::Integrity(deadlock_components::name_trace::PNG_TOO_LARGE.into()).into());
                }
                let raw = std::fs::read(&chosen).map_err(|e| crate::app::AppError::io("Could not read the PNG", e))?;
                Ok(deadlock_components::name_trace::trace_png(&raw, cancel)?)
            })?;
            cancel.check()?;
            let stem = Path::new(&chosen).file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            let folder = self.traced_name_pictures();
            let file = folder.join(traced.file_name(stem));
            if !file.is_file() {
                std::fs::create_dir_all(&folder).map_err(|e| crate::app::AppError::io("Could not create the folder for traced name pictures", e))?;
                deadlock_core::safety::atomic_write(&file, traced.svg.as_bytes())?;
            }
            Ok((traced, file))
        })?;
        let (traced, file) = traced;
        Ok(NamePictureSource {
            source: validate_asset_path(&file, AssetKind::VectorPicture)?,
            traced: true,
            size: Some([traced.size.0, traced.size.1]),
            shrunk_from: traced.shrunk_from.map(|(w, h)| [w, h]),
        })
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use crate::app::AppError;
    use std::sync::Arc;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    #[tauri::command]
    pub async fn name_picture_source(state: State<'_>, path: PathBuf) -> Result<NamePictureSource> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.name_picture_source(&path))
            .await
            .map_err(|e| AppError::new("internal", "The native catalog worker stopped", e))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_components::name_pictures as names;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/name-picture/ring-and-bar.png")
    }

    #[test]
    fn a_png_is_traced_once_into_an_svg_the_app_keeps() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let png = temp.path().join("Sample Logo.png");
        std::fs::copy(fixture(), &png).unwrap();
        let chosen = app.name_picture_source(&png).unwrap();
        assert!(chosen.traced);
        assert_eq!(chosen.size, Some([96, 48]));
        assert_eq!(chosen.shrunk_from, None);
        let source = PathBuf::from(&chosen.source);
        assert_eq!(crate::intake::files_gone(std::slice::from_ref(&source)), [false], "the kept picture is there by the path the row names");
        assert_eq!(source.parent().unwrap().canonicalize().unwrap(), app.traced_name_pictures().canonicalize().unwrap());
        let name = source.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("SampleLogo-") && name.ends_with(".svg") && name.len() == "SampleLogo-".len() + 12 + 4, "{name}");
        // From here it is an SVG name picture like any other: checked, measured.
        let (svg, _) = names::read_svg(&source).unwrap();
        assert!(names::measured(&svg).is_some());
        deadlock_project::name_pictures::validate_rows(&[deadlock_project::name_pictures::NamePictureRow {
            target: "panorama/images/heroes/hero_names/sample.vsvg_c".into(),
            enabled: true,
            source: chosen.source.clone(),
            original_sha256: None,
            layout: None,
        }])
        .unwrap();
        // The PNG changed or gone: the traced SVG stays as it was.
        let kept = std::fs::read(&source).unwrap();
        std::fs::remove_file(&png).unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), kept);
        // The same PNG again gives the same file.
        std::fs::copy(fixture(), &png).unwrap();
        assert_eq!(app.name_picture_source(&png).unwrap(), chosen);
        assert_eq!(std::fs::read_dir(app.traced_name_pictures()).unwrap().count(), 1);
    }

    #[test]
    fn an_svg_is_not_traced() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let svg = temp.path().join("name.svg");
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><path d=\"M0 0H10V10Z\"/></svg>";
        std::fs::write(&svg, text).unwrap();
        let chosen = app.name_picture_source(&svg).unwrap();
        assert_eq!(chosen, NamePictureSource { source: crate::intake::validate_asset_path(&svg, crate::intake::AssetKind::VectorPicture).unwrap(), traced: false, size: None, shrunk_from: None });
        assert_eq!(std::fs::read_to_string(&svg).unwrap(), text, "the file is not touched");
        assert!(!app.traced_name_pictures().exists(), "nothing is traced or written");
        assert!(app.get_timings().is_none(), "no operation ran");
    }
}
