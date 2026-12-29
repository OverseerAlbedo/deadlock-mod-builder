//! Build & install → Installed mods: the scan of the game's addons folder with
//! what this app knows about each file. Two small records live in the app's
//! state folder, never in the game folder or inside a VPK, both keyed by the
//! file's content identity (`vpk_contents::identity`), so they stay with the
//! file when a mod loader renames or renumbers it:
//! * `installed-vpks.json`: written after every install by this app (which
//!   project, which hero);
//! * `vpk-labels.json`: the labels the user typed.
//!
//! "Made here" is claimed only on an identity match: an install record, or a
//! VPK still in a workspace project's output folder.
use crate::app::{AppError, Application, Result};
use deadlock_pipeline::mod_update::{self, InstalledMod};
use deadlock_project::Project;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// The longest label kept, in characters.
pub const MAX_LABEL_CHARS: usize = 80;
/// At most this many labels and install records are kept (oldest dropped).
const MAX_ROWS: usize = 2000;
/// The items file is switched off in this version.
pub const ITEMS_OFF: &str = "This version of the app does not apply item changes on this PC; build the hero mod to carry them.";
/// The Deadlock folder is not set or has no addons folder.
pub const NO_ADDONS: &str = "Set the Deadlock folder in Settings first: the app's items file goes into its game/citadel/addons folder.";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallRecord {
    pub project_id: String,
    pub project_name: String,
    pub hero: String,
    /// The installed file's name when it was installed.
    pub file: String,
    /// Milliseconds since 1970.
    pub recorded: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Label {
    pub text: String,
    /// The file's name when the label was set (for the record only).
    pub file: String,
    pub updated: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Records {
    schema: u32,
    records: BTreeMap<String, InstallRecord>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Labels {
    schema: u32,
    labels: BTreeMap<String, Label>,
}

/// Which project of this app built the file, when that is certain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeHere {
    pub project_id: String,
    /// Empty when no record of the project's name is left.
    pub project_name: String,
    pub hero: String,
    /// A saved project file of that project on this PC, when one exists.
    pub project_file: Option<String>,
    /// `install` (recorded when this app installed it) or `output` (the same
    /// contents as a VPK in the project's output folder).
    pub source: String,
    /// Outputs of several projects hold these same files (assets-only builds
    /// with the same extras): made here, but no one project is named.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub several: bool,
}

/// What the app's own record of a build (its project's `build-manifest.json`)
/// says of an installed mod made here, claimed only when that record's package
/// has the installed file's content identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildFacts {
    /// The hero's own models the build carries only to keep their cloth moving
    /// on the menu screens (a build without a model of its own).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cloth_models: Vec<String>,
    /// The hero's menu files the build carries (an animation that repeats while
    /// the hero is hovered) whose game original a game update changed since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub old_menu_files: Vec<String>,
    /// The hero's own models the build carries for their cloth whose game
    /// original a game update changed since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub old_models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledModView {
    #[serde(flatten)]
    pub installed: InstalledMod,
    pub label: Option<String>,
    pub made: Option<MadeHere>,
    /// From the build's own record (`build_facts`); absent when not certain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildFacts>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
fn read<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    fs::read(path).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default()
}
fn prune<T>(rows: &mut BTreeMap<String, T>, stamp: impl Fn(&T) -> u64) {
    while rows.len() > MAX_ROWS {
        let Some(oldest) = rows.iter().min_by_key(|(_, v)| stamp(v)).map(|(k, _)| k.clone()) else { break };
        rows.remove(&oldest);
    }
}
fn valid_identity(identity: &str) -> bool {
    identity
        .strip_prefix(deadlock_components::vpk_contents::IDENTITY_VERSION)
        .and_then(|rest| rest.strip_prefix(':'))
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}
/// A label as it is kept: trimmed, control characters removed, at most
/// `MAX_LABEL_CHARS` characters. Empty means "no label".
pub fn clean_label(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    text.trim().chars().take(MAX_LABEL_CHARS).collect::<String>().trim().to_owned()
}

/// Names and records joined onto a scan. Pure, for tests.
pub fn join(
    scan: Vec<InstalledMod>,
    records: &BTreeMap<String, InstallRecord>,
    labels: &BTreeMap<String, Label>,
    outputs: &[mod_update::OwnOutput],
    project: &dyn Fn(&str) -> (Option<(String, String)>, Option<String>),
) -> Vec<InstalledModView> {
    scan.into_iter()
        .map(|installed| {
            let identity = installed.identity.clone();
            let known = !identity.is_empty();
            let label = known.then(|| labels.get(&identity)).flatten().map(|l| l.text.clone()).filter(|t| !t.is_empty());
            let made = if !known {
                None
            } else if let Some(record) = records.get(&identity) {
                let (summary, file) = project(&record.project_id);
                let (name, hero) = summary.unwrap_or_default();
                Some(MadeHere {
                    project_id: record.project_id.clone(),
                    project_name: if record.project_name.is_empty() { name } else { record.project_name.clone() },
                    hero: if record.hero.is_empty() { hero } else { record.hero.clone() },
                    project_file: file,
                    source: "install".into(),
                    several: false,
                })
            } else {
                let projects: std::collections::BTreeSet<&str> = outputs.iter().filter(|o| o.identity == identity).map(|o| o.project_id.as_str()).collect();
                match projects.len() {
                    0 => None,
                    1 => {
                        let id = projects.into_iter().next().unwrap_or_default();
                        let (summary, file) = project(id);
                        let (name, hero) = summary.unwrap_or_default();
                        Some(MadeHere { project_id: id.to_owned(), project_name: name, hero, project_file: file, source: "output".into(), several: false })
                    }
                    _ => Some(MadeHere { project_id: String::new(), project_name: String::new(), hero: String::new(), project_file: None, source: "output".into(), several: true }),
                }
            };
            InstalledModView { installed, label, made, build: None }
        })
        .collect()
}

/// A project's last build record (`<workspace>/<id>/build-manifest.json`) as
/// JSON, read tolerantly: anything unreadable is none.
fn manifest_of(workspace: &Path, project_id: &str) -> Option<serde_json::Value> {
    if !deadlock_pipeline::storage::is_project_id(project_id) {
        return None;
    }
    let path = workspace.join(project_id).join("build-manifest.json");
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > deadlock_pipeline::bundle::MAX_RECEIPT_BYTES {
        return None;
    }
    serde_json::from_slice(&fs::read(&path).ok()?).ok()
}

/// The facts of a build record (`manifest`, a `build-manifest.json`) about
/// the installed file of content identity `identity`: only when the record's
/// package has that identity (`identity_of` its path) and it carries the
/// hero's own model or menu file. `archive`: the game's current archive, to
/// find the carried files a game update changed since (none: not compared).
/// Pure but for `identity_of` and the archive, for tests.
pub fn build_facts(
    manifest: &serde_json::Value,
    identity: &str,
    identity_of: &dyn Fn(&Path) -> Option<String>,
    archive: Option<&deadlock_vpk::Vpk>,
) -> Option<BuildFacts> {
    use deadlock_components::{menu_cloth::ModelEntry, motion};
    let receipt = manifest.get("customization")?;
    let animations = receipt.get("animations")?;
    let list = |key: &str| animations.get(key).cloned().unwrap_or_else(|| serde_json::Value::Array(vec![]));
    let models: Vec<ModelEntry> = serde_json::from_value(list("models")).ok()?;
    let graphs: Vec<motion::GraphEntry> = serde_json::from_value(list("graphs")).ok()?;
    if models.is_empty() && graphs.is_empty() {
        return None;
    }
    let model_enabled = receipt.get("model_enabled")?.as_bool()?;
    let package = manifest.get("package")?.get("path")?.as_str()?;
    if identity.is_empty() || identity_of(Path::new(package))? != identity {
        return None;
    }
    let cloth_models = if model_enabled { vec![] } else { models.iter().map(|m| m.target.clone()).collect() };
    let changed = archive.map(|a| motion::changed_originals(a, &motion::AnimationReceipt { graphs, models, ..Default::default() })).unwrap_or_default();
    Some(BuildFacts { cloth_models, old_menu_files: changed.graphs, old_models: changed.models })
}

impl Application {
    fn records_path(&self) -> PathBuf {
        self.state_directory.join("installed-vpks.json")
    }
    fn labels_path(&self) -> PathBuf {
        self.state_directory.join("vpk-labels.json")
    }
    /// A saved project file of `id` on this PC: a remembered one that still
    /// carries the ID, else the workspace copy.
    pub(crate) fn project_file(&self, settings: &deadlock_project::Settings, id: &str) -> Option<String> {
        if let Some(found) = self.known_projects(settings, None).remove(id).and_then(|k| k.files.into_iter().find(|f| f.is_file())) {
            return Some(found.display().to_string());
        }
        if settings.workspace.is_empty() || !deadlock_pipeline::storage::is_project_id(id) {
            return None;
        }
        let copy = Path::new(&settings.workspace).join(id).join("project.dmb.json");
        copy.is_file().then(|| copy.display().to_string())
    }

    /// Every VPK in the game's addons folder with what it holds, the state of
    /// its hero models, its label and, when certain, the project that made it.
    pub fn installed_mods(&self) -> Result<Vec<InstalledModView>> {
        self.operation("Check installed mods", |_, token| {
            let settings = self.settings()?;
            let scan = mod_update::scan(&settings, token).map_err(AppError::from)?;
            let outputs = if settings.workspace.is_empty() {
                vec![]
            } else {
                mod_update::own_outputs(Path::new(&settings.workspace), token).map_err(AppError::from)?
            };
            let records: Records = read(&self.records_path());
            let labels: Labels = read(&self.labels_path());
            let workspace = PathBuf::from(&settings.workspace);
            let project = |id: &str| {
                let summary = (!settings.workspace.is_empty()).then(|| mod_update::project_summary(&workspace, id)).flatten();
                (summary, self.project_file(&settings, id))
            };
            let mut rows = join(scan, &records.records, &labels.labels, &outputs, &project);
            // What the build's own record says of a file made here (read only).
            if !settings.workspace.is_empty() {
                let archive = (!settings.pak.is_empty()).then(|| deadlock_vpk::Vpk::open(&settings.pak).ok()).flatten();
                let identity_of = |path: &Path| mod_update::identity_of(path).ok();
                for row in rows.iter_mut() {
                    token.check().map_err(AppError::from)?;
                    let Some(made) = row.made.as_ref().filter(|m| !m.several) else { continue };
                    if let Some(manifest) = manifest_of(&workspace, &made.project_id) {
                        row.build = build_facts(&manifest, &row.installed.identity, &identity_of, archive.as_ref());
                    }
                }
            }
            Ok(rows)
        })
        .map(|(mods, _)| mods)
    }

    /// Keeps `text` as the label of the VPK with this content identity (an
    /// empty text removes it). Only the app's state folder is written; no
    /// operation lease is taken, so a label can be typed while the app works.
    pub fn set_installed_mod_label(&self, identity: &str, file: &str, text: &str) -> Result<Option<String>> {
        if !valid_identity(identity) {
            return Err(AppError::validation("The label could not be saved", "Scan the installed mods again; this file's identity is not known."));
        }
        let text = clean_label(text);
        let mut labels: Labels = read(&self.labels_path());
        labels.schema = 1;
        if text.is_empty() {
            labels.labels.remove(identity);
        } else {
            labels.labels.insert(identity.to_owned(), Label { text: text.clone(), file: file.chars().take(260).collect(), updated: now() });
            prune(&mut labels.labels, |l| l.updated);
        }
        deadlock_core::safety::write_json(&self.labels_path(), &labels).map_err(|e| AppError::validation("The label could not be saved", e))?;
        Ok((!text.is_empty()).then_some(text))
    }

    /// After an install by this app: remember which project the installed
    /// contents came from. A failure only costs the Installed mods page some
    /// knowledge, so it is logged, not raised.
    pub(crate) fn record_install(&self, project: &Project, installed: &Path) {
        let result = mod_update::identity_of(installed).map_err(|e| e.to_string()).and_then(|identity| {
            let mut records: Records = read(&self.records_path());
            records.schema = 1;
            records.records.insert(
                identity,
                InstallRecord {
                    project_id: project.id.clone(),
                    project_name: project.name.clone(),
                    hero: project.hero_name.clone(),
                    file: installed.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned(),
                    recorded: now(),
                },
            );
            prune(&mut records.records, |r| r.recorded);
            deadlock_core::safety::write_json(&self.records_path(), &records).map_err(|e| e.to_string())
        });
        if let Err(error) = result {
            let _ = self.append_log("warning", &format!("The installed file could not be recorded for Installed mods: {error}"));
        }
    }

    /// The content identities of the files this app recorded installing for
    /// project `project_id` (`record_install`; none when the records cannot be
    /// read). Read only, without the operation lease.
    pub(crate) fn installed_identities(&self, project_id: &str) -> std::collections::BTreeSet<String> {
        if project_id.is_empty() {
            return Default::default();
        }
        let records: Records = read(&self.records_path());
        records.records.into_iter().filter(|(_, r)| r.project_id == project_id).map(|(identity, _)| identity).collect()
    }

    /// The install records of this app's mods as the reconcile reads them (by
    /// identity: which mod, installed when, and the model of the hero the record
    /// names). No file: none. A file that cannot be read: what could not be read
    /// (the reconcile then changes nothing).
    pub(crate) fn old_mods(&self) -> std::result::Result<BTreeMap<String, deadlock_pipeline::shared_package::OldMod>, String> {
        let path = self.records_path();
        let unread = || format!("The app's install records ({})", path.display());
        let records: Records = match fs::read(&path) {
            Ok(raw) => serde_json::from_slice(&raw).map_err(|_| unread())?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Records::default(),
            Err(_) => return Err(unread()),
        };
        let roster = deadlock_components::heroes::roster().unwrap_or_default();
        Ok(records
            .records
            .into_iter()
            .map(|(identity, r)| {
                let model = roster.iter().find(|h| !r.hero.trim().is_empty() && h.name.eq_ignore_ascii_case(r.hero.trim())).map(|h| h.path.clone());
                let source = if r.project_name.trim().is_empty() { r.file } else { r.project_name };
                (identity, deadlock_pipeline::shared_package::OldMod { source, recorded: r.recorded, model })
            })
            .collect())
    }
    /// Whether the app's shared hero tags file is in line with the loaded mods
    /// (`shared_tags::check`): reads only, takes no operation lease, never writes.
    pub fn check_hero_tags(&self) -> Result<crate::shared_tags::TagsCheck> {
        let settings = self.settings()?;
        Ok(crate::shared_tags::check(&self.state_directory, &settings, self.old_mods()))
    }
    /// Rebuild the tags file: the reconcile an install runs, without an
    /// install, under the operation lease. Its line (`None`: nothing to do).
    pub fn rebuild_hero_tags(&self) -> Result<Option<String>> {
        self.operation("Rebuild hero tags", |_, token| {
            let settings = self.settings()?;
            let line = crate::shared_tags::reconcile(&self.state_directory, &settings, self.old_mods(), token);
            if let Some(line) = &line {
                let _ = self.append_log("info", line);
            }
            Ok(line)
        })
        .map(|(line, _)| line)
    }
    /// Reset all to default for the hero tags file (`shared_tags::reset`), under
    /// the operation lease: every mod of the record taken back, then the reconcile.
    pub fn reset_hero_tags(&self) -> Result<crate::shared_tags::ResetDone> {
        self.operation("Reset hero tags", |_, token| {
            let settings = self.settings()?;
            let done = crate::shared_tags::reset(&self.state_directory, &settings, self.old_mods(), token).map_err(AppError::from)?;
            if done.marked > 0 {
                let _ = self.append_log("info", &format!("Hero tags: the tag values of {} installed mods were reset to the game's.", done.marked));
            }
            if let Some(line) = &done.line {
                let _ = self.append_log("info", line);
            }
            Ok(done)
        })
        .map(|(done, _)| done)
    }
    /// Where the items file and its record are; an error while the items file
    /// is switched off or the Deadlock folder has no addons folder.
    fn items_place(&self) -> Result<(deadlock_project::Settings, crate::items_file::Place)> {
        if !deadlock_components::items_file::on() {
            return Err(AppError::validation("Item changes are not available", ITEMS_OFF));
        }
        let settings = self.settings()?;
        let place = crate::items_file::Place::of(&self.state_directory, &settings).ok_or_else(|| AppError::validation("Item changes are not available", NO_ADDONS))?;
        Ok((settings, place))
    }
    /// Whether a project's file is there (the list marks the rows of a project that is gone).
    fn items_found(&self, settings: &deadlock_project::Settings) -> impl Fn(&str, Option<&str>) -> bool + '_ {
        let settings = settings.clone();
        move |id: &str, file: Option<&str>| file.is_some_and(|f| Path::new(f).is_file()) || self.project_file(&settings, id).is_some()
    }
    /// Whether the items file is in line with the record (`items_file::check`):
    /// reads only, takes no operation lease, never writes.
    pub fn check_items_file(&self) -> Result<crate::items_file::ItemsCheck> {
        let (settings, place) = self.items_place()?;
        let records = self.old_mods().unwrap_or_default();
        let older = |identity: &str| records.get(identity).map(|m| m.source.clone());
        Ok(crate::items_file::check(&place, &self.items_found(&settings), &older))
    }
    /// Write the items file again from the record (after a game update or a stopped write).
    pub fn rewrite_items_file(&self) -> Result<Option<String>> {
        let (_, place) = self.items_place()?;
        self.items_operation("Write the items file", |token| Ok(crate::items_file::rewrite(&place, token)))
    }
    /// Apply on a project's Items page: its item changes (and the taken-back
    /// rows `again` names) applied on this PC. The project is not written.
    pub fn apply_project_items(&self, project: Project, project_path: Option<PathBuf>, again: Vec<String>) -> Result<Option<String>> {
        let (settings, place) = self.items_place()?;
        let file = project_path.or_else(|| self.project_file(&settings, &project.id).map(PathBuf::from));
        self.items_operation("Apply item changes", |token| Ok(crate::shared_tags::archive_error(crate::items_file::apply_project(&place, &project, file.as_deref(), &again, token))?))
    }
    /// "Back to the game's own" for one row of the list: the change of every project the row names, in one step.
    pub fn take_back_item(&self, projects: Vec<String>, kind: crate::items_file::ChangeKind, key: String) -> Result<Option<String>> {
        let (settings, place) = self.items_place()?;
        let record = crate::items_file::load(&place).map_err(|e| AppError::from(deadlock_core::CoreError::Integrity(e)))?;
        let found = self.items_found(&settings);
        let projects: Vec<(String, bool)> = projects.into_iter().map(|id| {
            let present = record.projects.get(&id).is_some_and(|p| found(&id, p.file.as_deref()));
            (id, present)
        }).collect();
        self.items_operation("Take back an item change", |token| crate::items_file::take_back(&place, &projects, kind, &key, token).map_err(AppError::from))
    }
    /// How many item changes Reset all to default would take back (its second warning).
    pub fn items_counts(&self) -> Result<crate::items_file::Counts> {
        let (_, place) = self.items_place()?;
        let record = crate::items_file::load(&place).map_err(|e| AppError::from(deadlock_core::CoreError::Integrity(e)))?;
        Ok(crate::items_file::counts(&record))
    }
    /// Reset all to default: every applied item change taken back, the items file removed.
    pub fn reset_items(&self) -> Result<(crate::items_file::Counts, Option<String>)> {
        let (_, place) = self.items_place()?;
        self.items_operation("Reset item changes", |token| crate::items_file::reset(&place, token).map_err(AppError::from))
    }
    /// Make an item pack…: the applied item changes into a package at `dest`.
    pub fn make_item_pack(&self, dest: PathBuf, kind: deadlock_pipeline::items_package::PackKind) -> Result<(deadlock_pipeline::items_package::Pack, Vec<String>)> {
        let (_, place) = self.items_place()?;
        self.items_operation("Make an item pack", |token| crate::items_file::make_pack(&place, &dest, kind, token).map_err(AppError::from))
    }
    /// A project's item rows against what is applied on this PC (reads only).
    pub fn project_items_state(&self, project: Project) -> Result<crate::items_file::ProjectState> {
        let (_, place) = self.items_place()?;
        let record = crate::items_file::load(&place).map_err(|e| AppError::from(deadlock_core::CoreError::Integrity(e)))?;
        let mut state = crate::items_file::project_state(&record, &project);
        state.older_build = self.older_items_build(&place.addons, &project.id);
        Ok(state)
    }
    /// An installed mod this app installed for the project (by its install record, still the same
    /// contents) that carries item pictures or item names: its file name. Reads only.
    fn older_items_build(&self, addons: &Path, project_id: &str) -> Option<String> {
        let records: Records = read(&self.records_path());
        records.records.iter().filter(|(_, r)| r.project_id == project_id && !r.file.is_empty()).find_map(|(identity, r)| {
            let path = addons.join(&r.file);
            let vpk = deadlock_vpk::Vpk::open(&path).ok()?;
            let same = deadlock_components::vpk_contents::identity(vpk.entries.values()) == *identity;
            (same && vpk.entries.keys().any(|k| deadlock_components::items_file::is_items_path(k))).then(|| r.file.clone())
        })
    }
    /// The items file's writes take the lease and wait their turn behind a running operation.
    fn items_operation<T>(&self, name: &str, work: impl FnOnce(&deadlock_core::CancellationToken) -> Result<T>) -> Result<T> {
        self.waiting_operation(name, |_, token| {
            let value = work(token)?;
            Ok(value)
        })
        .map(|(value, _)| value)
    }
    /// Where the map textures file and its record are; an error while map
    /// textures are switched off or the Deadlock folder has no addons folder.
    fn maps_place(&self) -> Result<(deadlock_project::Settings, crate::items_file::Place)> {
        if !deadlock_components::map_pictures::on() {
            return Err(AppError::validation(deadlock_components::map_pictures::MAP_TEXTURES_OFF, "The map pictures switch is off."));
        }
        let settings = self.settings()?;
        let place = crate::items_file::Place::of(&self.state_directory, &settings).ok_or_else(|| AppError::validation("Map texture changes are not available", NO_ADDONS))?;
        Ok((settings, place))
    }
    /// Whether the map textures file is in line with the record, with its list
    /// (`map_textures_file::check`; the app-start check too): reads only, takes
    /// no operation lease, never writes.
    pub fn check_map_textures_file(&self) -> Result<crate::map_textures_file::MapCheck> {
        let (settings, place) = self.maps_place()?;
        let catalog = deadlock_components::map_pictures::catalog();
        let game = crate::map_textures_file::GameSheets::read(Path::new(&settings.pak), catalog);
        Ok(crate::map_textures_file::check(&place, &self.items_found(&settings), catalog, &game))
    }
    /// A map textures write under the lease, with the app's painter.
    fn maps_operation<T>(&self, name: &str, work: impl FnOnce(&deadlock_components::service::ComponentService<'_>) -> Result<T>) -> Result<T> {
        self.waiting_operation(name, |clock, token| {
            let settings = self.settings()?;
            let (runner, _observer) = self.create_runner(clock, token)?;
            let log = |line: &str| {
                let _ = self.append_log("info", line);
            };
            let service = deadlock_components::service::ComponentService { settings: &settings, runner: &runner, cancel: token, clock, log: &log };
            work(&service)
        })
        .map(|(value, _)| value)
    }
    fn log_line(&self, line: Option<String>) -> Option<String> {
        if let Some(line) = &line {
            let _ = self.append_log("info", line);
        }
        line
    }
    /// Write the map textures file again from the record: the fix after a game
    /// update (a changed sheet leaves the file) or a stopped write.
    pub fn rewrite_map_textures_file(&self) -> Result<Option<String>> {
        let (_, place) = self.maps_place()?;
        let line = self.maps_operation("Write the map textures file", |service| {
            Ok(crate::map_textures_file::with_painter(service, |painter| crate::map_textures_file::rewrite(&place, painter, service.cancel).0)?)
        })?;
        Ok(self.log_line(line))
    }
    /// Apply map texture changes on a project's Map textures tab (and the
    /// taken-back rows `again` names). The project is not written.
    pub fn apply_project_map_textures(&self, project: Project, project_path: Option<PathBuf>, again: Vec<String>) -> Result<Option<String>> {
        let (settings, place) = self.maps_place()?;
        let file = project_path.or_else(|| self.project_file(&settings, &project.id).map(PathBuf::from));
        let line = self.maps_operation("Apply map texture changes", |service| Ok(crate::shared_tags::archive_error(crate::map_textures_file::apply_with(service, &place, &project, file.as_deref(), &again).0)?))?;
        Ok(self.log_line(line))
    }
    /// "Use the game's own" for one row of the list, for every project it names.
    pub fn take_back_map_texture(&self, projects: Vec<String>, picture: String) -> Result<Option<String>> {
        let (settings, place) = self.maps_place()?;
        let record = crate::map_textures_file::load(&place).map_err(|e| AppError::from(deadlock_core::CoreError::Integrity(e)))?;
        let found = self.items_found(&settings);
        let projects: Vec<(String, bool)> = projects
            .into_iter()
            .map(|id| {
                let present = record.projects.get(&id).is_some_and(|p| found(&id, p.file.as_deref()));
                (id, present)
            })
            .collect();
        let line = self.maps_operation("Take back a map texture change", |service| {
            Ok(crate::map_textures_file::with_painter(service, |painter| crate::map_textures_file::take_back(&place, &projects, &picture, painter, service.cancel))??.0)
        })?;
        Ok(self.log_line(line))
    }
    /// How many map texture changes Reset all to default would take back.
    pub fn map_textures_counts(&self) -> Result<crate::map_textures_file::Counts> {
        let (_, place) = self.maps_place()?;
        let record = crate::map_textures_file::load(&place).map_err(|e| AppError::from(deadlock_core::CoreError::Integrity(e)))?;
        Ok(crate::map_textures_file::counts(&record))
    }
    /// Reset all to default: every applied map texture change taken back, the file removed.
    pub fn reset_map_textures(&self) -> Result<(crate::map_textures_file::Counts, Option<String>)> {
        let (_, place) = self.maps_place()?;
        let (counts, line) = self.maps_operation("Reset map texture changes", |service| {
            Ok(crate::map_textures_file::with_painter(service, |painter| crate::map_textures_file::reset(&place, painter, service.cancel))??)
        })?;
        Ok((counts, self.log_line(line)))
    }
    /// Make a map texture pack… at `dest`.
    pub fn make_map_texture_pack(&self, dest: PathBuf) -> Result<deadlock_pipeline::map_package::Pack> {
        let (_, place) = self.maps_place()?;
        self.waiting_operation("Make a map texture pack", |_, token| crate::map_textures_file::make_pack(&place, &dest, token).map_err(AppError::from)).map(|(pack, _)| pack)
    }
    /// A project's map rows against what is applied on this PC (reads only).
    pub fn project_map_textures_state(&self, project: Project) -> Result<crate::map_textures_file::ProjectState> {
        let (_, place) = self.maps_place()?;
        let record = crate::map_textures_file::load(&place).map_err(|e| AppError::from(deadlock_core::CoreError::Integrity(e)))?;
        Ok(crate::map_textures_file::project_state(&record, &project))
    }
    /// After Update rewrote a file in place: its label and install record
    /// follow the new contents.
    pub(crate) fn carry_identity(&self, before: &str, after: &str) {
        if before.is_empty() || after.is_empty() || before == after {
            return;
        }
        let mut labels: Labels = read(&self.labels_path());
        if let Some(label) = labels.labels.remove(before) {
            labels.labels.entry(after.to_owned()).or_insert(label);
            let _ = deadlock_core::safety::write_json(&self.labels_path(), &labels);
        }
        crate::shared_tags::carry(&self.state_directory.join(crate::shared_tags::VALUES_FILE), before, after);
        let mut records: Records = read(&self.records_path());
        if let Some(record) = records.records.remove(before) {
            records.records.entry(after.to_owned()).or_insert(record);
            let _ = deadlock_core::safety::write_json(&self.records_path(), &records);
        }
    }

    /// The addons folder, or a file directly in it, for Open / Show in folder.
    /// Anything else is refused.
    pub fn addons_target(&self, file: Option<&Path>) -> Result<PathBuf> {
        let settings = self.settings()?;
        if settings.deadlock.is_empty() {
            return Err(AppError::validation("The addons folder is not known", "Choose the Deadlock folder in Settings first."));
        }
        let folder = PathBuf::from(&settings.deadlock).join("game/citadel/addons");
        let folder = fs::canonicalize(&folder).map_err(|e| AppError::io("The game's addons folder was not found", e))?;
        let Some(file) = file else { return Ok(folder) };
        // The file's folder is resolved, not the file: a linked VPK is shown where it is listed.
        let parent = file.parent().map(fs::canonicalize).transpose().map_err(|e| AppError::io("The file is no longer in the addons folder", e))?;
        let name = file.file_name().filter(|n| *n != ".." && *n != ".");
        if !file.is_file() {
            return Err(AppError::io("The file is no longer in the addons folder", deadlock_core::safety::plain_path(file).display()));
        }
        match (parent, name) {
            (Some(parent), Some(name)) if parent == folder => Ok(folder.join(name)),
            _ => Err(AppError::validation("Only files in the game's addons folder are shown here", deadlock_core::safety::plain_path(file).display().to_string())),
        }
    }
    /// A saved project file of a project this app knows, for Show in folder.
    pub fn known_project_file(&self, path: &Path) -> Result<PathBuf> {
        let settings = self.settings()?;
        let target = fs::canonicalize(path).map_err(|e| AppError::io("The project file was not found", e))?;
        let known = self.known_projects(&settings, None).into_values().flat_map(|k| k.files).filter_map(|f| fs::canonicalize(f).ok()).any(|f| f == target);
        let workspace = !settings.workspace.is_empty()
            && fs::canonicalize(&settings.workspace).is_ok_and(|w| target.starts_with(w))
            && target.file_name().and_then(|n| n.to_str()) == Some("project.dmb.json");
        if known || workspace {
            Ok(target)
        } else {
            Err(AppError::validation("Only saved project files this app knows are shown here", deadlock_core::safety::plain_path(&target).display().to_string()))
        }
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use std::sync::Arc;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        tauri::async_runtime::spawn_blocking(work)
            .await
            .map_err(|e| AppError::new("internal", "The installed-mods worker stopped", e))?
    }
    #[tauri::command]
    pub async fn set_installed_mod_label(state: State<'_>, identity: String, file: String, label: String) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.set_installed_mod_label(&identity, &file, &label)).await
    }
    /// Opens the addons folder, or shows one of its files selected in Explorer.
    #[tauri::command]
    pub async fn show_installed_mod(state: State<'_>, path: Option<PathBuf>) -> Result<()> {
        let app = state.inner().clone();
        background(move || {
            let target = app.addons_target(path.as_deref())?;
            let shown = if path.is_some() { tauri_plugin_opener::reveal_item_in_dir(&target) } else { tauri_plugin_opener::open_path(&target, None::<&str>) };
            shown.map_err(|e| AppError::new("io", "The folder could not be opened", e))
        })
        .await
    }
    /// Whether the shared hero tags file is in line (no lease, nothing written).
    #[tauri::command]
    pub async fn check_hero_tags(state: State<'_>) -> Result<crate::shared_tags::TagsCheck> {
        let app = state.inner().clone();
        background(move || app.check_hero_tags()).await
    }
    /// Rebuild the tags file now; its line.
    #[tauri::command]
    pub async fn rebuild_hero_tags(state: State<'_>) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.rebuild_hero_tags()).await
    }
    /// Reset all to default for the hero tags file: what was taken back, and the line.
    #[tauri::command]
    pub async fn reset_hero_tags(state: State<'_>) -> Result<crate::shared_tags::ResetDone> {
        let app = state.inner().clone();
        background(move || app.reset_hero_tags()).await
    }
    /// Whether the items file is in line, with its list (no lease, nothing written).
    #[tauri::command]
    pub async fn check_items_file(state: State<'_>) -> Result<crate::items_file::ItemsCheck> {
        let app = state.inner().clone();
        background(move || app.check_items_file()).await
    }
    /// Write the items file again from the record; its line.
    #[tauri::command]
    pub async fn rewrite_items_file(state: State<'_>) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.rewrite_items_file()).await
    }
    /// Apply a project's item changes on this PC; its line.
    #[tauri::command]
    pub async fn apply_project_items(state: State<'_>, project: Project, project_path: Option<PathBuf>, again: Vec<String>) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.apply_project_items(project, project_path, again)).await
    }
    /// A project's item rows against what is applied on this PC.
    #[tauri::command]
    pub async fn project_items_state(state: State<'_>, project: Project) -> Result<crate::items_file::ProjectState> {
        let app = state.inner().clone();
        background(move || app.project_items_state(project)).await
    }
    /// One row of the list back to the game's own, for every project it names; the line.
    #[tauri::command]
    pub async fn take_back_item(state: State<'_>, projects: Vec<String>, kind: crate::items_file::ChangeKind, key: String) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.take_back_item(projects, kind, key)).await
    }
    /// How many item changes are applied (Reset all to default's second warning).
    #[tauri::command]
    pub async fn items_counts(state: State<'_>) -> Result<crate::items_file::Counts> {
        let app = state.inner().clone();
        background(move || app.items_counts()).await
    }
    /// Reset all to default: what was taken back, and the line.
    #[tauri::command]
    pub async fn reset_items(state: State<'_>) -> Result<(crate::items_file::Counts, Option<String>)> {
        let app = state.inner().clone();
        background(move || app.reset_items()).await
    }
    /// Make an item pack… at `dest`, with names or pictures only.
    #[tauri::command]
    pub async fn make_item_pack(state: State<'_>, dest: PathBuf, kind: deadlock_pipeline::items_package::PackKind) -> Result<(deadlock_pipeline::items_package::Pack, Vec<String>)> {
        let app = state.inner().clone();
        background(move || app.make_item_pack(dest, kind)).await
    }
    /// Whether the map textures file is in line, with its list (no lease, nothing written).
    #[tauri::command]
    pub async fn check_map_textures_file(state: State<'_>) -> Result<crate::map_textures_file::MapCheck> {
        let app = state.inner().clone();
        background(move || app.check_map_textures_file()).await
    }
    /// Write the map textures file again from the record; its line.
    #[tauri::command]
    pub async fn rewrite_map_textures_file(state: State<'_>) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.rewrite_map_textures_file()).await
    }
    /// Apply a project's map texture changes on this PC; its line.
    #[tauri::command]
    pub async fn apply_project_map_textures(state: State<'_>, project: Project, project_path: Option<PathBuf>, again: Vec<String>) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.apply_project_map_textures(project, project_path, again)).await
    }
    /// A project's map rows against what is applied on this PC.
    #[tauri::command]
    pub async fn project_map_textures_state(state: State<'_>, project: Project) -> Result<crate::map_textures_file::ProjectState> {
        let app = state.inner().clone();
        background(move || app.project_map_textures_state(project)).await
    }
    /// One row of the list back to the game's own, for every project it names; the line.
    #[tauri::command]
    pub async fn take_back_map_texture(state: State<'_>, projects: Vec<String>, picture: String) -> Result<Option<String>> {
        let app = state.inner().clone();
        background(move || app.take_back_map_texture(projects, picture)).await
    }
    /// How many map texture changes are applied (Reset all to default's second warning).
    #[tauri::command]
    pub async fn map_textures_counts(state: State<'_>) -> Result<crate::map_textures_file::Counts> {
        let app = state.inner().clone();
        background(move || app.map_textures_counts()).await
    }
    /// Reset all to default: what was taken back, and the line.
    #[tauri::command]
    pub async fn reset_map_textures(state: State<'_>) -> Result<(crate::map_textures_file::Counts, Option<String>)> {
        let app = state.inner().clone();
        background(move || app.reset_map_textures()).await
    }
    /// Make a map texture pack… at `dest`.
    #[tauri::command]
    pub async fn make_map_texture_pack(state: State<'_>, dest: PathBuf) -> Result<deadlock_pipeline::map_package::Pack> {
        let app = state.inner().clone();
        background(move || app.make_map_texture_pack(dest)).await
    }
    /// Shows a saved project file of a known project selected in Explorer.
    #[tauri::command]
    pub async fn show_project_file(state: State<'_>, path: PathBuf) -> Result<()> {
        let app = state.inner().clone();
        background(move || {
            let target = app.known_project_file(&path)?;
            tauri_plugin_opener::reveal_item_in_dir(&target).map_err(|e| AppError::new("io", "The folder could not be opened", e))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_components::vpk_contents::Contents;
    use deadlock_pipeline::mod_update::{OwnOutput, Status};

    const A: &str = "vpk-tree-v1:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "vpk-tree-v1:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "vpk-tree-v1:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn installed(file: &str, identity: &str) -> InstalledMod {
        InstalledMod {
            path: format!("C:/Game/addons/{file}"),
            file: file.into(),
            bytes: 1,
            models: vec![],
            status: Status::NoHeroModel,
            note: String::new(),
            identity: identity.into(),
            unreadable: None,
            unread: false,
            contents: Contents::default(),
            shared: vec![],
            own_package: false,
            items_file: false,
            map_file: false,
            size: None,
        }
    }

    #[test]
    fn records_labels_and_outputs_are_joined_by_identity_only() {
        let records = BTreeMap::from([(A.to_owned(), InstallRecord { project_id: ID.into(), project_name: "Sample".into(), hero: "Haze".into(), file: "pak05_dir.vpk".into(), recorded: 1 })]);
        let labels = BTreeMap::from([(A.to_owned(), Label { text: "Main skin".into(), file: "pak05_dir.vpk".into(), updated: 1 }), (C.to_owned(), Label { text: "From a friend".into(), file: "pak09_dir.vpk".into(), updated: 1 })]);
        let outputs = vec![OwnOutput { identity: B.into(), project_id: ID.into(), path: "C:/ws/out/pak02_dir.vpk".into() }];
        let project = |_: &str| (Some(("Sample".to_owned(), "Haze".to_owned())), None);
        // The recorded file was renumbered by a loader: the record and label follow its contents.
        let rows = join(vec![installed("pak11_dir.vpk", A), installed("pak02_dir.vpk", B), installed("pak09_dir.vpk", C), installed("broken.vpk", "")], &records, &labels, &outputs, &project);
        assert_eq!(rows[0].label.as_deref(), Some("Main skin"));
        let made = rows[0].made.as_ref().unwrap();
        assert_eq!((made.project_name.as_str(), made.source.as_str(), made.project_file.as_deref()), ("Sample", "install", None));
        assert_eq!(rows[1].made.as_ref().unwrap().source, "output");
        assert!(rows[1].label.is_none());
        // A label without a record is only a label: no project is claimed.
        assert_eq!(rows[2].label.as_deref(), Some("From a friend"));
        assert!(rows[2].made.is_none());
        assert!(rows[3].made.is_none() && rows[3].label.is_none());
        // Two projects whose outputs hold the same files: made here, but no project is named.
        let other = "fedcba9876543210fedcba9876543210";
        let outputs = vec![
            OwnOutput { identity: B.into(), project_id: ID.into(), path: "C:/ws/a/pak02_dir.vpk".into() },
            OwnOutput { identity: B.into(), project_id: other.into(), path: "C:/ws/b/pak04_dir.vpk".into() },
            OwnOutput { identity: B.into(), project_id: ID.into(), path: "C:/ws/a/pak03_dir.vpk".into() },
        ];
        let rows = join(vec![installed("pak02_dir.vpk", B)], &BTreeMap::new(), &BTreeMap::new(), &outputs, &project);
        let made = rows[0].made.as_ref().unwrap();
        assert!(made.several && made.project_id.is_empty() && made.project_name.is_empty());
        let rows = join(vec![installed("pak02_dir.vpk", B)], &BTreeMap::new(), &BTreeMap::new(), &outputs[..1], &project);
        assert!(!rows[0].made.as_ref().unwrap().several);
    }

    /// A game archive with `entries`, in `dir`.
    fn game(dir: &Path, entries: &[(&str, &[u8])]) -> deadlock_vpk::Vpk {
        let stage = dir.join("stage");
        for (relative, bytes) in entries {
            let file = stage.join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        let paths: Vec<String> = entries.iter().map(|(p, _)| (*p).to_owned()).collect();
        let target = dir.join("pak02_dir.vpk");
        deadlock_vpk::write_vpk(&stage, &paths, &target, None, 2, &mut || Ok(())).unwrap();
        deadlock_vpk::Vpk::open(&target).unwrap()
    }

    #[test]
    fn the_build_record_names_the_carried_model_and_what_a_game_update_changed_only_for_its_own_file() {
        const MODEL: &str = "models/heroes_wip/sample/sample.vmdl_c";
        const GRAPH: &str = "animation/graphs/sample/sample_menu.vnmgraph_c";
        let fingerprint = deadlock_components::resource_fingerprint;
        let manifest = |model_enabled: bool, model_original: &str, graph_original: &str| {
            serde_json::json!({
                "schema": 1,
                "package": {"path": "C:/ws/p/output/pak05_dir.vpk"},
                "customization": {"model_enabled": model_enabled, "animations": {
                    "files": [], "compile_sources": [], "replacements": [],
                    "graphs": [{"target": GRAPH, "clip": "sample_select", "original_sha256": graph_original, "output_sha256": "b"}],
                    "carry_model": true,
                    "models": [{"target": MODEL, "scenes": 2, "original_sha256": model_original, "output_sha256": "c"}],
                }},
            })
        };
        let identity_of = |path: &Path| (path == Path::new("C:/ws/p/output/pak05_dir.vpk")).then(|| A.to_owned());
        let temp = tempfile::tempdir().unwrap();
        let archive = game(temp.path(), &[(MODEL, b"model"), (GRAPH, b"graph after an update")]);
        let record = manifest(false, &fingerprint(b"model"), &fingerprint(b"graph"));
        // Its own file: the hero's own model carried for its cloth; the menu file the game changed since.
        let facts = build_facts(&record, A, &identity_of, Some(&archive)).unwrap();
        assert_eq!(facts, BuildFacts { cloth_models: vec![MODEL.into()], old_menu_files: vec![GRAPH.into()], old_models: vec![] });
        // Without the game: nothing compared.
        assert_eq!(build_facts(&record, A, &identity_of, None).unwrap().old_menu_files, Vec::<String>::new());
        // The model changed too; a build with a model of its own carries the hero's for nothing.
        let facts = build_facts(&manifest(true, &fingerprint(b"model before"), &fingerprint(b"graph after an update")), A, &identity_of, Some(&archive)).unwrap();
        assert_eq!(facts, BuildFacts { cloth_models: vec![], old_menu_files: vec![], old_models: vec![MODEL.into()] });
        // Another file than the record's package, a package that is gone, a bundle record, a record of nothing carried: no claim.
        assert_eq!(build_facts(&record, B, &identity_of, Some(&archive)), None);
        assert_eq!(build_facts(&record, A, &|_| None, Some(&archive)), None);
        assert_eq!(build_facts(&record, "", &identity_of, Some(&archive)), None);
        assert_eq!(build_facts(&serde_json::json!({"package": {"path": "C:/ws/p/output/pak05_dir.vpk"}, "bundle": {}}), A, &identity_of, Some(&archive)), None);
        let mut plain = record.clone();
        plain["customization"]["animations"]["graphs"] = serde_json::json!([]);
        plain["customization"]["animations"]["models"] = serde_json::json!([]);
        assert_eq!(build_facts(&plain, A, &identity_of, Some(&archive)), None);
    }

    #[test]
    fn labels_are_kept_in_the_state_folder_and_follow_an_update() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        assert_eq!(app.set_installed_mod_label(A, "pak05_dir.vpk", "  Main\u{7} skin  ").unwrap().as_deref(), Some("Main skin"));
        let long = "x".repeat(200);
        assert_eq!(app.set_installed_mod_label(B, "pak06_dir.vpk", &long).unwrap().unwrap().chars().count(), MAX_LABEL_CHARS);
        assert!(app.set_installed_mod_label("not an identity", "x.vpk", "label").is_err());
        let labels: Labels = read(&app.labels_path());
        assert_eq!(labels.labels[A].text, "Main skin");
        app.carry_identity(A, C);
        let labels: Labels = read(&app.labels_path());
        assert!(!labels.labels.contains_key(A) && labels.labels[C].text == "Main skin");
        assert_eq!(app.set_installed_mod_label(C, "pak05_dir.vpk", "   ").unwrap(), None);
        let labels: Labels = read(&app.labels_path());
        assert!(!labels.labels.contains_key(C));
    }
}
