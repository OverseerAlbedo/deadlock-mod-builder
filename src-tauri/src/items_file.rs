//! The items file (behind `deadlock_components::items_file::on`): the app's
//! record of the item changes applied on this PC, per PROJECT (never per
//! installed file), and every step that writes the items file
//! (`deadlock_pipeline::items_package`) from it.
//!
//! * `items-values.json` in the state folder: per project id its name, its
//!   project file, when it was last applied, its applied item pictures (each
//!   kept by content in `items-store/<sha256>.vtex_c`) and item names, and the
//!   rows taken back. A project's rows enter it ONLY when that project is
//!   applied or installed ([`apply_project`]); deleting or switching off a hero
//!   mod changes nothing here: only the list does ([`take_back`], [`reset`]).
//! * A row taken back stays taken back while the project's row is the same:
//!   the next Apply or install of its project leaves it out; the project's
//!   Items page can apply it again ([`apply_project`] with `again`). The
//!   project's own rows are never written here.
//! * Merge: per picture and per item name the later-applied project wins; the
//!   list keeps every project's row ([`list`]).
//! * The file's names are written whole from the game's text as it is when it
//!   is written, so after a game update the file is behind until it is written
//!   again: [`check`] notices it (the same form as the hero tags file's check)
//!   and never rewrites by itself.
//! * A record that cannot be read never writes or removes the file.
//! * Stored pictures are dropped when the last row naming them goes ([`prune`]).
use deadlock_components::items_file::{self as switch, Picture};
use deadlock_core::{CancellationToken, CoreError};
use deadlock_pipeline::items_package::{self, Contents, Outcome, PackKind};
use deadlock_pipeline::shared_package::{self, BaseDigest};
use deadlock_project::item_names::ItemNameRow;
use deadlock_project::Project;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The record's file name in the app's state folder.
pub const VALUES_FILE: &str = "items-values.json";
/// The stored pictures' folder in the app's state folder.
pub const STORE: &str = "items-store";
/// The last write's result in the app's state folder.
pub const STATE_FILE: &str = "items-file.json";

pub const RECORD_UNREADABLE: &str = "The app's record of the applied item changes could not be read";
pub const RECORD_NOT_SAVED: &str = "The app's record of the applied item changes could not be saved";
/// The start of the line when the items file could not be written.
pub const NOT_APPLIED: &str = "Item changes are not applied";
/// The last write's result could not be kept.
pub const STATE_NOT_KEPT: &str = "The app could not keep what it wrote into its items file";
/// The kept result of the last write could not be read (the check's doubt).
pub const STATE_UNREADABLE: &str = "The app's record of its items file";
/// A stored picture is gone from the state folder.
pub const PICTURE_NOT_KEPT: &str = "A stored item picture is missing from the app's state folder, so it was left out";
/// The game's picture changed after the change was applied.
pub const PICTURE_CHANGED: &str = "The game changed this item's picture after the change was applied, so it was left out";
/// A row the list names is not there (any more).
pub const NO_SUCH_ROW: &str = "This item change is not in the app's list of applied item changes (any more).";

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
fn io(what: &str, path: &Path, error: impl std::fmt::Display) -> CoreError {
    CoreError::Integrity(format!("{what} ({}): {error}", path.display()))
}

/// Where the items file and its record are: the state folder, the game's
/// addons folder and the game's `pak01_dir.vpk` (its names text beside it).
#[derive(Debug, Clone)]
pub struct Place {
    pub state: PathBuf,
    pub addons: PathBuf,
    pub archive: PathBuf,
}
impl Place {
    /// From the settings (`None` when the Deadlock folder is not set or has no addons folder).
    pub fn of(state: &Path, settings: &deadlock_project::Settings) -> Option<Self> {
        if settings.deadlock.is_empty() {
            return None;
        }
        let citadel = Path::new(&settings.deadlock).join("game").join("citadel");
        let addons = citadel.join("addons");
        addons.is_dir().then(|| Self { state: state.to_owned(), addons, archive: citadel.join("pak01_dir.vpk") })
    }
    fn values(&self) -> PathBuf {
        self.state.join(VALUES_FILE)
    }
    fn store(&self) -> PathBuf {
        self.state.join(STORE)
    }
}

/// One applied item picture of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureRow {
    /// The game's picture path, as the game spells it.
    pub target: String,
    /// SHA-256 of the written picture (its stored file's name).
    pub sha256: String,
    /// SHA-256 of the game's own picture it was made for.
    pub original_sha256: String,
    /// SHA-256 of the user's picture file, and how it was fitted.
    pub source_sha256: String,
    pub fit: String,
}
/// A row taken back: the picture by its target and what it was made from, a
/// name by its item and its new name. It stays taken back while the project's
/// row is the same.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakenBack {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<PictureRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<ItemNameRow>,
}
/// One project's item changes on this PC.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectItems {
    /// The project's name when it was last applied.
    pub name: String,
    /// The project file it was applied from (absent when not known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// When it was last applied (milliseconds since 1970): the later wins.
    pub applied: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<PictureRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<ItemNameRow>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub taken_back: TakenBack,
}
fn is_default(value: &TakenBack) -> bool {
    *value == TakenBack::default()
}
impl ProjectItems {
    fn is_empty(&self) -> bool {
        self.pictures.is_empty() && self.names.is_empty() && is_default(&self.taken_back)
    }
}
/// The record (`items-values.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemsRecord {
    pub schema: u32,
    /// By project id.
    pub projects: BTreeMap<String, ProjectItems>,
}
/// The record: empty when there is none; an error when it cannot be read
/// (never read as empty: that would remove the items file).
pub fn load(place: &Place) -> Result<ItemsRecord, String> {
    let path = place.values();
    let unreadable = |reason: String| format!("{RECORD_UNREADABLE} ({}): {reason}", path.display());
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(ItemsRecord::default()),
        Err(error) => return Err(unreadable(error.to_string())),
    };
    let record: ItemsRecord = serde_json::from_slice(&raw).map_err(|e| unreadable(e.to_string()))?;
    if record.schema != 1 {
        return Err(unreadable("it was written by another version of the app".into()));
    }
    Ok(record)
}
fn save(place: &Place, record: &ItemsRecord) -> deadlock_core::Result<()> {
    let path = place.values();
    deadlock_core::safety::write_json(&path, record).map_err(|e| io(RECORD_NOT_SAVED, &path, e))
}
fn stored(place: &Place, sha256: &str) -> PathBuf {
    place.store().join(format!("{sha256}.vtex_c"))
}
/// Drops every stored picture no row of the record names (taken-back rows
/// name none: applying again makes the picture from the project).
pub fn prune(place: &Place, record: &ItemsRecord) {
    let named: BTreeSet<String> = record.projects.values().flat_map(|p| p.pictures.iter().map(|r| format!("{}.vtex_c", r.sha256))).collect();
    crate::own_store::prune(&place.store(), ".vtex_c", &named);
}

/// Which change a winner or a list row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Picture,
    Name,
}
/// The change that shows for one picture or one item name, and its project.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Winner {
    pub kind: ChangeKind,
    /// The picture's path or the item's token (casefolded).
    pub key: String,
    pub project: String,
    /// The written picture's SHA-256 or the new name.
    pub value: String,
}
/// Merges the record: per picture path and per item token (casefolded) the
/// row of the latest-applied project wins (of two applied at the same time,
/// the one with the larger id). Returns the winners in key order.
pub fn merge(record: &ItemsRecord) -> Vec<Winner> {
    let mut order: Vec<(&String, &ProjectItems)> = record.projects.iter().collect();
    order.sort_by_key(|(id, p)| (p.applied, (*id).clone()));
    let mut winners: BTreeMap<(ChangeKind, String), Winner> = BTreeMap::new();
    for (id, project) in order {
        for row in &project.pictures {
            let key = deadlock_core::text::casefold(&row.target);
            winners.insert((ChangeKind::Picture, key.clone()), Winner { kind: ChangeKind::Picture, key, project: id.clone(), value: row.sha256.clone() });
        }
        for row in &project.names {
            let key = deadlock_core::text::casefold(&row.item);
            winners.insert((ChangeKind::Name, key.clone()), Winner { kind: ChangeKind::Name, key, project: id.clone(), value: row.name.clone() });
        }
    }
    winners.into_values().collect()
}
/// What the winners hold, the pictures read from the store; a picture that is
/// not stored, or whose game picture changed since it was applied (`game`:
/// target → the game's picture SHA-256 now, `None` when the game has none), is
/// left out with a line. An error when a game picture cannot be read: whether
/// the change still belongs to it is not known.
fn contents(place: &Place, record: &ItemsRecord, winners: &[Winner], game: &dyn Fn(&str) -> Result<Option<String>, String>) -> Result<(Contents, Vec<String>), String> {
    let (mut out, mut notes) = (Contents::default(), vec![]);
    for winner in winners {
        let Some(project) = record.projects.get(&winner.project) else { continue };
        match winner.kind {
            ChangeKind::Picture => {
                let Some(row) = project.pictures.iter().find(|r| deadlock_core::text::casefold(&r.target) == winner.key) else { continue };
                if game(&row.target)?.is_some_and(|now| now != row.original_sha256) {
                    notes.push(format!("{PICTURE_CHANGED}: {} ({}). Apply that project's item changes again.", row.target, project.name));
                    continue;
                }
                match fs::read(stored(place, &row.sha256)) {
                    Ok(bytes) if shared_package_sha(&bytes) == row.sha256 => out.pictures.push((row.target.clone(), bytes)),
                    _ => notes.push(format!("{PICTURE_NOT_KEPT}: {} ({}). Apply that project's item changes again.", row.target, project.name)),
                }
            }
            ChangeKind::Name => {
                if let Some(row) = project.names.iter().find(|r| deadlock_core::text::casefold(&r.item) == winner.key) {
                    out.names.push(ItemNameRow { enabled: true, ..row.clone() });
                }
            }
        }
    }
    Ok((out, notes))
}
fn shared_package_sha(bytes: &[u8]) -> String {
    deadlock_core::safety::digest_reader(&mut &bytes[..], &CancellationToken::new()).unwrap_or_default()
}
/// The game's own picture's SHA-256 per target, from its `pak01_dir.vpk` (`None` when there is no
/// package or it has no such picture; the reason when it is there and cannot be read).
fn game_pictures(archive: &Path) -> impl Fn(&str) -> Result<Option<String>, String> {
    let vpk = match deadlock_vpk::Vpk::open(archive) {
        Ok(vpk) => Ok(Some(vpk)),
        Err(error) if deadlock_components::unread::held(&error) => Err(error.to_string()),
        Err(_) => Ok(None),
    };
    move |target: &str| {
        let Some(vpk) = vpk.as_ref().map_err(Clone::clone)? else { return Ok(None) };
        let Some(entry) = vpk.entries.get(&deadlock_core::text::casefold(target)) else { return Ok(None) };
        vpk.read(&entry.path).map(|raw| Some(shared_package_sha(&raw))).map_err(|e| e.to_string())
    }
}

/// What the last write did (no `path`: no items file is in place).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ItemsState {
    pub schema: u32,
    pub path: Option<PathBuf>,
    pub size: u64,
    pub sha256: String,
    pub base: Vec<BaseDigest>,
    pub winners: Vec<Winner>,
    pub left: Vec<PathBuf>,
    pub recorded: u64,
}

/// Writes the items file from the record as it is (no project staged): the
/// one fix after a game update or a stopped write. Its line (`None`: nothing
/// happened); its problems are the line, never an error. A record that cannot
/// be read changes nothing.
pub fn rewrite(place: &Place, cancel: &CancellationToken) -> Option<String> {
    let record = match load(place) {
        Ok(record) => record,
        Err(error) => return Some(format!("{NOT_APPLIED}: {error}")),
    };
    write_file(place, &record, vec![], cancel)
}
fn write_file(place: &Place, record: &ItemsRecord, mut notes: Vec<String>, cancel: &CancellationToken) -> Option<String> {
    let winners = merge(record);
    let game = game_pictures(&place.archive);
    let Ok((contents, left_out)) = contents(place, record, &winners, &game) else {
        return Some(format!("{NOT_APPLIED}: {}. {LEFT_AS_IS_SENTENCE}", deadlock_components::unread::UNREAD));
    };
    notes.extend(left_out);
    let work = place.state.join("items-file-work");
    if let Err(error) = fs::create_dir_all(&work) {
        return Some(format!("{NOT_APPLIED}: {} ({error})", work.display()));
    }
    match items_package::apply(&place.addons, &place.archive, &contents, &work, cancel) {
        Ok(outcome) => {
            let written: BTreeSet<String> = contents.pictures.iter().map(|(t, _)| deadlock_core::text::casefold(t)).collect();
            let shown: Vec<Winner> = winners.iter().cloned().filter(|w| w.kind == ChangeKind::Name || written.contains(&w.key)).collect();
            // The kept winners are every merged one: a picture left out on purpose (not
            // stored, or its game picture changed) is told by this line and by the check's
            // game update, never as a stopped write.
            let kept = match &outcome {
                Outcome::Written(w) => ItemsState { schema: 1, path: Some(w.path.clone()), size: w.size, sha256: w.sha256.clone(), base: w.base.clone(), winners: winners.clone(), left: w.left.clone(), recorded: now() },
                Outcome::Deleted { left, .. } => ItemsState { schema: 1, winners: winners.clone(), left: left.clone(), recorded: now(), ..Default::default() },
                Outcome::SwitchedOff { .. } => ItemsState { schema: 1, recorded: now(), ..Default::default() },
            };
            let mut line = summary(&outcome, record, &shown, &notes);
            let state_file = place.state.join(STATE_FILE);
            if let Err(error) = deadlock_core::safety::write_json(&state_file, &kept) {
                let note = format!("{STATE_NOT_KEPT} ({}): {error}.", state_file.display());
                line = Some(line.map_or_else(|| format!("Items: {note}"), |l| format!("{l} {note}")));
            }
            line
        }
        Err(error) => Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))),
    }
}
/// The one plain line about the items file (`None` when nothing happened).
pub fn summary(outcome: &Outcome, record: &ItemsRecord, winners: &[Winner], notes: &[String]) -> Option<String> {
    let names = |paths: &[PathBuf]| paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
    let (mut line, repairs, left) = match outcome {
        Outcome::Written(w) => {
            let pictures = winners.iter().filter(|w| w.kind == ChangeKind::Picture).count();
            let renamed = winners.iter().filter(|w| w.kind == ChangeKind::Name && !w_unknown(w, &outcome_unknown(outcome))).count();
            let projects: BTreeSet<&str> = winners.iter().map(|w| w.project.as_str()).collect();
            let projects = projects.into_iter().map(|id| record.projects.get(id).map_or(id, |p| p.name.as_str())).collect::<Vec<_>>().join(", ");
            (
                format!("Items: the app's items file {} now holds {pictures} item {} and {renamed} item {} of {projects}.", w.path.file_name().unwrap_or_default().to_string_lossy(), plural(pictures, "picture"), plural(renamed, "name")),
                &w.repairs,
                &w.left[..],
            )
        }
        Outcome::Deleted { removed, left, repairs, .. } => (
            if removed.is_empty() { String::new() } else { "Items: no item change is applied now, so the app's items file was removed.".to_owned() },
            repairs,
            &left[..],
        ),
        Outcome::SwitchedOff { repairs, .. } => ("Items: the app's items file is switched off in a mod manager, so the app leaves it alone and the item changes are not applied.".to_owned(), repairs, &[][..]),
    };
    let mut more: Vec<String> = notes.to_vec();
    if !left.is_empty() {
        more.push(format!("An older copy of the items file could not be removed because the game holds it ({}): close the game and apply the item changes again.", names(left)));
    }
    if let Outcome::Written(w) = outcome {
        for item in &w.names.unknown {
            more.push(format!("Left out: {}: {item}.", w.names.left_out(item)));
        }
        for skipped in &w.names.skipped {
            more.push(format!("Item names: {} was not written ({}).", skipped.file, skipped.reason));
        }
        if !w.holders.is_empty() {
            more.push(format!("{} {}.", HOLDERS, w.holders.join(", ")));
        }
    }
    for s in &repairs.stranded {
        more.push(format!("Items: a file could not go back to its name and stays at {} (its name: {}).", s.private.display(), s.original.display()));
    }
    if line.is_empty() && more.is_empty() {
        return None;
    }
    if line.is_empty() {
        line = "Items:".to_owned();
    }
    for part in more {
        line.push(' ');
        line.push_str(&part);
    }
    Some(line)
}
fn outcome_unknown(outcome: &Outcome) -> Vec<String> {
    match outcome {
        Outcome::Written(w) => w.names.unknown.iter().map(|i| deadlock_core::text::casefold(i)).collect(),
        _ => vec![],
    }
}
fn w_unknown(winner: &Winner, unknown: &[String]) -> bool {
    unknown.contains(&winner.key)
}
fn plural(count: usize, word: &str) -> String {
    if count == 1 { word.to_owned() } else { format!("{word}s") }
}
/// The line's sentence naming loaded files of other makers that hold the same item files.
pub const HOLDERS: &str = "These loaded files hold the same item files as the app's items file:";

/// The enabled item rows of a project as a build sees them (none while its extras are switched off).
fn project_rows(project: &Project) -> (Vec<deadlock_project::customization::ResourceReplacement>, Vec<ItemNameRow>) {
    let value = &project.customization;
    if !value.active() {
        return (vec![], vec![]);
    }
    let pictures = value.item_icons.as_deref().unwrap_or_default().iter().filter(|r| r.enabled.unwrap_or(true)).cloned().collect();
    let names = value.item_names.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned().collect();
    (pictures, names)
}
fn same_picture(a: &PictureRow, b: &PictureRow) -> bool {
    deadlock_core::text::casefold(&a.target) == deadlock_core::text::casefold(&b.target) && a.source_sha256 == b.source_sha256 && a.fit == b.fit
}
fn same_name(a: &ItemNameRow, b: &ItemNameRow) -> bool {
    deadlock_core::text::casefold(&a.item) == deadlock_core::text::casefold(&b.item) && a.name == b.name
}
/// Applies one project's item changes (an Apply on its Items page, or every
/// install of it): its item pictures are made as a hero build makes them and
/// kept by content, its rows replace the project's earlier rows in the record
/// (it becomes the latest applied), rows taken back stay out unless `again`
/// names them (picture paths or item tokens), then the items file is written
/// from the whole record. Its line; its problems are the line. The project's
/// own rows are never written.
pub fn apply_project(place: &Place, project: &Project, project_file: Option<&Path>, again: &[String], cancel: &CancellationToken) -> Option<String> {
    let mut record = match load(place) {
        Ok(record) => record,
        Err(error) => return Some(format!("{NOT_APPLIED}: {error}")),
    };
    let (picture_rows, names) = project_rows(project);
    let made = if picture_rows.is_empty() {
        Ok(vec![])
    } else {
        (|| -> deadlock_core::Result<Vec<Picture>> {
            let archive = deadlock_components::unread::open_installed(&place.archive)?;
            let work = tempfile::Builder::new().prefix("items-apply-").tempdir_in(ensure(&place.state.join("items-file-work"))?).map_err(|e| CoreError::io("Create the items file's work folder", e))?;
            switch::compile_pictures(&archive, &picture_rows, work.path(), cancel)
        })()
    };
    let pictures = match made {
        Ok(pictures) => pictures,
        Err(error) => return Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error))),
    };
    let again: BTreeSet<String> = again.iter().map(|k| deadlock_core::text::casefold(k)).collect();
    let earlier = record.projects.remove(&project.id).unwrap_or_default();
    let mut entry = ProjectItems {
        name: if project.name.trim().is_empty() { project.id.clone() } else { project.name.clone() },
        file: project_file.map(|p| p.display().to_string()).or(earlier.file.clone()),
        applied: now().max(record.projects.values().map(|p| p.applied + 1).max().unwrap_or(0)),
        ..Default::default()
    };
    for picture in &pictures {
        let row = PictureRow { target: picture.target.clone(), sha256: picture.sha256.clone(), original_sha256: picture.original_sha256.clone(), source_sha256: picture.source_sha256.clone(), fit: picture.fit.clone() };
        let key = deadlock_core::text::casefold(&row.target);
        if !again.contains(&key) && earlier.taken_back.pictures.iter().any(|t| same_picture(t, &row)) {
            entry.taken_back.pictures.push(row);
            continue;
        }
        let path = stored(place, &row.sha256);
        if !path.is_file() {
            if let Err(error) = ensure(&place.store()).and_then(|_| deadlock_core::safety::atomic_write(&path, &picture.bytes)) {
                return Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error)));
            }
        }
        entry.pictures.push(row);
    }
    for row in names {
        let key = deadlock_core::text::casefold(&row.item);
        if !again.contains(&key) && earlier.taken_back.names.iter().any(|t| same_name(t, &row)) {
            entry.taken_back.names.push(row);
        } else {
            entry.names.push(row);
        }
    }
    if !entry.is_empty() {
        record.projects.insert(project.id.clone(), entry);
    }
    record.schema = 1;
    if let Err(error) = save(place, &record) {
        return Some(format!("{NOT_APPLIED}: {}", crate::shared_tags::message(error)));
    }
    prune(place, &record);
    write_file(place, &record, vec![], cancel)
}
fn ensure(folder: &Path) -> deadlock_core::Result<PathBuf> {
    fs::create_dir_all(folder).map_err(|e| CoreError::io(format!("Create {}", folder.display()), e))?;
    Ok(folder.to_owned())
}

/// "Back to the game's own" for one row of the list (one change, from every
/// project in `projects`, each with whether its project file is found): the
/// change leaves the items file at once, in one write. A found project keeps
/// the row as taken back (its next Apply or install leaves it out); a project
/// that is gone loses the row from the list. The projects' own rows are never written.
pub fn take_back(place: &Place, projects: &[(String, bool)], kind: ChangeKind, key: &str, cancel: &CancellationToken) -> deadlock_core::Result<Option<String>> {
    let mut record = load(place).map_err(CoreError::Integrity)?;
    let key = deadlock_core::text::casefold(key);
    if projects.is_empty() {
        return Err(CoreError::Integrity(NO_SUCH_ROW.into()));
    }
    for (project, found) in projects {
        let entry = record.projects.get_mut(project).ok_or_else(|| CoreError::Integrity(NO_SUCH_ROW.into()))?;
        match kind {
            ChangeKind::Picture => {
                let at = entry.pictures.iter().position(|r| deadlock_core::text::casefold(&r.target) == key).ok_or_else(|| CoreError::Integrity(NO_SUCH_ROW.into()))?;
                let row = entry.pictures.remove(at);
                if *found {
                    entry.taken_back.pictures.push(row);
                }
            }
            ChangeKind::Name => {
                let at = entry.names.iter().position(|r| deadlock_core::text::casefold(&r.item) == key).ok_or_else(|| CoreError::Integrity(NO_SUCH_ROW.into()))?;
                let row = entry.names.remove(at);
                if *found {
                    entry.taken_back.names.push(row);
                }
            }
        }
        if entry.is_empty() {
            record.projects.remove(project);
        }
    }
    save(place, &record)?;
    prune(place, &record);
    Ok(write_file(place, &record, vec![], cancel))
}

/// How many item changes are applied, for the second warning of Reset all to default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub pictures: usize,
    pub names: usize,
    pub projects: usize,
}
/// Counted as the list shows them: the same change from several projects counts once.
pub fn counts(record: &ItemsRecord) -> Counts {
    let rows = list(record, &|_, _| true);
    let projects = record.projects.values().filter(|p| !p.pictures.is_empty() || !p.names.is_empty()).count();
    Counts { pictures: rows.iter().filter(|r| r.kind == ChangeKind::Picture).count(), names: rows.iter().filter(|r| r.kind == ChangeKind::Name).count(), projects }
}
/// Reset all to default: every applied item change is taken back (each
/// project's rows are KEPT in the list as taken back, not deleted; the projects
/// themselves are not written) and the items file is removed. What was taken
/// back, and the line.
pub fn reset(place: &Place, cancel: &CancellationToken) -> deadlock_core::Result<(Counts, Option<String>)> {
    let mut record = load(place).map_err(CoreError::Integrity)?;
    let done = counts(&record);
    for entry in record.projects.values_mut() {
        let pictures = std::mem::take(&mut entry.pictures);
        entry.taken_back.pictures.extend(pictures);
        let names = std::mem::take(&mut entry.names);
        entry.taken_back.names.extend(names);
    }
    record.schema = 1;
    save(place, &record)?;
    prune(place, &record);
    Ok((done, write_file(place, &record, vec![], cancel)))
}

/// Make an item pack…: every item change applied on this PC (the winners)
/// into a package at `dest`, with names (the default) or pictures only. It
/// carries no marker of the app.
pub fn make_pack(place: &Place, dest: &Path, kind: PackKind, cancel: &CancellationToken) -> deadlock_core::Result<(items_package::Pack, Vec<String>)> {
    let record = load(place).map_err(CoreError::Integrity)?;
    let winners = merge(&record);
    let game = game_pictures(&place.archive);
    let (contents, notes) = contents(place, &record, &winners, &game).map_err(|e| CoreError::Integrity(format!("{}\n{e}", deadlock_components::unread::UNREAD)))?;
    let work = ensure(&place.state.join("items-file-work"))?;
    let pack = items_package::pack(dest, Some(&place.addons), &place.archive, &contents, kind, &work, cancel)?;
    Ok((pack, notes))
}

/// A project a row of the list comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowProject {
    pub project: String,
    pub name: String,
    /// The project file is there (else the project is marked; its row can still be taken back).
    pub found: bool,
}
/// One row of the items file's list (Installed mods, the opened items file):
/// one change, with every project that applied the same change (the same
/// picture bytes or the same name, as a copy of a project has them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListRow {
    pub kind: ChangeKind,
    /// The picture's path or the item's token, as the first project spells it.
    pub key: String,
    /// The written picture's SHA-256, or the new name.
    pub value: String,
    /// The projects with this same change, by name.
    pub projects: Vec<RowProject>,
    /// This change shows now (else `shown_by` names the project whose change shows).
    pub shows: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_by: Option<String>,
}
/// Every applied change of every project, one row per change: the same change
/// from several projects is ONE row naming them all; changes of one picture or
/// item that differ are rows of their own, the one that shows marked
/// (taken-back rows are not listed).
pub fn list(record: &ItemsRecord, found: &dyn Fn(&str, Option<&str>) -> bool) -> Vec<ListRow> {
    let winners = merge(record);
    let winner = |kind: ChangeKind, key: &str| winners.iter().find(|w| w.kind == kind && w.key == key);
    let mut groups: BTreeMap<(ChangeKind, String, String), ListRow> = BTreeMap::new();
    for (id, project) in &record.projects {
        let present = found(id, project.file.as_deref());
        let rows = project.pictures.iter().map(|r| (ChangeKind::Picture, r.target.clone(), r.sha256.clone())).chain(project.names.iter().map(|r| (ChangeKind::Name, r.item.clone(), r.name.clone())));
        for (kind, key, value) in rows {
            let folded = deadlock_core::text::casefold(&key);
            let row = groups.entry((kind, folded.clone(), value.clone())).or_insert_with(|| {
                // The change shows when the winner's change is the same (from whichever project of the group).
                let by = winner(kind, &folded);
                let shows = by.is_some_and(|w| w.value == value);
                ListRow {
                    kind,
                    key,
                    value: value.clone(),
                    projects: vec![],
                    shows,
                    shown_by: (!shows).then(|| by.and_then(|w| record.projects.get(&w.project).map(|p| p.name.clone()))).flatten(),
                }
            });
            row.projects.push(RowProject { project: id.clone(), name: project.name.clone(), found: present });
        }
    }
    let mut out: Vec<ListRow> = groups.into_values().collect();
    for row in &mut out {
        row.projects.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.project.cmp(&b.project)));
    }
    let first = |r: &ListRow| r.projects.first().map(|p| p.name.clone()).unwrap_or_default();
    out.sort_by(|a, b| (a.kind, deadlock_core::text::casefold(&a.key), !a.shows, first(a)).cmp(&(b.kind, deadlock_core::text::casefold(&b.key), !b.shows, first(b))));
    out
}

/// A project's item rows as its Items page shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProjectState {
    /// Picture paths and item tokens of the project's rows that are applied as they are now.
    pub applied: Vec<String>,
    /// Those taken back (each can be applied again).
    pub taken_back: Vec<String>,
    /// How many of the project's rows are not applied as they are now (new or changed since).
    pub not_applied: usize,
    /// An installed mod of this project (its file name) built while item changes went into the hero
    /// mod: it keeps working and is never touched; the project's next build and install moves them out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub older_build: Option<String>,
}
/// The project's item rows against the record (reads the users' picture files for their digests; writes nothing).
pub fn project_state(record: &ItemsRecord, project: &Project) -> ProjectState {
    let (pictures, names) = project_rows(project);
    let entry = record.projects.get(&project.id).cloned().unwrap_or_default();
    let mut state = ProjectState::default();
    for row in &pictures {
        let target = row.target.clone().unwrap_or_default();
        let key = deadlock_core::text::casefold(&target);
        let source = row.source.as_deref().map(Path::new).and_then(|p| fs::read(p).ok()).map(|raw| shared_package_sha(&raw));
        let fit = row.fit.clone().unwrap_or_else(|| "contain".into());
        let same = |r: &PictureRow| deadlock_core::text::casefold(&r.target) == key && Some(&r.source_sha256) == source.as_ref() && r.fit == fit;
        if entry.pictures.iter().any(same) {
            state.applied.push(target);
        } else if entry.taken_back.pictures.iter().any(same) {
            state.taken_back.push(target);
        } else {
            state.not_applied += 1;
        }
    }
    for row in &names {
        if entry.names.iter().any(|r| same_name(r, row)) {
            state.applied.push(row.item.clone());
        } else if entry.taken_back.names.iter().any(|r| same_name(r, row)) {
            state.taken_back.push(row.item.clone());
        } else {
            state.not_applied += 1;
        }
    }
    state
}

pub use crate::shared_tags::CheckState;
/// A project named in a reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedProject {
    pub project: String,
    pub name: String,
}
/// Why the items file is out of line (the same reasons, in the same form, as the hero tags file's check).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// The game's item names text (or an applied item's picture) changed after the file was written.
    GameUpdated,
    /// Changes of these projects are in the file but no longer in the list (a write after a take back stopped).
    ModRemoved { mods: Vec<NamedProject> },
    /// The file is not where it was written, or other bytes are there.
    MissingOrChanged,
    /// Changes of these projects are in the list but not in the file (a write stopped);
    /// no projects: a stopped run left a file under a private name.
    InstallStopped { mods: Vec<NamedProject> },
}
/// A loaded file from elsewhere (or an older mod of the app) that holds one of the items file's paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Holder {
    pub file: String,
    /// A mod the app built (by its install record): its project's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub older: Option<String>,
    /// It holds item pictures the file holds; it holds an item names file.
    pub pictures: bool,
    pub names: bool,
}
/// The result of [`check`], for Installed mods and the app-start notification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ItemsCheck {
    pub state: CheckState,
    pub reasons: Vec<Reason>,
    /// The items file in the addons folder (a switched-off copy's name when switched off; the recorded name when missing).
    pub file: Option<String>,
    /// Loaded files that hold the same item files as the items file ("holds the
    /// same files as the items file"; no sentence says which of two the game uses).
    pub holders: Vec<Holder>,
    /// What could not be read (state `unknown`).
    pub doubt: Option<String>,
    /// A free number lies below every file holding its paths.
    pub room: bool,
    /// The list (every applied row of every project).
    pub rows: Vec<ListRow>,
    pub counts: Counts,
}
/// Whether the items file is in line with the record, WITHOUT changing
/// anything (`items_package::look`, `leftovers`, `names_stale`): out of line
/// when a stopped run left a file, the merged winners differ from the written
/// ones, the written file is missing or other bytes are there, or the game's
/// names text or an applied item's game picture changed. A doubt is `Unknown`.
/// The app never rewrites by itself. `found` says whether a project's file is
/// there; `older` names the app's own earlier mods by content identity.
pub fn check(place: &Place, found: &dyn Fn(&str, Option<&str>) -> bool, older: &dyn Fn(&str) -> Option<String>) -> ItemsCheck {
    let unknown = |doubt: String| ItemsCheck { state: CheckState::Unknown, doubt: Some(doubt), ..Default::default() };
    let _guard = shared_package::lock();
    let state_file = place.state.join(STATE_FILE);
    let kept: Option<ItemsState> = match fs::read(&state_file) {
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
    let found_files = match items_package::look(&place.addons) {
        Ok(found) => found,
        Err(error) => return unknown(crate::shared_tags::message(error)),
    };
    let name_of = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let rows = list(&record, found);
    let counts = counts(&record);
    let (loaded, off): (Vec<&PathBuf>, Vec<&PathBuf>) = found_files.own.iter().partition(|p| shared_package::loaded_slot(&name_of(p)).is_some());
    if loaded.is_empty() && !off.is_empty() {
        return ItemsCheck { state: CheckState::SwitchedOff, file: Some(name_of(off[0])), rows, counts, ..Default::default() };
    }
    let kept_winners = kept.as_ref().map(|k| k.winners.clone()).unwrap_or_default();
    let merged = merge(&record);
    let mut reasons = vec![];
    let recorded = kept.as_ref().and_then(|k| k.path.clone());
    if let Some(path) = &recorded {
        let game = game_pictures(&place.archive);
        let mut picture_changed = false;
        for winner in kept_winners.iter().filter(|w| w.kind == ChangeKind::Picture) {
            let Some(row) = record.projects.get(&winner.project).and_then(|p| p.pictures.iter().find(|r| deadlock_core::text::casefold(&r.target) == winner.key)) else { continue };
            match game(&row.target) {
                Ok(now) => picture_changed |= now.is_some_and(|now| now != row.original_sha256),
                Err(_) => return unknown(format!("{}. {LEFT_AS_IS_SENTENCE}", deadlock_components::unread::UNREAD)),
            }
        }
        if kept.as_ref().is_some_and(|k| items_package::names_stale(&place.archive, &k.base)) || picture_changed {
            reasons.push(Reason::GameUpdated);
        }
        let same = shared_package::file_digest(path).is_some_and(|(size, sha256)| kept.as_ref().is_some_and(|k| size == k.size && sha256 == k.sha256));
        if !same || !loaded.iter().any(|p| *p == path) {
            reasons.push(Reason::MissingOrChanged);
        }
    } else if !loaded.is_empty() {
        reasons.push(Reason::MissingOrChanged);
    }
    let named = |winners: Vec<&Winner>| {
        let ids: BTreeSet<&str> = winners.iter().map(|w| w.project.as_str()).collect();
        ids.into_iter().map(|id| NamedProject { project: id.to_owned(), name: record.projects.get(id).map_or_else(|| id.to_owned(), |p| p.name.clone()) }).collect::<Vec<_>>()
    };
    let kept_set: BTreeSet<&Winner> = kept_winners.iter().collect();
    let merged_set: BTreeSet<&Winner> = merged.iter().collect();
    let gone: Vec<&Winner> = kept_winners.iter().filter(|w| !merged_set.contains(w)).collect();
    let added: Vec<&Winner> = merged.iter().filter(|w| !kept_set.contains(w)).collect();
    if !gone.is_empty() {
        reasons.push(Reason::ModRemoved { mods: named(gone) });
    }
    if !added.is_empty() {
        reasons.push(Reason::InstallStopped { mods: named(added) });
    }
    if !shared_package::leftovers(&shared_package::look(&place.addons).map(|s| s.files).unwrap_or_default()).is_empty() && !reasons.iter().any(|r| matches!(r, Reason::InstallStopped { .. })) {
        reasons.push(Reason::InstallStopped { mods: vec![] });
    }
    // The files holding the same item files, by number against the items file's.
    let own_slot = loaded.iter().filter_map(|p| shared_package::loaded_slot(&name_of(p))).min();
    let wanted = items_package::Wanted {
        pictures: merged.iter().filter(|w| w.kind == ChangeKind::Picture).map(|w| w.key.clone()).collect(),
        names: merged.iter().any(|w| w.kind == ChangeKind::Name),
    };
    let holder = |f: &items_package::AddonFile| {
        let identity = deadlock_vpk::Vpk::open(place.addons.join(&f.name)).ok().map(|v| deadlock_components::vpk_contents::identity(v.entries.values()));
        Holder { file: f.name.clone(), older: identity.and_then(|i| older(&i)), pictures: f.pictures.iter().any(|p| wanted.pictures.contains(p)), names: wanted.names && f.names }
    };
    let holders: Vec<Holder> = match own_slot {
        Some(_) => found_files.files.iter().filter(|f| !f.unreadable && f.holds_any(&wanted) && shared_package::loaded_slot(&f.name).is_some()).map(holder).collect(),
        None => vec![],
    };
    let room = merged.is_empty() || items_package::choose_slot(&found_files.files, &wanted).is_ok();
    let file = loaded.first().map(|p| name_of(p)).or_else(|| recorded.as_deref().map(name_of));
    let state = if !reasons.is_empty() {
        CheckState::OutOfLine
    } else if loaded.is_empty() && merged.is_empty() {
        CheckState::None
    } else {
        CheckState::InLine
    };
    ItemsCheck { state, reasons, file, holders, doubt: None, room, rows, counts }
}
/// The end of the check's doubt.
pub const LEFT_AS_IS: &str = "could not be read, so the app's items file was left as it is";
const LEFT_AS_IS_SENTENCE: &str = "The app's items file was left as it is.";
