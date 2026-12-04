//! The app's items file: ONE `pakNN_dir.vpk` in the game's addons folder that
//! holds the item pictures and item names of the projects applied or installed
//! on this PC, merged (`deadlock_components::items_file`; behind its switch).
//! It is a second own file beside the shared package for hero tags
//! ([`crate::shared_package`]) with its own marker ([`MARKER`]) and its own
//! number rule, so a file from elsewhere that holds item files can stop the
//! items file but never the hero tags file. It uses the shared package's
//! machinery for every delete and replace (each checked again on the file
//! itself, a private name, never over another file) and the same lock.
//!
//! * A file is the items file only when it holds the marker and nothing but
//!   the marker, item pictures (`panorama/images/items/…vtex_c`) and item
//!   names files ([`is_own`]); only such files are ever replaced or removed.
//!   A file without the marker (an item pack given away, [`pack`]) is never
//!   the app's own, on any PC.
//! * The number: the HIGHEST free number below every loaded file that holds
//!   one of the paths the items file writes (a names file of any kind counts
//!   for the names: the game reads one whole names file per language); a
//!   package that cannot be read counts as holding them. Taking the highest
//!   leaves the lowest free numbers to the hero tags file, which takes the
//!   lowest. The hero tags file and its holders only take their numbers here.
//! * The names files are written WHOLE per language from the game's names text
//!   beside its `pak01_dir.vpk` as it is when the file is written
//!   (`item_names::render`); [`names_stale`] notices a later change.
//! * A copy under a name the game does not load (switched off in a mod
//!   manager) is never deleted or replaced; with only such copies nothing is
//!   done ([`Outcome::SwitchedOff`]).
use crate::own_file;
use crate::shared_package::{self, BaseDigest, Owner, Repairs, NO_SLOT_BELOW};
use crate::invalid;
use deadlock_components::item_names::{self, NamesReceipt};
use deadlock_components::items_file::{is_item_picture, is_items_path};
use deadlock_core::{safety, text::casefold, CancellationToken, CoreError, Result};
use deadlock_project::item_names::ItemNameRow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The marker entry of the app's items file.
pub const MARKER: &str = "resource/deadlock_mod_builder/items_package.json";
/// The marker entry's bytes.
pub const MARKER_TEXT: &str = "{\"schema\":1}\n";

pub const NOT_OURS: &str = "A file the app's items file did not make holds this number in the addons folder, and the app never replaces it";
pub const IN_USE: &str = "The app's items file could not be replaced because the file is in use; close the game and try again";
pub const NO_FREE_SLOT: &str = "Every number from pak02 to pak99 is taken in the addons folder, so the app's items file has no place.";
pub const NOT_READ_BACK: &str = "The app's items file did not read back as it was written";
pub const NAMES_MOVED: &str = "The game's item names changed while the app's items file was being made: try again.";
/// A project install onto the number of the app's items file.
pub const ITEMS_NUMBER: &str = "This number is taken by the app's items file: choose another number for this mod.";
/// An item pack saved into the game's addons folder.
pub const PACK_IN_ADDONS: &str = "Save the item pack outside the game's addons folder: it is a file to give away, and in the addons folder it would hold the same files as the app's items file.";
/// An item pack under a name the game does not load.
pub const PACK_NAME: &str = "Name the item pack pakNN_dir.vpk with a two-digit number from 02 to 99, such as pak50_dir.vpk: the game loads only those names.";
/// An item pack with nothing in it.
pub const PACK_EMPTY: &str = "No item change is applied on this PC, so there is nothing to put into an item pack.";

pub(crate) const OWNER: Owner = Owner { owns: holds_own, not_ours: NOT_OURS, in_use: IN_USE };

/// Whether a package with these paths is the app's items file: the marker and
/// nothing but the marker, item pictures and item names files.
pub fn is_own<'a>(paths: impl IntoIterator<Item = &'a str>) -> bool {
    own_file::is_own(paths, MARKER, is_items_path)
}
fn holds_own(path: &Path) -> bool {
    shared_package::package_paths(path).is_some_and(|p| is_own(p.iter().map(String::as_str)))
}
/// Whether `path` is the app's items file (its marker inside).
pub fn holds_own_items(path: &Path) -> bool {
    path.is_file() && holds_own(path)
}

/// What the items file holds: the pictures (the game's path as the game
/// spells it, and the written bytes) and the item name rows, both merged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contents {
    pub pictures: Vec<(String, Vec<u8>)>,
    pub names: Vec<ItemNameRow>,
}
impl Contents {
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty() && self.names.is_empty()
    }
    /// The paths it writes, for the number rule.
    pub fn wanted(&self) -> Wanted {
        Wanted { pictures: self.pictures.iter().map(|(p, _)| casefold(p)).collect(), names: !self.names.is_empty() }
    }
}
/// The paths the items file writes: its pictures (casefolded) and whether it writes the names files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    pub pictures: BTreeSet<String>,
    pub names: bool,
}

/// A file in the addons folder as the items file sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonFile {
    pub name: String,
    /// The item pictures it holds (casefolded).
    pub pictures: BTreeSet<String>,
    /// It holds an item names file.
    pub names: bool,
    /// A package that could not be read (it counts as holding every item file).
    pub unreadable: bool,
}
impl AddonFile {
    /// Whether it holds one of the paths of `wanted` (a package that could not be read may).
    pub fn holds_any(&self, wanted: &Wanted) -> bool {
        self.unreadable || (wanted.names && self.names) || self.pictures.iter().any(|p| wanted.pictures.contains(p))
    }
    /// Whether it holds any item file at all.
    pub fn holds_items(&self) -> bool {
        self.names || !self.pictures.is_empty()
    }
}
/// What the addons folder holds, for the items file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Every name but the items file's own LOADED copies (switched-off copies
    /// take their numbers and are here too).
    pub files: Vec<AddonFile>,
    /// The items file's own copies, loaded or switched off.
    pub own: Vec<PathBuf>,
    pub repairs: Repairs,
}
/// Reads the addons folder and changes nothing (a leftover under a private
/// name stays and is listed as a file, see `shared_package::leftovers`).
pub fn look(addons: &Path) -> Result<Scan> {
    let mut scan = Scan::default();
    for entry in fs::read_dir(addons).map_err(|e| CoreError::io(format!("List {}", addons.display()), e))? {
        let entry = entry.map_err(|e| CoreError::io(format!("List {}", addons.display()), e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let mut file = AddonFile { name: name.clone(), pictures: BTreeSet::new(), names: false, unreadable: false };
        if let Some(after) = shared_package::package_name(&name).filter(|_| path.is_file()) {
            match shared_package::package_paths(&path) {
                Some(paths) if is_own(paths.iter().map(String::as_str)) => {
                    let loaded = shared_package::is_loaded(&path);
                    scan.own.push(path);
                    if loaded {
                        continue;
                    }
                }
                // A name switched off after `.vpk` only takes its number.
                _ if after => {}
                Some(paths) => {
                    for p in &paths {
                        let key = casefold(p);
                        if is_item_picture(&key) {
                            file.pictures.insert(key);
                        } else if item_names::is_names_file(&key) {
                            file.names = true;
                        }
                    }
                }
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
pub fn scan(addons: &Path) -> Result<Scan> {
    let repairs = shared_package::repair(addons)?;
    Ok(Scan { repairs, ..look(addons)? })
}

/// The lowest loaded file holding one of the paths of `wanted` (or unreadable), with its number.
pub fn lowest_holder<'a>(files: &'a [AddonFile], wanted: &Wanted) -> Option<(u8, &'a AddonFile)> {
    files.iter().filter(|f| f.holds_any(wanted)).filter_map(|f| shared_package::loaded_slot(&f.name).map(|slot| (slot, f))).min_by_key(|(slot, _)| *slot)
}
fn below(holder: &AddonFile, wanted: &Wanted) -> CoreError {
    let name = &holder.name;
    if holder.unreadable {
        return invalid(format!(
            "{NO_SLOT_BELOW} {name}, which could not be read, so it may carry item pictures or item names and the app's item changes might not show. The app does not move or rename other files."
        ));
    }
    let (what, shown) = if holder.pictures.iter().any(|p| wanted.pictures.contains(p)) {
        ("the game's item pictures", "item pictures")
    } else {
        ("the game's item names", "item names")
    };
    invalid(format!("{NO_SLOT_BELOW} {name}, which also carries {what}, so the app's {shown} would not show. The app does not move or rename other files."))
}
/// The items file's number from the addons folder's files (its own loaded
/// copies left out): the HIGHEST number from 02 that no name takes and that is
/// below every loaded file holding one of the paths of `wanted`; else an error
/// naming the lowest such file.
pub fn choose_slot(files: &[AddonFile], wanted: &Wanted) -> Result<u8> {
    let lowest = lowest_holder(files, wanted);
    if let Some(slot) = own_file::highest_free_below(files.iter().map(|f| f.name.as_str()), lowest.map(|(slot, _)| slot)) {
        return Ok(slot);
    }
    match lowest {
        Some((_, holder)) => Err(below(holder, wanted)),
        None => Err(invalid(NO_FREE_SLOT)),
    }
}

/// The digests of the game's item names text beside `archive` (the game's `pak01_dir.vpk`).
pub fn names_base(archive: &Path) -> Result<Vec<BaseDigest>> {
    let folder = item_names::folder(archive);
    item_names::folder_stamp(archive)
        .into_iter()
        .map(|(name, size, modified)| {
            let raw = fs::read(folder.join(&name)).map_err(|e| CoreError::io(format!("Read {name}"), e))?;
            Ok(BaseDigest { name, size, modified, sha256: shared_package::sha(&raw), crc32: None })
        })
        .collect()
}
/// Whether the game's item names text beside `archive` differs from `base`: a
/// file added or gone, or other bytes (size and time first, then the digest).
/// A file made without names (`base` empty) is never stale.
pub fn names_stale(archive: &Path, base: &[BaseDigest]) -> bool {
    if base.is_empty() {
        return false;
    }
    let now = item_names::folder_stamp(archive);
    if now.len() != base.len() {
        return true;
    }
    let folder = item_names::folder(archive);
    now.iter().zip(base).any(|((name, size, modified), was)| {
        if casefold(name) != casefold(&was.name) {
            return true;
        }
        if *size == was.size && *modified == was.modified {
            return false;
        }
        fs::read(folder.join(name)).map(|raw| shared_package::sha(&raw) != was.sha256).unwrap_or(true)
    })
}

/// The files of `contents` (no marker): the pictures, and the names files of
/// every language rendered whole from the game's current names text (only
/// with names). Rows whose item the game does not have now are left out and
/// listed in the receipt (`unknown`).
pub fn render(archive: &Path, contents: &Contents) -> Result<(BTreeMap<String, Vec<u8>>, Vec<BaseDigest>, NamesReceipt)> {
    let mut outputs = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (target, bytes) in &contents.pictures {
        let path = safety::relative_asset(target)?;
        if !is_item_picture(&path) || !seen.insert(casefold(&path)) {
            return Err(invalid(format!("{}: {target}", deadlock_components::item_icons::NOT_AN_ITEM_ICON)));
        }
        outputs.insert(path, bytes.clone());
    }
    let (mut base, mut receipt) = (vec![], NamesReceipt::default());
    if !contents.names.is_empty() {
        base = names_base(archive)?;
        let rendered = item_names::render(&item_names::folder(archive), &contents.names, item_names::switches())?;
        for file in &rendered.receipt.files {
            let name = file.path.strip_prefix(item_names::PACKAGE_FOLDER).unwrap_or(&file.path);
            if !base.iter().any(|b| casefold(&b.name) == casefold(name) && b.sha256 == file.game_sha256) {
                return Err(invalid(NAMES_MOVED));
            }
        }
        outputs.extend(rendered.outputs);
        receipt = rendered.receipt;
    }
    Ok((outputs, base, receipt))
}

/// The items file written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    /// Its paths (the marker included).
    pub entries: Vec<String>,
    /// The game's names text it was made from (empty without names).
    pub base: Vec<BaseDigest>,
    /// The names written, with the rows left out (`unknown`) and the languages skipped.
    pub names: NamesReceipt,
    /// The items file's older copies removed, and those that could not be (held open).
    pub removed: Vec<PathBuf>,
    pub left: Vec<PathBuf>,
    /// Copies under names the game does not load: never deleted or replaced.
    pub switched_off: Vec<PathBuf>,
    pub repairs: Repairs,
    /// Loaded files of other makers that hold one of its paths (named, never touched).
    pub holders: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Written(Written),
    /// Nothing to hold: the items file's loaded copies were removed (`left`: those that could not be).
    Deleted { removed: Vec<PathBuf>, left: Vec<PathBuf>, switched_off: Vec<PathBuf>, repairs: Repairs },
    /// The items file is only under names the game does not load: nothing was removed or written.
    SwitchedOff { files: Vec<PathBuf>, repairs: Repairs },
}

/// Packs `outputs` into a new package in a private folder under `work`, read back.
fn packed(outputs: &BTreeMap<String, Vec<u8>>, work: &Path, cancel: &CancellationToken) -> Result<(tempfile::TempDir, PathBuf)> {
    own_file::packed(outputs, work, ".items-package-", NOT_READ_BACK, cancel)
}
fn read_back(path: &Path, outputs: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    own_file::read_back(path, outputs, NOT_READ_BACK)
}

/// Writes the items file in `addons` from `contents` and the game's names
/// text beside `archive` (the game's own `pak01_dir.vpk`), under the one lock
/// of the app's own files (`shared_package::lock`). In order: the scan puts
/// back what a stopped run left; with only switched-off copies nothing is done;
/// nothing to hold removes the loaded copies; else the number is chosen
/// ([`choose_slot`]), the file is staged, packed, read back, put in place
/// without replacing anything that is not the items file, and read back again;
/// then its other loaded copies are removed. From then on nothing fails the
/// write. Writes only in `addons` and `work`.
pub fn apply(addons: &Path, archive: &Path, contents: &Contents, work: &Path, cancel: &CancellationToken) -> Result<Outcome> {
    let _guard = shared_package::lock();
    cancel.check()?;
    let found = scan(addons)?;
    let mut repairs = found.repairs.clone();
    let (loaded, switched_off): (Vec<PathBuf>, Vec<PathBuf>) = found.own.iter().cloned().partition(|p| shared_package::is_loaded(p));
    if loaded.is_empty() && !switched_off.is_empty() {
        return Ok(Outcome::SwitchedOff { files: switched_off, repairs });
    }
    let mut left = vec![];
    if contents.is_empty() {
        let removed = shared_package::remove_all_of(addons, &loaded, &mut left, &mut repairs.stranded, &OWNER);
        return Ok(Outcome::Deleted { removed, left, switched_off, repairs });
    }
    let (mut outputs, base, names) = render(archive, contents)?;
    if outputs.is_empty() {
        let removed = shared_package::remove_all_of(addons, &loaded, &mut left, &mut repairs.stranded, &OWNER);
        return Ok(Outcome::Deleted { removed, left, switched_off, repairs });
    }
    outputs.insert(MARKER.to_owned(), MARKER_TEXT.as_bytes().to_vec());
    let (_private, pending) = packed(&outputs, work, cancel)?;
    cancel.check()?;
    // Scan, choose and publish back to back (rendering took time).
    let fresh = scan(addons)?;
    repairs.restored.extend(fresh.repairs.restored.iter().cloned());
    repairs.stranded.extend(fresh.repairs.stranded.iter().cloned());
    let wanted = Wanted { pictures: outputs.keys().filter(|p| is_item_picture(p)).map(|p| casefold(p)).collect(), names: outputs.keys().any(|p| item_names::is_names_file(p)) };
    let slot = choose_slot(&fresh.files, &wanted)?;
    let name = shared_package::slot_name(slot);
    let fresh_loaded: Vec<PathBuf> = fresh.own.iter().filter(|p| shared_package::is_loaded(p)).cloned().collect();
    let existing = fresh_loaded.iter().find(|p| p.file_name().is_some_and(|n| casefold(&n.to_string_lossy()) == name)).cloned();
    let target = existing.clone().unwrap_or_else(|| addons.join(&name));
    let sha256 = shared_package::publish_as(addons, &pending, &target, existing.is_some(), cancel, &OWNER)?;
    read_back(&target, &outputs)?;
    let size = fs::metadata(&target).map_err(|e| CoreError::io(format!("Read {}", target.display()), e))?.len();
    // From here the new file is in place: nothing below fails the write.
    let others: Vec<PathBuf> = fresh_loaded.into_iter().filter(|p| *p != target).collect();
    let removed = shared_package::remove_all_of(addons, &others, &mut left, &mut repairs.stranded, &OWNER);
    let holders = fresh
        .files
        .iter()
        .filter(|f| !f.unreadable && f.holds_any(&wanted))
        .filter(|f| shared_package::loaded_slot(&f.name).is_some_and(|s| s > slot))
        .map(|f| f.name.clone())
        .collect();
    Ok(Outcome::Written(Written { path: target, size, sha256, entries: outputs.into_keys().collect(), base, names, removed, left, switched_off, repairs, holders }))
}

/// What an item pack holds: the pictures and the names (the default), or the pictures only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackKind {
    #[default]
    PicturesAndNames,
    PicturesOnly,
}
/// An item pack written.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Pack {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub entries: Vec<String>,
    pub names: NamesReceipt,
}
/// Writes an item pack at `dest` (a place the user chose, never in `addons`):
/// the same pictures and whole names files the items file holds, made from the
/// game's names text as it is now, and NO marker of the app, so on any PC it is
/// a file from another maker that the app never replaces, renumbers or
/// removes. A file at `dest` is replaced (the save window asked). With
/// [`PackKind::PicturesOnly`] it holds the pictures and NO names file at all
/// (nothing in it can fall behind a game update).
pub fn pack(dest: &Path, addons: Option<&Path>, archive: &Path, contents: &Contents, kind: PackKind, work: &Path, cancel: &CancellationToken) -> Result<Pack> {
    let only_pictures;
    let contents = match kind {
        PackKind::PicturesAndNames => contents,
        PackKind::PicturesOnly => {
            only_pictures = Contents { pictures: contents.pictures.clone(), names: vec![] };
            &only_pictures
        }
    };
    if contents.is_empty() {
        return Err(invalid(PACK_EMPTY));
    }
    own_file::pack_target(dest, addons, PACK_NAME, PACK_IN_ADDONS)?;
    let (outputs, _, names) = render(archive, contents)?;
    if outputs.is_empty() {
        return Err(invalid(PACK_EMPTY));
    }
    let (_private, pending) = packed(&outputs, work, cancel)?;
    let raw = fs::read(&pending).map_err(|e| CoreError::io(format!("Read {}", pending.display()), e))?;
    safety::atomic_write(dest, &raw)?;
    read_back(dest, &outputs)?;
    Ok(Pack { path: dest.to_owned(), size: raw.len() as u64, sha256: shared_package::sha(&raw), entries: outputs.into_keys().collect(), names })
}
