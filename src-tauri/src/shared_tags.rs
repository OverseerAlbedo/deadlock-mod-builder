//! Hero tags: the app's record of the tag values of the mods it installs
//! (`shared-values.json` in the app's state folder, keyed by the installed
//! file's content identity, written BEFORE the copy into the addons folder),
//! and the reconcile after every install, which writes or deletes the app's
//! shared package (`deadlock_pipeline::shared_package`) and gives the one line
//! the install shows. The record is never pruned: a mod switched off in a mod
//! manager keeps its values for when it is switched on again. The last
//! reconcile's result is kept in `shared-package.json`.
use deadlock_core::{CancellationToken, CoreError};
use deadlock_pipeline::shared_package::{self, AddonSource, BaseDigest, InstallValues, OldMod, Outcome, ValuesEntry, Winner};
use deadlock_project::Settings;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// The record's file name in the app's state folder.
pub const VALUES_FILE: &str = "shared-values.json";
/// The last reconcile's result in the app's state folder.
pub const STATE_FILE: &str = "shared-package.json";
/// The record of tag values exists but cannot be read.
pub const VALUES_UNREADABLE: &str = "The app's saved hero tag values could not be read";
/// The record of tag values could not be written.
pub const VALUES_NOT_SAVED: &str = "The app's hero tag values could not be saved";
/// The start of the install's line when the shared package could not be brought in line.
pub const NOT_APPLIED: &str = "Hero tags are not applied";
/// The last reconcile's result could not be kept in the state folder.
pub const STATE_NOT_KEPT: &str = "The app could not keep what it wrote";
/// The mods whose tag values Reset all to default took back, in the app's
/// state folder (a file of its own: the record above keeps its format).
pub const MARKS_FILE: &str = "shared-taken-back.json";
/// The list of taken-back mods exists but cannot be read.
pub const MARKS_UNREADABLE: &str = "The app's list of mods whose hero tags were reset could not be read";
/// The list of taken-back mods could not be written.
pub const MARKS_NOT_SAVED: &str = "The app's list of mods whose hero tags were reset could not be saved";

/// The taken-back mods by the installed file's content identity
/// ([`MARKS_FILE`]). A mark keeps a mod's values out of force until that mod
/// is installed again.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Marks {
    pub schema: u32,
    pub marks: BTreeMap<String, Mark>,
}
/// One taken-back mod.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mark {
    /// Its name as the record kept it.
    pub source: String,
    /// The installed file's name when it was installed.
    #[serde(default)]
    pub file: String,
    /// What was taken back: `recorded` (its values in the record). Other kinds
    /// may be written by a later version (a mod built by an earlier version
    /// read back); this version keeps them and reads none of them.
    #[serde(default = "recorded_kind")]
    pub kind: String,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub at: u64,
}
fn recorded_kind() -> String {
    "recorded".to_owned()
}
/// The marks: none when there is no file; an error when it cannot be read
/// (never read as none: that would bring taken-back values back).
pub fn load_marks(path: &Path) -> Result<Marks, String> {
    let unreadable = |reason: String| format!("{MARKS_UNREADABLE} ({}): {reason}", path.display());
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Marks::default()),
        Err(error) => return Err(unreadable(error.to_string())),
    };
    let marks: Marks = serde_json::from_slice(&raw).map_err(|e| unreadable(e.to_string()))?;
    if marks.schema != 1 {
        return Err(unreadable("it was written by another version of the app".into()));
    }
    Ok(marks)
}
fn save_marks(path: &Path, marks: &Marks) -> Result<(), String> {
    deadlock_core::safety::write_json(path, marks).map_err(|e| format!("{MARKS_NOT_SAVED} ({}): {e}", path.display()))
}
fn marks_path(values: &Path) -> PathBuf {
    values.with_file_name(MARKS_FILE)
}
/// The recorded values (by source and time) whose mods are taken back, with their projects.
fn taken_back(values: &SharedValues, marks: &Marks) -> BTreeMap<(String, u64), String> {
    values.values.iter().filter(|(identity, _)| marks.marks.contains_key(*identity)).map(|(_, s)| ((s.entry.source.clone(), s.entry.recorded), s.project_id.clone())).collect()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedValues {
    pub schema: u32,
    /// By the installed file's content identity.
    pub values: BTreeMap<String, StoredValues>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredValues {
    pub project_id: String,
    /// The installed file's name when it was installed.
    pub file: String,
    pub entry: ValuesEntry,
}
/// What the last reconcile did (no `path`: no package of the app is in place).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SharedState {
    pub schema: u32,
    pub path: Option<PathBuf>,
    pub size: u64,
    pub sha256: String,
    pub base: Vec<BaseDigest>,
    pub winners: Vec<Winner>,
    /// Older copies of the app's package the game held, left in place.
    pub left: Vec<PathBuf>,
    /// Milliseconds since 1970.
    pub recorded: u64,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
/// The record: empty when there is none; an error when it cannot be read
/// (never read as empty: that would delete the shared package).
pub fn load(path: &Path) -> Result<SharedValues, String> {
    let unreadable = |reason: String| format!("{VALUES_UNREADABLE} ({}): {reason}", path.display());
    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(SharedValues::default()),
        Err(error) => return Err(unreadable(error.to_string())),
    };
    let values: SharedValues = serde_json::from_slice(&raw).map_err(|e| unreadable(e.to_string()))?;
    if values.schema != 1 {
        return Err(unreadable("it was written by another version of the app".into()));
    }
    Ok(values)
}
/// The install's hook: keeps the values the package brings under its
/// identity, before the copy. A record that cannot be read or written stops
/// the install. A package without values writes nothing.
pub fn record(path: &Path, call: &InstallValues) -> deadlock_core::Result<()> {
    if call.heroes.is_empty() {
        return Ok(());
    }
    let mut values = load(path).map_err(CoreError::Integrity)?;
    // Installing a mod again is asking for its values: its mark goes (read first, so a
    // list that cannot be read stops the install before anything is written).
    let marks_file = marks_path(path);
    let mut marks = load_marks(&marks_file).map_err(CoreError::Integrity)?;
    values.schema = 1;
    let file = format!("pak{:02}_dir.vpk", call.project.vpk_number);
    let source = if call.project.name.trim().is_empty() { file.clone() } else { call.project.name.clone() };
    values.values.insert(
        call.identity.to_owned(),
        StoredValues { project_id: call.project.id.clone(), file, entry: ValuesEntry { source, recorded: now(), heroes: call.heroes.to_vec() } },
    );
    deadlock_core::safety::write_json(path, &values).map_err(|e| CoreError::Integrity(format!("{VALUES_NOT_SAVED} ({}): {e}", path.display())))?;
    if marks.marks.remove(call.identity).is_some() {
        marks.schema = 1;
        save_marks(&marks_file, &marks).map_err(CoreError::Integrity)?;
    }
    Ok(())
}
/// After Update rewrote a file in place: its values and its mark follow the
/// new contents (a file that cannot be read is left as it is).
pub fn carry(path: &Path, before: &str, after: &str) {
    if let Ok(mut values) = load(path) {
        if let Some(stored) = values.values.remove(before) {
            values.values.entry(after.to_owned()).or_insert(stored);
            let _ = deadlock_core::safety::write_json(path, &values);
        }
    }
    let marks_file = marks_path(path);
    if let Ok(mut marks) = load_marks(&marks_file) {
        if let Some(mark) = marks.marks.remove(before) {
            marks.marks.entry(after.to_owned()).or_insert(mark);
            let _ = save_marks(&marks_file, &marks);
        }
    }
}
/// What Reset all to default did: how many mods of the record it took back
/// now, and the reconcile's line (`None`: nothing to do or nothing happened).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ResetDone {
    pub marked: u32,
    pub line: Option<String>,
}
/// Reset all to default for the hero tags file: every mod in the record is
/// taken back (marked in [`MARKS_FILE`]; the record and the projects stay as
/// they are), then the reconcile brings the addons folder in line. Mods built
/// by an earlier version, read back from their own hero text, are not taken
/// back. Nothing new to mark: nothing is written and no reconcile runs. A
/// record or a list that cannot be read is an error, nothing changed.
pub fn reset(state: &Path, settings: &Settings, records: std::result::Result<BTreeMap<String, OldMod>, String>, cancel: &CancellationToken) -> deadlock_core::Result<ResetDone> {
    let values = load(&state.join(VALUES_FILE)).map_err(CoreError::Integrity)?;
    let marks_file = state.join(MARKS_FILE);
    let mut marks = load_marks(&marks_file).map_err(CoreError::Integrity)?;
    let at = now();
    let mut marked = 0;
    for (identity, stored) in &values.values {
        if !marks.marks.contains_key(identity) {
            marks.marks.insert(identity.clone(), Mark { source: stored.entry.source.clone(), file: stored.file.clone(), kind: recorded_kind(), at });
            marked += 1;
        }
    }
    if marked == 0 {
        return Ok(ResetDone::default());
    }
    cancel.check()?;
    marks.schema = 1;
    save_marks(&marks_file, &marks).map_err(CoreError::Integrity)?;
    Ok(ResetDone { marked, line: reconcile(state, settings, records, cancel) })
}
/// The recorded values by identity, as the app applies them now: without the
/// tag and icon colours while their switch is off (`hero_styles::switches`),
/// without the name area while its own is (`name_area::switches`).
/// Taken-back mods (`marks`) are left out.
fn in_force(values: SharedValues, marks: &Marks) -> BTreeMap<String, ValuesEntry> {
    let colors = deadlock_components::hero_styles::switches().colors;
    let area = deadlock_components::name_area::switches().area;
    values
        .values
        .into_iter()
        .filter(|(identity, _)| !marks.marks.contains_key(identity))
        .map(|(identity, stored)| {
            let mut entry = stored.entry;
            for hero in &mut entry.heroes {
                if !colors {
                    hero.colors = None;
                }
                if !area {
                    hero.name_area = None;
                }
                if hero.colors.is_none() && hero.name_area.is_none() {
                    hero.classes.clear();
                }
            }
            (identity, entry)
        })
        .collect()
}pub(crate) fn message(error: CoreError) -> String {
    match error {
        CoreError::Integrity(message) => message,
        other => other.to_string(),
    }
}
/// A line of an install that says the game's archive could not be read, without the reader's own words behind it
/// (the log keeps them).
pub(crate) fn archive_line(line: Option<String>) -> Option<String> {
    line.map(|line| if deadlock_components::unread::archive_named(&line).is_some() { line.lines().next().unwrap_or_default().to_owned() } else { line })
}
/// The same line where the user applied the changes by hand: the error that it is, with its help.
pub(crate) fn archive_error(line: Option<String>) -> deadlock_core::Result<Option<String>> {
    match line.as_deref().and_then(|line| deadlock_components::unread::archive_named(line).map(|at| line[at..].to_owned())) {
        Some(reason) => Err(CoreError::Integrity(reason)),
        None => Ok(line),
    }
}
/// After an install: brings the app's shared package in line with the loaded
/// mods of `settings.deadlock` (the base is always the game's own text beside
/// `game/citadel/pak01_dir.vpk`). Mods of the app without values that carry
/// the whole heroes text (built by an older version) are read back for the
/// hero their install record names (`records`: by identity; an error when the
/// records could not be read). The line the install shows, or `None` when
/// nothing happened. Its problems are this line, never an install error; on
/// any doubt the addons folder is left as it is. Callable without an install.
pub fn reconcile(state: &Path, settings: &Settings, records: std::result::Result<BTreeMap<String, OldMod>, String>, cancel: &CancellationToken) -> Option<String> {
    if settings.deadlock.is_empty() {
        return None;
    }
    let citadel = Path::new(&settings.deadlock).join("game").join("citadel");
    let addons = citadel.join("addons");
    if !addons.is_dir() {
        return None;
    }
    let archive = citadel.join("pak01_dir.vpk");
    let values = match load(&state.join(VALUES_FILE)) {
        Ok(values) => values,
        Err(error) => return Some(format!("{NOT_APPLIED}: {error}")),
    };
    let marks = match load_marks(&state.join(MARKS_FILE)) {
        Ok(marks) => marks,
        Err(error) => return Some(format!("{NOT_APPLIED}: {error}")),
    };
    let entries = in_force(values, &marks);
    let work = state.join("shared-package-work");
    if let Err(error) = fs::create_dir_all(&work) {
        return Some(format!("{NOT_APPLIED}: {} ({error})", work.display()));
    }
    let records = match records {
        Ok(records) => records,
        Err(what) => return Some(format!("{NOT_APPLIED}: {what} {}.", shared_package::LEFT_AS_IS)),
    };
    let old = |source: &AddonSource| records.get(&source.identity).cloned();
    // The hero's keys from the game's definitions (an archive that cannot be opened has none to read).
    let keys = |model: &str| keys_of(&archive, model);
    match shared_package::reconcile(&addons, &archive, &work, &entries, &old, &keys, cancel) {
        Ok(done) => {
            let state_file = state.join(STATE_FILE);
            let kept = match &done.outcome {
                Outcome::Written(w) => SharedState {
                    schema: 1,
                    path: Some(w.path.clone()),
                    size: w.size,
                    sha256: w.sha256.clone(),
                    base: w.base.clone(),
                    winners: done.winners.clone(),
                    left: w.left.clone(),
                    recorded: now(),
                },
                Outcome::Deleted { left, .. } => SharedState { schema: 1, left: left.clone(), recorded: now(), ..Default::default() },
                Outcome::SwitchedOff { .. } => SharedState { schema: 1, recorded: now(), ..Default::default() },
            };
            let mut line = shared_package::summary(&done);
            if let Err(error) = deadlock_core::safety::write_json(&state_file, &kept) {
                let note = format!("{STATE_NOT_KEPT} ({}): {error}.", state_file.display());
                line = Some(line.map_or_else(|| format!("Hero tags: {note}"), |l| format!("{l} {note}")));
            }
            line
        }
        Err(error) => Some(format!("{NOT_APPLIED}: {}", message(error))),
    }
}

/// What the check found ([`check`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    /// No package of the app and none needed.
    None,
    /// The package holds what the loaded mods bring, made from the game's current text.
    InLine,
    /// A rebuild would change it (`reasons` say why).
    OutOfLine,
    /// The app's package is only under names the game does not load.
    SwitchedOff,
    /// Something could not be read (`doubt`): nothing is claimed.
    Unknown,
}
impl Default for CheckState {
    fn default() -> Self {
        Self::None
    }
}
/// A mod named in a reason: its name as the record keeps it, and its heroes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedMod {
    pub source: String,
    pub heroes: Vec<String>,
}
/// Why the package is out of line; the page words each one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// The game's hero text changed after the package was written.
    GameUpdated,
    /// Tag words of these mods are in the package, but the mods are no longer loaded.
    ModRemoved { mods: Vec<NamedMod> },
    /// The package is not where it was written, or other bytes are there.
    MissingOrChanged,
    /// These mods are loaded but their tag words are not in the package (an
    /// install stopped before the package was written, or a mod was switched
    /// on again); no mods: a stopped run left a file under a private name.
    InstallStopped { mods: Vec<NamedMod> },
    /// The package still holds tag words or colors of these mods, which Reset
    /// all to default took back (its reconcile did not finish): Rebuild takes them out.
    TakenBack { mods: Vec<NamedMod> },
}
/// What the package holds for one hero from one mod: its tag words, its tag and icon
/// colours, its name area (each true when the mod brings it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    pub model: String,
    pub hero: String,
    pub source: String,
    pub words: bool,
    pub colors: bool,
    pub area: bool,
}
/// The package's winners per hero and mod, with what each brings (in the winners' order).
pub fn holds_of(winners: &[Winner]) -> Vec<Held> {
    let mut out: Vec<Held> = vec![];
    for w in winners {
        let at = match out.iter().position(|h| h.model == w.model && h.source == w.source) {
            Some(at) => at,
            None => {
                out.push(Held { model: w.model.clone(), hero: hero_name(&w.model), source: w.source.clone(), words: false, colors: false, area: false });
                out.len() - 1
            }
        };
        let held = &mut out[at];
        if w.area.is_some() {
            held.area = true;
        } else if w.color.is_some() {
            held.colors = true;
        } else {
            held.words = true;
        }
    }
    out
}
/// The result of [`check`], for Installed mods, the app-start notification and
/// Select screen → Hero tags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TagsCheck {
    pub state: CheckState,
    pub reasons: Vec<Reason>,
    /// The app's package in the addons folder (a switched-off copy's name when
    /// switched off; the recorded name when it is missing).
    pub file: Option<String>,
    /// The tag words the package holds (from the last reconcile), per hero and mod.
    pub holds: Vec<Held>,
    /// Loaded files carrying the hero text whose hero text the app's package hides.
    pub hidden: Vec<String>,
    /// Loaded files with a lower number than the app's file that also carry the
    /// game's two style files of the hero's name: the game reads their copy
    /// first, so the name area of the app's file does not show.
    pub area_lost_to: Vec<String>,
    /// Loaded files of other makers with a lower number than the app's file that
    /// also carry the game's hero text, while the app's file holds tag words: the
    /// game reads their copy first, so the tag words of the app's file do not
    /// show. Mods of an earlier version of the app are told by `older` instead.
    pub text_lost_to: Vec<String>,
    /// What could not be read (state `unknown`).
    pub doubt: Option<String>,
    /// Loaded mods built by an earlier version of the app, which carry the
    /// game's hero text themselves; their tag words are read back from it.
    pub older: Vec<OlderMod>,
    /// The one of `older` that stands in front of every other file with the
    /// hero text while no number below it is free: the app's file cannot be
    /// placed until it is built again (Rebuild cannot help). `None` also when
    /// it brings every tag word, because its own text then shows them.
    pub build_again: Option<OlderMod>,
    /// A free number lies in front of every loaded file with the shared files the
    /// values need, so the app's file can be written there (also when no values).
    pub room: bool,
    /// Free numbers a new mod must not take: each is the last free number in
    /// front of an earlier version's mod with tag words (`older`), so with a mod
    /// there the app's file would have no place. For the slot chooser only.
    #[serde(skip)]
    pub keep_free: Vec<u8>,
    /// How many loaded mods of the record have tag values in force (what Reset
    /// all to default takes back; `older` are not counted and not taken back).
    pub in_force: u32,
    /// The loaded mods whose values Reset all to default took back (they come
    /// back when the mod is installed again).
    pub taken_back: Vec<TakenMod>,
}
/// A loaded mod whose values Reset all to default took back ([`TagsCheck::taken_back`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TakenMod {
    /// Its name as the record keeps it.
    pub source: String,
    pub heroes: Vec<String>,
    /// The project it was built from.
    pub project_id: String,
}
/// A loaded mod built by an earlier version of the app ([`TagsCheck::older`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OlderMod {
    /// Its name as the install record keeps it.
    pub source: String,
    /// The heroes whose tag words it sets.
    pub heroes: Vec<String>,
    /// Its file in the addons folder.
    pub file: String,
    /// Its tag words show in the game now: its own hero text is the one the
    /// game reads, or the app's file holds them.
    pub shows: bool,
}
/// The kept record of the last reconcile could not be read.
pub const STATE_UNREADABLE: &str = "The app's record of its shared package for hero tags";

fn hero_name(model: &str) -> String {
    deadlock_components::heroes::display_name(model).unwrap_or_else(|| model.rsplit('/').next().unwrap_or(model).trim_end_matches(".vmdl").to_owned())
}
fn named(winners: &[&Winner]) -> Vec<NamedMod> {
    let mut out: Vec<NamedMod> = vec![];
    for w in winners {
        let hero = hero_name(&w.model);
        match out.iter_mut().find(|m| m.source == w.source) {
            Some(found) if !found.heroes.contains(&hero) => found.heroes.push(hero),
            Some(_) => {}
            None => out.push(NamedMod { source: w.source.clone(), heroes: vec![hero] }),
        }
    }
    out
}
/// Whether the app's package is in line with the loaded mods, WITHOUT changing
/// anything in the addons folder or the state folder (`shared_package::look`,
/// `leftovers`, `plan`, `stale`). Out of line: a leftover of a stopped run;
/// the merged winners differ from the recorded ones; the recorded package is
/// missing or other bytes are there; the game's hero text changed since. Any
/// doubt is state `Unknown`, never out of line. The app never rewrites by itself.
pub fn check(state: &Path, settings: &Settings, records: std::result::Result<BTreeMap<String, OldMod>, String>) -> TagsCheck {
    let unknown = |doubt: String| TagsCheck { state: CheckState::Unknown, doubt: Some(doubt), ..Default::default() };
    if settings.deadlock.is_empty() {
        return TagsCheck::default();
    }
    let citadel = Path::new(&settings.deadlock).join("game").join("citadel");
    let addons = citadel.join("addons");
    if !addons.is_dir() {
        return TagsCheck::default();
    }
    let archive = citadel.join("pak01_dir.vpk");
    // A reconcile's private names would look like leftovers: never check during one.
    let _guard = shared_package::lock();
    let state_file = state.join(STATE_FILE);
    let kept: Option<SharedState> = match fs::read(&state_file) {
        Ok(raw) => match serde_json::from_slice(&raw) {
            Ok(kept) => Some(kept),
            Err(_) => return unknown(format!("{STATE_UNREADABLE} ({}) {}.", state_file.display(), shared_package::LEFT_AS_IS)),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return unknown(format!("{STATE_UNREADABLE} ({}) {}.", state_file.display(), shared_package::LEFT_AS_IS)),
    };
    let values = match load(&state.join(VALUES_FILE)) {
        Ok(values) => values,
        Err(error) => return unknown(error),
    };
    let marks = match load_marks(&state.join(MARKS_FILE)) {
        Ok(marks) => marks,
        Err(error) => return unknown(error),
    };
    let records = match records {
        Ok(records) => records,
        Err(what) => return unknown(format!("{what} {}.", shared_package::LEFT_AS_IS)),
    };
    let found = match shared_package::look(&addons) {
        Ok(found) => found,
        Err(error) => return unknown(message(error)),
    };
    let name_of = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let back = taken_back(&values, &marks);
    let is_back = |w: &Winner| back.contains_key(&(w.source.clone(), w.recorded));
    // A taken-back mod is never a winner of the kept file: words of it still
    // there (a reset whose reconcile did not finish) are their own reason.
    let (kept_back, kept_winners): (Vec<Winner>, Vec<Winner>) = kept.as_ref().map(|k| k.winners.clone()).unwrap_or_default().into_iter().partition(|w| is_back(w));
    let holds = holds_of(&kept_winners);
    let (loaded, off): (Vec<&PathBuf>, Vec<&PathBuf>) = found.own.iter().partition(|p| shared_package::loaded_slot(&name_of(p)).is_some());
    if loaded.is_empty() && !off.is_empty() {
        return TagsCheck { state: CheckState::SwitchedOff, file: Some(name_of(off[0])), holds, ..Default::default() };
    }
    // Planned with the taken-back values too, to tell which loaded mods they are; then left out.
    let entries = in_force(values, &Marks::default());
    let old = |source: &AddonSource| records.get(&source.identity).cloned();
    let keys = |model: &str| keys_of(&archive, model);
    let mut planned = match shared_package::plan(&addons, &archive, &found.files, &entries, &old, &keys) {
        Ok(planned) => planned,
        Err(error) => return unknown(message(error)),
    };
    let older_keys = planned.older.clone();
    let is_older = |e: &ValuesEntry| older_keys.iter().any(|(_, source, recorded)| e.source == *source && e.recorded == *recorded);
    let (back_entries, kept_entries): (Vec<ValuesEntry>, Vec<ValuesEntry>) =
        std::mem::take(&mut planned.entries).into_iter().partition(|e| !is_older(e) && back.contains_key(&(e.source.clone(), e.recorded)));
    let brings = |e: &ValuesEntry| e.heroes.iter().any(|h| !h.rows.is_empty() || h.colors.is_some() || h.name_area.is_some());
    let in_force_count = kept_entries.iter().filter(|e| !is_older(e) && brings(e)).count() as u32;
    let mut taken: Vec<TakenMod> = vec![];
    for e in &back_entries {
        let project_id = back.get(&(e.source.clone(), e.recorded)).cloned().unwrap_or_default();
        let heroes: Vec<String> = e.heroes.iter().map(|h| hero_name(&h.model)).collect();
        match taken.iter_mut().find(|m| m.source == e.source && m.project_id == project_id) {
            Some(found) => found.heroes.extend(heroes.into_iter().filter(|h| !found.heroes.contains(h)).collect::<Vec<_>>()),
            None => taken.push(TakenMod { source: e.source.clone(), heroes, project_id }),
        }
    }
    planned.entries = kept_entries;
    let merged = shared_package::merge_tags(&planned.entries);
    let kinds = merged.kinds();
    // Mods built by an earlier version: their words come from their own hero text.
    let read_back = |w: &Winner| planned.older.iter().any(|(_, source, recorded)| w.source == *source && w.recorded == *recorded);
    let front = shared_package::older_in_front(&found.files, &kinds, &planned);
    let placeable = kinds.is_empty() || shared_package::choose_slot(&found.files, &kinds).is_ok();
    // A free number a new mod would take while it is the last one in front of an
    // earlier version's mod with tag words: the app's file would have no place.
    let keep_free: Vec<u8> = if placeable && !kinds.is_empty() && front.is_some() {
        let taken: std::collections::BTreeSet<u8> = found.files.iter().filter_map(|f| shared_package::slot_of(&f.name)).collect();
        (shared_package::FIRST_SLOT..=shared_package::LAST_SLOT)
            .filter(|slot| !taken.contains(slot))
            .filter(|&slot| {
                let mut files = found.files.clone();
                files.push(shared_package::AddonFile { name: shared_package::slot_name(slot), holds: vec![], unreadable: false });
                shared_package::choose_slot(&files, &kinds).is_err()
            })
            .collect()
    } else {
        vec![]
    };
    let older: Vec<OlderMod> = planned
        .older
        .iter()
        .map(|(file, source, recorded)| {
            let words: Vec<&Winner> = merged.winners.iter().filter(|w| w.source == *source && w.recorded == *recorded).collect();
            let in_front = loaded.is_empty() && front.is_some_and(|(name, _, _)| name == file);
            let held = !loaded.is_empty() && words.iter().all(|w| kept_winners.contains(*w));
            let heroes = named(&words).into_iter().next().map(|m| m.heroes).unwrap_or_default();
            OlderMod { source: source.clone(), heroes, file: file.clone(), shows: in_front || held }
        })
        .collect();
    let build_again = match front {
        Some((file, source, recorded)) if !placeable && !shared_package::all_from(&merged, source, *recorded) => older.iter().find(|m| m.file == *file).cloned(),
        _ => None,
    };
    let mut reasons = vec![];
    let recorded = kept.as_ref().and_then(|k| k.path.clone());
    if let Some(path) = &recorded {
        if kept.as_ref().is_some_and(|k| shared_package::stale(&archive, &k.base)) {
            reasons.push(Reason::GameUpdated);
        }
        let same = shared_package::file_digest(path).is_some_and(|(size, sha256)| kept.as_ref().is_some_and(|k| size == k.size && sha256 == k.sha256));
        if !same || !loaded.iter().any(|p| *p == path) {
            reasons.push(Reason::MissingOrChanged);
        }
    } else if !loaded.is_empty() {
        reasons.push(Reason::MissingOrChanged);
    }
    if merged.winners != kept_winners {
        let gone: Vec<&Winner> = kept_winners.iter().filter(|w| !merged.winners.iter().any(|m| m.source == w.source)).collect();
        let added: Vec<&Winner> = merged.winners.iter().filter(|m| !kept_winners.contains(m)).collect();
        // Words read back from an earlier version's mod are no stopped install:
        // they are told by `older` (and whether they show).
        let installed: Vec<&Winner> = added.iter().copied().filter(|w| !read_back(w)).collect();
        if !gone.is_empty() {
            reasons.push(Reason::ModRemoved { mods: named(&gone) });
        }
        if !installed.is_empty() || (gone.is_empty() && added.len() == installed.len()) {
            reasons.push(Reason::InstallStopped { mods: named(&installed) });
        }
    }
    if !kept_back.is_empty() {
        let refs: Vec<&Winner> = kept_back.iter().collect();
        reasons.push(Reason::TakenBack { mods: named(&refs) });
    }
    if !shared_package::leftovers(&found.files).is_empty() && !reasons.iter().any(|r| matches!(r, Reason::InstallStopped { .. })) {
        reasons.push(Reason::InstallStopped { mods: vec![] });
    }
    let own_slot = loaded.iter().filter_map(|p| shared_package::loaded_slot(&name_of(p))).min();
    let hidden = match own_slot {
        Some(own) => shared_package::hiding(&found.files, planned.holders, &merged.kinds())
            .into_iter()
            .filter(|name| shared_package::loaded_slot(name).is_some_and(|slot| slot > own))
            .collect(),
        None => vec![],
    };
    let area_lost_to = area_lost_to(&found.files, own_slot, &merged.kinds());
    let text_lost_to = text_lost_to(&found.files, own_slot, &merged.kinds(), &planned.older);
    let file = loaded.first().map(|p| name_of(p)).or_else(|| recorded.as_deref().map(name_of));
    let state = if !reasons.is_empty() {
        CheckState::OutOfLine
    } else if loaded.is_empty() && merged.winners.iter().all(|w| read_back(w)) {
        CheckState::None
    } else {
        CheckState::InLine
    };
    TagsCheck { state, reasons, file, holds, hidden, area_lost_to, text_lost_to, doubt: None, older, build_again, room: placeable, keep_free, in_force: in_force_count, taken_back: taken }
}
/// The loaded files of `files` in front of the app's file at `own` (a lower
/// number) that carry either style file of the hero's name, while the app's
/// file holds a name area (`kinds`): their copy is the one the game reads.
fn area_lost_to(files: &[shared_package::AddonFile], own: Option<u8>, kinds: &[shared_package::SharedKind]) -> Vec<String> {
    let area = [shared_package::SharedKind::NameStyle, shared_package::SharedKind::RosterStyle];
    match own {
        Some(own) if kinds.iter().any(|k| area.contains(k)) => files
            .iter()
            .filter(|f| f.holds_any(&area) && shared_package::loaded_slot(&f.name).is_some_and(|slot| slot < own))
            .map(|f| f.name.clone())
            .collect(),
        _ => vec![],
    }
}
/// The loaded files of `files` in front of the app's file at `own` (a lower
/// number) that carry the game's hero text, while the app's file holds tag
/// words (`kinds`): their copy is the one the game reads. The mods of an
/// earlier version of the app (`older`, by file name) are left out.
fn text_lost_to(files: &[shared_package::AddonFile], own: Option<u8>, kinds: &[shared_package::SharedKind], older: &[(String, String, u64)]) -> Vec<String> {
    let text = [shared_package::SharedKind::HeroText];
    match own {
        Some(own) if kinds.contains(&text[0]) => files
            .iter()
            .filter(|f| f.holds_any(&text) && shared_package::loaded_slot(&f.name).is_some_and(|slot| slot < own))
            .filter(|f| !older.iter().any(|(name, _, _)| *name == f.name))
            .map(|f| f.name.clone())
            .collect(),
        _ => vec![],
    }
}
/// The hero's three tag keys from the game's definitions in `archive`.
fn keys_of(archive: &Path, model: &str) -> std::result::Result<[String; 3], &'static str> {
    match deadlock_vpk::Vpk::open(archive) {
        Ok(vpk) => deadlock_components::hero_tags::read_keys(&vpk, model),
        Err(_) => Err(deadlock_components::hero_tags::KEYS_NO_DEFINITIONS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_components::hero_tags;

    #[test]
    fn what_the_package_holds_names_words_colours_and_name_area_apart() {
        let win = |model: &str, source: &str, slot: u8, color: Option<shared_package::ColorValue>, area: bool| Winner {
            model: model.into(), slot, text: String::new(), source: source.into(), recorded: 1, color, class: String::new(),
            area: area.then(deadlock_project::name_area::NameArea::default),
        };
        let a = "models/heroes_staging/a/a.vmdl";
        let b = "models/heroes_staging/b/b.vmdl";
        let held = holds_of(&[
            win(a, "Mod 1", 1, None, false),
            win(a, "Mod 1", 2, None, false),
            win(b, "Mod 2", 0, Some(shared_package::ColorValue::TagBackground), false),
            win(b, "Mod 2", 0, None, true),
        ]);
        assert_eq!(held.len(), 2);
        assert_eq!((held[0].source.as_str(), held[0].words, held[0].colors, held[0].area), ("Mod 1", true, false, false));
        // A mod that brought only colours and a name area brings no tag words.
        assert_eq!((held[1].source.as_str(), held[1].words, held[1].colors, held[1].area), ("Mod 2", false, true, true));
    }
    use deadlock_pipeline::shared_package::HeroValues;
    use deadlock_project::hero_tags::HeroTagRow;

    const SAMPLE: &str = "models/heroes_wip/sample/sample.vmdl";

    fn keys() -> [String; 3] {
        [1, 2, 3].map(|n| format!("Citadel_Sample_HeroTag_{n}"))
    }
    fn heroes(word: &str) -> Vec<HeroValues> {
        vec![HeroValues { model: SAMPLE.into(), keys: keys(), rows: vec![HeroTagRow { slot: 1, enabled: true, text: word.into() }], classes: vec![], colors: None, name_area: None }]
    }
    fn english(first: &str) -> String {
        format!("\u{feff}\"lang\"\r\n{{\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t\"Citadel_Sample_HeroTag_1\"\t\"{first}\"\r\n\t\t\"Citadel_Sample_HeroTag_2\"\t\"S2\"\r\n\t\t\"Citadel_Sample_HeroTag_3\"\t\"S3\"\r\n\t}}\r\n}}\r\n")
    }
    /// A game folder with its English heroes text and an addons folder, in a temporary folder.
    fn deadlock(temp: &Path) -> Settings {
        let citadel = temp.join("deadlock/game/citadel");
        let folder = hero_tags::folder(&citadel.join("pak01_dir.vpk"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("citadel_heroes_english.txt"), english("S1")).unwrap();
        fs::create_dir_all(citadel.join("addons")).unwrap();
        Settings { deadlock: temp.join("deadlock").display().to_string(), ..Settings::default() }
    }
    /// A mod in the addons folder with one small file; its identity.
    fn mod_file(settings: &Settings, name: &str, entries: &[(&str, &[u8])]) -> String {
        let stage = tempfile::tempdir().unwrap();
        for (relative, bytes) in entries {
            let file = stage.path().join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        let paths: Vec<String> = entries.iter().map(|(p, _)| (*p).to_owned()).collect();
        let target = Path::new(&settings.deadlock).join("game/citadel/addons").join(name);
        deadlock_vpk::write_vpk(stage.path(), &paths, &target, None, 2, &mut || Ok(())).unwrap();
        deadlock_pipeline::mod_update::identity_of(&target).unwrap()
    }
    fn project(name: &str) -> deadlock_project::Project {
        let mut project = deadlock_project::Project::default();
        project.name = name.into();
        project.vpk_number = 30;
        project
    }
    fn shared(settings: &Settings) -> PathBuf {
        Path::new(&settings.deadlock).join("game/citadel/addons/pak02_dir.vpk")
    }

    #[test]
    fn the_values_are_recorded_under_the_identity_and_a_bad_record_stops_the_install() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(VALUES_FILE);
        let p = project("Sample mod");
        record(&path, &InstallValues { project: &p, identity: "id-1", heroes: &heroes("Mine") }).unwrap();
        let saved = load(&path).unwrap();
        assert_eq!(saved.values["id-1"].entry.source, "Sample mod");
        assert_eq!(saved.values["id-1"].file, "pak30_dir.vpk");
        assert_eq!(saved.values["id-1"].entry.heroes, heroes("Mine"));
        // A record that cannot be read stops an install with values, and says so.
        fs::write(&path, b"{ not json").unwrap();
        let error = record(&path, &InstallValues { project: &p, identity: "id-2", heroes: &heroes("Mine") }).unwrap_err().to_string();
        assert!(error.contains(VALUES_UNREADABLE), "{error}");
        assert_eq!(fs::read(&path).unwrap(), b"{ not json", "the record is left as it was");
        // A mod without tags does not need the record.
        record(&path, &InstallValues { project: &p, identity: "id-3", heroes: &[] }).unwrap();
    }

    #[test]
    fn the_install_writes_the_package_and_doubt_leaves_it_as_it_is() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let state = temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let cancel = CancellationToken::new();
        let identity = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        let p = project("Sample mod");
        record(&state.join(VALUES_FILE), &InstallValues { project: &p, identity: &identity, heroes: &heroes("Mine") }).unwrap();
        let line = reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        assert!(line.contains("pak02_dir.vpk"), "{line}");
        let package = deadlock_vpk::Vpk::open(shared(&settings)).unwrap();
        assert_eq!(package.read("resource/localization/citadel_heroes/citadel_heroes_english.txt").unwrap(), english("Mine").into_bytes());
        drop(package);
        let kept: SharedState = serde_json::from_slice(&fs::read(state.join(STATE_FILE)).unwrap()).unwrap();
        assert_eq!(kept.path.as_deref(), Some(shared(&settings).as_path()));
        assert_eq!(kept.winners.len(), 1);
        // The record cannot be read: the line says so and the package stays.
        fs::write(state.join(VALUES_FILE), b"[").unwrap();
        let line = reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        assert!(line.starts_with(NOT_APPLIED) && line.contains(VALUES_UNREADABLE), "{line}");
        assert!(shared(&settings).is_file());
        // The install records cannot be read: nothing changes.
        let before = fs::read(shared(&settings)).unwrap();
        fs::write(state.join(VALUES_FILE), b"{\"schema\":1,\"values\":{}}").unwrap();
        let line = reconcile(&state, &settings, Err("The app's install records".into()), &cancel).unwrap();
        assert!(line.contains(shared_package::LEFT_AS_IS), "{line}");
        assert_eq!(fs::read(shared(&settings)).unwrap(), before);
        // A loaded file that cannot be read: nothing changes, though no values are left.
        fs::write(Path::new(&settings.deadlock).join("game/citadel/addons/pak33_dir.vpk"), b"not a package").unwrap();
        let line = reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        assert!(line.contains("pak33_dir.vpk") && line.contains(shared_package::LEFT_AS_IS), "{line}");
        assert_eq!(fs::read(shared(&settings)).unwrap(), before);
    }

    /// Every name in the addons folder with its bytes: a check must leave it exactly so.
    fn snapshot(settings: &Settings) -> BTreeMap<String, Vec<u8>> {
        let addons = Path::new(&settings.deadlock).join("game/citadel/addons");
        fs::read_dir(addons).unwrap().map(|e| e.unwrap()).map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap())).collect()
    }
    fn checked(state: &Path, settings: &Settings) -> TagsCheck {
        let before = snapshot(settings);
        let found = check(state, settings, Ok(BTreeMap::new()));
        assert_eq!(snapshot(settings), before, "the check changes nothing in the addons folder");
        found
    }
    #[test]
    fn a_lower_numbered_file_with_the_name_s_style_files_is_named_when_the_app_s_file_holds_a_name_area() {
        use shared_package::{AddonFile, SharedKind::*};
        let file = |name: &str, holds: Vec<shared_package::SharedKind>| AddonFile { name: name.into(), holds, unreadable: false };
        let files = [file("pak01_dir.vpk", vec![NameStyle]), file("pak02_dir.vpk", vec![RosterStyle, HeroText]), file("pak03_dir.vpk", vec![HeroText]), file("pak09_dir.vpk", vec![NameStyle]), file("pak04_dir_off.vpk", vec![NameStyle])];
        // The app's file at pak05 with a name area: the two in front that carry a name style file.
        assert_eq!(area_lost_to(&files, Some(5), &[HeroText, NameStyle, RosterStyle]), ["pak01_dir.vpk", "pak02_dir.vpk"]);
        // Without a name area, or without the app's file loaded, nothing is lost.
        assert!(area_lost_to(&files, Some(5), &[HeroText]).is_empty());
        assert!(area_lost_to(&files, None, &[NameStyle]).is_empty());
        // A file that could not be read may carry them.
        let unread = [AddonFile { name: "pak03_dir.vpk".into(), holds: vec![], unreadable: true }];
        assert_eq!(area_lost_to(&unread, Some(5), &[NameStyle]), ["pak03_dir.vpk"]);
    }
    #[test]
    fn a_lower_numbered_file_of_another_maker_with_the_hero_text_is_named_when_the_app_s_file_holds_tag_words() {
        use shared_package::{AddonFile, SharedKind::*};
        let file = |name: &str, holds: Vec<shared_package::SharedKind>| AddonFile { name: name.into(), holds, unreadable: false };
        let files = [file("pak01_dir.vpk", vec![NameStyle]), file("pak02_dir.vpk", vec![HeroText]), file("pak03_dir.vpk", vec![HeroText, TagStyle]), file("pak09_dir.vpk", vec![HeroText]), file("pak04_dir_off.vpk", vec![HeroText])];
        let older = [("pak03_dir.vpk".to_owned(), "Older mod".to_owned(), 1)];
        // The app's file at pak05 with tag words: the other maker's file in front; the earlier version's mod is told apart.
        assert_eq!(text_lost_to(&files, Some(5), &[HeroText], &older), ["pak02_dir.vpk"]);
        assert_eq!(text_lost_to(&files, Some(5), &[HeroText, NameStyle], &[]), ["pak02_dir.vpk", "pak03_dir.vpk"]);
        // Without tag words in the app's file, or without the app's file loaded, nothing is lost.
        assert!(text_lost_to(&files, Some(5), &[TagStyle, NameStyle], &[]).is_empty());
        assert!(text_lost_to(&files, None, &[HeroText], &[]).is_empty());
        // A file that could not be read may carry it.
        let unread = [AddonFile { name: "pak03_dir.vpk".into(), holds: vec![], unreadable: true }];
        assert_eq!(text_lost_to(&unread, Some(5), &[HeroText], &[]), ["pak03_dir.vpk"]);
    }
    fn names(mods: &[NamedMod]) -> Vec<&str> {
        mods.iter().map(|m| m.source.as_str()).collect()
    }

    #[test]
    fn the_check_changes_nothing_and_is_in_line_right_after_a_reconcile() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let state = temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let cancel = CancellationToken::new();
        // Nothing installed, nothing kept: nothing to say.
        assert_eq!(checked(&state, &settings).state, CheckState::None);
        let identity = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("Sample mod"), identity: &identity, heroes: &heroes("Mine") }).unwrap();
        // The install stopped after the copy: its tag words are not in a file yet.
        let found = checked(&state, &settings);
        assert_eq!(found.state, CheckState::OutOfLine);
        assert!(matches!(&found.reasons[..], [Reason::InstallStopped { mods }] if names(mods) == ["Sample mod"]), "{found:?}");
        reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        let found = checked(&state, &settings);
        assert_eq!((found.state, found.file.as_deref()), (CheckState::InLine, Some("pak02_dir.vpk")), "{found:?}");
        assert!(found.reasons.is_empty() && found.hidden.is_empty());
        assert_eq!(found.holds.len(), 1);
        assert_eq!((found.holds[0].source.as_str(), found.holds[0].model.as_str()), ("Sample mod", SAMPLE));
        assert!(found.text_lost_to.is_empty());
        // Another maker's mod with the hero text at a lower number than the app's file.
        let addons = Path::new(&settings.deadlock).join("game/citadel/addons");
        // The app's file renumbered by a mod manager, then another maker's mod in front of it.
        fs::rename(addons.join("pak02_dir.vpk"), addons.join("pak04_dir.vpk")).unwrap();
        mod_file(&settings, "pak03_dir.vpk", &[("resource/localization/citadel_heroes/citadel_heroes_english.txt", english("Other").as_bytes())]);
        let found = checked(&state, &settings);
        assert_eq!((found.file.as_deref(), found.text_lost_to.clone()), (Some("pak04_dir.vpk"), vec!["pak03_dir.vpk".to_owned()]), "{found:?}");
        assert!(found.hidden.is_empty(), "{found:?}");
    }

    /// The game's archive holding a compiled ability stylesheet with `text`.
    fn styled_game(settings: &Settings, text: &str) {
        let mut data = vec![1, 2, 3, 4, 0, 0];
        data.extend(text.as_bytes());
        let blocks = [("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())];
        let mut style = vec![0u8; 16];
        style[4..6].copy_from_slice(&12u16.to_le_bytes());
        style[8..12].copy_from_slice(&8u32.to_le_bytes());
        style[12..16].copy_from_slice(&3u32.to_le_bytes());
        style.resize(16 + 36, 0);
        for (i, (name, bytes)) in blocks.iter().enumerate() {
            style.resize((style.len() + 15) & !15, 0);
            let (start, entry) = (style.len(), 16 + 12 * i);
            style.extend(bytes);
            style[entry..entry + 4].copy_from_slice(name.as_bytes());
            style[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
            style[entry + 8..entry + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        }
        let size = style.len() as u32;
        style[..4].copy_from_slice(&size.to_le_bytes());
        let stage = tempfile::tempdir().unwrap();
        let path = deadlock_components::hero_styles::ABILITIES_STYLE;
        fs::create_dir_all(stage.path().join(path).parent().unwrap()).unwrap();
        fs::write(stage.path().join(path), style).unwrap();
        let citadel = Path::new(&settings.deadlock).join("game/citadel");
        deadlock_vpk::write_vpk(stage.path(), &[path.to_owned()], &citadel.join("pak90_dir.vpk"), None, 2, &mut || Ok(())).unwrap();
        fs::rename(citadel.join("pak90_dir.vpk"), citadel.join("pak01_dir.vpk")).unwrap();
    }

    #[test]
    fn a_package_of_colours_only_is_in_line_after_a_reconcile_and_out_of_date_after_a_game_update() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        styled_game(&settings, "CitadelHeroAbilities{opacity: 1;}\nCitadelHeroAbilities.hero_sample{wash-color: sampleColor;}\n");
        let state = temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let identity = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        let colors = deadlock_project::hero_colors::HeroColors { ability_icons: Some("#00ff00".into()), ..Default::default() };
        let values = [HeroValues { model: SAMPLE.into(), keys: Default::default(), rows: vec![], classes: vec!["hero_sample".into()], colors: Some(colors), name_area: None }];
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("Sample mod"), identity: &identity, heroes: &values }).unwrap();
        // The only test of this binary that sets the colour switch (one that reads the colours waits for it).
        let _switch = crate::hero_tags::COLOR_SWITCH.lock().unwrap_or_else(|e| e.into_inner());
        let result = std::panic::catch_unwind(|| {
            // Switched off, the colours are not applied: no package.
            deadlock_components::hero_styles::open_for_test(Some(deadlock_components::hero_styles::Switches { colors: false }));
            assert!(reconcile(&state, &settings, Ok(BTreeMap::new()), &CancellationToken::new()).is_none());
            assert_eq!(checked(&state, &settings).state, CheckState::None);
            // The app's switches apply them.
            deadlock_components::hero_styles::open_for_test(None);
            let line = reconcile(&state, &settings, Ok(BTreeMap::new()), &CancellationToken::new()).unwrap();
            assert!(line.contains("pak02_dir.vpk"), "{line}");
            let found = checked(&state, &settings);
            assert_eq!((found.state, found.reasons.clone()), (CheckState::InLine, vec![]), "{found:?}");
            // The game's stylesheet changed: out of date.
            styled_game(&settings, "CitadelHeroAbilities{opacity: 0.5;}\nCitadelHeroAbilities.hero_sample{wash-color: sampleColor;}\n");
            let found = checked(&state, &settings);
            assert_eq!((found.state, found.reasons.clone()), (CheckState::OutOfLine, vec![Reason::GameUpdated]), "{found:?}");
        });
        deadlock_components::hero_styles::open_for_test(None);
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    #[test]
    fn the_check_names_each_reason_and_changes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let state = temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let cancel = CancellationToken::new();
        let addons = Path::new(&settings.deadlock).join("game/citadel/addons");
        let identity = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("Sample mod"), identity: &identity, heroes: &heroes("Mine") }).unwrap();
        let fresh = || reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        fresh();
        // The game was updated: its hero text changed after the file was written.
        let english_file = hero_tags::folder(&Path::new(&settings.deadlock).join("game/citadel/pak01_dir.vpk")).join("citadel_heroes_english.txt");
        fs::write(&english_file, english("Patched")).unwrap();
        let found = checked(&state, &settings);
        assert_eq!((found.state, &found.reasons[..]), (CheckState::OutOfLine, &[Reason::GameUpdated][..]), "{found:?}");
        fresh();
        assert_eq!(checked(&state, &settings).state, CheckState::InLine);
        // A mod with tag words was removed (or switched off): its words are still in the file.
        let moved = temp.path().join("pak30_dir.vpk");
        fs::rename(addons.join("pak30_dir.vpk"), &moved).unwrap();
        let found = checked(&state, &settings);
        assert!(matches!(&found.reasons[..], [Reason::ModRemoved { mods }] if names(mods) == ["Sample mod"] && mods[0].heroes.len() == 1), "{found:?}");
        fs::rename(&moved, addons.join("pak30_dir.vpk")).unwrap();
        assert_eq!(checked(&state, &settings).state, CheckState::InLine);
        // The file is missing.
        let package = fs::read(shared(&settings)).unwrap();
        fs::remove_file(shared(&settings)).unwrap();
        let found = checked(&state, &settings);
        assert_eq!((&found.reasons[..], found.file.as_deref()), (&[Reason::MissingOrChanged][..], Some("pak02_dir.vpk")), "{found:?}");
        // A stopped run left a file under a private name: the check leaves it there.
        fs::write(shared(&settings), &package).unwrap();
        fs::write(addons.join(".dmb-check-0123456789abcdef0123456789abcdef--pak09_dir.vpk.tmp"), b"x").unwrap();
        let found = checked(&state, &settings);
        assert!(matches!(&found.reasons[..], [Reason::InstallStopped { mods }] if mods.is_empty()), "{found:?}");
        fs::remove_file(addons.join(".dmb-check-0123456789abcdef0123456789abcdef--pak09_dir.vpk.tmp")).unwrap();
        // Another maker's mod with the hero text: its hero text does not show while the file is in place.
        mod_file(&settings, "pak40_dir.vpk", &[("resource/localization/citadel_heroes/citadel_heroes_english.txt", english("Theirs").as_bytes())]);
        let found = checked(&state, &settings);
        assert_eq!((found.state, found.hidden.clone()), (CheckState::InLine, vec!["pak40_dir.vpk".to_owned()]), "{found:?}");
        fs::remove_file(addons.join("pak40_dir.vpk")).unwrap();
        // Switched off in a mod manager: said, nothing else.
        fs::rename(shared(&settings), addons.join("pak02_dir_off.vpk")).unwrap();
        let found = checked(&state, &settings);
        assert_eq!((found.state, found.file.as_deref()), (CheckState::SwitchedOff, Some("pak02_dir_off.vpk")), "{found:?}");
        fs::rename(addons.join("pak02_dir_off.vpk"), shared(&settings)).unwrap();
        assert_eq!(checked(&state, &settings).state, CheckState::InLine);
        // Switched off by a name after `.vpk`: the same, and a reconcile writes no second package.
        fs::rename(shared(&settings), addons.join("pak02_dir.vpk.disabled")).unwrap();
        let found = checked(&state, &settings);
        assert_eq!((found.state, found.file.as_deref(), found.reasons.len()), (CheckState::SwitchedOff, Some("pak02_dir.vpk.disabled"), 0), "{found:?}");
        let before = snapshot(&settings);
        fresh();
        assert_eq!(snapshot(&settings), before, "nothing is written beside the switched-off copy");
        fs::rename(addons.join("pak02_dir.vpk.disabled"), shared(&settings)).unwrap();
        fresh();
        assert_eq!(checked(&state, &settings).state, CheckState::InLine);
        // Doubt is never "out of date": a loaded file, the kept record or the install records that cannot be read.
        fs::write(addons.join("pak33_dir.vpk"), b"not a package").unwrap();
        let found = checked(&state, &settings);
        assert!(found.state == CheckState::Unknown && found.doubt.as_deref().is_some_and(|d| d.contains("pak33_dir.vpk")), "{found:?}");
        fs::remove_file(addons.join("pak33_dir.vpk")).unwrap();
        let kept = fs::read(state.join(STATE_FILE)).unwrap();
        fs::write(state.join(STATE_FILE), b"[").unwrap();
        let found = checked(&state, &settings);
        assert!(found.state == CheckState::Unknown && found.doubt.as_deref().is_some_and(|d| d.contains(STATE_FILE)), "{found:?}");
        fs::write(state.join(STATE_FILE), kept).unwrap();
        let found = check(&state, &settings, Err("The app's install records".into()));
        assert!(found.state == CheckState::Unknown && found.doubt.as_deref().is_some_and(|d| d.contains("install records")), "{found:?}");
        assert_eq!(checked(&state, &settings).state, CheckState::InLine);
    }

    /// The page's two calls: the check (no operation lease) and Rebuild (the reconcile without an install).
    #[test]
    fn rebuild_brings_the_file_in_line_and_the_check_takes_no_lease() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        app.save_settings(&settings).unwrap();
        let identity = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        record(&app.state_directory.join(VALUES_FILE), &InstallValues { project: &project("Sample mod"), identity: &identity, heroes: &heroes("Mine") }).unwrap();
        // While another operation runs, the check still answers.
        let during = app.operation("Sample operation", |_, _| app.check_hero_tags()).unwrap().0;
        assert_eq!(during.state, CheckState::OutOfLine);
        let line = app.rebuild_hero_tags().unwrap().unwrap();
        assert!(line.contains("pak02_dir.vpk"), "{line}");
        assert_eq!(app.check_hero_tags().unwrap().state, CheckState::InLine);
        assert!(shared(&settings).is_file());
    }

    #[test]
    fn an_identity_change_carries_the_values() {
        let temp = tempfile::tempdir().unwrap();
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        let path = app.state_directory.join(VALUES_FILE);
        let p = project("Sample mod");
        record(&path, &InstallValues { project: &p, identity: "before", heroes: &heroes("Mine") }).unwrap();
        app.carry_identity("before", "after");
        let saved = load(&path).unwrap();
        assert!(!saved.values.contains_key("before"));
        assert_eq!(saved.values["after"].entry.heroes, heroes("Mine"));
    }

    /// The game archive with hero definitions for a roster hero and another
    /// hero, and an English text holding both heroes' tags.
    fn game_with_definitions(settings: &Settings, hero: &str) {
        let citadel = Path::new(&settings.deadlock).join("game/citadel");
        let tree = tempfile::tempdir().unwrap();
        let definitions = format!(
            r##"{{ hero_one = {{ m_strModelName = "{hero}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] }} hero_two = {{ m_strModelName = "models/heroes_wip/other/other.vmdl" m_vecHeroTags = [ "#Citadel_Other_HeroTag_1", "#Citadel_Other_HeroTag_2", "#Citadel_Other_HeroTag_3" ] }} }}"##
        );
        fs::create_dir_all(tree.path().join("scripts")).unwrap();
        fs::write(tree.path().join("scripts/heroes.vdata"), definitions).unwrap();
        // The writer refuses the game's own name: written as another number and renamed.
        let spare = citadel.join("pak42_dir.vpk");
        deadlock_vpk::write_vpk(tree.path(), &["scripts/heroes.vdata".to_owned()], &spare, None, 2, &mut || Ok(())).unwrap();
        fs::rename(&spare, citadel.join("pak01_dir.vpk")).unwrap();
        fs::write(hero_tags::folder(&citadel.join("pak01_dir.vpk")).join("citadel_heroes_english.txt"), two_heroes("S1", "O1")).unwrap();
    }
    fn two_heroes(sample: &str, other: &str) -> String {
        format!("\u{feff}\"lang\"\r\n{{\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t\"Citadel_Sample_HeroTag_1\"\t\"{sample}\"\r\n\t\t\"Citadel_Sample_HeroTag_2\"\t\"S2\"\r\n\t\t\"Citadel_Sample_HeroTag_3\"\t\"S3\"\r\n\t\t\"Citadel_Other_HeroTag_1\"\t\"{other}\"\r\n\t\t\"Citadel_Other_HeroTag_2\"\t\"O2\"\r\n\t\t\"Citadel_Other_HeroTag_3\"\t\"O3\"\r\n\t}}\r\n}}\r\n")
    }

    #[test]
    fn an_older_mod_gives_the_tags_of_the_hero_its_install_record_names() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let hero = deadlock_components::heroes::roster().unwrap().remove(0);
        game_with_definitions(&settings, &hero.path);
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        let state = app.state_directory.clone();
        let cancel = CancellationToken::new();
        // An older mod of the hero whose text also holds stale words of the other hero.
        let older = mod_file(&settings, "pak31_dir.vpk", &[("resource/localization/citadel_heroes/citadel_heroes_english.txt", two_heroes("Older", "Stale").as_bytes())]);
        let records = serde_json::json!({"schema": 1, "records": {older.clone(): {"project_id": "p", "project_name": "Older mod", "hero": hero.name, "file": "pak31_dir.vpk", "recorded": 5}}});
        fs::create_dir_all(&state).unwrap();
        fs::write(state.join("installed-vpks.json"), serde_json::to_vec(&records).unwrap()).unwrap();
        let found = app.old_mods().unwrap();
        assert_eq!(found[&older].model.as_deref(), Some(hero.path.as_str()), "the record's hero names the model");
        let line = reconcile(&state, &settings, app.old_mods(), &cancel).unwrap();
        assert!(line.contains("Older mod"), "{line}");
        let package = deadlock_vpk::Vpk::open(shared(&settings)).unwrap();
        let english = package.read("resource/localization/citadel_heroes/citadel_heroes_english.txt").unwrap();
        assert_eq!(String::from_utf8(english).unwrap(), two_heroes("Older", "O1"), "only the record's hero; the other hero's stale words are not taken");
        drop(package);
        // Right after the reconcile the check finds the file in line, the read-back mod included.
        let found = check(&state, &settings, app.old_mods());
        assert_eq!(found.state, CheckState::InLine, "{found:?}");
        // The definitions cannot be read: nothing changes.
        let before = fs::read(shared(&settings)).unwrap();
        fs::write(Path::new(&settings.deadlock).join("game/citadel/pak01_dir.vpk"), b"not an archive").unwrap();
        let line = reconcile(&state, &settings, app.old_mods(), &cancel).unwrap();
        assert!(line.contains(shared_package::LEFT_AS_IS), "{line}");
        assert_eq!(fs::read(shared(&settings)).unwrap(), before);
        // Install records that cannot be read are said, not read as none.
        fs::write(state.join("installed-vpks.json"), b"[").unwrap();
        assert!(app.old_mods().unwrap_err().contains("install records"));
    }

    /// The install records as the earlier version wrote them (`installed-vpks.json`):
    /// (identity, project name, hero name, file) per installed mod.
    fn earlier_records(state: &Path, mods: &[(&str, &str, &str, &str)]) {
        let records: serde_json::Map<String, serde_json::Value> = mods
            .iter()
            .map(|(identity, name, hero, file)| ((*identity).to_owned(), serde_json::json!({"project_id": "00000000-0000-4000-8000-000000000001", "project_name": name, "hero": hero, "file": file, "recorded": 1_700_000_000_000u64})))
            .collect();
        fs::create_dir_all(state).unwrap();
        fs::write(state.join("installed-vpks.json"), serde_json::to_vec_pretty(&serde_json::json!({"schema": 1, "records": records})).unwrap()).unwrap();
    }
    /// A mod built by the earlier version: the whole heroes text with its hero's words.
    fn earlier_mod(settings: &Settings, name: &str, sample: &str, other: &str, extra: &[(&str, &[u8])]) -> String {
        let text = two_heroes(sample, other);
        let mut entries: Vec<(&str, &[u8])> = vec![("resource/localization/citadel_heroes/citadel_heroes_english.txt", text.as_bytes())];
        entries.extend_from_slice(extra);
        mod_file(settings, name, &entries)
    }
    /// The check with the app's records, asserting it changes nothing in the
    /// addons folder or the state folder.
    fn looked(app: &crate::app::Application, settings: &Settings) -> TagsCheck {
        let (addons, state) = (snapshot(settings), state_names(&app.state_directory));
        let found = check(&app.state_directory, settings, app.old_mods());
        assert_eq!((snapshot(settings), state_names(&app.state_directory)), (addons, state), "the check changes nothing");
        found
    }
    fn state_names(state: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(state).map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }
    /// The game with definitions, an app with an empty state folder, and its settings.
    fn after_the_update(temp: &Path) -> (Settings, crate::app::Application, deadlock_components::heroes::Hero) {
        let settings = deadlock(temp);
        let hero = deadlock_components::heroes::roster().unwrap().remove(0);
        game_with_definitions(&settings, &hero.path);
        let app = crate::app::Application::new(temp.join("state")).unwrap();
        (settings, app, hero)
    }

    /// The first start after the update: the only mod with tag words was built by
    /// the earlier version at the lowest number, so its own hero text shows its
    /// words and no number is free in front of it. Nothing is out of date and
    /// nothing is written, neither by the check nor by the next install.
    #[test]
    fn an_earlier_mod_alone_in_front_needs_no_notice_and_no_new_file() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        let older = earlier_mod(&settings, "pak02_dir.vpk", "Older", "O1", &[]);
        earlier_records(&app.state_directory, &[(&older, "Older mod", &hero.name, "pak02_dir.vpk")]);
        let found = looked(&app, &settings);
        assert_eq!((found.state, found.reasons.clone()), (CheckState::None, vec![]), "{found:?}");
        let shown = OlderMod { source: "Older mod".into(), heroes: vec![hero.name.clone()], file: "pak02_dir.vpk".into(), shows: true };
        assert_eq!((found.older, found.build_again, found.room), (vec![shown], None, false), "told, and nothing to build again: its own text shows its words");
        // The next install's reconcile (or Rebuild): nothing to write, nothing to say.
        let before = snapshot(&settings);
        let line = reconcile(&app.state_directory, &settings, app.old_mods(), &CancellationToken::new());
        assert_eq!(line, None);
        assert_eq!(snapshot(&settings), before, "no file of the app is added and the earlier mod stays as it is");
        assert_eq!(looked(&app, &settings).state, CheckState::None);
    }

    /// The same mod further back with a free number in front: its words show
    /// already, so the first start says nothing; the next install puts them
    /// into the app's file in front of it, read back from its own text.
    #[test]
    fn an_earlier_mod_further_back_shows_already_and_is_read_back_at_the_next_install() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        let older = earlier_mod(&settings, "pak05_dir.vpk", "Older", "O1", &[]);
        earlier_records(&app.state_directory, &[(&older, "Older mod", &hero.name, "pak05_dir.vpk")]);
        let found = looked(&app, &settings);
        assert_eq!((found.state, found.reasons.clone()), (CheckState::None, vec![]), "{found:?}");
        assert!(matches!(&found.older[..], [m] if m.shows && m.file == "pak05_dir.vpk") && found.build_again.is_none() && found.room, "{found:?}");
        let line = reconcile(&app.state_directory, &settings, app.old_mods(), &CancellationToken::new()).unwrap();
        assert!(line.contains("pak02_dir.vpk") && line.contains("Older mod"), "{line}");
        assert!(Path::new(&settings.deadlock).join("game/citadel/addons/pak05_dir.vpk").is_file(), "the earlier mod is not renamed");
        let found = looked(&app, &settings);
        assert_eq!(found.state, CheckState::InLine);
        assert!(matches!(&found.older[..], [m] if m.shows), "the app's file holds its words: {found:?}");
    }

    /// Two earlier mods for two heroes: the game showed only the hero text of the
    /// lower number. With a free number in front, the next install shows both;
    /// without one, the mod in front is the one to build again.
    #[test]
    fn two_earlier_mods_show_both_heroes_once_the_file_can_go_in_front() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        let first = earlier_mod(&settings, "pak03_dir.vpk", "Older", "O1", &[]);
        // A mod of the other hero, whose record names no hero the app knows: its one hero model says it.
        let second = earlier_mod(&settings, "pak04_dir.vpk", "S1", "Second", &[("models/heroes_wip/other/other.vmdl_c", b"m")]);
        earlier_records(&app.state_directory, &[(&first, "Older mod", &hero.name, "pak03_dir.vpk"), (&second, "Second mod", "", "pak04_dir.vpk")]);
        let found = looked(&app, &settings);
        let shows: Vec<(&str, bool)> = found.older.iter().map(|m| (m.source.as_str(), m.shows)).collect();
        assert_eq!(shows, [("Older mod", true), ("Second mod", false)], "{found:?}");
        assert!(found.build_again.is_none(), "a number is free in front: {found:?}");
        // The lower numbers taken by a mod without tags: no place in front any more.
        mod_file(&settings, "pak02_dir.vpk", &[("resource/deadlock_mod_builder/cccc.txt", b"c")]);
        let found = looked(&app, &settings);
        assert_eq!(found.build_again.as_ref().map(|m| m.source.as_str()), Some("Older mod"), "{found:?}");
        let line = reconcile(&app.state_directory, &settings, app.old_mods(), &CancellationToken::new()).unwrap();
        assert!(line.contains("Build Older mod again") && line.contains("pak03_dir.vpk"), "{line}");
        // Free again: the next install writes the file in front, with both heroes' words.
        fs::remove_file(Path::new(&settings.deadlock).join("game/citadel/addons/pak02_dir.vpk")).unwrap();
        reconcile(&app.state_directory, &settings, app.old_mods(), &CancellationToken::new()).unwrap();
        let package = deadlock_vpk::Vpk::open(shared(&settings)).unwrap();
        let english = package.read("resource/localization/citadel_heroes/citadel_heroes_english.txt").unwrap();
        assert_eq!(String::from_utf8(english).unwrap(), two_heroes("Older", "Second"));
        drop(package);
        let found = looked(&app, &settings);
        assert!(found.state == CheckState::InLine && found.older.iter().all(|m| m.shows), "{found:?}");
    }

    /// The slot chooser for a project whose own number is taken: with an earlier
    /// mod with tag words at pak03 and only pak02 free in front of it, it takes
    /// the next free number after it, so the app's file still has its place;
    /// without the earlier mod it takes the lowest free number as before.
    #[test]
    fn the_slot_chooser_leaves_the_last_number_in_front_of_an_earlier_mod_free() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        app.save_settings(&settings).unwrap();
        let older = earlier_mod(&settings, "pak03_dir.vpk", "Older", "O1", &[]);
        earlier_records(&app.state_directory, &[(&older, "Older mod", &hero.name, "pak03_dir.vpk")]);
        let mut sample = project("Sample mod");
        sample.vpk_number = 3;
        let found = looked(&app, &settings);
        assert!(found.room && found.keep_free == [2], "{found:?}");
        let before = snapshot(&settings);
        assert_eq!(app.choose_free_vpk_slot(sample.clone()).unwrap().slot, 4);
        assert_eq!(snapshot(&settings), before, "choosing writes nothing in the addons folder");
        // A mod at the chosen number leaves the place in front free.
        mod_file(&settings, "pak04_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        assert!(looked(&app, &settings).room);
        // Its own free number is skipped too while it is the last one in front.
        sample.vpk_number = 2;
        assert_eq!(app.choose_free_vpk_slot(sample.clone()).unwrap().slot, 5);
        // Without the earlier mod's record, nothing is kept free.
        earlier_records(&app.state_directory, &[]);
        assert!(looked(&app, &settings).keep_free.is_empty());
        sample.vpk_number = 3;
        assert_eq!(app.choose_free_vpk_slot(sample).unwrap().slot, 2);
    }

    /// An earlier mod switched off in a mod manager stays off: nothing reads
    /// it, renames it or writes for it.
    #[test]
    fn an_earlier_mod_switched_off_stays_off() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        let older = earlier_mod(&settings, "pak05_dir.vpk", "Older", "O1", &[]);
        let addons = Path::new(&settings.deadlock).join("game/citadel/addons");
        fs::rename(addons.join("pak05_dir.vpk"), addons.join("pak05_dir.vpk.disabled")).unwrap();
        earlier_records(&app.state_directory, &[(&older, "Older mod", &hero.name, "pak05_dir.vpk")]);
        let found = looked(&app, &settings);
        assert_eq!((found.state, found.older.len()), (CheckState::None, 0), "{found:?}");
        let before = snapshot(&settings);
        assert_eq!(reconcile(&app.state_directory, &settings, app.old_mods(), &CancellationToken::new()), None);
        assert_eq!(snapshot(&settings), before);
    }

    /// An earlier mod in front with no free number below it while a newer mod
    /// brings tag words for another hero: the line names the earlier mod to
    /// build again; the addons folder stays as it is.
    #[test]
    fn an_earlier_mod_in_front_is_named_when_a_newer_mod_brings_tags() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        let older = earlier_mod(&settings, "pak02_dir.vpk", "Older", "O1", &[]);
        earlier_records(&app.state_directory, &[(&older, "Older mod", &hero.name, "pak02_dir.vpk")]);
        let newer = mod_file(&settings, "pak03_dir.vpk", &[("resource/deadlock_mod_builder/bbbb.txt", b"b")]);
        let other = [1, 2, 3].map(|n| format!("Citadel_Other_HeroTag_{n}"));
        let values = [HeroValues { model: "models/heroes_wip/other/other.vmdl".into(), keys: other, rows: vec![HeroTagRow { slot: 1, enabled: true, text: "Newer".into() }], classes: vec![], colors: None, name_area: None }];
        record(&app.state_directory.join(VALUES_FILE), &InstallValues { project: &project("Newer mod"), identity: &newer, heroes: &values }).unwrap();
        let found = looked(&app, &settings);
        assert!(matches!(&found.reasons[..], [Reason::InstallStopped { mods }] if names(mods) == ["Newer mod"]), "only the newer mod's words are missing: {found:?}");
        assert_eq!(found.build_again.as_ref().map(|m| (m.source.as_str(), m.file.as_str(), m.shows)), Some(("Older mod", "pak02_dir.vpk", true)), "{found:?}");
        let before = snapshot(&settings);
        let line = reconcile(&app.state_directory, &settings, app.old_mods(), &CancellationToken::new()).unwrap();
        assert!(line.starts_with(NOT_APPLIED) && line.contains(shared_package::OLDER_IN_FRONT) && line.contains("Build Older mod again"), "{line}");
        assert_eq!(snapshot(&settings), before);
    }

    /// From the build through the install's hook and record to the written
    /// package, on the hero fixture with made-up definitions and text.
    #[test]
    fn a_build_that_installs_records_the_values_and_writes_the_package() {
        const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
        let temp = tempfile::tempdir().unwrap();
        let tree = temp.path().join("game-source");
        let base = deadlock_vpk::Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
        let mut paths = vec![];
        for entry in base.entries.values() {
            deadlock_core::safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
            paths.push(entry.path.clone());
        }
        drop(base);
        let definitions = format!(r##"{{ hero_sample = {{ m_strModelName = "{HERO}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] }} }}"##);
        deadlock_core::safety::atomic_write(&tree.join("scripts/heroes.vdata"), definitions.into_bytes()).unwrap();
        paths.push("scripts/heroes.vdata".into());
        let citadel = temp.path().join("deadlock/game/citadel");
        fs::create_dir_all(citadel.join("addons")).unwrap();
        let spare = citadel.join("pak42_dir.vpk");
        deadlock_vpk::write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
        let pak = citadel.join("pak01_dir.vpk");
        fs::rename(&spare, &pak).unwrap();
        let folder = hero_tags::folder(&pak);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("citadel_heroes_english.txt"), english("S1")).unwrap();
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        let mut settings = Settings::default();
        settings.workspace = temp.path().join("workspace").display().to_string();
        settings.deadlock = temp.path().join("deadlock").display().to_string();
        settings.pak = pak.display().to_string();
        app.save_settings(&settings).unwrap();
        let mut project = project("Sample mod");
        project.original_model = HERO.into();
        project.install = true;
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        project.customization.hero_tags = Some(vec![HeroTagRow { slot: 1, enabled: true, text: "Mine".into() }]);
        let built = app.build_project(project, false, false, None).unwrap();
        let installed = built.result.installed.clone().unwrap();
        let identity = deadlock_pipeline::mod_update::identity_of(&installed).unwrap();
        let saved = load(&app.state_directory.join(VALUES_FILE)).unwrap();
        assert_eq!(saved.values[&identity].entry.heroes[0].rows, [HeroTagRow { slot: 1, enabled: true, text: "Mine".into() }]);
        let line = built.tags.unwrap();
        assert!(line.contains("pak02_dir.vpk"), "{line}");
        let package = deadlock_vpk::Vpk::open(citadel.join("addons/pak02_dir.vpk")).unwrap();
        assert_eq!(package.read("resource/localization/citadel_heroes/citadel_heroes_english.txt").unwrap(), english("Mine").into_bytes());
    }

    const OTHER: &str = "models/heroes_wip/other/other.vmdl";
    /// The other hero's values with one tag word.
    fn other_values(word: &str) -> Vec<HeroValues> {
        let keys = [1, 2, 3].map(|n| format!("Citadel_Other_HeroTag_{n}"));
        vec![HeroValues { model: OTHER.into(), keys, rows: vec![HeroTagRow { slot: 1, enabled: true, text: word.into() }], classes: vec![], colors: None, name_area: None }]
    }
    fn english_of_the_package(settings: &Settings) -> String {
        let package = deadlock_vpk::Vpk::open(shared(settings)).unwrap();
        String::from_utf8(package.read("resource/localization/citadel_heroes/citadel_heroes_english.txt").unwrap()).unwrap()
    }
    fn sources(mods: &[TakenMod]) -> Vec<&str> {
        let mut out: Vec<&str> = mods.iter().map(|m| m.source.as_str()).collect();
        out.sort();
        out
    }

    /// Two recorded mods and no earlier-version mod: the reset takes both back and
    /// the app's file goes; the record and the projects stay; a second reset and a
    /// Rebuild change nothing; installing one mod again brings only its values back.
    #[test]
    fn reset_takes_back_every_recorded_mod_and_the_file_goes() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        app.save_settings(&settings).unwrap();
        let state = app.state_directory.clone();
        let first = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        let second = mod_file(&settings, "pak31_dir.vpk", &[("resource/deadlock_mod_builder/bbbb.txt", b"b")]);
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: &first, heroes: &heroes("One") }).unwrap();
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("Second mod"), identity: &second, heroes: &heroes("Two") }).unwrap();
        // A changed reinstall of the first mod left its earlier identity in the record (never pruned): not loaded, not counted.
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: "an-earlier-install", heroes: &heroes("Old") }).unwrap();
        app.rebuild_hero_tags().unwrap();
        assert!(shared(&settings).is_file());
        let before = app.check_hero_tags().unwrap();
        assert_eq!((before.in_force, before.taken_back.len()), (2, 0), "{before:?}");
        let record_bytes = fs::read(state.join(VALUES_FILE)).unwrap();

        let done = app.reset_hero_tags().unwrap();
        assert_eq!(done.marked, 3, "every mod of the record is marked");
        assert!(done.line.as_deref().is_some_and(|l| l.contains("removed")), "{done:?}");
        assert!(!shared(&settings).exists(), "nothing in force: the app's file goes");
        assert_eq!(fs::read(state.join(VALUES_FILE)).unwrap(), record_bytes, "the record is unchanged");
        let found = app.check_hero_tags().unwrap();
        assert_eq!((found.state, found.in_force, found.reasons.clone()), (CheckState::None, 0, vec![]), "{found:?}");
        assert_eq!(sources(&found.taken_back), ["First mod", "Second mod"], "only the loaded mods are named");
        assert!(found.holds.is_empty());

        // Nothing left to take back: nothing is written.
        let (addons, marks) = (snapshot(&settings), fs::read(state.join(MARKS_FILE)).unwrap());
        assert_eq!(app.reset_hero_tags().unwrap(), ResetDone::default());
        assert_eq!((snapshot(&settings), fs::read(state.join(MARKS_FILE)).unwrap()), (addons.clone(), marks));
        // Rebuild never brings a taken-back mod's values back.
        assert_eq!(app.rebuild_hero_tags().unwrap(), None);
        assert_eq!(snapshot(&settings), addons, "Rebuild writes nothing");

        // Installing the second mod again: only its values are in force.
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("Second mod"), identity: &second, heroes: &heroes("Two") }).unwrap();
        assert!(!load_marks(&state.join(MARKS_FILE)).unwrap().marks.contains_key(&second));
        app.rebuild_hero_tags().unwrap();
        assert_eq!(english_of_the_package(&settings), english("Two"));
        let found = app.check_hero_tags().unwrap();
        assert_eq!((found.state, found.in_force), (CheckState::InLine, 1), "{found:?}");
        assert_eq!(sources(&found.taken_back), ["First mod"]);
        assert!(found.holds.iter().all(|h| h.source == "Second mod"));
    }

    /// A mod built by an earlier version beside two recorded mods: it is not taken
    /// back, so the app's file stays, holding its words and the game's for the others.
    #[test]
    fn reset_keeps_an_earlier_mod_read_back_and_the_file_with_it() {
        let temp = tempfile::tempdir().unwrap();
        let (settings, app, hero) = after_the_update(temp.path());
        app.save_settings(&settings).unwrap();
        let state = app.state_directory.clone();
        let older = earlier_mod(&settings, "pak05_dir.vpk", "Older", "Stale", &[]);
        earlier_records(&state, &[(&older, "Older mod", &hero.name, "pak05_dir.vpk")]);
        let first = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        let second = mod_file(&settings, "pak31_dir.vpk", &[("resource/deadlock_mod_builder/bbbb.txt", b"b")]);
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: &first, heroes: &other_values("One") }).unwrap();
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("Second mod"), identity: &second, heroes: &other_values("Two") }).unwrap();
        app.rebuild_hero_tags().unwrap();
        assert!(english_of_the_package(&settings).contains("\"Older\""));
        let found = app.check_hero_tags().unwrap();
        assert_eq!((found.in_force, found.older.len()), (2, 1), "the earlier mod is not counted: {found:?}");

        let done = app.reset_hero_tags().unwrap();
        assert_eq!(done.marked, 2);
        assert_eq!(english_of_the_package(&settings), two_heroes("Older", "O1"), "its own hero's words and the game's for the other hero");
        let found = app.check_hero_tags().unwrap();
        assert_eq!((found.state, found.in_force, found.reasons.clone()), (CheckState::InLine, 0, vec![]), "{found:?}");
        assert!(matches!(&found.older[..], [m] if m.shows && m.source == "Older mod"), "{found:?}");
        assert_eq!(sources(&found.taken_back), ["First mod", "Second mod"]);
        assert!(found.holds.iter().all(|h| h.source == "Older mod"), "{found:?}");
    }

    /// The reset's reconcile stops on doubt: the marks stay, the file is left as it
    /// is, the check gives the true reason (no "mod removed"), and Rebuild finishes.
    #[test]
    fn a_reset_whose_reconcile_stops_is_finished_by_rebuild() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let state = temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let cancel = CancellationToken::new();
        let first = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: &first, heroes: &heroes("One") }).unwrap();
        reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        let package = fs::read(shared(&settings)).unwrap();
        let done = reset(&state, &settings, Err("The app's install records".into()), &cancel).unwrap();
        let line = done.line.unwrap();
        assert!(line.starts_with(NOT_APPLIED) && line.contains(shared_package::LEFT_AS_IS), "{line}");
        assert_eq!(fs::read(shared(&settings)).unwrap(), package, "the addons folder is left as it is");
        assert!(load_marks(&state.join(MARKS_FILE)).unwrap().marks.contains_key(&first), "the mark stays written");
        let found = checked(&state, &settings);
        assert_eq!(found.state, CheckState::OutOfLine, "{found:?}");
        assert!(matches!(&found.reasons[..], [Reason::TakenBack { mods }] if names(mods) == ["First mod"]), "{found:?}");
        assert!(found.holds.is_empty() && found.in_force == 0, "{found:?}");
        assert!(reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap().contains("removed"));
        assert!(!shared(&settings).exists());
        let found = checked(&state, &settings);
        assert_eq!((found.state, found.reasons.clone()), (CheckState::None, vec![]), "{found:?}");
    }

    /// A list of taken-back mods that cannot be read: the reset, the reconcile, the
    /// check and an install with tags all stop on it; nothing changes.
    #[test]
    fn an_unreadable_list_of_taken_back_mods_changes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let settings = deadlock(temp.path());
        let state = temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let cancel = CancellationToken::new();
        let first = mod_file(&settings, "pak30_dir.vpk", &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: &first, heroes: &heroes("One") }).unwrap();
        reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        fs::write(state.join(MARKS_FILE), b"[").unwrap();
        let (addons, values) = (snapshot(&settings), fs::read(state.join(VALUES_FILE)).unwrap());
        let error = reset(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap_err().to_string();
        assert!(error.contains(MARKS_UNREADABLE) && error.contains(MARKS_FILE), "{error}");
        let help = crate::troubleshooting::help("validation", &error, "").expect("the message has its help");
        assert!(help.steps.iter().any(|s| s.contains("move it away")), "{help:?}");
        let line = reconcile(&state, &settings, Ok(BTreeMap::new()), &cancel).unwrap();
        assert!(line.starts_with(NOT_APPLIED) && line.contains(MARKS_UNREADABLE), "{line}");
        assert!(help.cause.contains(MARKS_FILE), "{help:?}");
        let on_line = crate::troubleshooting::help("validation", &line, "").expect("the line has its help");
        assert!(on_line.cause.contains(MARKS_FILE), "{line}: {on_line:?}");
        let not_saved = format!("Integrity check failed: {MARKS_NOT_SAVED} (C:/state/{MARKS_FILE}): access denied");
        let saved_help = crate::troubleshooting::help("validation", &not_saved, "").expect("the message has its help");
        assert!(saved_help.cause.contains(MARKS_FILE) && saved_help.steps.iter().any(|s| s.contains("can be written")), "{saved_help:?}");
        let found = checked(&state, &settings);
        assert!(found.state == CheckState::Unknown && found.doubt.as_deref().is_some_and(|d| d.contains(MARKS_UNREADABLE)), "{found:?}");
        let error = record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: &first, heroes: &heroes("Again") }).unwrap_err().to_string();
        assert!(error.contains(MARKS_UNREADABLE), "{error}");
        assert_eq!((snapshot(&settings), fs::read(state.join(VALUES_FILE)).unwrap(), fs::read(state.join(MARKS_FILE)).unwrap()), (addons, values, b"[".to_vec()));
        // A cancelled reset marks nothing.
        fs::remove_file(state.join(MARKS_FILE)).unwrap();
        cancel.cancel();
        assert!(reset(&state, &settings, Ok(BTreeMap::new()), &cancel).is_err());
        assert!(!state.join(MARKS_FILE).exists());
    }

    /// Update's identity change carries a mark, also for an identity without values.
    #[test]
    fn an_identity_change_carries_the_mark() {
        let temp = tempfile::tempdir().unwrap();
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        let state = app.state_directory.clone();
        fs::create_dir_all(&state).unwrap();
        record(&state.join(VALUES_FILE), &InstallValues { project: &project("First mod"), identity: "before", heroes: &heroes("One") }).unwrap();
        let mark = |source: &str| Mark { source: source.into(), file: "pak30_dir.vpk".into(), kind: recorded_kind(), at: 1 };
        let marks = Marks { schema: 1, marks: [("before".to_owned(), mark("First mod")), ("lone".to_owned(), mark("Lone mod"))].into() };
        save_marks(&state.join(MARKS_FILE), &marks).unwrap();
        app.carry_identity("before", "after");
        app.carry_identity("lone", "lone-after");
        let marks = load_marks(&state.join(MARKS_FILE)).unwrap();
        assert_eq!(marks.marks.keys().collect::<Vec<_>>(), ["after", "lone-after"]);
        assert!(load(&state.join(VALUES_FILE)).unwrap().values.contains_key("after"));
    }

    /// The record as written before the list of taken-back mods existed loads as
    /// before; a mark of a kind this version does not write is kept and read.
    #[test]
    fn a_record_written_before_loads_and_the_list_takes_other_kinds() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(VALUES_FILE);
        let earlier = r#"{"schema":1,"values":{"id-1":{"project_id":"p","file":"pak30_dir.vpk","entry":{"source":"Sample mod","recorded":5,"heroes":[{"model":"models/heroes_wip/sample/sample.vmdl","keys":["a","b","c"],"rows":[{"slot":1,"enabled":true,"text":"Mine"}]}]}}}}"#;
        fs::write(&path, earlier).unwrap();
        let values = load(&path).unwrap();
        assert_eq!(values.values["id-1"].entry.heroes[0].rows[0].text, "Mine");
        fs::write(temp.path().join(MARKS_FILE), r#"{"schema":1,"marks":{"id-9":{"source":"Older mod","file":"pak05_dir.vpk","kind":"older","at":1,"later":true}}}"#).unwrap();
        let marks = load_marks(&temp.path().join(MARKS_FILE)).unwrap();
        assert_eq!(marks.marks["id-9"].kind, "older");
        assert!(taken_back(&values, &marks).is_empty(), "a mark of a mod not in the record takes no recorded values back");
    }
}
