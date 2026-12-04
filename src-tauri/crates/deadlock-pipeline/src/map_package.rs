//! The app's map textures file: ONE `pakNN_dir.vpk` in the game's addons folder
//! that holds the map picture sheets of the projects applied or installed on
//! this PC, each sheet painted with every applied picture on it
//! (`deadlock_components::map_pictures`; behind its switch). A third own file
//! beside the hero tags file ([`crate::shared_package`]) and the items file
//! ([`crate::items_package`]), with its own marker ([`MARKER`]) and the items
//! file's number rule with its own holders. It uses the shared package's
//! machinery for every delete and replace and the same lock.
//!
//! * A file is the map textures file only when it holds the marker and nothing
//!   but the marker and compiled textures (`….vtex_c`, a pattern, so a later
//!   list that drops a sheet never strands the file as "not ours").
//! * The number: the HIGHEST free number below every loaded file that holds one
//!   of the sheets it writes (a package that cannot be read counts as holding
//!   them); never a number another file has.
//! * A copy under a name the game does not load is never deleted or replaced.
use crate::invalid;
use crate::own_file;
use crate::shared_package::{self, Owner, Repairs, NO_SLOT_BELOW};
use deadlock_core::{safety, text::casefold, CancellationToken, CoreError, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The marker entry of the app's map textures file.
pub const MARKER: &str = "resource/deadlock_mod_builder/map_textures_package.json";
/// The marker entry's bytes.
pub const MARKER_TEXT: &str = "{\"schema\":1}\n";

pub const NOT_OURS: &str = "A file the app's map textures file did not make holds this number in the addons folder, and the app never replaces it";
pub const IN_USE: &str = "The app's map textures file could not be replaced because the file is in use; close the game and try again";
pub const NO_FREE_SLOT: &str = "Every number from pak02 to pak99 is taken in the addons folder, so the app's map textures file has no place.";
pub const NOT_READ_BACK: &str = "The app's map textures file did not read back as it was written";
/// A project install onto the number of the app's map textures file.
pub const MAP_NUMBER: &str = "This number is taken by the app's map textures file: choose another number for this mod.";
/// A map texture pack saved into the game's addons folder.
pub const PACK_IN_ADDONS: &str = "Save the map texture pack outside the game's addons folder: it is a file to give away, and in the addons folder it would hold the same files as the app's map textures file.";
/// A map texture pack under a name the game does not load.
pub const PACK_NAME: &str = "Name the map texture pack pakNN_dir.vpk with a two-digit number from 02 to 99, such as pak50_dir.vpk: the game loads only those names.";
/// A map texture pack with nothing in it.
pub const PACK_EMPTY: &str = "No map texture change is applied on this PC, so there is nothing to put into a map texture pack.";

pub(crate) const OWNER: Owner = Owner { owns: holds_own, not_ours: NOT_OURS, in_use: IN_USE };

/// Whether a path is of the kind the map textures file holds (a compiled texture).
pub fn is_map_path(path: &str) -> bool {
    casefold(path).ends_with(".vtex_c")
}
/// Whether a package with these paths is the app's map textures file.
pub fn is_own<'a>(paths: impl IntoIterator<Item = &'a str>) -> bool {
    own_file::is_own(paths, MARKER, is_map_path)
}
fn holds_own(path: &Path) -> bool {
    shared_package::package_paths(path).is_some_and(|p| is_own(p.iter().map(String::as_str)))
}
/// Whether `path` is the app's map textures file (its marker inside).
pub fn holds_own_map(path: &Path) -> bool {
    path.is_file() && holds_own(path)
}

/// A file in the addons folder as the map textures file sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonFile {
    pub name: String,
    /// The listed sheets it holds (casefolded).
    pub sheets: BTreeSet<String>,
    /// A package that could not be read (it counts as holding every sheet).
    pub unreadable: bool,
}
impl AddonFile {
    /// Whether it holds one of `wanted` (a package that could not be read may).
    pub fn holds_any(&self, wanted: &BTreeSet<String>) -> bool {
        self.unreadable || self.sheets.iter().any(|s| wanted.contains(s))
    }
}
/// What the addons folder holds, for the map textures file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Every name but the map textures file's own LOADED copies (switched-off copies take their numbers).
    pub files: Vec<AddonFile>,
    /// The map textures file's own copies, loaded or switched off.
    pub own: Vec<PathBuf>,
    pub repairs: Repairs,
}
/// Reads the addons folder and changes nothing; `sheets` (casefolded) are the
/// textures a file is looked at for.
pub fn look(addons: &Path, sheets: &BTreeSet<String>) -> Result<Scan> {
    let mut scan = Scan::default();
    for entry in fs::read_dir(addons).map_err(|e| CoreError::io(format!("List {}", addons.display()), e))? {
        let entry = entry.map_err(|e| CoreError::io(format!("List {}", addons.display()), e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let mut file = AddonFile { name: name.clone(), sheets: BTreeSet::new(), unreadable: false };
        if let Some(after) = shared_package::package_name(&name).filter(|_| path.is_file()) {
            match shared_package::package_paths(&path) {
                Some(paths) if is_own(paths.iter().map(String::as_str)) => {
                    let loaded = shared_package::is_loaded(&path);
                    scan.own.push(path);
                    if loaded {
                        continue;
                    }
                }
                _ if after => {}
                Some(paths) => file.sheets = paths.iter().map(|p| casefold(p)).filter(|p| sheets.contains(p)).collect(),
                None => file.unreadable = true,
            }
        }
        scan.files.push(file);
    }
    scan.files.sort_by_key(|f| casefold(&f.name));
    scan.own.sort();
    Ok(scan)
}
/// [`look`] after putting back what a stopped run left under a private name.
pub fn scan(addons: &Path, sheets: &BTreeSet<String>) -> Result<Scan> {
    let repairs = shared_package::repair(addons)?;
    Ok(Scan { repairs, ..look(addons, sheets)? })
}

/// The lowest loaded file holding one of `wanted` (or unreadable), with its number.
pub fn lowest_holder<'a>(files: &'a [AddonFile], wanted: &BTreeSet<String>) -> Option<(u8, &'a AddonFile)> {
    files.iter().filter(|f| f.holds_any(wanted)).filter_map(|f| shared_package::loaded_slot(&f.name).map(|slot| (slot, f))).min_by_key(|(slot, _)| *slot)
}
/// The map textures file's number (the items file's rule with its own holders):
/// the HIGHEST free number from 02 below every loaded file holding one of
/// `wanted`; else an error naming the lowest such file.
pub fn choose_slot(files: &[AddonFile], wanted: &BTreeSet<String>) -> Result<u8> {
    let lowest = lowest_holder(files, wanted);
    if let Some(slot) = own_file::highest_free_below(files.iter().map(|f| f.name.as_str()), lowest.map(|(slot, _)| slot)) {
        return Ok(slot);
    }
    match lowest {
        Some((_, holder)) if holder.unreadable => Err(invalid(format!(
            "{NO_SLOT_BELOW} {}, which could not be read, so it may carry map pictures and the app's map texture changes might not show. The app does not move or rename other files.",
            holder.name
        ))),
        Some((_, holder)) => Err(invalid(format!(
            "{NO_SLOT_BELOW} {}, which also carries the game's map pictures, so the app's map pictures would not show. The app does not move or rename other files.",
            holder.name
        ))),
        None => Err(invalid(NO_FREE_SLOT)),
    }
}

/// The sheets of the loaded map textures file in `addons` (path → bytes; the
/// marker left out), so an unchanged sheet is carried over without a compile.
/// Empty without one, or when it cannot be read.
pub fn current(addons: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(found) = look(addons, &BTreeSet::new()) else { return BTreeMap::new() };
    let Some(path) = found.own.iter().find(|p| shared_package::is_loaded(p)) else { return BTreeMap::new() };
    let Ok(vpk) = deadlock_vpk::Vpk::open(path) else { return BTreeMap::new() };
    let mut out = BTreeMap::new();
    for key in vpk.entries.keys().filter(|k| casefold(k) != MARKER) {
        match vpk.read(key) {
            Ok(bytes) => {
                out.insert(key.clone(), bytes);
            }
            Err(_) => return BTreeMap::new(),
        }
    }
    out
}

/// The map textures file written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    /// Its paths (the marker included).
    pub entries: Vec<String>,
    /// Its older copies removed, and those that could not be (held open).
    pub removed: Vec<PathBuf>,
    pub left: Vec<PathBuf>,
    /// Copies under names the game does not load: never deleted or replaced.
    pub switched_off: Vec<PathBuf>,
    pub repairs: Repairs,
    /// Loaded files of other makers that hold one of its sheets (named, never touched).
    pub holders: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Written(Written),
    /// Nothing to hold: its loaded copies were removed (`left`: those that could not be).
    Deleted { removed: Vec<PathBuf>, left: Vec<PathBuf>, switched_off: Vec<PathBuf>, repairs: Repairs },
    /// It is only under names the game does not load: nothing was removed or written.
    SwitchedOff { files: Vec<PathBuf>, repairs: Repairs },
}

/// Writes the map textures file in `addons` from `sheets` (path → bytes, no
/// marker), under the one lock of the app's own files, the way the items file
/// is written: the scan puts back what a stopped run left; with only
/// switched-off copies nothing is done; no sheet removes the loaded copies;
/// else the number is chosen, the file staged, packed, read back, put in place
/// without replacing anything that is not this file, read back again, and its
/// other loaded copies removed. Writes only in `addons` and `work`.
pub fn apply(addons: &Path, sheets: &BTreeMap<String, Vec<u8>>, work: &Path, cancel: &CancellationToken) -> Result<Outcome> {
    let _guard = shared_package::lock();
    cancel.check()?;
    let wanted: BTreeSet<String> = sheets.keys().map(|p| casefold(p)).collect();
    let found = scan(addons, &wanted)?;
    let mut repairs = found.repairs.clone();
    let (loaded, switched_off): (Vec<PathBuf>, Vec<PathBuf>) = found.own.iter().cloned().partition(|p| shared_package::is_loaded(p));
    if loaded.is_empty() && !switched_off.is_empty() {
        return Ok(Outcome::SwitchedOff { files: switched_off, repairs });
    }
    let mut left = vec![];
    if sheets.is_empty() {
        let removed = shared_package::remove_all_of(addons, &loaded, &mut left, &mut repairs.stranded, &OWNER);
        return Ok(Outcome::Deleted { removed, left, switched_off, repairs });
    }
    let mut outputs = BTreeMap::new();
    for (target, bytes) in sheets {
        let path = safety::relative_asset(target)?;
        if !is_map_path(&path) {
            return Err(invalid(format!("{}: {target}", deadlock_components::map_pictures::UNKNOWN_PICTURE)));
        }
        outputs.insert(path, bytes.clone());
    }
    outputs.insert(MARKER.to_owned(), MARKER_TEXT.as_bytes().to_vec());
    let (_private, pending) = own_file::packed(&outputs, work, ".map-package-", NOT_READ_BACK, cancel)?;
    cancel.check()?;
    let fresh = scan(addons, &wanted)?;
    repairs.restored.extend(fresh.repairs.restored.iter().cloned());
    repairs.stranded.extend(fresh.repairs.stranded.iter().cloned());
    let slot = choose_slot(&fresh.files, &wanted)?;
    let name = shared_package::slot_name(slot);
    let fresh_loaded: Vec<PathBuf> = fresh.own.iter().filter(|p| shared_package::is_loaded(p)).cloned().collect();
    let existing = fresh_loaded.iter().find(|p| p.file_name().is_some_and(|n| casefold(&n.to_string_lossy()) == name)).cloned();
    let target = existing.clone().unwrap_or_else(|| addons.join(&name));
    let sha256 = shared_package::publish_as(addons, &pending, &target, existing.is_some(), cancel, &OWNER)?;
    own_file::read_back(&target, &outputs, NOT_READ_BACK)?;
    let size = fs::metadata(&target).map_err(|e| CoreError::io(format!("Read {}", target.display()), e))?.len();
    let others: Vec<PathBuf> = fresh_loaded.into_iter().filter(|p| *p != target).collect();
    let removed = shared_package::remove_all_of(addons, &others, &mut left, &mut repairs.stranded, &OWNER);
    let holders = fresh
        .files
        .iter()
        .filter(|f| !f.unreadable && f.holds_any(&wanted))
        .filter(|f| shared_package::loaded_slot(&f.name).is_some_and(|s| s > slot))
        .map(|f| f.name.clone())
        .collect();
    Ok(Outcome::Written(Written { path: target, size, sha256, entries: outputs.into_keys().collect(), removed, left, switched_off, repairs, holders }))
}

/// A map texture pack written.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Pack {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub entries: Vec<String>,
}
/// Writes a map texture pack at `dest` (a place the user chose, never in
/// `addons`): the sheets the map textures file holds and NO marker of the app,
/// so on any PC it is a file from another maker that the app never replaces,
/// renumbers or removes. A file at `dest` is replaced (the save window asked).
pub fn pack(dest: &Path, addons: Option<&Path>, sheets: &BTreeMap<String, Vec<u8>>, work: &Path, cancel: &CancellationToken) -> Result<Pack> {
    if sheets.is_empty() {
        return Err(invalid(PACK_EMPTY));
    }
    own_file::pack_target(dest, addons, PACK_NAME, PACK_IN_ADDONS)?;
    let (_private, pending) = own_file::packed(sheets, work, ".map-pack-", NOT_READ_BACK, cancel)?;
    let raw = fs::read(&pending).map_err(|e| CoreError::io(format!("Read {}", pending.display()), e))?;
    safety::atomic_write(dest, &raw)?;
    own_file::read_back(dest, sheets, NOT_READ_BACK)?;
    Ok(Pack { path: dest.to_owned(), size: raw.len() as u64, sha256: shared_package::sha(&raw), entries: sheets.keys().cloned().collect() })
}
