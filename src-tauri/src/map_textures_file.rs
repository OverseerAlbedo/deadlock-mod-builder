//! The map textures file (behind `deadlock_components::map_pictures::on`): the
//! app's record of the map pictures applied on this PC, per PROJECT, and every
//! step that writes the map textures file (`deadlock_pipeline::map_package`).
//!
//! Where it is not the items file: an item row is a finished file, a map row is
//! not. A sheet in the file is DERIVED from the game's sheet plus every applied
//! picture on it, in applied order, so:
//!
//! * At Apply the user's picture is kept by content in `map-textures-store`
//!   (`<sha256>.png` / `.jpg`, the file as given) with its fit; a take back
//!   paints the sheet again from the other rows' stored pictures, whose projects
//!   may have moved or gone. Stored pictures go when no row names them.
//! * Every write rebuilds per sheet. The kept state records, per sheet, a digest
//!   of its inputs (the game's CRC32, the list's version, the painted pictures
//!   in painted order with their stored digests and fits); a sheet whose digest
//!   is unchanged is carried over from the file as it is, with no compile (every
//!   install applies). A sheet written uncompressed is built again once a
//!   picture compiler is there.
//! * The list pins each sheet by its CRC32: a sheet the game changed is locked,
//!   never painted. [`check`] notices a held sheet the game changed (lease-free,
//!   never writes); the fix ([`rewrite`], on the user's click) writes the file
//!   without it and its rows show locked with the engine's reason.
//! * Rows enter the record only at Apply or an install ([`apply_project`]); a
//!   row taken back stays out until it changes or is applied again; Reset keeps
//!   the rows as taken back; the same picture with the same content from several
//!   projects is ONE list row, and a take back takes it back for all.
//! * A record that cannot be read never writes or removes the file.
use deadlock_components::map_pictures::{self, Catalog, Fit, MapBuild, PictureRequest};
use deadlock_components::service::ComponentService;
use deadlock_core::{text::casefold, CancellationToken, CoreError};
use deadlock_pipeline::map_package::{self, Outcome};
use deadlock_pipeline::shared_package;
use deadlock_project::map_textures::MapTextureRow;
use deadlock_project::Project;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub use crate::items_file::Place;
pub use crate::shared_tags::CheckState;

/// The record's file name in the app's state folder.
pub const VALUES_FILE: &str = "map-textures-values.json";
/// The stored pictures' folder in the app's state folder.
pub const STORE: &str = "map-textures-store";
/// The last write's result in the app's state folder.
pub const STATE_FILE: &str = "map-textures-file.json";
/// The work folder in the app's state folder.
const WORK: &str = "map-textures-work";

pub const RECORD_UNREADABLE: &str = "The app's record of the applied map texture changes could not be read";
pub const RECORD_NOT_SAVED: &str = "The app's record of the applied map texture changes could not be saved";
/// The start of the line when the map textures file could not be written.
pub const NOT_APPLIED: &str = "Map texture changes are not applied";
/// The last write's result could not be kept.
pub const STATE_NOT_KEPT: &str = "The app could not keep what it wrote into its map textures file";
/// The kept result of the last write could not be read (the check's doubt).
pub const STATE_UNREADABLE: &str = "The app's record of its map textures file";
/// A stored picture is gone from the state folder.
pub const PICTURE_NOT_KEPT: &str = "A stored map picture is missing from the app's state folder, so it was left out";
/// A row the list names is not there (any more).
pub const NO_SUCH_ROW: &str = "This map texture change is not in the app's list of applied map texture changes (any more).";
/// A row's picture file cannot be read at Apply.
pub const SOURCE_UNREADABLE: &str = "The picture of a map texture change could not be read";
/// The end of the check's doubt.
pub const LEFT_AS_IS: &str = "could not be read, so the app's map textures file was left as it is";
const LEFT_AS_IS_SENTENCE: &str = "The app's map textures file was left as it is.";
/// The line's sentence naming loaded files of other makers that hold the same sheets.
pub const HOLDERS: &str = "These loaded files hold the same map pictures as the app's map textures file:";

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
fn sha(bytes: &[u8]) -> String {
    deadlock_core::safety::digest_reader(&mut &bytes[..], &CancellationToken::new()).unwrap_or_default()
}
fn ensure(folder: &Path) -> deadlock_core::Result<PathBuf> {
    fs::create_dir_all(folder).map_err(|e| CoreError::io(format!("Create {}", folder.display()), e))?;
    Ok(folder.to_owned())
}

/// One applied map picture of a project: the picture, the stored file and its fit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapRow {
    /// The picture's id in the list.
    pub picture: String,
    /// SHA-256 of the user's picture file as given (its stored file's name).
    pub sha256: String,
    /// `png` or `jpg`: the stored file's extension.
    pub ext: String,
    pub fit: Fit,
}
impl MapRow {
    fn same(&self, other: &MapRow) -> bool {
        self.picture == other.picture && self.sha256 == other.sha256 && self.fit == other.fit
    }
}
/// One project's map pictures on this PC.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectMaps {
    /// The project's name when it was last applied.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// When it was last applied (milliseconds since 1970): the later is painted.
    pub applied: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<MapRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken_back: Vec<MapRow>,
}
impl ProjectMaps {
    fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.taken_back.is_empty()
    }
}
/// The record (`map-textures-values.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapRecord {
    pub schema: u32,
    /// By project id.
    pub projects: BTreeMap<String, ProjectMaps>,
}

/// The record: empty when there is none; an error when it cannot be read
/// (never read as empty: that would remove the map textures file).
pub fn load(place: &Place) -> Result<MapRecord, String> {
    let path = place.state.join(VALUES_FILE);
    let unreadable = |reason: String| format!("{RECORD_UNREADABLE} ({}): {reason}", path.display());
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(MapRecord::default()),
        Err(error) => return Err(unreadable(error.to_string())),
    };
    let record: MapRecord = serde_json::from_slice(&raw).map_err(|e| unreadable(e.to_string()))?;
    if record.schema != 1 {
        return Err(unreadable("it was written by another version of the app".into()));
    }
    Ok(record)
}
fn save(place: &Place, record: &MapRecord) -> deadlock_core::Result<()> {
    let path = place.state.join(VALUES_FILE);
    deadlock_core::safety::write_json(&path, record).map_err(|e| CoreError::Integrity(format!("{RECORD_NOT_SAVED} ({}): {e}", path.display())))
}
fn store(place: &Place) -> PathBuf {
    place.state.join(STORE)
}
fn stored(place: &Place, row: &MapRow) -> PathBuf {
    store(place).join(format!("{}.{}", row.sha256, row.ext))
}
/// Drops every stored picture no applied row names (a taken-back row names none:
/// applying again stores the picture from the project).
pub fn prune(place: &Place, record: &MapRecord) {
    let named: BTreeSet<String> = record.projects.values().flat_map(|p| p.rows.iter().map(|r| format!("{}.{}", r.sha256, r.ext))).collect();
    for ext in [".png", ".jpg"] {
        crate::own_store::prune(&store(place), ext, &named);
    }
}

/// The game's sheets as the package's directory gives them: texture → (CRC32
/// as 8 hex digits, file size). Read once per write or check.
pub struct GameSheets {
    sheets: BTreeMap<String, (String, u64)>,
    /// The package is there and could not be opened: which sheets the game has is not known.
    unread: bool,
}
impl GameSheets {
    /// From the game's `pak01_dir.vpk` (empty when there is none: every sheet is then locked).
    pub fn read(archive: &Path, catalog: &Catalog) -> Self {
        match deadlock_vpk::Vpk::open(archive) {
            Ok(vpk) => Self::of(&vpk, catalog),
            Err(error) => Self { sheets: BTreeMap::new(), unread: deadlock_components::unread::held(&error) },
        }
    }
    /// From the opened package.
    pub fn of(vpk: &deadlock_vpk::Vpk, catalog: &Catalog) -> Self {
        let sheets = catalog
            .sheets
            .iter()
            .filter_map(|s| vpk.entries.get(&casefold(&s.texture)).map(|e| (casefold(&s.texture), (format!("{:08x}", e.crc), e.preload.len() as u64 + u64::from(e.length)))))
            .collect();
        Self { sheets, unread: false }
    }
    fn crc(&self, texture: &str) -> Option<&str> {
        self.sheets.get(&casefold(texture)).map(|(crc, _)| crc.as_str())
    }
    /// The game's file size of a sheet.
    pub fn size(&self, texture: &str) -> Option<u64> {
        self.sheets.get(&casefold(texture)).map(|(_, size)| *size)
    }
    /// Whether the game's sheet is the one the list describes.
    pub fn ready(&self, sheet: &map_pictures::Sheet) -> bool {
        self.crc(&sheet.texture).is_some_and(|crc| sheet.is_known(crc))
    }
}

/// The picture that is painted for one id, and its project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Winner {
    pub picture: String,
    pub project: String,
    pub sha256: String,
    pub fit: Fit,
}
/// Every applied row in applied order (projects by when they were applied, of two
/// at the same time the larger id later), with its project id.
fn applied_order(record: &MapRecord) -> Vec<(&String, &ProjectMaps, &MapRow)> {
    let mut order: Vec<(&String, &ProjectMaps)> = record.projects.iter().collect();
    order.sort_by_key(|(id, p)| (p.applied, (*id).clone()));
    order.into_iter().flat_map(|(id, p)| p.rows.iter().map(move |r| (id, p, r))).collect()
}
/// What the engine paints: per picture the last applied row, in the order the
/// ids first appear (the engine's own rule).
pub fn merge(record: &MapRecord) -> Vec<Winner> {
    let mut chosen: Vec<Winner> = vec![];
    for (id, _, row) in applied_order(record) {
        let winner = Winner { picture: row.picture.clone(), project: id.clone(), sha256: row.sha256.clone(), fit: row.fit };
        match chosen.iter_mut().find(|w| w.picture == row.picture) {
            Some(earlier) => *earlier = winner,
            None => chosen.push(winner),
        }
    }
    chosen
}
/// The digest of a sheet's inputs: the game's CRC32, the list's version, and
/// the painted pictures in painted order with their stored digests and fits.
fn sheet_digest(crc32: &str, version: u32, painted: &[&Winner]) -> String {
    let mut text = format!("{}|{version}", crc32.to_ascii_lowercase());
    for w in painted {
        text.push_str(&format!("|{}:{}:{:?}", w.picture, w.sha256, w.fit));
    }
    sha(text.as_bytes())
}

/// One sheet of the file as the last write left it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptSheet {
    pub texture: String,
    /// The game's CRC32 when it was written.
    pub crc32: String,
    pub digest: String,
    /// The written file's SHA-256 and size, and the game's size.
    pub sha256: String,
    pub bytes: u64,
    pub game_bytes: u64,
    pub compressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The picture ids painted on it, in painted order.
    pub pictures: Vec<String>,
}
/// What the last write did (no `path`: no map textures file is in place).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapState {
    pub schema: u32,
    pub path: Option<PathBuf>,
    pub size: u64,
    pub sha256: String,
    pub sheets: Vec<KeptSheet>,
    pub winners: Vec<Winner>,
    pub left: Vec<PathBuf>,
    pub recorded: u64,
}
fn kept_state(place: &Place) -> Option<MapState> {
    fs::read(place.state.join(STATE_FILE)).ok().and_then(|raw| serde_json::from_slice(&raw).ok())
}

/// How a write paints its sheets: the list, the game's sheets, the engine
/// (requests → the built sheets) and whether a picture compiler is there now.
pub struct Painter<'a> {
    pub catalog: &'a Catalog,
    pub game: &'a GameSheets,
    pub build: &'a mut dyn FnMut(&[PictureRequest]) -> deadlock_core::Result<MapBuild>,
    pub compiler: bool,
}

/// Runs `work` with the app's painter: the app's list, the game in Settings,
/// and the engine with the toolset's picture compiler (uncompressed without
/// one). Used inside a running operation (an install, or a write's lease).
pub fn with_painter<T>(service: &ComponentService<'_>, work: impl FnOnce(&mut Painter<'_>) -> T) -> deadlock_core::Result<T> {
    let pak = Path::new(&service.settings.pak);
    if service.settings.pak.is_empty() || !pak.is_file() {
        return Err(CoreError::Integrity(map_pictures::MAP_NO_GAME.into()));
    }
    let catalog = map_pictures::catalog();
    // The list of sheets and their contents come from one opening of the package.
    let archive = deadlock_vpk::Vpk::open(pak).map_err(|e| {
        if deadlock_components::unread::held(&e) {
            (service.log)(&format!("Map pictures: {e}"));
            return CoreError::Integrity(deadlock_components::unread::UNREAD.into());
        }
        deadlock_components::unread::game_archive(pak, e)
    })?;
    let game = GameSheets::of(&archive, catalog);
    let toolset = deadlock_tools::toolchain::select(service.settings, true).ok();
    if toolset.is_none() {
        (service.log)("Map pictures: no picture compiler; changed sheets are stored uncompressed.");
    }
    let on = map_pictures::on();
    let mut build = |requests: &[PictureRequest]| match &toolset {
        Some(toolset) => {
            let mut compile = |target: &str, original: &[u8], picture: &[u8]| service.compile_map_sheet(toolset, target, original, picture);
            map_pictures::build(on, catalog, &archive, requests, Some(&mut compile), service.cancel)
        }
        None => map_pictures::build(on, catalog, &archive, requests, None, service.cancel),
    };
    let mut painter = Painter { catalog, game: &game, build: &mut build, compiler: toolset.is_some() };
    Ok(work(&mut painter))
}
/// [`apply_project`] with the app's painter (an install's hook and Apply).
pub fn apply_with(service: &ComponentService<'_>, place: &Place, project: &Project, file: Option<&Path>, again: &[String]) -> (Option<String>, Painted) {
    match with_painter(service, |painter| apply_project(place, project, file, again, painter, service.cancel)) {
        Ok(done) => done,
        Err(error) => (Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))), Painted::default()),
    }
}

/// What a write did with each sheet, for the line and the tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Painted {
    /// Sheets carried over without a build.
    pub carried: Vec<String>,
    /// Sheets built.
    pub built: Vec<String>,
    /// Pictures left out (a locked sheet, a stored picture gone, a picture the list does not have), with why.
    pub skipped: Vec<(String, String)>,
}

/// Writes the map textures file from the record: per sheet the carried bytes
/// or a build, then the file. Its line (`None`: nothing happened); its
/// problems are the line, never an error.
fn write_file(place: &Place, record: &MapRecord, painter: &mut Painter<'_>, cancel: &CancellationToken) -> (Option<String>, Painted) {
    let mut painted = Painted::default();
    let winners = merge(record);
    if painter.game.unread && !winners.is_empty() {
        return (Some(format!("{NOT_APPLIED}: {}. {LEFT_AS_IS_SENTENCE}", deadlock_components::unread::UNREAD)), painted);
    }
    let kept = kept_state(place);
    let current = map_package::current(&place.addons);
    let name_of = |id: &str| record.projects.get(id).map_or_else(|| id.to_owned(), |p| p.name.clone());
    // Per sheet of the list, its painted pictures in painted order.
    let mut sheets: BTreeMap<String, (&map_pictures::Sheet, Vec<&Winner>)> = BTreeMap::new();
    for winner in &winners {
        let Some((sheet, picture)) = map_pictures::find(painter.catalog, &winner.picture) else {
            painted.skipped.push((winner.picture.clone(), map_pictures::UNKNOWN_PICTURE.into()));
            continue;
        };
        if !map_pictures::listed(picture) {
            painted.skipped.push((winner.picture.clone(), map_pictures::NOT_IN_THIS_VERSION.into()));
            continue;
        }
        sheets.entry(sheet.texture.clone()).or_insert((sheet, vec![])).1.push(winner);
    }
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut kept_sheets: Vec<KeptSheet> = vec![];
    let mut requests: Vec<PictureRequest> = vec![];
    let mut to_build: Vec<(&map_pictures::Sheet, String)> = vec![];
    for (texture, (sheet, pictures)) in &sheets {
        if !painter.game.ready(sheet) {
            painted.skipped.extend(pictures.iter().map(|w| (w.picture.clone(), map_pictures::SHEET_CHANGED.into())));
            continue;
        }
        let crc = painter.game.crc(texture).unwrap_or_default().to_owned();
        let digest = sheet_digest(&crc, painter.catalog.version, pictures);
        let carried = kept.as_ref().and_then(|k| k.sheets.iter().find(|s| casefold(&s.texture) == casefold(texture) && s.digest == digest)).and_then(|k| {
            let bytes = current.iter().find(|(p, _)| casefold(p) == casefold(texture)).map(|(_, b)| b)?;
            (sha(bytes) == k.sha256 && (k.compressed || !painter.compiler)).then(|| (k.clone(), bytes.clone()))
        });
        if let Some((sheet_kept, bytes)) = carried {
            painted.carried.push(texture.clone());
            files.insert(sheet.texture.clone(), bytes);
            kept_sheets.push(sheet_kept);
            continue;
        }
        let mut missing = false;
        for w in pictures {
            let row = record.projects.get(&w.project).and_then(|p| p.rows.iter().find(|r| r.picture == w.picture && r.sha256 == w.sha256));
            match row.map(|r| stored(place, r)).filter(|p| fs::read(p).is_ok_and(|raw| sha(&raw) == w.sha256)) {
                Some(path) => requests.push(PictureRequest { id: w.picture.clone(), picture: path, fit: w.fit, from: name_of(&w.project) }),
                None => {
                    painted.skipped.push((w.picture.clone(), PICTURE_NOT_KEPT.into()));
                    missing = true;
                }
            }
        }
        let _ = missing;
        to_build.push((sheet, digest));
    }
    let mut built = MapBuild::default();
    if !requests.is_empty() {
        match (painter.build)(&requests) {
            Ok(result) => built = result,
            Err(error) => return (Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))), painted),
        }
    }
    painted.skipped.extend(built.skipped.iter().map(|s| (s.id.clone(), s.reason.clone())));
    for (sheet, digest) in &to_build {
        let Some((path, bytes)) = built.files.iter().find(|(p, _)| casefold(p) == casefold(&sheet.texture)) else { continue };
        let report = built.sheets.iter().find(|s| casefold(&s.texture) == casefold(&sheet.texture));
        painted.built.push(sheet.texture.clone());
        kept_sheets.push(KeptSheet {
            texture: sheet.texture.clone(),
            crc32: painter.game.crc(&sheet.texture).unwrap_or_default().to_owned(),
            digest: digest.clone(),
            sha256: sha(bytes),
            bytes: bytes.len() as u64,
            game_bytes: report.map_or(0, |r| r.game_bytes as u64),
            compressed: report.is_some_and(|r| r.compressed),
            note: report.and_then(|r| r.note.clone()),
            pictures: report.map(|r| r.pictures.clone()).unwrap_or_default(),
        });
        files.insert(path.clone(), bytes.clone());
    }
    let work = place.state.join(WORK);
    if let Err(error) = fs::create_dir_all(&work) {
        return (Some(format!("{NOT_APPLIED}: {} ({error})", work.display())), painted);
    }
    match map_package::apply(&place.addons, &files, &work, cancel) {
        Ok(outcome) => {
            let state = match &outcome {
                Outcome::Written(w) => MapState { schema: 1, path: Some(w.path.clone()), size: w.size, sha256: w.sha256.clone(), sheets: kept_sheets, winners: winners.clone(), left: w.left.clone(), recorded: now() },
                Outcome::Deleted { left, .. } => MapState { schema: 1, winners: winners.clone(), left: left.clone(), recorded: now(), ..Default::default() },
                Outcome::SwitchedOff { .. } => MapState { schema: 1, recorded: now(), ..Default::default() },
            };
            let mut line = summary(&outcome, record, &state, &painted);
            let state_file = place.state.join(STATE_FILE);
            if let Err(error) = deadlock_core::safety::write_json(&state_file, &state) {
                let note = format!("{STATE_NOT_KEPT} ({}): {error}.", state_file.display());
                line = Some(line.map_or_else(|| format!("Map textures: {note}"), |l| format!("{l} {note}")));
            }
            (line, painted)
        }
        Err(error) => (Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))), painted),
    }
}
fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}
/// The one plain line about the map textures file (`None` when nothing happened).
pub fn summary(outcome: &Outcome, record: &MapRecord, state: &MapState, painted: &Painted) -> Option<String> {
    let names = |paths: &[PathBuf]| paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
    let (mut line, repairs, left) = match outcome {
        Outcome::Written(w) => {
            let pictures: usize = state.sheets.iter().map(|s| s.pictures.len()).sum();
            let projects: BTreeSet<&str> = state.winners.iter().filter(|w| state.sheets.iter().any(|s| s.pictures.contains(&w.picture))).map(|w| w.project.as_str()).collect();
            let projects = projects.into_iter().map(|id| record.projects.get(id).map_or(id, |p| p.name.as_str())).collect::<Vec<_>>().join(", ");
            (
                format!(
                    "Map textures: the app's map textures file {} now holds {} on {} of {projects}.",
                    w.path.file_name().unwrap_or_default().to_string_lossy(),
                    plural(pictures, "map picture", "map pictures"),
                    plural(state.sheets.len(), "sheet", "sheets")
                ),
                &w.repairs,
                &w.left[..],
            )
        }
        Outcome::Deleted { removed, left, repairs, .. } => (
            if removed.is_empty() { String::new() } else { "Map textures: no map texture change is applied now, so the app's map textures file was removed.".to_owned() },
            repairs,
            &left[..],
        ),
        Outcome::SwitchedOff { repairs, .. } => ("Map textures: the app's map textures file is switched off in a mod manager, so the app leaves it alone and the map texture changes are not applied.".to_owned(), repairs, &[][..]),
    };
    let mut more: Vec<String> = vec![];
    for (picture, reason) in &painted.skipped {
        more.push(format!("Left out: {picture}: {reason}"));
    }
    for sheet in &state.sheets {
        if let Some(note) = &sheet.note {
            more.push(format!("{}: {note}", sheet.texture));
        }
    }
    if !left.is_empty() {
        more.push(format!("An older copy of the map textures file could not be removed because the game holds it ({}): close the game and apply the map texture changes again.", names(left)));
    }
    if let Outcome::Written(w) = outcome {
        if !w.holders.is_empty() {
            more.push(format!("{HOLDERS} {}.", w.holders.join(", ")));
        }
    }
    for s in &repairs.stranded {
        more.push(format!("Map textures: a file could not go back to its name and stays at {} (its name: {}).", s.private.display(), s.original.display()));
    }
    if line.is_empty() && more.is_empty() {
        return None;
    }
    if line.is_empty() {
        line = "Map textures:".to_owned();
    }
    for part in more {
        line.push(' ');
        line.push_str(part.trim_end_matches('.'));
        line.push('.');
    }
    Some(line)
}

/// Writes the map textures file from the record as it is (no project staged):
/// the fix after a game update (a changed sheet leaves the file, its rows show
/// locked) or a stopped write. A record that cannot be read changes nothing.
pub fn rewrite(place: &Place, painter: &mut Painter<'_>, cancel: &CancellationToken) -> (Option<String>, Painted) {
    match load(place) {
        Ok(record) => write_file(place, &record, painter, cancel),
        Err(error) => (Some(format!("{NOT_APPLIED}: {error}")), Painted::default()),
    }
}

/// The switched-on rows of a project as Apply sees them (none while its extras are paused).
fn project_rows(project: &Project) -> Vec<MapTextureRow> {
    let value = &project.customization;
    if !value.active() {
        return vec![];
    }
    value.map_textures.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned().collect()
}
fn fit_of(text: &str) -> Fit {
    match text {
        "fit" => Fit::Fit,
        "stretch" => Fit::Stretch,
        _ => Fit::Fill,
    }
}
/// A project row read: its stored form and the user's file (`None` when unreadable).
fn read_row(row: &MapTextureRow) -> Option<(MapRow, Vec<u8>)> {
    let path = Path::new(row.source.as_deref()?);
    let raw = fs::read(path).ok()?;
    let ext = path.extension().map(|e| casefold(&e.to_string_lossy())).unwrap_or_default();
    let ext = if ext == "jpg" || ext == "jpeg" { "jpg" } else { "png" };
    Some((MapRow { picture: row.picture.clone(), sha256: sha(&raw), ext: ext.into(), fit: fit_of(&row.fit) }, raw))
}

/// Applies one project's map pictures (Apply on its Map textures tab, or every
/// install of it, after the items): each picture is kept by content, the rows
/// replace the project's earlier rows (it becomes the latest applied), rows
/// taken back stay out unless `again` names their picture, then the file is
/// written. Its line; its problems are the line. The project is never written.
pub fn apply_project(place: &Place, project: &Project, project_file: Option<&Path>, again: &[String], painter: &mut Painter<'_>, cancel: &CancellationToken) -> (Option<String>, Painted) {
    let mut record = match load(place) {
        Ok(record) => record,
        Err(error) => return (Some(format!("{NOT_APPLIED}: {error}")), Painted::default()),
    };
    let rows = project_rows(project);
    let earlier = record.projects.remove(&project.id).unwrap_or_default();
    let mut entry = ProjectMaps {
        name: if project.name.trim().is_empty() { project.id.clone() } else { project.name.clone() },
        file: project_file.map(|p| p.display().to_string()).or(earlier.file.clone()),
        applied: now().max(record.projects.values().map(|p| p.applied + 1).max().unwrap_or(0)),
        ..Default::default()
    };
    for row in &rows {
        let Some((map_row, raw)) = read_row(row) else {
            return (Some(format!("{NOT_APPLIED}: {SOURCE_UNREADABLE}: {} ({}).", deadlock_core::safety::plain_path(Path::new(row.source.as_deref().unwrap_or_default())).display(), row.picture)), Painted::default());
        };
        if !again.contains(&map_row.picture) && earlier.taken_back.iter().any(|t| t.same(&map_row)) {
            entry.taken_back.push(map_row);
            continue;
        }
        let path = stored(place, &map_row);
        if !path.is_file() {
            if let Err(error) = ensure(&store(place)).and_then(|_| deadlock_core::safety::atomic_write(&path, &raw)) {
                return (Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))), Painted::default());
            }
        }
        entry.rows.push(map_row);
    }
    if !entry.is_empty() {
        record.projects.insert(project.id.clone(), entry);
    }
    record.schema = 1;
    if let Err(error) = save(place, &record) {
        return (Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))), Painted::default());
    }
    prune(place, &record);
    write_file(place, &record, painter, cancel)
}

/// "Use the game's own" for one row of the list (one picture, from every
/// project in `projects`, each with whether its project file is found): the
/// picture leaves the file at once, its sheet painted again from the other
/// rows. A found project keeps the row as taken back; a project that is gone
/// loses it.
pub fn take_back(place: &Place, projects: &[(String, bool)], picture: &str, painter: &mut Painter<'_>, cancel: &CancellationToken) -> deadlock_core::Result<(Option<String>, Painted)> {
    let mut record = load(place).map_err(CoreError::Integrity)?;
    if projects.is_empty() {
        return Err(CoreError::Integrity(NO_SUCH_ROW.into()));
    }
    for (project, found) in projects {
        let entry = record.projects.get_mut(project).ok_or_else(|| CoreError::Integrity(NO_SUCH_ROW.into()))?;
        let at = entry.rows.iter().position(|r| r.picture == picture).ok_or_else(|| CoreError::Integrity(NO_SUCH_ROW.into()))?;
        let row = entry.rows.remove(at);
        if *found {
            entry.taken_back.push(row);
        }
        if entry.is_empty() {
            record.projects.remove(project);
        }
    }
    save(place, &record)?;
    prune(place, &record);
    Ok(write_file(place, &record, painter, cancel))
}

/// How many map pictures are applied, as the list counts them (the same
/// change from several projects once), and from how many projects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub pictures: usize,
    pub projects: usize,
}
pub fn counts(record: &MapRecord) -> Counts {
    let rows = list(record, &|_, _| true, &Catalog::default(), None);
    Counts { pictures: rows.len(), projects: record.projects.values().filter(|p| !p.rows.is_empty()).count() }
}
/// Reset all to default: every applied map picture taken back (the rows stay
/// in the list as taken back; the projects are not written) and the file removed.
pub fn reset(place: &Place, painter: &mut Painter<'_>, cancel: &CancellationToken) -> deadlock_core::Result<(Counts, Option<String>)> {
    let mut record = load(place).map_err(CoreError::Integrity)?;
    let done = counts(&record);
    for entry in record.projects.values_mut() {
        let rows = std::mem::take(&mut entry.rows);
        entry.taken_back.extend(rows);
    }
    record.schema = 1;
    save(place, &record)?;
    prune(place, &record);
    Ok((done, write_file(place, &record, painter, cancel).0))
}

/// Make a map texture pack…: the sheets the map textures file holds, at `dest`, with no marker.
pub fn make_pack(place: &Place, dest: &Path, cancel: &CancellationToken) -> deadlock_core::Result<map_package::Pack> {
    let sheets = map_package::current(&place.addons);
    let work = ensure(&place.state.join(WORK))?;
    map_package::pack(dest, Some(&place.addons), &sheets, &work, cancel)
}

/// A project a row of the list comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowProject {
    pub project: String,
    pub name: String,
    /// The project file is there (else the project is marked).
    pub found: bool,
}
/// One row of the map textures file's list: one picture with one content, with
/// every project that applied it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListRow {
    pub picture: String,
    pub sha256: String,
    pub fit: Fit,
    /// The sheet it is painted on (empty when the list does not have the picture).
    pub texture: String,
    pub projects: Vec<RowProject>,
    /// This picture shows now (else `shown_by` names the project whose picture shows).
    pub shows: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_by: Option<String>,
    /// Why it cannot show (a sheet the game changed, a picture the list does not have).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
}
/// Every applied map picture of every project, one row per picture and content
/// (taken-back rows are not listed); `game` (when known) locks the rows of a
/// sheet the game changed.
pub fn list(record: &MapRecord, found: &dyn Fn(&str, Option<&str>) -> bool, catalog: &Catalog, game: Option<&GameSheets>) -> Vec<ListRow> {
    let winners = merge(record);
    let mut groups: BTreeMap<(String, String, String), ListRow> = BTreeMap::new();
    for (id, project) in &record.projects {
        let present = found(id, project.file.as_deref());
        for row in &project.rows {
            let key = (row.picture.clone(), row.sha256.clone(), format!("{:?}", row.fit));
            let entry = groups.entry(key).or_insert_with(|| {
                let by = winners.iter().find(|w| w.picture == row.picture);
                let shows = by.is_some_and(|w| w.sha256 == row.sha256 && w.fit == row.fit);
                let found = map_pictures::find(catalog, &row.picture);
                let sheet = found.map(|(s, _)| s);
                let locked = match (sheet, game) {
                    (None, _) if !catalog.sheets.is_empty() => Some(map_pictures::UNKNOWN_PICTURE.to_owned()),
                    _ if found.is_some_and(|(_, p)| !map_pictures::listed(p)) => Some(map_pictures::NOT_IN_THIS_VERSION.to_owned()),
                    (Some(sheet), Some(game)) if !game.ready(sheet) => Some(map_pictures::SHEET_CHANGED.to_owned()),
                    _ => None,
                };
                ListRow {
                    picture: row.picture.clone(),
                    sha256: row.sha256.clone(),
                    fit: row.fit,
                    texture: sheet.map(|s| s.texture.clone()).unwrap_or_default(),
                    projects: vec![],
                    shows,
                    shown_by: (!shows).then(|| by.and_then(|w| record.projects.get(&w.project).map(|p| p.name.clone()))).flatten(),
                    locked,
                }
            });
            entry.projects.push(RowProject { project: id.clone(), name: project.name.clone(), found: present });
        }
    }
    let mut out: Vec<ListRow> = groups.into_values().collect();
    for row in &mut out {
        row.projects.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.project.cmp(&b.project)));
    }
    let first = |r: &ListRow| r.projects.first().map(|p| p.name.clone()).unwrap_or_default();
    out.sort_by(|a, b| (a.picture.clone(), !a.shows, first(a)).cmp(&(b.picture.clone(), !b.shows, first(b))));
    out
}

/// A project's map rows as its tab shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProjectState {
    /// Picture ids of the project's rows that are applied as they are now.
    pub applied: Vec<String>,
    /// Those taken back (each can be applied again).
    pub taken_back: Vec<String>,
    /// How many of the project's rows are not applied as they are now (new or changed since).
    pub not_applied: usize,
}
/// The project's rows against the record (reads the users' picture files for their digests; writes nothing).
pub fn project_state(record: &MapRecord, project: &Project) -> ProjectState {
    let entry = record.projects.get(&project.id).cloned().unwrap_or_default();
    let mut state = ProjectState::default();
    for row in project_rows(project) {
        let Some((map_row, _)) = read_row(&row) else {
            state.not_applied += 1;
            continue;
        };
        if entry.rows.iter().any(|r| r.same(&map_row)) {
            state.applied.push(row.picture);
        } else if entry.taken_back.iter().any(|r| r.same(&map_row)) {
            state.taken_back.push(row.picture);
        } else {
            state.not_applied += 1;
        }
    }
    state
}

/// A project named in a reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedProject {
    pub project: String,
    pub name: String,
}
/// Why the map textures file is out of line (the items file's reasons, in its form).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// The game changed a sheet the file holds: the file hides the game's new pictures there.
    GameUpdated { sheets: Vec<String> },
    /// The game changed a sheet of applied pictures, and the list knows the sheet as it is now: the
    /// next write paints them on it. The file holds the sheet as it was, or was written without it.
    SheetsReady { sheets: Vec<String> },
    ModRemoved { mods: Vec<NamedProject> },
    MissingOrChanged,
    InstallStopped { mods: Vec<NamedProject> },
}
/// A loaded file from elsewhere that holds one of the file's sheets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Holder {
    pub file: String,
}
/// One sheet of the file, for the details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SheetLine {
    pub texture: String,
    pub bytes: u64,
    pub game_bytes: u64,
    pub compressed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
/// The result of [`check`], for Installed mods and the app-start notice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MapCheck {
    pub state: CheckState,
    pub reasons: Vec<Reason>,
    pub file: Option<String>,
    /// The file's size.
    pub size: u64,
    pub holders: Vec<Holder>,
    pub doubt: Option<String>,
    pub room: bool,
    pub rows: Vec<ListRow>,
    pub counts: Counts,
    pub sheets: Vec<SheetLine>,
}
/// Whether the map textures file is in line with the record, WITHOUT changing
/// anything: out of line when the game changed a held sheet (its recorded
/// CRC32 against the game's), a stopped run left a file, the painted pictures
/// differ from the written ones, or the written file is missing or other bytes
/// are there. A doubt is `Unknown`. The app never rewrites by itself.
pub fn check(place: &Place, found: &dyn Fn(&str, Option<&str>) -> bool, catalog: &Catalog, game: &GameSheets) -> MapCheck {
    let unknown = |doubt: String| MapCheck { state: CheckState::Unknown, doubt: Some(doubt), ..Default::default() };
    let _guard = shared_package::lock();
    let state_file = place.state.join(STATE_FILE);
    let kept: Option<MapState> = match fs::read(&state_file) {
        Ok(raw) => match serde_json::from_slice(&raw) {
            Ok(kept) => Some(kept),
            Err(_) => return unknown(format!("{STATE_UNREADABLE} ({}) {}.", state_file.display(), LEFT_AS_IS)),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return unknown(format!("{STATE_UNREADABLE} ({}) {}.", state_file.display(), LEFT_AS_IS)),
    };
    let record = match load(place) {
        Ok(record) => record,
        Err(error) => return unknown(format!("{error}. {LEFT_AS_IS_SENTENCE}")),
    };
    let wanted: BTreeSet<String> = catalog.sheets.iter().map(|s| casefold(&s.texture)).collect();
    let found_files = match map_package::look(&place.addons, &wanted) {
        Ok(found) => found,
        Err(error) => return unknown(crate::shared_tags::message(error)),
    };
    let name_of = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let rows = list(&record, found, catalog, Some(game));
    let counts = counts(&record);
    let (loaded, off): (Vec<&PathBuf>, Vec<&PathBuf>) = found_files.own.iter().partition(|p| shared_package::loaded_slot(&name_of(p)).is_some());
    if loaded.is_empty() && !off.is_empty() {
        return MapCheck { state: CheckState::SwitchedOff, file: Some(name_of(off[0])), rows, counts, ..Default::default() };
    }
    let kept_sheets = kept.as_ref().map(|k| k.sheets.clone()).unwrap_or_default();
    let mut reasons = vec![];
    let mut ready_again: BTreeSet<String> = BTreeSet::new();
    let recorded = kept.as_ref().and_then(|k| k.path.clone());
    if game.unread && (recorded.is_some() || counts.pictures > 0) {
        return unknown(format!("{}. {LEFT_AS_IS_SENTENCE}", deadlock_components::unread::UNREAD));
    }
    if let Some(path) = &recorded {
        let changed: Vec<String> = kept_sheets.iter().filter(|s| game.crc(&s.texture).is_none_or(|now| !now.eq_ignore_ascii_case(&s.crc32))).map(|s| s.texture.clone()).collect();
        let known = |texture: &String| catalog.sheets.iter().any(|s| casefold(&s.texture) == casefold(texture) && game.ready(s));
        let (known, changed): (Vec<String>, Vec<String>) = changed.into_iter().partition(known);
        ready_again.extend(known);
        if !changed.is_empty() {
            reasons.push(Reason::GameUpdated { sheets: changed });
        }
        let same = shared_package::file_digest(path).is_some_and(|(size, sha256)| kept.as_ref().is_some_and(|k| size == k.size && sha256 == k.sha256));
        if !same || !loaded.iter().any(|p| *p == path) {
            reasons.push(Reason::MissingOrChanged);
        }
    } else if !loaded.is_empty() {
        reasons.push(Reason::MissingOrChanged);
    }
    // The painted pictures against the written ones; a picture of a locked sheet is
    // left out on purpose (told by the rows), never a stopped write.
    let paintable = |w: &Winner| map_pictures::find(catalog, &w.picture).is_some_and(|(s, p)| game.ready(s) && map_pictures::listed(p));
    let key = |w: &Winner| format!("{}|{}|{}|{:?}", w.picture, w.project, w.sha256, w.fit);
    let kept_winners: BTreeMap<String, Winner> = kept.as_ref().map(|k| k.winners.iter().filter(|w| paintable(w)).map(|w| (key(w), w.clone())).collect()).unwrap_or_default();
    let merged: BTreeMap<String, Winner> = merge(&record).into_iter().filter(|w| paintable(w)).map(|w| (key(&w), w)).collect();
    let named = |winners: Vec<&Winner>| {
        let ids: BTreeSet<&str> = winners.iter().map(|w| w.project.as_str()).collect();
        ids.into_iter().map(|id| NamedProject { project: id.to_owned(), name: record.projects.get(id).map_or_else(|| id.to_owned(), |p| p.name.clone()) }).collect::<Vec<_>>()
    };
    // Written without its sheet, which was locked then: a write paints it now, if its picture is still stored.
    for winner in merged.iter().filter(|(k, _)| kept_winners.contains_key(*k)).map(|(_, w)| w) {
        let Some((sheet, _)) = map_pictures::find(catalog, &winner.picture) else { continue };
        let row = record.projects.get(&winner.project).and_then(|p| p.rows.iter().find(|r| r.picture == winner.picture && r.sha256 == winner.sha256));
        if !kept_sheets.iter().any(|k| casefold(&k.texture) == casefold(&sheet.texture)) && row.is_some_and(|r| stored(place, r).is_file()) {
            ready_again.insert(sheet.texture.clone());
        }
    }
    if !ready_again.is_empty() {
        reasons.push(Reason::SheetsReady { sheets: ready_again.into_iter().collect() });
    }
    let gone: Vec<&Winner> = kept_winners.iter().filter(|(k, _)| !merged.contains_key(*k)).map(|(_, w)| w).collect();
    let added: Vec<&Winner> = merged.iter().filter(|(k, _)| !kept_winners.contains_key(*k)).map(|(_, w)| w).collect();
    if !gone.is_empty() {
        reasons.push(Reason::ModRemoved { mods: named(gone) });
    }
    if !added.is_empty() {
        reasons.push(Reason::InstallStopped { mods: named(added) });
    }
    if !shared_package::leftovers(&shared_package::look(&place.addons).map(|s| s.files).unwrap_or_default()).is_empty() && !reasons.iter().any(|r| matches!(r, Reason::InstallStopped { .. })) {
        reasons.push(Reason::InstallStopped { mods: vec![] });
    }
    let held: BTreeSet<String> = merged.values().filter_map(|w| map_pictures::find(catalog, &w.picture).map(|(s, _)| casefold(&s.texture))).collect();
    let own_slot = loaded.iter().filter_map(|p| shared_package::loaded_slot(&name_of(p))).min();
    let holders: Vec<Holder> = match own_slot {
        Some(_) => found_files.files.iter().filter(|f| !f.unreadable && f.holds_any(&held) && shared_package::loaded_slot(&f.name).is_some()).map(|f| Holder { file: f.name.clone() }).collect(),
        None => vec![],
    };
    let room = held.is_empty() || map_package::choose_slot(&found_files.files, &held).is_ok();
    let file = loaded.first().map(|p| name_of(p)).or_else(|| recorded.as_deref().map(name_of));
    let state = if !reasons.is_empty() {
        CheckState::OutOfLine
    } else if loaded.is_empty() && merged.is_empty() {
        CheckState::None
    } else {
        CheckState::InLine
    };
    let sheets = kept_sheets.iter().map(|s| SheetLine { texture: s.texture.clone(), bytes: s.bytes, game_bytes: s.game_bytes, compressed: s.compressed, note: s.note.clone() }).collect();
    MapCheck { state, reasons, file, size: kept.as_ref().map_or(0, |k| k.size), holders, doubt: None, room, rows, counts, sheets }
}
