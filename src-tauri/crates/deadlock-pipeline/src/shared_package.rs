//! The app's own shared package: ONE `pakNN_dir.vpk` in the game's addons
//! folder that holds the shared files every installed mod of the app changes
//! (the heroes text, `hero_tags`, and the game's stylesheets of the hero tags
//! and ability icons, `hero_styles`), with all their values
//! merged, so two mods that set tags for two heroes both show them. Of two
//! packages that hold the same file the game uses the one with the LOWEST
//! number, so the package takes the lowest free number from 02 up that is below
//! every other loaded package holding one of its files.
//!
//! * The game loads only files named exactly `pakNN_dir.vpk` (two digits, 01 to
//!   99): only those count as holders of a shared file, and a package that
//!   cannot be read counts as one. Any name that starts with `pak` and two
//!   digits takes that number, so the package never sits beside a renamed
//!   `pakNN_dir<…>.vpk`.
//! * The package carries one marker entry, [`MARKER`], so the app knows its own
//!   file after a rename or a lost state folder. A file is the app's own only
//!   when it holds that marker and nothing but the marker and shared files
//!   ([`is_own`]); only such files are ever replaced or removed. A project's
//!   own marker (`resource/deadlock_mod_builder/<project id>.txt`, in a mod's
//!   package) is a different thing and never makes a file the app's own.
//! * The folder can change between the scan and a later step (a mod manager
//!   renumbers it at any time), so ownership is checked AGAIN at every replace
//!   and delete: only a file that still looks like the app's is moved to a
//!   private name in the same folder (one atomic rename; the private name keeps
//!   its name), its contents checked there, and only then deleted or replaced;
//!   a file that is no longer the app's goes back to its name, never over
//!   another file. What cannot go back is named, and every scan puts back what
//!   a stopped run left. A new package never overwrites a file that appeared
//!   at its place.
//! * A copy of the app's package under a name the game does not load (switched
//!   off in a mod manager, also by a word after `.vpk` such as
//!   `pak02_dir.vpk.disabled`) is never deleted or replaced; when only such
//!   copies exist nothing is done: [`Outcome::SwitchedOff`].
//! * The base is always the game's current text beside its `pak01_dir.vpk`,
//!   and its current stylesheets inside it; [`BaseDigest`] records them so a
//!   changed game text or stylesheet is noticed ([`stale`]).
//! * Each call opens a package only for that call and keeps none.
use crate::{invalid, vpk_error};
use deadlock_components::hero_styles::{self, TagPattern};
use deadlock_components::hero_tags::{self, TagsReceipt};
use deadlock_core::{safety, text::casefold, CancellationToken, CoreError, Result};
use deadlock_components::name_area;
use deadlock_components::name_pictures::{LOGO_STYLE, ROSTER_STYLE};
use deadlock_project::hero_colors::HeroColors;
use deadlock_project::name_area::NameArea;
use deadlock_project::hero_tags::HeroTagRow;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The marker entry of the app's shared package.
pub const MARKER: &str = "resource/deadlock_mod_builder/shared_package.json";
/// The marker entry's bytes.
pub const MARKER_TEXT: &str = "{\"schema\":1}\n";
/// The numbers the package may take (01 is the game's own; the game loads two digits only).
pub const FIRST_SLOT: u8 = 2;
pub const LAST_SLOT: u8 = 99;

pub const NO_SLOT_BELOW: &str = "No free number in the addons folder is lower than";
pub const NO_FREE_SLOT: &str = "Every number from pak02 to pak99 is taken in the addons folder, so the app's shared package has no place.";
pub const NOT_OURS: &str = "A file the app's shared package did not make holds this number in the addons folder, and the app never replaces it";
pub const SLOT_RANGE: &str = "The app's shared package takes a number from pak02 to pak99.";
pub const NOT_READ_BACK: &str = "The app's shared package did not read back as it was written";
pub const BASE_MOVED: &str = "The game's hero text changed while the app's shared package was being made: try again.";
pub const OFF_HERE: &str = "A copy of the app's shared package that is switched off in a mod manager holds this number, and the app leaves it alone";
pub const IN_USE: &str = "The app's shared package could not be replaced because the file is in use; close the game and try again";
pub const STYLES_MOVED: &str = "The game's style files changed while the app's shared package was being made: try again.";
/// How the single-tag rules of a hero that has them take its colours
/// (`hero_styles::TAG_PATTERN`, the one place it is decided).
pub const TAG_PATTERN: TagPattern = hero_styles::TAG_PATTERN;

/// The kinds of shared file the package can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SharedKind {
    /// The game's heroes text (every language file).
    HeroText,
    /// The stylesheet of the hero tags (`hero_styles::TAGS_STYLE`).
    TagStyle,
    /// The stylesheet of the ability icons (`hero_styles::ABILITIES_STYLE`).
    AbilityStyle,
    /// The stylesheet of the hero's name picture (`name_pictures::LOGO_STYLE`).
    NameStyle,
    /// The select screen's stylesheet (`name_pictures::ROSTER_STYLE`).
    RosterStyle,
}

/// One hero's values from one installed mod: its tag words and its colours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroValues {
    /// The hero's model path (shown with the winners).
    pub model: String,
    /// The hero's three text keys, from the game's definitions (they name the
    /// hero's tags); three empty strings when they are not known (colours only).
    #[serde(default)]
    pub keys: [String; 3],
    #[serde(default)]
    pub rows: Vec<HeroTagRow>,
    /// The hero classes the model loads (`hero_<code>`, the hero definitions'
    /// keys): the colours apply to each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<HeroColors>,
    /// The hero's name area, for each of `classes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_area: Option<NameArea>,
}
/// The values one installed mod file brings (a bundle brings several heroes' rows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValuesEntry {
    /// What the page names as the source (the mod's name or file).
    pub source: String,
    /// When it was installed (milliseconds since 1970); the later wins.
    pub recorded: u64,
    pub heroes: Vec<HeroValues>,
}
/// Which colour a [`Winner`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorValue {
    TagBackground,
    TagWords,
    AbilityIcons,
}
/// The value that shows for one tag (`slot` 1 to 3, `text` its words) or one
/// colour of a hero class (`color` and `class` set, `slot` 0, `text` the
/// colour), and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Winner {
    pub model: String,
    pub slot: u8,
    pub text: String,
    pub source: String,
    pub recorded: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorValue>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// The name area that shows for `class` (`slot` 0, `text` empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<NameArea>,
}
/// The merged values: per hero its keys and winning rows (by slot), for
/// `hero_tags::render_many`; per hero class its winning colours, for
/// `hero_styles`; and the winners (the tags by hero, then slot; then the
/// colours by class, then value).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Merged {
    pub heroes: Vec<([String; 3], Vec<HeroTagRow>)>,
    pub colors: Vec<(String, HeroColors)>,
    /// Per hero class its winning name area, for `name_area`.
    pub areas: Vec<(String, NameArea)>,
    pub winners: Vec<Winner>,
}
impl Merged {
    /// The kinds of shared file these values change.
    pub fn kinds(&self) -> Vec<SharedKind> {
        let mut kinds = kinds_of(&self.heroes, &self.colors);
        kinds.extend(area_kinds(&self.areas));
        kinds
    }
}
/// The kinds of shared file the name areas `areas` change.
fn area_kinds(areas: &[(String, NameArea)]) -> Vec<SharedKind> {
    let mut kinds = vec![];
    if areas.iter().any(|(_, a)| !a.is_empty()) {
        kinds.push(SharedKind::NameStyle);
    }
    if areas.iter().any(|(_, a)| a.width.is_some()) {
        kinds.push(SharedKind::RosterStyle);
    }
    kinds
}
fn kinds_of(heroes: &[([String; 3], Vec<HeroTagRow>)], colors: &[(String, HeroColors)]) -> Vec<SharedKind> {
    let mut kinds = vec![];
    if heroes.iter().any(|(_, rows)| !rows.is_empty()) {
        kinds.push(SharedKind::HeroText);
    }
    if colors.iter().any(|(_, c)| c.tag_background.is_some() || c.tag_words.is_some()) {
        kinds.push(SharedKind::TagStyle);
    }
    if colors.iter().any(|(_, c)| c.ability_icons.is_some()) {
        kinds.push(SharedKind::AbilityStyle);
    }
    kinds
}

/// Merges the entries, each value on its own: per hero (its three keys,
/// casefolded; one hero may come under several model paths) and per tag slot
/// the enabled row of the last-recorded entry wins (of two with the same time,
/// the one given later); per hero class and per colour the same. A hero's keys
/// are spelled as in its last-recorded entry. A hero with colours only (or
/// keys not known) brings no tags.
pub fn merge_tags(entries: &[ValuesEntry]) -> Merged {
    let mut order: Vec<&ValuesEntry> = entries.iter().collect();
    order.sort_by_key(|e| e.recorded);
    struct Hero {
        keys: [String; 3],
        slots: [Option<Winner>; 3],
    }
    let mut heroes: BTreeMap<Vec<String>, Hero> = BTreeMap::new();
    // By casefolded class: its spelling and its three colours' winners.
    let mut classes: BTreeMap<String, (String, [Option<Winner>; 3])> = BTreeMap::new();
    // By casefolded class: the winner of its name area (a whole area wins).
    let mut areas: BTreeMap<String, Winner> = BTreeMap::new();
    for entry in &order {
        for values in &entry.heroes {
            if let Some(area) = values.name_area.filter(|a| !a.is_empty()) {
                for class in &values.classes {
                    areas.insert(casefold(class), Winner { model: values.model.clone(), slot: 0, text: String::new(), source: entry.source.clone(), recorded: entry.recorded, color: None, class: class.clone(), area: Some(area) });
                }
            }
        }
    }
    for entry in &order {
        for values in &entry.heroes {
            let Some(colors) = &values.colors else { continue };
            for class in &values.classes {
                let (spelled, slots) = classes.entry(casefold(class)).or_insert_with(|| (class.clone(), Default::default()));
                *spelled = class.clone();
                let kinds = [ColorValue::TagBackground, ColorValue::TagWords, ColorValue::AbilityIcons];
                for ((slot, value), kind) in slots.iter_mut().zip(colors.values()).zip(kinds) {
                    if let Some(value) = value {
                        *slot = Some(Winner {
                            model: values.model.clone(),
                            slot: 0,
                            text: value.to_ascii_lowercase(),
                            source: entry.source.clone(),
                            recorded: entry.recorded,
                            color: Some(kind),
                            class: class.clone(),
                            area: None,
                        });
                    }
                }
            }
        }
    }
    for entry in order {
        for values in &entry.heroes {
            if values.keys.iter().any(|k| k.is_empty()) {
                // Colours only: no tags without the hero's keys.
                continue;
            }
            let id: Vec<String> = values.keys.iter().map(|k| casefold(k)).collect();
            let hero = heroes.entry(id).or_insert_with(|| Hero { keys: values.keys.clone(), slots: Default::default() });
            hero.keys = values.keys.clone();
            for row in values.rows.iter().filter(|r| r.enabled && (1..=3).contains(&r.slot)) {
                hero.slots[usize::from(row.slot - 1)] = Some(Winner {
                    model: values.model.clone(),
                    slot: row.slot,
                    text: row.text.clone(),
                    source: entry.source.clone(),
                    recorded: entry.recorded,
                    color: None,
                    class: String::new(),
                    area: None,
                });
            }
        }
    }
    let mut merged = Merged::default();
    for hero in heroes.into_values() {
        let winners: Vec<Winner> = hero.slots.into_iter().flatten().collect();
        if winners.is_empty() {
            continue;
        }
        merged.heroes.push((hero.keys, winners.iter().map(|w| HeroTagRow { slot: w.slot, enabled: true, text: w.text.clone() }).collect()));
        merged.winners.extend(winners);
    }
    for (class, slots) in classes.into_values() {
        let pick = |i: usize| slots[i].as_ref().map(|w| w.text.clone());
        let colors = HeroColors { tag_background: pick(0), tag_words: pick(1), ability_icons: pick(2) };
        if colors.is_empty() {
            continue;
        }
        merged.colors.push((class, colors));
        merged.winners.extend(slots.into_iter().flatten());
    }
    for winner in areas.into_values() {
        if let Some(area) = winner.area {
            merged.areas.push((winner.class.clone(), area));
            merged.winners.push(winner);
        }
    }
    merged
}

/// A file in the addons folder, by name, and which kinds of shared file it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonFile {
    pub name: String,
    /// The kinds of shared file it holds (each once, in order).
    pub holds: Vec<SharedKind>,
    /// A package that could not be read (it counts as holding every kind).
    pub unreadable: bool,
}
impl AddonFile {
    /// Whether it holds one of `kinds` (a package that could not be read may).
    pub fn holds_any(&self, kinds: &[SharedKind]) -> bool {
        self.unreadable || self.holds.iter().any(|k| kinds.contains(k))
    }
}
/// The number a name takes: any name that starts with `pak` and exactly two
/// digits (the game loads only `pak01` to `pak99`; a name with three or more
/// digits takes no number).
pub fn slot_of(name: &str) -> Option<u8> {
    let name = casefold(name);
    let rest = name.strip_prefix("pak")?.as_bytes();
    let two = rest.len() >= 2 && rest[0].is_ascii_digit() && rest[1].is_ascii_digit() && !rest.get(2).is_some_and(u8::is_ascii_digit);
    two.then(|| (rest[0] - b'0') * 10 + (rest[1] - b'0'))
}
/// The number of a name the game loads: exactly `pakNN_dir.vpk`.
pub fn loaded_slot(name: &str) -> Option<u8> {
    let slot = slot_of(name)?;
    (casefold(name) == slot_name(slot)).then_some(slot)
}
/// The package's file name at a number.
pub fn slot_name(slot: u8) -> String {
    format!("pak{slot:02}_dir.vpk")
}
/// The lowest loaded file holding one of the shared files of `kinds` (or
/// unreadable), with its number.
fn lowest_holder<'a>(files: &'a [AddonFile], kinds: &[SharedKind]) -> Option<(u8, &'a AddonFile)> {
    files.iter().filter(|f| f.holds_any(kinds)).filter_map(|f| loaded_slot(&f.name).map(|slot| (slot, f))).min_by_key(|(slot, _)| *slot)
}
/// What a holder carries, in the words of the error: the first of `kinds` it holds.
fn carried_words(kind: SharedKind) -> (&'static str, &'static str) {
    match kind {
        SharedKind::HeroText => ("the game's hero text", "tags"),
        SharedKind::TagStyle => ("the game's style file for the hero tags", "colors"),
        SharedKind::AbilityStyle => ("the game's style file for the ability icons", "colors"),
        SharedKind::NameStyle => ("the game's style file for the hero's name", "name area"),
        SharedKind::RosterStyle => ("the game's style file for the select screen", "name area"),
    }
}
fn below(holder: &AddonFile, kinds: &[SharedKind]) -> CoreError {
    let name = &holder.name;
    if holder.unreadable {
        let (what, shown) = carried_words(kinds.first().copied().unwrap_or(SharedKind::HeroText));
        invalid(format!(
            "{NO_SLOT_BELOW} {name}, which could not be read, so it may carry {what} and the app's {shown} might not show. The app does not move or rename other files."
        ))
    } else {
        let kind = kinds.iter().copied().find(|k| holder.holds.contains(k)).unwrap_or(SharedKind::HeroText);
        let (what, shown) = carried_words(kind);
        invalid(format!("{NO_SLOT_BELOW} {name}, which also carries {what}, so the app's {shown} would not show. The app does not move or rename other files."))
    }
}
/// The package's number from the addons folder's files (the app's own
/// packages left out), for a package carrying the shared files of `kinds`:
/// the lowest number from 02 that no name takes and that is below every loaded
/// file holding one of those files; else an error naming the lowest such file.
pub fn choose_slot(files: &[AddonFile], kinds: &[SharedKind]) -> Result<u8> {
    let taken: std::collections::BTreeSet<u8> = files.iter().filter_map(|f| slot_of(&f.name)).collect();
    let lowest = lowest_holder(files, kinds);
    for slot in FIRST_SLOT..=LAST_SLOT {
        if let Some((limit, holder)) = lowest {
            if slot >= limit {
                return Err(below(holder, kinds));
            }
        }
        if !taken.contains(&slot) {
            return Ok(slot);
        }
    }
    Err(invalid(NO_FREE_SLOT))
}

/// The kind of shared file a package path is, if it is one.
pub fn kind_of(path: &str) -> Option<SharedKind> {
    let path = casefold(path);
    if hero_tags::is_text_file(&path) {
        Some(SharedKind::HeroText)
    } else if path == hero_styles::TAGS_STYLE {
        Some(SharedKind::TagStyle)
    } else if path == hero_styles::ABILITIES_STYLE {
        Some(SharedKind::AbilityStyle)
    } else if path == LOGO_STYLE {
        Some(SharedKind::NameStyle)
    } else if path == ROSTER_STYLE {
        Some(SharedKind::RosterStyle)
    } else {
        None
    }
}
/// Whether a package path is one of the shared files.
pub fn is_shared(path: &str) -> bool {
    kind_of(path).is_some()
}
/// The kinds of shared file among `paths` (each once, in order).
fn kinds_held<'a>(paths: impl IntoIterator<Item = &'a String>) -> Vec<SharedKind> {
    let mut kinds: Vec<SharedKind> = paths.into_iter().filter_map(|p| kind_of(p)).collect();
    kinds.sort();
    kinds.dedup();
    kinds
}
/// Whether a package with these paths is the app's shared package: the marker
/// and nothing but the marker and shared files.
pub fn is_own<'a>(paths: impl IntoIterator<Item = &'a str>) -> bool {
    let mut marker = false;
    for path in paths {
        let path = casefold(path);
        if path == MARKER {
            marker = true;
        } else if !is_shared(&path) {
            return false;
        }
    }
    marker
}
/// Whether a name is a package's: one ending `.vpk` (`Some(false)`), or one
/// switched off in a mod manager by a word after it (`<name>.vpk.disabled`,
/// `.off`, `.bak`, …; `Some(true)`). The app's private names are none. A
/// `_NNN.vpk` is a chunk of a `_dir.vpk`, not a package.
pub(crate) fn package_name(name: &str) -> Option<bool> {
    if name.starts_with(CHECK_PREFIX) || name.starts_with(PUBLISH_PREFIX) {
        return None;
    }
    let name = casefold(name);
    let (stem, after) = match name.strip_suffix(".vpk") {
        Some(stem) => (stem, false),
        None => {
            let (stem, word) = name.rsplit_once(".vpk.")?;
            if word.is_empty() || word.contains('.') {
                return None;
            }
            (stem, true)
        }
    };
    let chunk = stem.rsplit_once('_').is_some_and(|(_, tail)| tail.len() == 3 && tail.bytes().all(|b| b.is_ascii_digit()));
    (!chunk).then_some(after)
}
/// The paths of a package, read from its directory only (the file is closed again).
pub(crate) fn package_paths(path: &Path) -> Option<Vec<String>> {
    let vpk = deadlock_vpk::Vpk::open(path).ok()?;
    Some(vpk.entries.values().map(|e| e.path.clone()).collect())
}
fn holds_own(path: &Path) -> bool {
    package_paths(path).is_some_and(|p| is_own(p.iter().map(String::as_str)))
}
/// Which of the app's own files a delete or replace may touch, and the words
/// its refusals use: the shared package for hero tags ([`TAGS`]) or the items
/// file (`items_package::OWNER`). Neither is ever the other's own.
pub(crate) struct Owner {
    /// Whether the package at a path is this own file (its marker inside, nothing else but its files).
    pub owns: fn(&Path) -> bool,
    pub not_ours: &'static str,
    pub in_use: &'static str,
}
/// The shared package for hero tags.
pub(crate) const TAGS: Owner = Owner { owns: holds_own, not_ours: NOT_OURS, in_use: IN_USE };
/// Whether the package at a path is one of the app's own files, of any kind.
fn holds_any_own(path: &Path) -> bool {
    package_paths(path).is_some_and(|p| {
        is_own(p.iter().map(String::as_str)) || crate::items_package::is_own(p.iter().map(String::as_str)) || crate::map_package::is_own(p.iter().map(String::as_str))
    })
}
/// Whether the game loads a file under this path's name (exactly `pakNN_dir.vpk`).
pub(crate) fn is_loaded(path: &Path) -> bool {
    path.file_name().and_then(|n| loaded_slot(&n.to_string_lossy())).is_some()
}
/// What the addons folder holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Every name but the app's own LOADED packages (switched-off copies of
    /// the app's package are here too, as they take their numbers): the list
    /// for [`choose_slot`].
    pub files: Vec<AddonFile>,
    /// The app's own packages, loaded or switched off.
    pub own: Vec<PathBuf>,
    pub repairs: Repairs,
}
/// A file under a private name that could not go back to its name (the name
/// is taken now): it stays where it is, and the page can say where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stranded {
    pub private: PathBuf,
    pub original: PathBuf,
}
/// What the scan put back from a stopped run, and what it could not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Repairs {
    /// Files put back under their names.
    pub restored: Vec<PathBuf>,
    pub stranded: Vec<Stranded>,
}
/// Puts back the files a stopped run left under a private name ([`claim`]):
/// each goes back to the name it carries, never over another file. A
/// leftover copy of one of the app's own files (the shared package or the
/// items file) whose name is taken is a stale copy and is deleted; any other
/// leftover whose name is taken stays and is named. A leftover publish copy
/// (always the app's own) is deleted.
pub(crate) fn repair(addons: &Path) -> Result<Repairs> {
    let mut repairs = Repairs::default();
    for entry in fs::read_dir(addons).map_err(|e| CoreError::io(format!("List {}", addons.display()), e))? {
        let entry = entry.map_err(|e| CoreError::io(format!("List {}", addons.display()), e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let private = entry.path();
        if name.starts_with(PUBLISH_PREFIX) && name.ends_with(".tmp") && private.is_file() {
            let _ = fs::remove_file(&private);
            continue;
        }
        let Some(original) = original_name(&name) else { continue };
        if !private.is_file() {
            continue;
        }
        let original = addons.join(original);
        if rename_noclobber(&private, &original).is_ok() {
            repairs.restored.push(original);
        } else if original.exists() && holds_any_own(&private) {
            let _ = fs::remove_file(&private);
        } else {
            repairs.stranded.push(Stranded { private, original });
        }
    }
    Ok(repairs)
}
/// Reads the addons folder: first puts back what a stopped run left under a
/// private name ([`Scan::repairs`]), then names, then each package's
/// directory (no file content).
pub fn scan(addons: &Path) -> Result<Scan> {
    let repairs = repair(addons)?;
    Ok(Scan { repairs, ..look(addons)? })
}
/// Reads the addons folder like [`scan`] but changes nothing: a leftover
/// under a private name stays where it is (it is listed as a file; see
/// [`leftovers`]). For a check that must not touch the folder.
pub fn look(addons: &Path) -> Result<Scan> {
    let mut scan = Scan::default();
    for entry in fs::read_dir(addons).map_err(|e| CoreError::io(format!("List {}", addons.display()), e))? {
        let entry = entry.map_err(|e| CoreError::io(format!("List {}", addons.display()), e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let (holds, unreadable) = if let Some(after) = package_name(&name).filter(|_| path.is_file()) {
            match package_paths(&path) {
                Some(paths) if is_own(paths.iter().map(String::as_str)) => {
                    // A switched-off copy still takes its number (it may be switched on again).
                    let loaded = is_loaded(&path);
                    scan.own.push(path);
                    if loaded {
                        continue;
                    }
                    (vec![], false)
                }
                // A name switched off after `.vpk` counts only when it is the
                // app's own (its marker inside); any other such file only takes its number.
                _ if after => (vec![], false),
                Some(paths) => (kinds_held(&paths), false),
                None => (vec![], true),
            }
        } else {
            (vec![], false)
        };
        scan.files.push(AddonFile { name, holds, unreadable });
    }
    scan.files.sort_by_key(|f| casefold(&f.name));
    scan.own.sort();
    Ok(scan)
}
/// The app's own packages in the addons folder, under any name.
pub fn find_own(addons: &Path) -> Result<Vec<PathBuf>> {
    Ok(scan(addons)?.own)
}

/// One language file of the game's text the package was made from, or (with
/// `crc32`) one of the game's stylesheets in its `pak01_dir.vpk`: its package
/// path, size and CRC-32 as the archive's directory gives them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseDigest {
    pub name: String,
    pub size: u64,
    /// Modified time, nanoseconds since 1970 (0 when unknown).
    pub modified: u128,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crc32: Option<u32>,
}
pub(crate) fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// A file's size and digest as [`Written`] keeps them (`None`: it cannot be read).
pub fn file_digest(path: &Path) -> Option<(u64, String)> {
    let raw = fs::read(path).ok()?;
    Some((raw.len() as u64, sha(&raw)))
}
/// The digests of the game's heroes text beside `archive` (the game's `pak01_dir.vpk`).
pub fn base_digests(archive: &Path) -> Result<Vec<BaseDigest>> {
    let folder = hero_tags::folder(archive);
    hero_tags::folder_stamp(archive)
        .into_iter()
        .map(|(name, size, modified)| {
            let raw = fs::read(folder.join(&name)).map_err(|e| CoreError::io(format!("Read {name}"), e))?;
            Ok(BaseDigest { name, size, modified, sha256: sha(&raw), crc32: None })
        })
        .collect()
}
/// A game stylesheet's digest from the archive's directory: its path, size and CRC-32.
fn style_digest(vpk: &deadlock_vpk::Vpk, path: &str) -> Option<BaseDigest> {
    let entry = vpk.entries.get(path)?;
    let size = u64::from(entry.length) + entry.preload.len() as u64;
    Some(BaseDigest { name: path.to_owned(), size, modified: 0, sha256: String::new(), crc32: Some(entry.crc) })
}
/// Whether the files a render read are the ones the digests describe
/// (`BASE_MOVED` when the game's text changed in between).
pub fn base_matches(base: &[BaseDigest], receipt: &TagsReceipt) -> Result<()> {
    for file in &receipt.files {
        let file_name = file.path.strip_prefix(hero_tags::PACKAGE_FOLDER).unwrap_or(&file.path);
        if !base.iter().any(|b| casefold(&b.name) == casefold(file_name) && b.sha256 == file.game_sha256) {
            return Err(invalid(BASE_MOVED));
        }
    }
    Ok(())
}
/// Whether the game's heroes text beside `archive` differs from the one the
/// package was made from: a file added or gone, or other bytes (size and time
/// first, then the digest).
pub fn stale(archive: &Path, base: &[BaseDigest]) -> bool {
    let (styles, text): (Vec<&BaseDigest>, Vec<&BaseDigest>) = base.iter().partition(|b| b.crc32.is_some());
    if !styles.is_empty() {
        // The stylesheets by the archive's directory (no file content read).
        let Ok(vpk) = deadlock_vpk::Vpk::open(archive) else { return true };
        if styles.iter().any(|was| style_digest(&vpk, &was.name).as_ref() != Some(*was)) {
            return true;
        }
    }
    if text.is_empty() {
        // A package of colours only was made from no hero text.
        return false;
    }
    let now = hero_tags::folder_stamp(archive);
    if now.len() != text.len() {
        return true;
    }
    let folder = hero_tags::folder(archive);
    now.iter().zip(text).any(|((name, size, modified), was)| {
        if casefold(name) != casefold(&was.name) {
            return true;
        }
        if *size == was.size && *modified == was.modified {
            return false;
        }
        fs::read(folder.join(name)).map(|raw| sha(&raw) != was.sha256).unwrap_or(true)
    })
}

/// A hero left out of the package: a key its rows use is not in the game's
/// English text now (the other heroes are written).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dropped {
    pub keys: [String; 3],
    pub reason: String,
}
/// A package written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
    /// The package's paths (the marker included).
    pub entries: Vec<String>,
    /// The game text it was made from.
    pub base: Vec<BaseDigest>,
    /// The app's other packages removed.
    pub removed: Vec<PathBuf>,
    /// The app's other packages that could not be removed (held open, for
    /// example): still in the folder; the new package is in place all the same.
    pub left: Vec<PathBuf>,
    /// Copies of the app's package under names the game does not load
    /// (switched off in a mod manager): never deleted or replaced.
    pub switched_off: Vec<PathBuf>,
    /// What the scan put back from a stopped run, and the files under a private
    /// name that could not go back to their names (also from this run).
    pub repairs: Repairs,
    pub dropped: Vec<Dropped>,
    pub receipt: TagsReceipt,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Written(Written),
    /// No values that can show: the app's loaded packages were removed (`left`:
    /// those that could not be; `switched_off` and `repairs` as in
    /// [`Written`]; `dropped`: heroes left out).
    Deleted { removed: Vec<PathBuf>, left: Vec<PathBuf>, switched_off: Vec<PathBuf>, repairs: Repairs, dropped: Vec<Dropped> },
    /// The app's package is only under names the game does not load (switched
    /// off in a mod manager): nothing was removed or written.
    SwitchedOff { files: Vec<PathBuf>, repairs: Repairs },
}

/// The private name of a published copy before it is renamed into place.
const PUBLISH_PREFIX: &str = ".dmb-publish-";
/// The private name of a file being checked: `.dmb-check-<id>--<its name>.tmp`,
/// so a stopped run's leftover can go back to its name ([`scan`]).
const CHECK_PREFIX: &str = ".dmb-check-";
/// A private name in `folder` for a published copy (the game loads no such
/// name, and no scan takes it for a package).
fn publish_name(folder: &Path) -> PathBuf {
    folder.join(format!("{PUBLISH_PREFIX}{}.tmp", uuid::Uuid::new_v4().simple()))
}
/// The private name for checking the file `original` (its name kept in it).
fn check_name(folder: &Path, original: &str) -> PathBuf {
    folder.join(format!("{CHECK_PREFIX}{}--{original}.tmp", uuid::Uuid::new_v4().simple()))
}
/// The name a private check name carries, if it is one.
fn original_name(private: &str) -> Option<&str> {
    let rest = private.strip_prefix(CHECK_PREFIX)?.strip_suffix(".tmp")?;
    let (id, original) = rest.split_once("--")?;
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) && !original.is_empty() && !original.contains(['/', '\\'])).then_some(original)
}
/// Renames without replacing anything at `to`; on failure `from` stays.
fn rename_noclobber(from: &Path, to: &Path) -> std::io::Result<()> {
    match tempfile::TempPath::try_from_path(from)?.persist_noclobber(to) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = error.path.keep();
            Err(error.error)
        }
    }
}
enum Claim {
    /// The app's own, now under this private name.
    Own(PathBuf),
    NotOwn,
    Gone,
    /// The file could not be moved (held open, for example): still under its name.
    Unmoved,
    /// Moved, found not to be the app's after all, and its name was taken
    /// before it could go back: it stays under the private name.
    Stranded(Stranded),
}
/// Checks `path` and, only when it is the app's, moves it to a private name
/// (one atomic rename, the name kept in it) and checks it again there: the
/// contents checked are the contents later deleted or replaced. A file that
/// turns out not to be the app's goes back to its name, never over another
/// file; when it cannot, it is named ([`Claim::Stranded`]) and the next scan
/// tries again.
fn claim(addons: &Path, path: &Path, owner: &Owner) -> Claim {
    let holds_own = owner.owns;
    if !path.exists() {
        return Claim::Gone;
    }
    if !holds_own(path) {
        return Claim::NotOwn;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let private = check_name(addons, &name);
    match fs::rename(path, &private) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Claim::Gone,
        Err(_) => return Claim::Unmoved,
    }
    if holds_own(&private) {
        return Claim::Own(private);
    }
    match rename_noclobber(&private, path) {
        Ok(()) => Claim::NotOwn,
        Err(_) => Claim::Stranded(Stranded { private, original: path.to_owned() }),
    }
}
/// What happened to a file the scan found to be the app's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removal {
    Removed,
    /// Not there any more.
    Gone,
    /// Another file is there now: left alone.
    NotOwn,
    /// It could not be moved or deleted (held open, for example): still under its name.
    Left,
    /// It is under a private name and could not go back to its name (taken now).
    Stranded(Stranded),
}
/// Deletes `path` only if it is the app's own package NOW (see [`claim`]).
pub fn remove_if_own(addons: &Path, path: &Path) -> Result<Removal> {
    remove_if(addons, path, &TAGS)
}
/// [`remove_if_own`] for the own file `owner` names.
pub(crate) fn remove_if(addons: &Path, path: &Path, owner: &Owner) -> Result<Removal> {
    Ok(match claim(addons, path, owner) {
        Claim::Own(private) => match fs::remove_file(&private) {
            Ok(()) => Removal::Removed,
            Err(_) => match rename_noclobber(&private, path) {
                Ok(()) => Removal::Left,
                Err(_) => Removal::Stranded(Stranded { private, original: path.to_owned() }),
            },
        },
        Claim::NotOwn => Removal::NotOwn,
        Claim::Gone => Removal::Gone,
        Claim::Unmoved => Removal::Left,
        Claim::Stranded(stranded) => Removal::Stranded(stranded),
    })
}
/// Removes the app's packages, each checked again; never fails: what could
/// not go is in `left`, what could not go back to its name in `stranded`.
fn remove_all(addons: &Path, own: &[PathBuf], left: &mut Vec<PathBuf>, stranded: &mut Vec<Stranded>) -> Vec<PathBuf> {
    remove_all_of(addons, own, left, stranded, &TAGS)
}
/// [`remove_all`] for the own file `owner` names.
pub(crate) fn remove_all_of(addons: &Path, own: &[PathBuf], left: &mut Vec<PathBuf>, stranded: &mut Vec<Stranded>, owner: &Owner) -> Vec<PathBuf> {
    let mut removed = vec![];
    for path in own {
        match remove_if(addons, path, owner) {
            Ok(Removal::Removed) => removed.push(path.clone()),
            Ok(Removal::Left) | Err(_) => left.push(path.clone()),
            Ok(Removal::Stranded(s)) => stranded.push(s),
            Ok(Removal::Gone | Removal::NotOwn) => {}
        }
    }
    removed
}
/// Puts the verified package `pending` at `target` in `addons`: copied to a
/// private name there and checked, then renamed into place WITHOUT replacing
/// anything. With `was_own` (the scan found the app's package at `target`)
/// that file is first claimed and checked again; a file that is no longer the
/// app's is never replaced (`NOT_OURS`). Returns the copy's SHA-256.
pub fn publish(addons: &Path, pending: &Path, target: &Path, was_own: bool, cancel: &CancellationToken) -> Result<String> {
    publish_as(addons, pending, target, was_own, cancel, &TAGS)
}
/// [`publish`] for the own file `owner` names.
pub(crate) fn publish_as(addons: &Path, pending: &Path, target: &Path, was_own: bool, cancel: &CancellationToken, owner: &Owner) -> Result<String> {
    deadlock_vpk::check_unlinked_path(target, true).map_err(vpk_error)?;
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let not_ours = || invalid(format!("{}: {name}.", owner.not_ours));
    let staged = publish_name(addons);
    let sha256 = match safety::copy_verified(pending, &staged, cancel) {
        Ok(sha) => sha,
        Err(error) => {
            let _ = fs::remove_file(&staged);
            return Err(error);
        }
    };
    let staged = match tempfile::TempPath::try_from_path(&staged) {
        Ok(path) => path,
        Err(error) => {
            let _ = fs::remove_file(&staged);
            return Err(CoreError::io("Hold the shared package's private copy", error));
        }
    };
    let old = if was_own {
        match claim(addons, target, owner) {
            Claim::Own(private) => Some(private),
            Claim::Gone => None,
            Claim::NotOwn => return Err(not_ours()),
            Claim::Unmoved => return Err(invalid(format!("{}: {name}.", owner.in_use))),
            Claim::Stranded(s) => return Err(invalid(format!("{}: {name} (it is now {}).", owner.not_ours, s.private.display()))),
        }
    } else {
        None
    };
    if let Err(error) = staged.persist_noclobber(target) {
        // `error.path` is dropped here: the private copy is deleted.
        let exists = error.error.kind() == std::io::ErrorKind::AlreadyExists || target.exists();
        if let Some(old) = &old {
            // The app's old package goes back; when its name is taken it stays
            // under its private name, which the next scan puts back or tidies.
            let _ = rename_noclobber(old, target);
        }
        return Err(if exists { not_ours() } else { CoreError::io(format!("Publish {}", target.display()), error.error) });
    }
    if let Some(old) = old {
        // The app's old package, now under a private name: the next scan tidies it if this fails.
        let _ = fs::remove_file(old);
    }
    Ok(sha256)
}
/// Opens a package once and checks it holds exactly `outputs`, byte for byte.
pub(crate) fn read_back(path: &Path, outputs: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let wrong = || invalid(format!("{NOT_READ_BACK}: {}.", path.display()));
    let vpk = deadlock_vpk::Vpk::open(path).map_err(|_| wrong())?;
    if vpk.entries.len() != outputs.len() {
        return Err(wrong());
    }
    for (relative, bytes) in outputs {
        if vpk.read(relative).map_err(|_| wrong())? != *bytes {
            return Err(wrong());
        }
    }
    Ok(())
}
/// The heroes whose keys the English text holds, and the ones left out.
fn split_heroes(folder: &Path, heroes: &[([String; 3], Vec<HeroTagRow>)]) -> Result<(Vec<([String; 3], Vec<HeroTagRow>)>, Vec<Dropped>)> {
    let english = hero_tags::english(folder)?;
    let (mut kept, mut dropped) = (vec![], vec![]);
    for (keys, rows) in heroes {
        let missing = rows.iter().filter_map(|row| keys.get(usize::from(row.slot).checked_sub(1)?)).find(|key| english.raw(&casefold(key)).is_none());
        match missing {
            Some(key) => dropped.push(Dropped { keys: keys.clone(), reason: format!("{}: {key}.", hero_tags::TAG_MISSING) }),
            None => kept.push((keys.clone(), rows.clone())),
        }
    }
    Ok((kept, dropped))
}

/// Writes the app's shared package as `addons/pakNN_dir.vpk` (`slot`, see
/// [`choose_slot`]) from the game's heroes text beside `archive` (the game's
/// own `pak01_dir.vpk`, never a kept copy) and its stylesheets inside it, and the
/// merged `heroes` and `colors` ([`Merged`]). In order:
/// * the scan first puts back what a stopped run left under a private name
///   (`repairs` in every outcome);
/// * a copy of the app's package under a name the game does not load
///   (switched off in a mod manager) is NEVER deleted or replaced, and is
///   listed; when only such copies exist nothing is done
///   ([`Outcome::SwitchedOff`]);
/// * no values (or only heroes left out, [`Dropped`]): the app's loaded
///   packages are removed, whatever `slot` is ([`Outcome::Deleted`]);
/// * a slot outside 02 to 99, taken by any other file (a switched-off copy
///   included), or not below the lowest loaded holder of a shared file the
///   package carries: refused;
/// * else the package is staged and packed in a private folder under `work`,
///   read back, put in place without replacing anything that is not the app's
///   ([`publish`]) and read back again; then the app's other loaded packages
///   are removed, each checked again. From then on nothing fails the write:
///   what could not be removed is in [`Written::left`], what could not go
///   back to its name in `repairs.stranded`.
///
/// Writes only in `addons` and `work`.
pub fn write(
    addons: &Path,
    slot: u8,
    archive: &Path,
    heroes: &[([String; 3], Vec<HeroTagRow>)],
    colors: &[(String, HeroColors)],
    work: &Path,
    cancel: &CancellationToken,
) -> Result<Outcome> {
    write_with(addons, slot, archive, heroes, colors, &[], work, cancel)
}
/// [`write`] with the merged name areas `areas` too (per hero class).
#[allow(clippy::too_many_arguments)]
pub fn write_with(
    addons: &Path,
    slot: u8,
    archive: &Path,
    heroes: &[([String; 3], Vec<HeroTagRow>)],
    colors: &[(String, HeroColors)],
    areas: &[(String, NameArea)],
    work: &Path,
    cancel: &CancellationToken,
) -> Result<Outcome> {
    cancel.check()?;
    let found = scan(addons)?;
    let mut repairs = found.repairs.clone();
    let (loaded, switched_off): (Vec<PathBuf>, Vec<PathBuf>) = found.own.iter().cloned().partition(|p| is_loaded(p));
    if loaded.is_empty() && !switched_off.is_empty() {
        return Ok(Outcome::SwitchedOff { files: switched_off, repairs });
    }
    let folder = hero_tags::folder(archive);
    let (heroes, dropped) = if heroes.iter().all(|(_, rows)| rows.is_empty()) { (vec![], vec![]) } else { split_heroes(&folder, heroes)? };
    let colors: Vec<(String, HeroColors)> = colors.iter().filter(|(_, c)| !c.is_empty()).cloned().collect();
    let areas: Vec<(String, NameArea)> = areas.iter().filter(|(_, a)| !a.is_empty()).cloned().collect();
    let mut kinds = kinds_of(&heroes, &colors);
    kinds.extend(area_kinds(&areas));
    let mut left = vec![];
    // Removing needs no number: it never depends on the one given.
    if kinds.is_empty() {
        let removed = remove_all(addons, &loaded, &mut left, &mut repairs.stranded);
        return Ok(Outcome::Deleted { removed, left, switched_off, repairs, dropped });
    }
    if !(FIRST_SLOT..=LAST_SLOT).contains(&slot) {
        return Err(invalid(SLOT_RANGE));
    }
    if let Some(off) = switched_off.iter().find(|p| p.file_name().and_then(|n| slot_of(&n.to_string_lossy())) == Some(slot)) {
        return Err(invalid(format!("{OFF_HERE}: {}.", off.file_name().unwrap_or_default().to_string_lossy())));
    }
    if let Some(other) = found.files.iter().find(|f| slot_of(&f.name) == Some(slot)) {
        return Err(invalid(format!("{NOT_OURS}: {}.", other.name)));
    }
    if let Some((limit, holder)) = lowest_holder(&found.files, &kinds) {
        if slot >= limit {
            return Err(below(holder, &kinds));
        }
    }
    let name = slot_name(slot);
    let existing = loaded.iter().find(|p| p.file_name().is_some_and(|n| casefold(&n.to_string_lossy()) == name)).cloned();
    let target = existing.clone().unwrap_or_else(|| addons.join(&name));
    let mut outputs = BTreeMap::new();
    let (mut base, mut receipt) = (vec![], TagsReceipt::default());
    // The hero text only for tag words (a package of colours reads none of it).
    if kinds.contains(&SharedKind::HeroText) {
        base = base_digests(archive)?;
        let rendered = hero_tags::render_many(&folder, &heroes)?;
        if let Some(reason) = &rendered.receipt.unknown {
            return Err(invalid(reason.clone()));
        }
        base_matches(&base, &rendered.receipt)?;
        outputs = rendered.outputs;
        receipt = rendered.receipt;
    }
    for (digest, bytes) in restyled(archive, &colors, &areas)? {
        outputs.insert(digest.name.clone(), bytes);
        base.push(digest);
    }
    if outputs.is_empty() {
        let removed = remove_all(addons, &loaded, &mut left, &mut repairs.stranded);
        return Ok(Outcome::Deleted { removed, left, switched_off, repairs, dropped });
    }
    outputs.insert(MARKER.to_owned(), MARKER_TEXT.as_bytes().to_vec());
    fs::create_dir_all(work).map_err(|e| CoreError::io(format!("Create {}", work.display()), e))?;
    let private = tempfile::Builder::new()
        .prefix(".shared-package-")
        .tempdir_in(work)
        .map_err(|e| CoreError::io("Create the shared package's private folder", e))?;
    let root = private.path().join("stage");
    fs::create_dir_all(&root).map_err(|e| CoreError::io("Create the shared package's stage", e))?;
    for (relative, bytes) in &outputs {
        safety::atomic_write(&safety::inside(&root, relative)?, bytes)?;
    }
    let pending = private.path().join("package.vpk");
    let mut check = || cancel.check().map_err(|_| deadlock_vpk::Error::Cancelled);
    deadlock_vpk::write_vpk(&root, &outputs.keys().cloned().collect::<Vec<_>>(), &pending, None, 2, &mut check).map_err(vpk_error)?;
    read_back(&pending, &outputs)?;
    cancel.check()?;
    let sha256 = publish(addons, &pending, &target, existing.is_some(), cancel)?;
    read_back(&target, &outputs)?;
    let size = fs::metadata(&target).map_err(|e| CoreError::io(format!("Read {}", target.display()), e))?.len();
    // From here the new package is in place: nothing below fails the write.
    let others: Vec<PathBuf> = loaded.into_iter().filter(|p| *p != target).collect();
    let removed = remove_all(addons, &others, &mut left, &mut repairs.stranded);
    Ok(Outcome::Written(Written { path: target, size, sha256, entries: outputs.into_keys().collect(), base, removed, left, switched_off, repairs, dropped, receipt }))
}
/// The game's stylesheets in `archive` (its `pak01_dir.vpk`, opened for this
/// call only) with `colors` written in, each with its digest: only those the
/// colours change, none (and nothing opened) without colours. A stylesheet
/// whose entry in the archive's directory moved while it was read: `STYLES_MOVED`.
fn restyled(archive: &Path, colors: &[(String, HeroColors)], areas: &[(String, NameArea)]) -> Result<Vec<(BaseDigest, Vec<u8>)>> {
    let mut wanted = kinds_of(&[], colors);
    wanted.extend(area_kinds(areas));
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let vpk = deadlock_vpk::Vpk::open(archive).map_err(vpk_error)?;
    let mut out = vec![];
    let files = [(SharedKind::TagStyle, hero_styles::TAGS_STYLE), (SharedKind::AbilityStyle, hero_styles::ABILITIES_STYLE), (SharedKind::NameStyle, LOGO_STYLE), (SharedKind::RosterStyle, ROSTER_STYLE)];
    for (kind, path) in files {
        if !wanted.contains(&kind) {
            continue;
        }
        let form = if matches!(kind, SharedKind::NameStyle | SharedKind::RosterStyle) { name_area::STYLE_FORM } else { hero_styles::STYLE_FORM };
        let digest = style_digest(&vpk, path).ok_or_else(|| invalid(form))?;
        let raw = vpk.read(path).map_err(vpk_error)?;
        let written = match kind {
            SharedKind::TagStyle => hero_styles::restyle_tags(&raw, colors, TAG_PATTERN)?,
            SharedKind::AbilityStyle => hero_styles::restyle_abilities(&raw, colors)?,
            SharedKind::NameStyle => name_area::restyle_logo(&raw, areas)?,
            _ => name_area::restyle_roster(&raw, areas)?,
        };
        if written != raw {
            out.push((digest, written));
        }
    }
    let digests: Vec<BaseDigest> = out.iter().map(|(digest, _)| digest.clone()).collect();
    styles_unmoved(archive, &digests)?;
    Ok(out)
}
/// The check `write` makes after reading the game's stylesheets: each of
/// `read` (stylesheet digests) is still what the archive's directory says now;
/// else `STYLES_MOVED`.
pub fn styles_unmoved(archive: &Path, read: &[BaseDigest]) -> Result<()> {
    let again = deadlock_vpk::Vpk::open(archive).map_err(vpk_error)?;
    if read.iter().any(|digest| style_digest(&again, &digest.name).as_ref() != Some(digest)) {
        return Err(invalid(STYLES_MOVED));
    }
    Ok(())
}


/// The one lock around every [`scan`], [`find_own`] and [`write`] of a
/// process: a scan changes the folder now (it puts back leftovers), so two
/// at once could undo each other. Take it once, around the whole reconcile.
pub fn lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A loaded file of the addons folder as the reconcile sees it: its content
/// identity, its English heroes text when it holds one (for mods that carry
/// the whole text) and the hero models it holds (without `_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonSource {
    pub name: String,
    pub identity: String,
    pub english: Option<Vec<u8>>,
    pub models: Vec<String>,
}
/// The English heroes text file's package path.
fn english_path() -> String {
    format!("{}{}{}.txt", hero_tags::PACKAGE_FOLDER, hero_tags::PREFIX, hero_tags::ENGLISH)
}
/// What the reconcile could not read: it then changes nothing in the addons folder.
pub const LEFT_AS_IS: &str = "could not be read, so the app's shared package was left as it is";
/// The line's sentence naming loaded files whose hero text the app's package now hides.
pub const HIDDEN: &str = "The game shows only one package's hero text, and the app's package now comes before the hero text of";
fn doubt(what: impl std::fmt::Display) -> CoreError {
    invalid(format!("{what} {LEFT_AS_IS}."))
}
/// The files of `files` (a [`scan`]'s list) the game loads, each opened once.
/// Renamed files (not loaded) are left out: their values do not count. A
/// loaded file that cannot be read is an error ([`LEFT_AS_IS`]): what it
/// brings is not known.
pub fn sources(addons: &Path, files: &[AddonFile]) -> Result<Vec<AddonSource>> {
    let english = english_path();
    let mut out = vec![];
    for f in files.iter().filter(|f| loaded_slot(&f.name).is_some()) {
        let unread = || doubt(format!("{} in the addons folder", f.name));
        let vpk = deadlock_vpk::Vpk::open(addons.join(&f.name)).map_err(|_| unread())?;
        let identity = deadlock_components::vpk_contents::identity(vpk.entries.values());
        let text = match vpk.entries.contains_key(&casefold(&english)) {
            true => Some(vpk.read(&english).map_err(|_| unread())?),
            false => None,
        };
        let models = vpk
            .entries
            .keys()
            .filter(|k| k.starts_with("models/heroes") && k.ends_with(".vmdl_c"))
            .map(|k| k.strip_suffix("_c").unwrap_or(k).to_owned())
            .collect();
        out.push(AddonSource { name: f.name.clone(), identity, english: text, models });
    }
    Ok(out)
}
/// The tags a mod that carries the whole heroes text sets for the hero with
/// `keys`: each of the hero's tags whose text differs from the game's English
/// text now. Nothing when either text cannot be read.
pub fn read_back_tags(game: &[u8], installed: &[u8], keys: &[String; 3]) -> Vec<HeroTagRow> {
    use deadlock_components::item_names::NamesFile;
    let (Ok(game), Ok(installed)) = (NamesFile::read(game), NamesFile::read(installed)) else { return vec![] };
    let mut rows = vec![];
    for (index, key) in keys.iter().enumerate() {
        let key = casefold(key);
        let Some(text) = installed.raw(&key) else { continue };
        if game.raw(&key) != Some(text) && !text.is_empty() {
            rows.push(HeroTagRow { slot: index as u8 + 1, enabled: true, text: text.to_owned() });
        }
    }
    rows
}

/// What an install is about to put into the addons folder: the frozen
/// package's content identity and the tag values it brings (several heroes
/// for a bundle). Given to the hook set with [`with_before_copy`].
pub struct InstallValues<'a> {
    pub project: &'a deadlock_project::Project,
    pub identity: &'a str,
    pub heroes: &'a [HeroValues],
}
/// Called by every install after its checks and BEFORE the copy into the
/// addons folder; an error stops the install with the folder untouched.
pub type BeforeCopy = dyn Fn(&InstallValues) -> Result<()>;
thread_local! {
    static BEFORE_COPY: std::cell::RefCell<Option<std::rc::Rc<BeforeCopy>>> = const { std::cell::RefCell::new(None) };
}
/// Runs `work` with `hook` called before every install's copy (on this
/// thread); without a hook an install calls nothing.
pub fn with_before_copy<T>(hook: std::rc::Rc<BeforeCopy>, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<std::rc::Rc<BeforeCopy>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            BEFORE_COPY.with(|slot| *slot.borrow_mut() = previous);
        }
    }
    let _restore = Restore(BEFORE_COPY.with(|slot| slot.borrow_mut().replace(hook)));
    work()
}
/// The install's call of the hook (none set: nothing).
pub fn before_copy(project: &deadlock_project::Project, identity: &str, heroes: &[HeroValues]) -> Result<()> {
    let hook = BEFORE_COPY.with(|slot| slot.borrow().clone());
    match hook {
        Some(hook) => hook(&InstallValues { project, identity, heroes }),
        None => Ok(()),
    }
}

/// A project install onto the number of the app's shared package.
pub const SHARED_NUMBER: &str = "This number is taken by the app's shared package for hero tags: choose another number for this mod.";
/// Whether `path` is a package of the app's own (its marker inside).
pub fn holds_own_package(path: &Path) -> bool {
    path.is_file() && holds_own(path)
}
/// A loaded mod of the app built before the shared package, which carries the
/// whole heroes text: what its install record names, when it was installed,
/// and the model of the hero the record names (when it names one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldMod {
    pub source: String,
    pub recorded: u64,
    pub model: Option<String>,
}
/// What one reconcile did: the outcome, the winners of the merge, the
/// sources whose tags were read back from their own heroes text, and the
/// loaded files whose hero text the app's package now hides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciled {
    pub outcome: Outcome,
    pub winners: Vec<Winner>,
    pub read_back: Vec<String>,
    pub hidden: Vec<String>,
}
fn repairs_of(outcome: &mut Outcome) -> &mut Repairs {
    match outcome {
        Outcome::Written(written) => &mut written.repairs,
        Outcome::Deleted { repairs, .. } | Outcome::SwitchedOff { repairs, .. } => repairs,
    }
}
/// The values the loaded mods bring, from what can be known for certain.
/// Read only: nothing in the addons folder changes.
pub struct Planned {
    pub entries: Vec<ValuesEntry>,
    pub read_back: Vec<String>,
    /// Loaded files that carry a shared file and gave no values (see [`hiding`]).
    pub holders: Vec<String>,
    /// The loaded files whose tags were read back (built by an older version):
    /// each file's name and the source and time of its entry in `entries`.
    pub older: Vec<(String, String, u64)>,
}
/// The start of the reason after [`NO_SLOT_BELOW`] and a file's name when that
/// file is a mod of the app built by an older version.
pub const OLDER_IN_FRONT: &str = "a mod built by an earlier version of the app that carries the game's hero text itself, so the app's tags would not show";
/// The reason the package has no place when an older mod of the app (`name`,
/// built from `source`) stands in front with no number below it.
pub fn older_in_the_way(name: &str, source: &str) -> String {
    format!("{NO_SLOT_BELOW} {name}, {OLDER_IN_FRONT}. Build {source} again and install it over {name}: a build of this version leaves the hero text to the app's shared package.")
}
/// Of the loaded files `planned` read back, the lowest-numbered file holding one
/// of the shared files of `kinds` when it is the lowest of ALL such files (it is
/// then the one whose hero text the game shows, as long as no package of the app
/// is in front of it): its name, source and time.
pub fn older_in_front<'a>(files: &[AddonFile], kinds: &[SharedKind], planned: &'a Planned) -> Option<&'a (String, String, u64)> {
    let (_, holder) = lowest_holder(files, kinds)?;
    planned.older.iter().find(|(name, _, _)| *name == holder.name)
}
/// Whether every merged value comes from the one entry with `source` and `recorded`
/// (an older mod's own hero text then already shows exactly them).
pub fn all_from(merged: &Merged, source: &str, recorded: u64) -> bool {
    merged.colors.is_empty() && merged.areas.is_empty() && merged.winners.iter().all(|w| w.source == source && w.recorded == recorded)
}
/// Of `holders` (a [`Planned::holders`]), the files that hold one of the
/// shared files of `kinds` (the ones a package carrying them hides).
pub fn hiding(files: &[AddonFile], holders: Vec<String>, kinds: &[SharedKind]) -> Vec<String> {
    holders.into_iter().filter(|name| files.iter().any(|f| f.name == *name && f.holds_any(kinds))).collect()
}
/// What the loaded files of `files` bring: the values of each file from
/// `values` (by content identity; a renamed or deleted file brings none), or,
/// for a file `old` knows that carries the whole heroes text, the tags of its
/// own hero only (the model its record names, else the one hero model it
/// holds; else none) read back against the game's English text, with the
/// hero's keys from `keys`. Read only. Any doubt is an error
/// ([`LEFT_AS_IS`]): a loaded file, the game's English text or the hero
/// definitions that cannot be read.
pub fn plan(
    addons: &Path,
    archive: &Path,
    files: &[AddonFile],
    values: &std::collections::BTreeMap<String, ValuesEntry>,
    old: &dyn Fn(&AddonSource) -> Option<OldMod>,
    keys: &dyn Fn(&str) -> std::result::Result<[String; 3], &'static str>,
) -> Result<Planned> {
    let mut planned = Planned { entries: vec![], read_back: vec![], holders: vec![], older: vec![] };
    let mut game_english: Option<Vec<u8>> = None;
    let holds = |name: &str| files.iter().any(|f| f.name == name && !f.holds.is_empty());
    for source in sources(addons, files)? {
        if let Some(entry) = values.get(&source.identity) {
            planned.entries.push(entry.clone());
            continue;
        }
        let record = source.english.as_ref().and_then(|_| old(&source));
        let model = record.as_ref().and_then(|r| r.model.clone()).or_else(|| (source.models.len() == 1).then(|| source.models[0].clone()));
        let (Some(text), Some(record), Some(model)) = (&source.english, record, model) else {
            if holds(&source.name) {
                planned.holders.push(source.name);
            }
            continue;
        };
        let hero_keys = match keys(&model) {
            Ok(found) => found,
            Err(reason) if reason == hero_tags::KEYS_NO_DEFINITIONS => return Err(doubt("The game's hero definitions")),
            Err(_) => {
                planned.holders.push(source.name);
                continue;
            }
        };
        if game_english.is_none() {
            let path = hero_tags::folder(archive).join(format!("{}{}.txt", hero_tags::PREFIX, hero_tags::ENGLISH));
            let raw = fs::read(&path).ok().filter(|raw| deadlock_components::item_names::NamesFile::read(raw).is_ok());
            game_english = Some(raw.ok_or_else(|| doubt("The game's English hero text"))?);
        }
        let rows = read_back_tags(game_english.as_deref().unwrap_or_default(), text, &hero_keys);
        if !rows.is_empty() {
            planned.read_back.push(record.source.clone());
            planned.older.push((source.name.clone(), record.source.clone(), record.recorded));
            planned.entries.push(ValuesEntry { source: record.source, recorded: record.recorded, heroes: vec![HeroValues { model, keys: hero_keys, rows, classes: vec![], colors: None, name_area: None }] });
        }
    }
    Ok(planned)
}
/// Brings the addons folder in line with the loaded mods, under [`lock`]:
/// scans (putting back leftovers), [`plan`]s, then scans again, chooses the
/// number and writes or deletes the package right after. A doubt in the plan
/// changes nothing. When a leftover was put back, it runs again (at most
/// three times); the repairs of every run are kept in the outcome.
pub fn reconcile(
    addons: &Path,
    archive: &Path,
    work: &Path,
    values: &std::collections::BTreeMap<String, ValuesEntry>,
    old: &dyn Fn(&AddonSource) -> Option<OldMod>,
    keys: &dyn Fn(&str) -> std::result::Result<[String; 3], &'static str>,
    cancel: &CancellationToken,
) -> Result<Reconciled> {
    let _guard = lock();
    let mut kept = Repairs::default();
    for run in 0..3 {
        cancel.check()?;
        let found = scan(addons)?;
        kept.restored.extend(found.repairs.restored.iter().cloned());
        kept.stranded.extend(found.repairs.stranded.iter().cloned());
        let planned = plan(addons, archive, &found.files, values, old, keys)?;
        let merged = merge_tags(&planned.entries);
        let kinds = merged.kinds();
        // Scan, choose and write back to back (reading the mods above took time).
        let fresh = scan(addons)?;
        kept.restored.extend(fresh.repairs.restored.iter().cloned());
        kept.stranded.extend(fresh.repairs.stranded.iter().cloned());
        if !fresh.repairs.restored.is_empty() && run < 2 {
            continue;
        }
        if fresh.files.iter().any(|f| f.unreadable && loaded_slot(&f.name).is_some()) {
            let name = &fresh.files.iter().find(|f| f.unreadable && loaded_slot(&f.name).is_some()).map(|f| f.name.clone()).unwrap_or_default();
            return Err(doubt(format!("{name} in the addons folder")));
        }
        // No values: the package goes, whatever number is free.
        let mut quiet = false;
        let slot = if kinds.is_empty() {
            FIRST_SLOT
        } else {
            match choose_slot(&fresh.files, &kinds) {
                Ok(slot) => slot,
                // An older mod of the app stands in front with no number below it.
                Err(error) => match older_in_front(&fresh.files, &kinds, &planned) {
                    // It brings every value, and its own hero text shows them: nothing to write.
                    Some((_, source, recorded)) if all_from(&merged, source, *recorded) => {
                        quiet = true;
                        FIRST_SLOT
                    }
                    Some((name, source, _)) => return Err(invalid(older_in_the_way(name, source))),
                    None => return Err(error),
                },
            }
        };
        let (heroes, colors, areas) = if quiet { (&[][..], &[][..], &[][..]) } else { (&merged.heroes[..], &merged.colors[..], &merged.areas[..]) };
        let mut outcome = write_with(addons, slot, archive, heroes, colors, areas, work, cancel)?;
        let repairs = repairs_of(&mut outcome);
        let again = !repairs.restored.is_empty() && run < 2;
        kept.restored.append(&mut repairs.restored);
        kept.stranded.append(&mut repairs.stranded);
        if !again {
            *repairs = std::mem::take(&mut kept);
            let hidden = if matches!(outcome, Outcome::Written(_)) { hiding(&fresh.files, planned.holders, &kinds) } else { vec![] };
            if quiet {
                // The older mod's own text shows its words: nothing was read into a package.
                return Ok(Reconciled { outcome, winners: vec![], read_back: vec![], hidden });
            }
            return Ok(Reconciled { outcome, winners: merged.winners, read_back: planned.read_back, hidden });
        }
    }
    unreachable!("the last run returns")
}
/// The one plain line an install shows about the shared package (`None` when
/// nothing happened).
pub fn summary(done: &Reconciled) -> Option<String> {
    let names = |paths: &[PathBuf]| paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
    let (mut line, repairs, left, dropped) = match &done.outcome {
        Outcome::Written(w) => (
            format!("Hero tags: the app's shared package {} now holds the {} of the installed mods.", w.path.file_name().unwrap_or_default().to_string_lossy(), {
                let words = w.entries.iter().any(|p| kind_of(p) == Some(SharedKind::HeroText));
                let colors = w.entries.iter().any(|p| matches!(kind_of(p), Some(SharedKind::TagStyle | SharedKind::AbilityStyle)));
                let area = w.entries.iter().any(|p| matches!(kind_of(p), Some(SharedKind::NameStyle | SharedKind::RosterStyle)));
                let mut parts = vec![];
                if words {
                    parts.push("tag words");
                }
                if colors {
                    parts.push(if words { "the tag and icon colors" } else { "tag and icon colors" });
                }
                if area {
                    parts.push(if parts.is_empty() { "name area" } else { "the name area" });
                }
                match parts.len() {
                    0 => "tag words".to_owned(),
                    1 => parts[0].to_owned(),
                    2 => format!("{} and {}", parts[0], parts[1]),
                    _ => format!("{}, {} and {}", parts[0], parts[1], parts[2]),
                }
            }),
            &w.repairs,
            &w.left[..],
            &w.dropped[..],
        ),
        Outcome::Deleted { removed, left, repairs, dropped, .. } => {
            let text = if removed.is_empty() { String::new() } else { "Hero tags: no installed mod sets tag words or colors now, so the app's shared package was removed.".to_owned() };
            (text, repairs, &left[..], &dropped[..])
        }
        Outcome::SwitchedOff { repairs, .. } => (
            "Hero tags: the app's shared package is switched off in a mod manager, so the app leaves it alone and the tag words and colors are not applied.".to_owned(),
            repairs,
            &[][..],
            &[][..],
        ),
    };
    let mut more = vec![];
    if !left.is_empty() {
        more.push(format!("An older copy could not be removed because the game holds it ({}): close the game and install again.", names(left)));
    }
    for d in dropped {
        more.push(format!("Left out: {}", d.reason));
    }
    for s in &repairs.stranded {
        more.push(format!("A file could not go back to its name and stays at {} (its name: {}).", s.private.display(), s.original.display()));
    }
    if !done.read_back.is_empty() {
        more.push(format!("Tag words read back from mods built by an older version of the app: {}. Build them again to keep them as they are.", done.read_back.join(", ")));
    }
    if !done.hidden.is_empty() {
        more.push(format!("{} {}.", HIDDEN, done.hidden.join(", ")));
    }
    if line.is_empty() && more.is_empty() {
        return None;
    }
    if line.is_empty() {
        line = "Hero tags:".to_owned();
    }
    for part in more {
        line.push(' ');
        line.push_str(&part);
    }
    Some(line)
}
/// The hero values of build receipts (a bundle: one per form with tag rows or
/// colours), for one install: the tag rows with their three keys, and the
/// colours with the hero's classes (a receipt of colours only gives empty keys
/// and no rows).
pub fn hero_values<'a>(receipts: impl IntoIterator<Item = (&'a str, &'a hero_tags::TagsReceipt)>) -> Vec<HeroValues> {
    receipts
        .into_iter()
        .filter_map(|(model, receipt)| {
            let tags = !receipt.rows.is_empty() && receipt.keys.len() == 3;
            let colors = receipt.colors.clone().filter(|c| !c.is_empty() && !receipt.classes.is_empty());
            let area = receipt.name_area.filter(|a| !a.is_empty() && !receipt.classes.is_empty());
            if !tags && colors.is_none() && area.is_none() {
                return None;
            }
            Some(HeroValues {
                model: model.to_owned(),
                keys: if tags { [receipt.keys[0].clone(), receipt.keys[1].clone(), receipt.keys[2].clone()] } else { Default::default() },
                rows: if tags { receipt.rows.clone() } else { vec![] },
                classes: if colors.is_some() || area.is_some() { receipt.classes.clone() } else { vec![] },
                colors,
                name_area: area,
            })
        })
        .collect()
}
/// The names in a [`look`] that a stopped run left under a private name (a
/// [`scan`] would put them back or delete them).
pub fn leftovers(files: &[AddonFile]) -> Vec<String> {
    files.iter().filter(|f| original_name(&f.name).is_some() || (f.name.starts_with(PUBLISH_PREFIX) && f.name.ends_with(".tmp"))).map(|f| f.name.clone()).collect()
}
