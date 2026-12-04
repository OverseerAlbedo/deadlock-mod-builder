//! Map pictures (behind `map_pictures::MAP_TEXTURES`): the list with each
//! sheet's state against the game in Settings, the game's own picture of an
//! entry, and the writer. The list's states are kept per game archive (path,
//! size and modification time of `pak01_dir.vpk`) like the item catalog, and so
//! are the decoded sheets the pictures are cut from; both are lease-free reads.
//! Writing takes the operation lease (it runs the picture compiler). Every call
//! made with the switch off refuses.
use crate::app::{AppError, Application, Result};
use deadlock_components::map_pictures::{self, Catalog, Fit, MapBuild, PictureRequest, SheetState};
use deadlock_components::service::ComponentService;
use deadlock_core::CancellationToken;

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

/// The list for a page: the app's own list and each sheet's state in the user's game.
#[derive(Debug, Clone, Serialize)]
pub struct MapPictureList {
    #[serde(flatten)]
    pub catalog: Catalog,
    /// Texture path → its state.
    pub states: BTreeMap<String, SheetState>,
    /// Texture path → the game's own file size of the sheet (bytes, as the package holds it).
    pub sizes: BTreeMap<String, u64>,
}

struct Kept {
    pak: String,
    stamp: (u64, u128),
    archive: Arc<deadlock_vpk::Vpk>,
    states: BTreeMap<String, SheetState>,
    sizes: BTreeMap<String, u64>,
    /// The most recently decoded sheets (texture path, image), newest last.
    sheets: Vec<(String, Arc<map_pictures::SheetImage>)>,
}
/// Decoded sheets kept at once (a 4096 sheet is 64 MiB).
const KEPT_SHEETS: usize = 2;

fn kept() -> &'static Mutex<Option<Kept>> {
    static KEPT: OnceLock<Mutex<Option<Kept>>> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(None))
}
fn stamp(pak: &str) -> Result<(u64, u128)> {
    let meta = std::fs::metadata(pak).map_err(|e| AppError::validation(map_pictures::MAP_NO_GAME, e))?;
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    Ok((meta.len(), modified))
}
/// The game's own file size of every listed sheet (preload and data, as the package holds it).
pub fn game_sizes(catalog: &Catalog, archive: &deadlock_vpk::Vpk) -> BTreeMap<String, u64> {
    catalog
        .sheets
        .iter()
        .filter_map(|s| archive.entries.get(&deadlock_core::text::casefold(&s.texture)).map(|e| (s.texture.clone(), e.preload.len() as u64 + u64::from(e.length))))
        .collect()
}
/// Several small pictures in one answer: per picture its id's length (u32,
/// little-endian), the id, the PNG's length (u32) and the PNG.
pub fn pack_thumbnails(pictures: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![];
    for (id, png) in pictures {
        out.extend_from_slice(&(id.len() as u32).to_le_bytes());
        out.extend_from_slice(id.as_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(png);
    }
    out
}
fn off() -> AppError {
    AppError::validation(map_pictures::MAP_TEXTURES_OFF, "The map pictures switch is off.")
}

impl Application {
    fn map_game(&self) -> Result<String> {
        let settings = self.settings()?;
        if settings.pak.is_empty() || !Path::new(&settings.pak).is_file() {
            return Err(AppError::validation(map_pictures::MAP_NO_GAME, "No game archive is configured."));
        }
        Ok(settings.pak)
    }

    /// The list with each sheet's state, kept until the game archive changes or
    /// `reload` asks for a new read. Read-only and lease-free.
    pub fn map_picture_list(&self, on: bool, reload: bool) -> Result<MapPictureList> {
        if !on {
            return Err(off());
        }
        let pak = self.map_game()?;
        let current = stamp(&pak)?;
        let mut guard = kept().lock().unwrap_or_else(|e| e.into_inner());
        if reload || !guard.as_ref().is_some_and(|k| k.pak == pak && k.stamp == current) {
            let archive = deadlock_vpk::Vpk::open(&pak).map_err(|e| AppError::validation("Could not read the game archive", e))?;
            let states = map_pictures::sheet_states(on, map_pictures::catalog(), &archive)?;
            let sizes = game_sizes(map_pictures::catalog(), &archive);
            *guard = Some(Kept { pak, stamp: current, archive: Arc::new(archive.released()), states, sizes, sheets: vec![] });
        }
        let (states, sizes) = guard.as_ref().map(|k| (k.states.clone(), k.sizes.clone())).unwrap_or_default();
        Ok(MapPictureList { catalog: map_pictures::catalog().clone(), states, sizes })
    }

    /// The game's own picture of entry `id`, upright (or, with `source`, the
    /// user's picture as it will fill that frame), at most `max_dimension` on its
    /// longer side, as PNG. Read-only and lease-free; a locked sheet is refused
    /// with its reason.
    pub fn map_picture_preview(&self, on: bool, id: &str, source: Option<&Path>, fit: Fit, max_dimension: u32) -> Result<Vec<u8>> {
        if !on {
            return Err(off());
        }
        let list = self.map_picture_list(on, false)?;
        let (sheet, picture) = map_pictures::find(&list.catalog, id).ok_or_else(|| AppError::validation(map_pictures::UNKNOWN_PICTURE, id))?;
        let cancel = CancellationToken::new();
        if let Some(source) = source {
            crate::intake::validate_asset_path(source, crate::intake::AssetKind::Icon)?;
            let image = map_pictures::fitted_picture(source, picture, fit, &cancel)?;
            return Ok(map_pictures::preview_png(&image, max_dimension)?);
        }
        if list.states.get(&sheet.texture) != Some(&SheetState::Ready) {
            return Err(AppError::validation(map_pictures::SHEET_CHANGED, &sheet.texture));
        }
        let image = self.map_sheet_image(sheet, &cancel)?;
        Ok(map_pictures::preview_png(&map_pictures::game_picture(&image, picture), max_dimension)?)
    }

    /// The size of the user's picture (width, height), for the frame line of
    /// the chosen entry. Read-only and lease-free; needs no game archive.
    pub fn map_source_size(&self, on: bool, source: &Path) -> Result<[u32; 2]> {
        if !on {
            return Err(off());
        }
        crate::intake::validate_asset_path(source, crate::intake::AssetKind::Icon)?;
        Ok(map_pictures::source_size(source, &CancellationToken::new())?)
    }

    /// Every picture of one sheet, the game's own, upright, at most
    /// `max_dimension` on its longer side, in one answer ([`pack_thumbnails`]):
    /// one decode per sheet, so the tab fills sheet by sheet. Read-only and
    /// lease-free; a locked sheet is refused with its reason.
    pub fn map_sheet_thumbnails(&self, on: bool, texture: &str, max_dimension: u32) -> Result<Vec<u8>> {
        if !on {
            return Err(off());
        }
        let list = self.map_picture_list(on, false)?;
        let sheet = list.catalog.sheets.iter().find(|s| s.texture == texture).ok_or_else(|| AppError::validation(map_pictures::UNKNOWN_PICTURE, texture))?;
        if list.states.get(&sheet.texture) != Some(&SheetState::Ready) {
            return Err(AppError::validation(map_pictures::SHEET_CHANGED, &sheet.texture));
        }
        let cancel = CancellationToken::new();
        let image = self.map_sheet_image(sheet, &cancel)?;
        let mut pictures = vec![];
        for picture in &sheet.pictures {
            cancel.check()?;
            pictures.push((picture.id.clone(), map_pictures::preview_png(&map_pictures::game_picture(&image, picture), max_dimension)?));
        }
        Ok(pack_thumbnails(&pictures))
    }

    /// The decoded sheet, from the kept ones or read once from the kept archive.
    fn map_sheet_image(&self, sheet: &map_pictures::Sheet, cancel: &CancellationToken) -> Result<Arc<map_pictures::SheetImage>> {
        let archive = {
            let guard = kept().lock().unwrap_or_else(|e| e.into_inner());
            let kept = guard.as_ref().ok_or_else(|| AppError::validation(map_pictures::SHEET_CHANGED, &sheet.texture))?;
            if let Some((_, image)) = kept.sheets.iter().find(|(t, _)| *t == sheet.texture) {
                return Ok(image.clone());
            }
            kept.archive.clone()
        };
        // One sheet decoded at a time; a second caller then finds it kept.
        static READING: Mutex<()> = Mutex::new(());
        let _reading = READING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, image)) = kept().lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|k| k.sheets.iter().find(|(t, _)| *t == sheet.texture).cloned()) {
            return Ok(image);
        }
        let (_, image) = map_pictures::read_sheet(&archive, sheet, cancel)?;
        let image = Arc::new(image);
        if let Some(kept) = kept().lock().unwrap_or_else(|e| e.into_inner()).as_mut().filter(|k| Arc::ptr_eq(&k.archive, &archive)) {
            kept.sheets.retain(|(t, _)| *t != sheet.texture);
            kept.sheets.push((sheet.texture.clone(), image.clone()));
            let extra = kept.sheets.len().saturating_sub(KEPT_SHEETS);
            kept.sheets.drain(..extra);
        }
        Ok(image)
    }

    /// Paints `requests` (applied order, possibly from several projects) and
    /// writes one texture per sheet: compiled and spliced into the game's own
    /// file when the model toolset is set up, else uncompressed (noted per sheet).
    /// Takes the operation lease. The files are returned, not installed.
    pub fn write_map_pictures(&self, on: bool, requests: &[PictureRequest]) -> Result<MapBuild> {
        if !on {
            return Err(off());
        }
        let (built, _) = self.operation("Write map pictures", |clock, cancel| {
            let settings = self.settings()?;
            let (runner, _observer) = self.create_runner(clock, cancel)?;
            let log = |line: &str| {
                let _ = self.append_log("info", line);
            };
            let service = ComponentService { settings: &settings, runner: &runner, cancel, clock, log: &log };
            let built = service.map_pictures(on, requests)?;
            for sheet in &built.sheets {
                let _ = self.append_log(
                    "info",
                    &format!(
                        "Map pictures: {} ({} pictures) {} bytes (game {}) in {:.1} s{}",
                        sheet.texture,
                        sheet.pictures.len(),
                        sheet.bytes,
                        sheet.game_bytes,
                        sheet.seconds,
                        sheet.note.as_deref().map(|n| format!("; {n}")).unwrap_or_default()
                    ),
                );
            }
            Ok(built)
        })?;
        Ok(built)
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use std::path::PathBuf;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        tauri::async_runtime::spawn_blocking(work).await.map_err(|e| AppError::new("internal", "The map pictures worker stopped", e))?
    }
    /// The list with each sheet's state and the game's size (no lease).
    #[tauri::command]
    pub async fn map_picture_list(state: State<'_>, reload: bool) -> Result<MapPictureList> {
        let app = state.inner().clone();
        background(move || app.map_picture_list(map_pictures::on(), reload)).await
    }
    /// One entry's game picture, or the user's picture as it fills that frame (PNG; no lease).
    #[tauri::command]
    pub async fn map_picture_preview(state: State<'_>, id: String, source: Option<PathBuf>, fit: Fit, max_dimension: u32) -> Result<tauri::ipc::Response> {
        let app = state.inner().clone();
        background(move || app.map_picture_preview(map_pictures::on(), &id, source.as_deref(), fit, max_dimension)).await.map(tauri::ipc::Response::new)
    }
    /// The width and height of the user's picture (no lease).
    #[tauri::command]
    pub async fn map_source_size(state: State<'_>, source: PathBuf) -> Result<[u32; 2]> {
        let app = state.inner().clone();
        background(move || app.map_source_size(map_pictures::on(), &source)).await
    }
    /// Every game picture of one sheet ([`pack_thumbnails`]; no lease).
    #[tauri::command]
    pub async fn map_sheet_thumbnails(state: State<'_>, texture: String, max_dimension: u32) -> Result<tauri::ipc::Response> {
        let app = state.inner().clone();
        background(move || app.map_sheet_thumbnails(map_pictures::on(), &texture, max_dimension)).await.map(tauri::ipc::Response::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_on_and_nothing_answers_a_call_made_with_it_off() {
        assert!(map_pictures::MAP_TEXTURES);
        let dir = tempfile::tempdir().unwrap();
        let app = Application::new(dir.path().join("state")).unwrap();
        for error in [
            app.map_picture_list(false, false).unwrap_err(),
            app.map_picture_preview(false, "hideout_portraits/1", None, Fit::Fill, 256).unwrap_err(),
            app.write_map_pictures(false, &[]).unwrap_err(),
            app.map_sheet_thumbnails(false, "materials/x.vtex_c", 128).unwrap_err(),
            app.map_source_size(false, Path::new("a.png")).unwrap_err(),
        ] {
            assert_eq!(error.message, map_pictures::MAP_TEXTURES_OFF);
        }
    }

    #[test]
    fn the_size_of_the_users_picture_is_read_without_a_game_archive() {
        let dir = tempfile::tempdir().unwrap();
        let app = Application::new(dir.path().join("state")).unwrap();
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/icons/profile.png");
        // A PNG's width and height are its IHDR's first two big-endian words.
        let raw = std::fs::read(&picture).unwrap();
        let word = |at: usize| u32::from_be_bytes(raw[at..at + 4].try_into().unwrap());
        assert_eq!(app.map_source_size(true, &picture).unwrap(), [word(16), word(20)]);
        let text = dir.path().join("not-a-picture.png");
        std::fs::write(&text, b"plain words").unwrap();
        let error = app.map_source_size(true, &text).unwrap_err();
        assert!(crate::troubleshooting::help(&error.kind, &error.message, &error.details).is_some(), "{}", error.message);
    }

    #[test]
    fn without_a_game_archive_the_list_says_where_to_set_it() {
        let dir = tempfile::tempdir().unwrap();
        let app = Application::new(dir.path().join("state")).unwrap();
        let error = app.map_picture_list(true, false).unwrap_err();
        assert_eq!(error.message, map_pictures::MAP_NO_GAME);
        assert!(crate::troubleshooting::help(&error.kind, &error.message, &error.details).is_some());
    }
}
